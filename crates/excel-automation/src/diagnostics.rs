//! Delete disposable Office logs once an exclusive file handle can be acquired.
use std::{fs, io, os::windows::fs::OpenOptionsExt, path::Path};

#[derive(Debug, Default)]
pub struct Cleanup {
    pub deleted_files: u64,
    pub deleted_bytes: u64,
    pub skipped_files: u64,
}

/// Only visit Diagnostics/EXCEL below the caller's known Excel temporary root.
/// Live file handles prevent deletion even when their sharing flags allow delete.
pub fn remove_closed_logs(temporary: &Path) -> io::Result<Cleanup> {
    let root = temporary.join("Diagnostics").join("EXCEL");
    let mut result = Cleanup::default();
    if !root.try_exists()? {
        return Ok(result);
    }
    let mut directories = vec![root];
    while let Some(directory) = directories.pop() {
        if fs::symlink_metadata(&directory)?.file_type().is_symlink() {
            continue;
        }
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            // Windows junctions and other reparse points must never be traversed.
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x400 != 0 {
                continue;
            }
            if metadata.is_dir() {
                directories.push(entry.path());
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !(name.starts_with("additional") || name.starts_with("primary"))
                || !(name.ends_with(".log") || name.ends_with(".etl"))
            {
                continue;
            }
            // OPEN_EXISTING, no sharing, DELETE_ON_CLOSE and OPEN_REPARSE_POINT.
            // Keeping deletion on this handle avoids a close-then-unlink race.
            match fs::OpenOptions::new()
                .read(true)
                .write(true)
                .share_mode(0)
                .custom_flags(0x04000000 | 0x00200000)
                .open(entry.path())
            {
                Ok(file) => {
                    let length = file.metadata()?.len();
                    drop(file);
                    result.deleted_files += 1;
                    result.deleted_bytes += length;
                }
                Err(error) if matches!(error.raw_os_error(), Some(2 | 3 | 5 | 32 | 33)) => {
                    result.skipped_files += 1;
                }
                Err(error) => return Err(error),
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletes_only_closed_diagnostics_and_preserves_other_files() {
        let temporary =
            std::env::temp_dir().join(format!("excel-diagnostics-{}", uuid::Uuid::new_v4()));
        let root = temporary.join("Diagnostics/EXCEL/Additional");
        fs::create_dir_all(&root).unwrap();
        let closed = root.join("Additional-closed.log");
        let live = root.join("Primary-live.log");
        let other = root.join("report.json");
        fs::write(&closed, b"disposable").unwrap();
        fs::write(&live, b"active").unwrap();
        fs::write(&other, b"evidence").unwrap();
        // A logger can permit FILE_SHARE_DELETE and still must remain protected.
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(7)
            .open(&live)
            .unwrap();
        let first = remove_closed_logs(&temporary).unwrap();
        assert_eq!(first.deleted_files, 1);
        assert_eq!(first.skipped_files, 1);
        assert!(!closed.exists());
        assert!(live.exists());
        assert!(other.exists());
        drop(held);
        assert_eq!(remove_closed_logs(&temporary).unwrap().deleted_files, 1);
        fs::remove_dir_all(temporary).unwrap();
    }
}
