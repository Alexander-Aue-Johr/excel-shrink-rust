//! Remove only recovery values bound to a closed, run-owned worker directory.
use anyhow::{ensure, Context, Result};
use corpus_runner::artifacts::{atomic_write, sha256};
use serde_json::json;
use std::{fs, path::Path, ptr};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS},
    System::Registry::{
        RegCloseKey, RegDeleteValueW, RegEnumKeyExW, RegEnumValueW, RegOpenKeyExW,
        RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_ENUMERATE_SUB_KEYS, KEY_QUERY_VALUE,
        KEY_SET_VALUE, REG_BINARY,
    },
};

const RECOVERY_ROOT: &str = r"Software\Microsoft\Office\16.0\Excel\Resiliency\DocumentRecovery";
const MAX_RECORD_BYTES: usize = 1024 * 1024;
const MAX_CHILD_KEYS: u32 = 4096;
const MAX_VALUES_PER_KEY: u32 = 512;

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: Each successful open transfers exactly one registry handle here.
        unsafe { RegCloseKey(self.0) };
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn registry_result(status: u32) -> Result<()> {
    ensure!(
        status == 0,
        "registry operation: {}",
        std::io::Error::from_raw_os_error(status as i32)
    );
    Ok(())
}

fn open(parent: HKEY, path: &str, access: u32) -> Result<Option<Key>> {
    let mut handle = ptr::null_mut();
    // SAFETY: Strings are NUL-terminated; handle points to writable storage.
    let status = unsafe { RegOpenKeyExW(parent, wide(path).as_ptr(), 0, access, &mut handle) };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    registry_result(status)?;
    Ok(Some(Key(handle)))
}

