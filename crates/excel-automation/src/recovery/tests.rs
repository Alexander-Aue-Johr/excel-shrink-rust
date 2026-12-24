use super::*;
use windows_sys::Win32::System::Registry::{RegCreateKeyW, RegDeleteTreeW, RegSetValueExW, REG_SZ};

struct TestRegistry {
    path: String,
    key: Key,
}

impl TestRegistry {
    fn new() -> Self {
        let path = format!(
            r"Software\DeltaSieve\RecoveryCleanupTests\{}",
            uuid::Uuid::new_v4()
        );
        let mut handle = ptr::null_mut();
        registry_result(unsafe {
            RegCreateKeyW(HKEY_CURRENT_USER, wide(&path).as_ptr(), &mut handle)
        })
        .unwrap();
        Self {
            path,
            key: Key(handle),
        }
    }

    fn child(&self) -> Key {
        let mut handle = ptr::null_mut();
        registry_result(unsafe {
            RegCreateKeyW(self.key.0, wide("closed-worker").as_ptr(), &mut handle)
        })
        .unwrap();
        Key(handle)
    }
}

impl Drop for TestRegistry {
    fn drop(&mut self) {
        assert!(self
            .path
            .starts_with(r"Software\DeltaSieve\RecoveryCleanupTests\"));
        let id = self.path.rsplit('\\').next().unwrap();
        uuid::Uuid::parse_str(id).unwrap();
        // Delete only the isolated test UUID subtree, never the Office registry.
        registry_result(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&self.path).as_ptr()) })
            .unwrap();
    }
}

struct TestSession {
    directory: std::path::PathBuf,
    parent: std::path::PathBuf,
}

impl TestSession {
    fn new() -> Self {
        let parent = std::env::temp_dir().canonicalize().unwrap();
        let directory = parent.join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&directory).unwrap();
        Self { directory, parent }
    }
}

impl Drop for TestSession {
    fn drop(&mut self) {
        assert_eq!(self.directory.parent(), Some(self.parent.as_path()));
        assert!(self
            .directory
            .canonicalize()
            .unwrap()
            .starts_with(&self.parent));
        uuid::Uuid::parse_str(self.directory.file_name().unwrap().to_str().unwrap()).unwrap();
        fs::remove_dir_all(&self.directory).unwrap();
    }
}

