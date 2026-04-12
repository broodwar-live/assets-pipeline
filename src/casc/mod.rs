mod ffi;

use anyhow::{Context, Result, bail};
use std::ffi::CString;
use std::path::Path;
use tracing::debug;

/// CASC storage handle for reading files from SC:Remastered installs.
pub struct CascStorage {
    handle: ffi::HANDLE,
}

impl CascStorage {
    /// Open a CASC storage from a StarCraft install directory.
    ///
    /// `path` should point to the install root (e.g. `/Applications/StarCraft/`).
    pub fn open(path: &Path) -> Result<Self> {
        let path_str = CString::new(path.to_string_lossy().as_bytes())
            .context("invalid path for CASC storage")?;

        let mut handle: ffi::HANDLE = std::ptr::null_mut();

        let ok =
            unsafe { ffi::CascOpenStorage(path_str.as_ptr(), ffi::CASC_LOCALE_ALL, &mut handle) };

        if !ok || handle.is_null() {
            let err = unsafe { ffi::GetCascError() };
            bail!(
                "failed to open CASC storage at {}: error code {err}",
                path.display()
            );
        }

        debug!(path = %path.display(), "opened CASC storage");
        Ok(Self { handle })
    }

    /// Read a file from the CASC storage by its internal path.
    ///
    /// Paths can use forward or backslashes: `unit/terran/marine.grp` or `unit\terran\marine.grp`
    pub fn read_file(&self, internal_path: &str) -> Result<Vec<u8>> {
        debug!(path = internal_path, "reading from CASC");

        let path_cstr = CString::new(internal_path)
            .with_context(|| format!("invalid file path: {internal_path}"))?;

        let mut file_handle: ffi::HANDLE = std::ptr::null_mut();

        let ok = unsafe {
            ffi::CascOpenFile(
                self.handle,
                path_cstr.as_ptr() as *const std::ffi::c_void,
                ffi::CASC_LOCALE_ALL,
                ffi::CASC_OPEN_BY_NAME,
                &mut file_handle,
            )
        };

        if !ok || file_handle.is_null() {
            let err = unsafe { ffi::GetCascError() };
            bail!("file not found in CASC: {internal_path} (error code {err})");
        }

        // Get file size
        let mut file_size: u64 = 0;
        let ok = unsafe { ffi::CascGetFileSize64(file_handle, &mut file_size) };
        if !ok {
            unsafe { ffi::CascCloseFile(file_handle) };
            bail!("failed to get file size for: {internal_path}");
        }

        // Read file contents
        let mut buf = vec![0u8; file_size as usize];
        let mut bytes_read: ffi::DWORD = 0;

        let ok = unsafe {
            ffi::CascReadFile(
                file_handle,
                buf.as_mut_ptr() as *mut std::ffi::c_void,
                file_size as ffi::DWORD,
                &mut bytes_read,
            )
        };

        unsafe { ffi::CascCloseFile(file_handle) };

        if !ok {
            let err = unsafe { ffi::GetCascError() };
            bail!("failed to read CASC file: {internal_path} (error code {err})");
        }

        buf.truncate(bytes_read as usize);
        debug!(path = internal_path, size = bytes_read, "read from CASC");
        Ok(buf)
    }

    /// Enumerate files in the CASC storage matching a glob pattern.
    ///
    /// For example, `"*.wpe"` finds all WPE palette files, `"*"` lists everything.
    /// Returns a list of `(file_name, file_size)` pairs.
    pub fn find_files(&self, mask: &str) -> Result<Vec<(String, u64)>> {
        let mask_cstr =
            CString::new(mask).with_context(|| format!("invalid search mask: {mask}"))?;

        let mut find_data: ffi::CascFindData = unsafe { std::mem::zeroed() };

        let find_handle = unsafe {
            ffi::CascFindFirstFile(
                self.handle,
                mask_cstr.as_ptr(),
                &mut find_data,
                std::ptr::null(),
            )
        };

        // CascFindFirstFile returns -1 cast to pointer on failure
        if find_handle.is_null() || find_handle == (-1isize as *mut std::ffi::c_void) {
            let err = unsafe { ffi::GetCascError() };
            // Error code 2 = ERROR_FILE_NOT_FOUND — no matches, not a real error
            if err == 2 {
                return Ok(Vec::new());
            }
            bail!("CascFindFirstFile failed for mask '{mask}': error code {err}");
        }

        let mut results = Vec::new();

        // Process first result
        let name = extract_file_name(&find_data);
        results.push((name, find_data.file_size));

        // Iterate remaining results
        loop {
            let mut next_data: ffi::CascFindData = unsafe { std::mem::zeroed() };
            let ok = unsafe { ffi::CascFindNextFile(find_handle, &mut next_data) };
            if !ok {
                break;
            }
            let name = extract_file_name(&next_data);
            results.push((name, next_data.file_size));
        }

        unsafe { ffi::CascFindClose(find_handle) };

        debug!(mask, count = results.len(), "CASC file search complete");
        Ok(results)
    }
}

/// Extract a null-terminated file name from CASC_FIND_DATA.
fn extract_file_name(data: &ffi::CascFindData) -> String {
    let bytes: &[u8] = unsafe {
        std::slice::from_raw_parts(data.sz_file_name.as_ptr() as *const u8, ffi::MAX_PATH)
    };
    // Find the null terminator
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..len]).into_owned()
}

impl Drop for CascStorage {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { ffi::CascCloseStorage(self.handle) };
        }
    }
}

// SAFETY: CascLib's storage handle is thread-safe for concurrent reads.
unsafe impl Send for CascStorage {}
