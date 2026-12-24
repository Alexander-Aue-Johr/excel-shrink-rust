//! Disposable JavaScript bytecode cache maintenance at a confirmed process-exit boundary.
use std::{fs, io, path::Path};

const MAX_CACHE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_CACHE_FILES: u64 = 8192;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct RemovedCache {
    pub bytes: u64,
    pub files: u64,
}

/// The caller must hold the profile lease and have confirmed whole owned-job exit.
/// Persistent browser state and every cache outside this exact subtree remain intact.
pub(super) fn maintain_after_job_exit(profile: &Path) -> io::Result<Option<RemovedCache>> {
    maintain_with_limits(profile, MAX_CACHE_BYTES, MAX_CACHE_FILES)
}

fn maintain_with_limits(
    profile: &Path,
    max_bytes: u64,
    max_files: u64,
) -> io::Result<Option<RemovedCache>> {
    if !profile.is_absolute() {
        return Err(io::Error::other("Profile cache root must be absolute"));
    }
    require_real_directory(profile)?;
    let mut cache = profile.to_owned();
    for component in ["private", "EBWebView", "Default", "Code Cache", "js"] {
        cache.push(component);
        match fs::symlink_metadata(&cache) {
            Ok(_) => require_real_directory(&cache)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        }
    }
    let mut footprint = RemovedCache::default();
    measure_real_tree(&cache, &mut footprint)?;
    if footprint.bytes <= max_bytes && footprint.files <= max_files {
        return Ok(None);
    }
    // The exclusive lease and confirmed process exit prevent a browser from writing
    // during this scan/removal. Refuse junctions and links before entering any tree.
    fs::remove_dir_all(&cache)?;
    Ok(Some(footprint))
}

fn require_real_directory(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    require_non_link(&metadata)?;
    if !metadata.is_dir() {
        return Err(io::Error::other("Expected a real profile cache directory"));
    }
    Ok(())
}

fn require_non_link(metadata: &fs::Metadata) -> io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return Err(io::Error::other("Refuse profile cache reparse point"));
        }
    }
    if metadata.file_type().is_symlink() {
        return Err(io::Error::other("Refuse profile cache symbolic link"));
    }
    Ok(())
}

fn measure_real_tree(directory: &Path, footprint: &mut RemovedCache) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        let metadata = fs::symlink_metadata(&path)?;
        require_non_link(&metadata)?;
        if metadata.is_dir() {
            measure_real_tree(&path, footprint)?;
        } else if metadata.is_file() {
            footprint.bytes += metadata.len();
            footprint.files += 1;
        } else {
            return Err(io::Error::other("Unexpected profile cache file type"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let root =
            std::env::temp_dir().join(format!("profile-code-cache-{}-{name}", std::process::id()));
        assert!(!root.exists());
        let cache = root.join("private/EBWebView/Default/Code Cache/js");
        fs::create_dir_all(&cache).unwrap();
        (root, cache)
    }

    #[test]
    fn leaves_small_cache_and_persistent_browser_state_intact() -> io::Result<()> {
        let (root, cache) = fixture("small");
        fs::write(cache.join("bytecode"), b"compiled")?;
        fs::write(root.join("persistent-state"), b"keep")?;
        assert_eq!(maintain_with_limits(&root, 8, 1)?, None);
        assert_eq!(fs::read(cache.join("bytecode"))?, b"compiled");
        assert_eq!(fs::read(root.join("persistent-state"))?, b"keep");
        fs::remove_dir_all(root)
    }

    #[test]
    fn prunes_only_exact_bytecode_tree_when_either_limit_is_exceeded() -> io::Result<()> {
        for (name, bytes, files) in [("bytes", 1, 100), ("files", 100, 0)] {
            let (root, cache) = fixture(name);
            fs::create_dir(cache.join("index-dir"))?;
            fs::write(cache.join("index-dir/index"), b"compiled")?;
            let sibling = cache.parent().unwrap().join("wasm");
            fs::create_dir(&sibling)?;
            fs::write(sibling.join("keep"), b"retain")?;
            assert_eq!(
                maintain_with_limits(&root, bytes, files)?,
                Some(RemovedCache { bytes: 8, files: 1 })
            );
            assert!(!cache.exists());
            assert_eq!(fs::read(sibling.join("keep"))?, b"retain");
            assert_eq!(maintain_after_job_exit(&root)?, None);
            fs::remove_dir_all(root)?;
        }
        Ok(())
    }

    #[test]
    fn rejects_relative_roots_and_unexpected_parent_files() -> io::Result<()> {
        assert!(maintain_after_job_exit(Path::new("relative-profile")).is_err());
        let (root, cache) = fixture("wrong-parent");
        fs::remove_dir_all(root.join("private"))?;
        fs::write(root.join("private"), b"not a directory")?;
        assert!(maintain_with_limits(&root, 0, 0).is_err());
        assert!(!cache.exists());
        assert_eq!(fs::read(root.join("private"))?, b"not a directory");
        fs::remove_dir_all(root)
    }

    #[cfg(windows)]
    #[test]
    fn refuses_nested_junction_without_touching_its_target() -> io::Result<()> {
        let (root, cache) = fixture("junction");
        let target = root.join("outside-cache");
        fs::create_dir(&target)?;
        fs::write(target.join("keep"), b"retain")?;
        let link = cache.join("redirect");
        let status = std::process::Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .output()?;
        assert!(status.status.success(), "Could not create junction fixture");
        assert!(maintain_with_limits(&root, 0, 0).is_err());
        assert_eq!(fs::read(target.join("keep"))?, b"retain");
        fs::remove_dir(&link)?;
        fs::remove_dir_all(root)
    }
}
