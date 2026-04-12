use anyhow::{Context, Result};
use mpq::Archive;
use std::path::Path;
use tracing::debug;

/// Thin wrapper around the `mpq` crate for extracting files from BW archives.
pub struct MpqArchive {
    archive: Archive,
}

impl MpqArchive {
    pub fn open(path: &Path) -> Result<Self> {
        let archive = Archive::open(path)
            .with_context(|| format!("failed to open MPQ archive: {}", path.display()))?;
        Ok(Self { archive })
    }

    /// Extract a file from the archive by its internal path.
    ///
    /// MPQ paths use backslashes: `unit\\terran\\marine.grp`
    pub fn read_file(&mut self, internal_path: &str) -> Result<Vec<u8>> {
        debug!(path = internal_path, "extracting from MPQ");

        let file = self
            .archive
            .open_file(internal_path)
            .with_context(|| format!("file not found in MPQ: {internal_path}"))?;

        let size = file.size();
        let mut buf = vec![0u8; size as usize];
        file.read(&mut self.archive, &mut buf)
            .with_context(|| format!("failed to read MPQ file: {internal_path}"))?;

        Ok(buf)
    }
}
