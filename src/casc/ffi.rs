//! Minimal FFI bindings to CascLib.
//!
//! Only the functions we actually use are declared here.

use std::ffi::c_void;
use std::os::raw::{c_char, c_int};

pub type HANDLE = *mut c_void;
pub type DWORD = u32;
pub type LPCSTR = *const c_char;

pub const CASC_OPEN_BY_NAME: DWORD = 0x00000000;
pub const CASC_LOCALE_ALL: DWORD = 0xFFFFFFFF;

/// Maximum path length in CascLib (matches CascPort.h on non-Windows).
pub const MAX_PATH: usize = 1024;

/// MD5 hash size used by CascLib for content/encoded keys.
pub const MD5_HASH_SIZE: usize = 0x10;

/// Name type returned in CASC_FIND_DATA.
/// We only care about whether we got a real name, so we store it as u32.
pub type CascNameType = u32;

/// Mirror of CascLib's CASC_FIND_DATA structure.
///
/// Field layout must match the C struct exactly. The bitfield `bFileAvailable:1`
/// and the subsequent `NameType` enum are packed into adjacent u32 fields — since
/// we only read `szFileName` and `FileSize`, exact bitfield layout doesn't matter
/// as long as the overall struct size is correct.
#[repr(C)]
pub struct CascFindData {
    /// Full file name (null-terminated, up to MAX_PATH bytes).
    pub sz_file_name: [c_char; MAX_PATH],
    /// Content key (16 bytes).
    pub c_key: [u8; MD5_HASH_SIZE],
    /// Encoded key (16 bytes).
    pub e_key: [u8; MD5_HASH_SIZE],
    /// Tag bitmask.
    pub tag_bit_mask: u64,
    /// File size from CKey entry.
    pub file_size: u64,
    /// Pointer to plain name within sz_file_name (set by CascLib).
    pub sz_plain_name: *mut c_char,
    /// File data ID.
    pub dw_file_data_id: DWORD,
    /// Locale flags.
    pub dw_locale_flags: DWORD,
    /// Content flags.
    pub dw_content_flags: DWORD,
    /// Span count.
    pub dw_span_count: DWORD,
    /// Bitfield: bFileAvailable (1 bit) — stored as u32 due to C bitfield packing.
    pub b_file_available: DWORD,
    /// Name type enum.
    pub name_type: CascNameType,
}

unsafe extern "C" {
    pub fn CascOpenStorage(szParams: LPCSTR, dwLocaleMask: DWORD, phStorage: *mut HANDLE) -> bool;

    pub fn CascCloseStorage(hStorage: HANDLE) -> bool;

    pub fn CascOpenFile(
        hStorage: HANDLE,
        pvFileName: *const c_void,
        dwLocaleFlags: DWORD,
        dwOpenFlags: DWORD,
        phFile: *mut HANDLE,
    ) -> bool;

    pub fn CascGetFileSize64(hFile: HANDLE, pFileSize: *mut u64) -> bool;

    pub fn CascReadFile(
        hFile: HANDLE,
        lpBuffer: *mut c_void,
        dwToRead: DWORD,
        pdwRead: *mut DWORD,
    ) -> bool;

    pub fn CascCloseFile(hFile: HANDLE) -> bool;

    pub fn GetCascError() -> c_int;

    /// Begin enumerating files in a CASC storage.
    ///
    /// `szMask` is a glob pattern (e.g. `"*.wpe"` or `"*"` for all files).
    /// `szListFile` can be null to use the storage's built-in file list.
    /// Returns INVALID_HANDLE_VALUE on failure.
    pub fn CascFindFirstFile(
        hStorage: HANDLE,
        szMask: LPCSTR,
        pFindData: *mut CascFindData,
        szListFile: LPCSTR,
    ) -> HANDLE;

    /// Continue enumerating files. Returns false when no more files match.
    pub fn CascFindNextFile(hFind: HANDLE, pFindData: *mut CascFindData) -> bool;

    /// Close a find handle.
    pub fn CascFindClose(hFind: HANDLE) -> bool;
}