fn field_record(path: &[u16]) -> Record {
    let mut bytes = vec![0, 0, 0, 0];
    bytes.extend_from_slice(&(path.len() as u32).to_le_bytes());
    for word in path {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    bytes.extend_from_slice(&[4, 0, 0, 0]);
    Record {
        kind: REG_BINARY,
        bytes,
    }
}

fn set_value(key: &Key, name: &str, record: &Record) {
    registry_result(unsafe {
        RegSetValueExW(
            key.0,
            wide(name).as_ptr(),
            0,
            record.kind,
            record.bytes.as_ptr(),
            record.bytes.len() as u32,
        )
    })
    .unwrap();
}

#[test]
fn real_closed_worker_record_requires_its_exact_private_directory() {
    let record = Record {
        kind: REG_BINARY,
        bytes: include_bytes!("fixtures/closed-worker-record.bin").to_vec(),
    };
    let worker = Path::new(
        r"G:\deltasieve-work\post-icde2027\identity-com-native-batch0045-20261201\rebuild\workers\5e28ec01-753d-400c-a0d2-13c5d8790c88",
    );
    assert!(belongs_to_session(&record, &session_path(worker).unwrap()));
    let foreign = Path::new(
        r"G:\deltasieve-work\post-icde2027\identity-com-native-batch0045-20261201\rebuild\workers\00000000-0000-0000-0000-000000000000",
    );
    assert!(!belongs_to_session(
        &record,
        &session_path(foreign).unwrap()
    ));
}

#[test]
fn slash_and_verbatim_spelling_resolve_to_one_session_field() {
    let ordinary =
        session_path(Path::new(r"G:\work\5e28ec01-753d-400c-a0d2-13c5d8790c88")).unwrap();
    let forward = session_path(Path::new("G:/work/5e28ec01-753d-400c-a0d2-13c5d8790c88")).unwrap();
    let extended = session_path(Path::new(
        r"\\?\G:\work\5e28ec01-753d-400c-a0d2-13c5d8790c88",
    ))
    .unwrap();
    assert_eq!(ordinary, forward);
    assert_eq!(ordinary, extended);
    let lower: Vec<u16> = ordinary.iter().map(|word| ascii_fold(*word)).collect();
    assert!(belongs_to_session(&field_record(&lower), &ordinary));
}

#[test]
fn embedded_paths_prefixes_and_unknown_record_types_are_preserved() {
    let session = session_path(Path::new(r"G:\work\5e28ec01-753d-400c-a0d2-13c5d8790c88")).unwrap();
    let mut longer = session.clone();
    longer.extend("unrelated\\".encode_utf16());
    assert!(!belongs_to_session(&field_record(&longer), &session));
    let mut wrong_length = field_record(&session);
    wrong_length.bytes[4] = 0;
    assert!(!belongs_to_session(&wrong_length, &session));
    let mut unaligned = field_record(&session);
    unaligned.bytes.insert(0, 99);
    assert!(!belongs_to_session(&unaligned, &session));
    let mut wrong_type = field_record(&session);
    wrong_type.kind = REG_SZ;
    assert!(!belongs_to_session(&wrong_type, &session));
    assert!(session_path(Path::new("relative-worker")).is_err());
    assert!(session_path(Path::new(r"G:\work\not-a-worker-uuid")).is_err());
}

#[test]
fn native_cleanup_backs_up_owned_value_and_preserves_foreign_values_and_files() {
    let registry = TestRegistry::new();
    let child = registry.child();
    let session = TestSession::new();
    let own = field_record(&session_path(&session.directory).unwrap());
    let foreign_session = TestSession::new();
    let foreign = field_record(&session_path(&foreign_session.directory).unwrap());
    set_value(&child, "own", &own);
    set_value(&child, "foreign", &foreign);
    let recovery_file = session.directory.join("retained.xar");
    fs::write(&recovery_file, b"never delete recovery files").unwrap();
    assert_eq!(remove_at(&registry.path, &session.directory).unwrap(), 1);
    assert!(read_value(&child, "own").unwrap().is_none());
    assert!(read_value(&child, "foreign").unwrap().as_ref() == Some(&foreign));
    assert!(recovery_file.is_file());
    let backups = fs::read_dir(session.directory.join("recovery-registry-backups"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(backups.len(), 1);
    let backup: serde_json::Value =
        serde_json::from_slice(&fs::read(&backups[0]).unwrap()).unwrap();
    assert_eq!(backup["value_name"], "own");
    assert_eq!(backup["sha256"], sha256(&own.bytes));
    assert_eq!(
        serde_json::from_value::<Vec<u8>>(backup["bytes"].clone()).unwrap(),
        own.bytes
    );
    assert_eq!(remove_at(&registry.path, &session.directory).unwrap(), 0);
}

#[test]
fn native_changed_value_is_not_deleted() {
    let registry = TestRegistry::new();
    let child = registry.child();
    let session = TestSession::new();
    let expected = field_record(&session_path(&session.directory).unwrap());
    let foreign_session = TestSession::new();
    let foreign = field_record(&session_path(&foreign_session.directory).unwrap());
    set_value(&child, "value", &foreign);
    assert!(delete_unchanged(&child, "value", &expected).is_err());
    assert!(read_value(&child, "value").unwrap().as_ref() == Some(&foreign));
}

#[test]
fn native_backup_failure_preserves_owned_registry_value() {
    let registry = TestRegistry::new();
    let child = registry.child();
    let session = TestSession::new();
    let own = field_record(&session_path(&session.directory).unwrap());
    set_value(&child, "own", &own);
    fs::write(
        session.directory.join("recovery-registry-backups"),
        b"not a directory",
    )
    .unwrap();
    assert!(remove_at(&registry.path, &session.directory).is_err());
    assert!(read_value(&child, "own").unwrap().as_ref() == Some(&own));
}