fn child_names(key: &Key) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for index in 0..MAX_CHILD_KEYS {
        let mut buffer = [0u16; 256];
        let mut length = buffer.len() as u32;
        // SAFETY: Buffer length matches capacity. Optional output pointers are unused.
        let status = unsafe {
            RegEnumKeyExW(
                key.0,
                index,
                buffer.as_mut_ptr(),
                &mut length,
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if status == ERROR_NO_MORE_ITEMS {
            return Ok(names);
        }
        registry_result(status)?;
        names.push(String::from_utf16(&buffer[..length as usize])?);
    }
    anyhow::bail!("Excel recovery key enumeration exceeded its bound")
}

fn value_names(key: &Key) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for index in 0..MAX_VALUES_PER_KEY {
        let mut buffer = vec![0u16; 16_384];
        let mut length = buffer.len() as u32;
        // SAFETY: Only the value name is requested, using the supplied bounded buffer.
        let status = unsafe {
            RegEnumValueW(
                key.0,
                index,
                buffer.as_mut_ptr(),
                &mut length,
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if status == ERROR_NO_MORE_ITEMS {
            return Ok(names);
        }
        registry_result(status)?;
        names.push(String::from_utf16(&buffer[..length as usize])?);
    }
    anyhow::bail!("Excel recovery value enumeration exceeded its bound")
}

#[derive(PartialEq, Eq)]
struct Record {
    kind: u32,
    bytes: Vec<u8>,
}

fn read_value(key: &Key, name: &str) -> Result<Option<Record>> {
    let name = wide(name);
    let mut kind = 0;
    let mut length = 0;
    // SAFETY: The first call requests only type and required data length.
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            ptr::null(),
            &mut kind,
            ptr::null_mut(),
            &mut length,
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    registry_result(status)?;
    ensure!(
        length as usize <= MAX_RECORD_BYTES,
        "Excel recovery record exceeds the backup bound"
    );
    let mut bytes = vec![0u8; length as usize];
    // SAFETY: The second call receives a buffer of the previously queried size.
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            ptr::null(),
            &mut kind,
            bytes.as_mut_ptr(),
            &mut length,
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    ensure!(
        status != ERROR_MORE_DATA,
        "Excel recovery record changed size during inspection"
    );
    registry_result(status)?;
    bytes.truncate(length as usize);
    Ok(Some(Record { kind, bytes }))
}

fn session_path(directory: &Path) -> Result<Vec<u16>> {
    ensure!(
        directory.is_absolute(),
        "Recovery cleanup requires an absolute worker directory"
    );
    let name = directory
        .file_name()
        .and_then(|name| name.to_str())
        .context("worker UUID missing")?;
    uuid::Uuid::parse_str(name).context("recovery cleanup requires a private worker UUID")?;
    let path = directory
        .to_str()
        .context("worker path is not Unicode")?
        .replace('/', "\\");
    let path = path.strip_prefix(r"\\?\").unwrap_or(&path);
    Ok(format!("{}\\", path.trim_end_matches('\\'))
        .encode_utf16()
        .collect())
}

fn ascii_fold(word: u16) -> u16 {
    if (b'A' as u16..=b'Z' as u16).contains(&word) {
        word + 32
    } else {
        word
    }
}

fn belongs_to_session(record: &Record, session: &[u16]) -> bool {
    if record.kind != REG_BINARY || record.bytes.len() < 4 + session.len() * 2 {
        return false;
    }
    // Observed Office records contain a length-prefixed UTF-16 working directory.
    // Require that whole field, including its trailing separator, not a substring.
    // Unknown encodings/layouts remain untouched. No recovery-file path is deleted.
    let expected_length = (session.len() as u32).to_le_bytes();
    for offset in (4..=record.bytes.len() - session.len() * 2).step_by(2) {
        if record.bytes[offset - 4..offset] != expected_length {
            continue;
        }
        let matches = record.bytes[offset..offset + session.len() * 2]
            .chunks_exact(2)
            .zip(session)
            .all(|(bytes, expected)| {
                ascii_fold(u16::from_le_bytes([bytes[0], bytes[1]])) == ascii_fold(*expected)
            });
        if matches {
            return true;
        }
    }
    false
}

fn delete_unchanged(key: &Key, name: &str, expected: &Record) -> Result<()> {
    let Some(current) = read_value(key, name)? else {
        return Ok(());
    };
    ensure!(
        current == *expected,
        "Excel recovery value changed after backup; left untouched"
    );
    // SAFETY: Delete only this immediately rechecked value, never a key or subtree.
    let status = unsafe { RegDeleteValueW(key.0, wide(name).as_ptr()) };
    if status != ERROR_FILE_NOT_FOUND {
        registry_result(status)?;
    }
    Ok(())
}

/// The caller must first verify helper and exact Excel process exit.
/// Back up matching values before removal; preserve all files and foreign records.
pub(crate) fn remove_closed_worker_values(directory: &Path) -> Result<usize> {
    remove_at(RECOVERY_ROOT, directory)
}

fn remove_at(root_path: &str, directory: &Path) -> Result<usize> {
    ensure!(directory.is_dir(), "Closed worker directory is missing");
    let session = session_path(directory)?;
    let Some(root) = open(HKEY_CURRENT_USER, root_path, KEY_ENUMERATE_SUB_KEYS)? else {
        return Ok(0);
    };
    let mut processed = 0;
    for child in child_names(&root)? {
        let Some(key) = open(root.0, &child, KEY_QUERY_VALUE | KEY_SET_VALUE)? else {
            continue;
        };
        for name in value_names(&key)? {
            let Some(record) = read_value(&key, &name)? else {
                continue;
            };
            if !belongs_to_session(&record, &session) {
                continue;
            }
            let backup_directory = directory.join("recovery-registry-backups");
            fs::create_dir_all(&backup_directory)?;
            let backup = backup_directory.join(format!("{}.json", uuid::Uuid::new_v4()));
            let payload = json!({
                "registry_key":format!("{root_path}\\{child}"), "value_name":name,
                "registry_type":record.kind, "bytes":record.bytes,
                "sha256":sha256(&record.bytes), "closed_worker_directory":directory,
                "scope":"Exact closed-worker working-directory field; no keys or recovery files removed."
            });
            atomic_write(&backup, &serde_json::to_vec_pretty(&payload)?)?;
            ensure!(
                fs::read(&backup)? == serde_json::to_vec_pretty(&payload)?,
                "Recovery backup verification failed"
            );
            delete_unchanged(&key, &name, &record)?;
            processed += 1;
        }
    }
    Ok(processed)
}

#[cfg(test)]
mod tests;
