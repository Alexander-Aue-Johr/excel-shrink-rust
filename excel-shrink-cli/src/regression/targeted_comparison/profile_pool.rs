//! Exclusive browser profiles survive successful sessions; interrupted leases stay quarantined.
use anyhow::{ensure, Context, Result};
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    path::{Path, PathBuf},
};

#[path = "profile_code_cache.rs"]
mod code_cache;

const DEFAULT_PROFILE_SLOTS: usize = 2;
const MAX_PROFILE_SLOTS: usize = 128;
const PROFILE_CAPACITY_ENV: &str = "EXCEL_SHRINK_WEBVIEW_PROFILE_CAPACITY";

fn profile_capacity(value: Option<&str>) -> Result<usize> {
    let Some(value) = value else {
        return Ok(DEFAULT_PROFILE_SLOTS);
    };
    let capacity = value
        .parse::<usize>()
        .context("WebView profile capacity must be an integer")?;
    ensure!(
        (2..=MAX_PROFILE_SLOTS).contains(&capacity),
        "WebView profile capacity must be between 2 and {MAX_PROFILE_SLOTS}"
    );
    Ok(capacity)
}

#[derive(Debug)]
pub(super) struct Exhausted;

impl std::fmt::Display for Exhausted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("No clean WebView profile slot available; inspect active or quarantined slots")
    }
}

impl std::error::Error for Exhausted {}

pub(super) struct ProfileLease {
    pub directory: PathBuf,
    _lock: File,
}

impl ProfileLease {
    /// Claim a clean profile without waiting on another session's browser.
    pub fn acquire(root: &Path) -> Result<Self> {
        let configured = match std::env::var(PROFILE_CAPACITY_ENV) {
            Ok(value) => Some(value),
            Err(std::env::VarError::NotPresent) => None,
            Err(error) => {
                return Err(error).context(Exhausted).context("Read WebView profile capacity");
            }
        };
        let capacity = profile_capacity(configured.as_deref()).context(Exhausted)?;
        Self::acquire_with_capacity(root, capacity)
    }

    fn acquire_with_capacity(root: &Path, capacity: usize) -> Result<Self> {
        ensure!(root.is_absolute(), "WebView profile pool must be absolute");
        fs::create_dir_all(root)?;
        for index in 0..capacity {
            let directory = root.join(format!("slot-{index:03}"));
            fs::create_dir_all(&directory)?;
            let lock = OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(directory.join("lease.lock"))?;
            match lock.try_lock() {
                Ok(()) => {}
                Err(TryLockError::WouldBlock) => continue,
                Err(error) => return Err(error.into()),
            }
            if directory.join("in-use").try_exists()? {
                let recovered = fs::read(directory.join("in-use")).ok()
                    .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
                    .is_some_and(|marker| {
                        marker["session"].as_str().is_some_and(|session| {
                            super::session_profile_exit_confirmed(Path::new(session), &directory)
                                || parent_job_exit_confirmed(&marker, &directory)
                        })
                    });
                if !recovered {
                    continue;
                }
                fs::remove_file(directory.join("in-use"))?;
            }
            fs::write(directory.join("in-use"), uuid::Uuid::new_v4().to_string())?;
            return Ok(Self {
                directory,
                _lock: lock,
            });
        }
        Err(Exhausted.into())
    }

    /// Persist the unique resident path before a browser can start, for crash recovery.
    pub fn bind_session(&self, session: &Path) -> Result<()> {
        ensure!(session.is_absolute(), "Resident session must be absolute");
        let session = crate::regression::excel_automation::power_shell_path(session)?;
        #[cfg(windows)]
        let owner_started_ms = crate::native_process::current_started_unix_ms();
        #[cfg(not(windows))]
        let owner_started_ms: Option<i64> = None;
        fs::write(self.directory.join("in-use"), serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "lease_id": uuid::Uuid::new_v4().to_string(),
            "owner_pid": std::process::id(),
            "owner_started_ms": owner_started_ms,
            "session": session,
        }))?).context("Record WebView profile recovery identity")
    }

    /// Only the caller holding confirmed whole-job exit may clear the dirty marker.
    pub fn release_after_job_exit(self) -> Result<()> {
        if let Some(removed) = code_cache::maintain_after_job_exit(&self.directory)
            .context("Maintain disposable WebView code cache after confirmed job exit")?
        {
            fs::write(
                self.directory.join("code-cache-maintenance.json"),
                serde_json::to_vec(&serde_json::json!({
                    "version": 1,
                    "action": "removed_disposable_javascript_code_cache",
                    "removed_bytes": removed.bytes,
                    "removed_files": removed.files,
                    "owner_pid": std::process::id(),
                    "boundary": "exclusive_lease_after_confirmed_owned_job_exit",
                }))?,
            ).context("Record WebView code-cache maintenance")?;
        }
        fs::remove_file(self.directory.join("in-use"))
            .context("Release confirmed WebView profile")
    }
}

/// The outer owned job can certify termination even if the CLI could not run Drop.
fn parent_job_exit_confirmed(marker: &serde_json::Value, directory: &Path) -> bool {
    let Some(owner) = marker["owner_pid"].as_u64() else { return false };
    let Some(started) = marker["owner_started_ms"].as_i64() else { return false };
    #[cfg(windows)]
    if i64::try_from(owner).ok().and_then(|pid| crate::native_process::process_alive(pid, started)) != Some(false) {
        return false;
    }
    let Some(session) = marker["session"].as_str().map(Path::new) else { return false };
    let Some(output) = session.parent().and_then(Path::parent) else { return false };
    let Some(lease_id) = marker["lease_id"].as_str() else { return false };
    let Ok(profile) = crate::regression::excel_automation::power_shell_path(directory) else {
        return false;
    };
    let Ok(expected_session) = crate::regression::excel_automation::power_shell_path(session) else {
        return false;
    };
    let receipt = output.join(format!("owned-job-exit-{owner}-{started}.json"));
    fs::read(receipt).ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .is_some_and(|receipt| {
            receipt["whole_job_exit_confirmed"] == true
                && receipt["owner_pid"].as_u64() == Some(owner)
                && receipt["owner_started_ms"].as_i64() == Some(started)
                && receipt["profile_leases"].as_array().is_some_and(|leases| {
                    leases.iter().any(|lease| {
                        lease["lease_id"].as_str() == Some(lease_id)
                            && lease["profile_directory"].as_str()
                                .is_some_and(|path| Path::new(path) == Path::new(&profile))
                            && lease["session"].as_str()
                                .is_some_and(|path| Path::new(path) == Path::new(&expected_session))
                    })
                })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_records_pruned_bytecode_without_removing_persistent_state() -> Result<()> {
        let root = std::env::temp_dir().join(format!("profile-cache-release-{}", uuid::Uuid::new_v4()));
        let lease = ProfileLease::acquire(&root)?;
        let directory = lease.directory.clone();
        let cache = directory.join("private/EBWebView/Default/Code Cache/js");
        fs::create_dir_all(&cache)?;
        File::create(cache.join("bytecode"))?.set_len(64 * 1024 * 1024 + 1)?;
        fs::write(directory.join("persistent-state"), b"retain")?;

        lease.release_after_job_exit()?;

        assert!(!cache.exists());
        assert!(!directory.join("in-use").exists());
        assert_eq!(fs::read(directory.join("persistent-state"))?, b"retain");
        let receipt: serde_json::Value = serde_json::from_slice(
            &fs::read(directory.join("code-cache-maintenance.json"))?,
        )?;
        assert_eq!(receipt["removed_files"], 1);
        assert_eq!(receipt["removed_bytes"], 64 * 1024 * 1024 + 1);
        let reused = ProfileLease::acquire(&root)?;
        assert_eq!(reused.directory, directory);
        reused.release_after_job_exit()?;
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn cache_maintenance_failure_keeps_profile_quarantined() -> Result<()> {
        let root = std::env::temp_dir().join(format!("profile-cache-failure-{}", uuid::Uuid::new_v4()));
        let lease = ProfileLease::acquire(&root)?;
        let directory = lease.directory.clone();
        fs::write(directory.join("private"), b"unexpected file")?;

        assert!(lease.release_after_job_exit().is_err());

        assert!(directory.join("in-use").exists());
        assert!(!directory.join("code-cache-maintenance.json").exists());
        let next = ProfileLease::acquire(&root)?;
        assert_ne!(next.directory, directory);
        next.release_after_job_exit()?;
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn capacity_is_explicit_and_invalid_values_fail_closed() -> Result<()> {
        assert_eq!(profile_capacity(None)?, 2);
        assert_eq!(profile_capacity(Some("4"))?, 4);
        for value in ["", "0", "1", "129", "-1", "two"] {
            let error = profile_capacity(Some(value)).context(Exhausted).unwrap_err();
            assert!(super::super::profile_pool_exhausted(&error), "{value}");
        }
        Ok(())
    }

    #[test]
    fn shared_pool_capacity_bounds_live_and_quarantined_slots() -> Result<()> {
        let root = std::env::temp_dir().join(format!("profile-capacity-{}", uuid::Uuid::new_v4()));
        let mut leases = Vec::new();
        for _ in 0..4 {
            leases.push(ProfileLease::acquire_with_capacity(&root, 4)?);
        }
        assert!(ProfileLease::acquire_with_capacity(&root, 4).is_err());
        drop(leases.pop());
        assert!(ProfileLease::acquire_with_capacity(&root, 4).is_err());
        assert_eq!(fs::read_dir(&root)?.count(), 4);
        let released = leases.pop().unwrap();
        let expected = released.directory.clone();
        released.release_after_job_exit()?;
        let reused = ProfileLease::acquire_with_capacity(&root, 4)?;
        assert_eq!(reused.directory, expected);
        reused.release_after_job_exit()?;
        for lease in leases {
            lease.release_after_job_exit()?;
        }
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn leases_are_exclusive_reusable_and_quarantined_on_drop() -> Result<()> {
        let root = std::env::temp_dir().join(format!("profile-pool-{}", uuid::Uuid::new_v4()));
        let first = ProfileLease::acquire(&root)?;
        let first_path = first.directory.clone();
        fs::write(first_path.join("cached-data"), b"retain")?;
        let second = ProfileLease::acquire(&root)?;
        assert_ne!(first.directory, second.directory);
        first.release_after_job_exit()?;
        let reused = ProfileLease::acquire(&root)?;
        assert_eq!(reused.directory, first_path);
        assert_eq!(fs::read(reused.directory.join("cached-data"))?, b"retain");
        drop(reused);
        drop(second);
        assert!(ProfileLease::acquire_with_capacity(&root, 2).is_err());
        assert!(first_path.join("in-use").exists());
        assert_eq!(fs::read_dir(&root)?.count(), 2);
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn recoverable_receipt_never_bypasses_an_active_profile_lock() -> Result<()> {
        let root = std::env::temp_dir().join(format!("profile-recovery-{}", uuid::Uuid::new_v4()));
        let pool = root.join("profiles");
        let session = root.join("session");
        fs::create_dir_all(&session)?;
        let first = ProfileLease::acquire(&pool)?;
        let first_directory = first.directory.clone();
        first.bind_session(&session)?;
        let browser_directory = crate::regression::excel_automation::power_shell_path(
            &first_directory.join("private"),
        )?;
        fs::write(session.join("metrics.json"), serde_json::to_vec(&serde_json::json!({
            "profile_job_exit_confirmed":true,
            "clients":{"one":{"webview2_user_data_folder":browser_directory}},
        }))?)?;
        // Without a terminal receipt, an unlocked failed session stays quarantined.
        drop(first);
        let second = ProfileLease::acquire(&pool)?;
        assert_ne!(second.directory, first_directory);
        fs::write(session.join("launcher-result.json"), b"{}")?;
        let recovered = ProfileLease::acquire(&pool)?;
        assert_eq!(recovered.directory, first_directory);
        assert!(ProfileLease::acquire_with_capacity(&pool, 2).is_err());
        recovered.release_after_job_exit()?;
        second.release_after_job_exit()?;
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn repeated_confirmed_sessions_reuse_one_profile_beyond_the_slot_limit() -> Result<()> {
        let root = std::env::temp_dir().join(format!("profile-repeat-{}", uuid::Uuid::new_v4()));
        let first = ProfileLease::acquire(&root)?;
        let expected = first.directory.clone();
        first.release_after_job_exit()?;
        for _ in 0..(MAX_PROFILE_SLOTS * 3) {
            let lease = ProfileLease::acquire(&root)?;
            assert_eq!(lease.directory, expected);
            lease.release_after_job_exit()?;
        }
        assert_eq!(fs::read_dir(&root)?.count(), 1);
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn exhausted_pool_keeps_its_error_type_through_context() -> Result<()> {
        let root = std::env::temp_dir().join(format!("profile-exhaustion-{}", uuid::Uuid::new_v4()));
        for index in 0..MAX_PROFILE_SLOTS {
            let directory = root.join(format!("slot-{index:03}"));
            fs::create_dir_all(&directory)?;
            fs::write(directory.join("in-use"), b"unconfirmed legacy session")?;
        }
        let error = match ProfileLease::acquire(&root) {
            Ok(_) => anyhow::bail!("Exhausted pool unexpectedly admitted a browser"),
            Err(error) => error.context("Start comparison pair"),
        };
        assert!(super::super::profile_pool_exhausted(&error));
        assert!(!super::super::profile_pool_exhausted(&anyhow::anyhow!(
            "Workbook-specific failure"
        )));
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn outer_job_recovery_requires_the_exact_process_birth_and_lease_token() -> Result<()> {
        let root = std::env::temp_dir().join(format!("profile-outer-job-{}", uuid::Uuid::new_v4()));
        let session = root.join("comparison/resident-O-unique/session");
        let directory = root.join("profiles/slot-000");
        fs::create_dir_all(session.parent().context("Session parent")?)?;
        let profile = crate::regression::excel_automation::power_shell_path(&directory)?;
        let session_path = crate::regression::excel_automation::power_shell_path(&session)?;
        let marker = serde_json::json!({
            "owner_pid":1234, "owner_started_ms":5678, "lease_id":"unique-lease", "session":session_path
        });
        let receipt_path = root.join("comparison/owned-job-exit-1234-5678.json");
        let valid = serde_json::json!({
            "owner_pid":1234, "owner_started_ms":5678, "whole_job_exit_confirmed":true,
            "profile_leases":[{"lease_id":"unique-lease", "session":session_path, "profile_directory":profile}]
        });
        assert!(!parent_job_exit_confirmed(&marker, &directory));
        fs::write(&receipt_path, serde_json::to_vec(&valid)?)?;
        assert!(parent_job_exit_confirmed(&marker, &directory));
        for invalid in [
            serde_json::json!({"owner_started_ms":9999}),
            serde_json::json!({"whole_job_exit_confirmed":false}),
            serde_json::json!({"profile_leases":[{"lease_id":"other-lease", "session":session_path, "profile_directory":profile}]}),
        ] {
            let mut receipt = valid.clone();
            for (key, value) in invalid.as_object().context("Test patch")? {
                receipt[key] = value.clone();
            }
            fs::write(&receipt_path, serde_json::to_vec(&receipt)?)?;
            assert!(!parent_job_exit_confirmed(&marker, &directory));
        }
        fs::write(&receipt_path, serde_json::to_vec(&valid)?)?;
        assert!(!parent_job_exit_confirmed(&marker, &root.join("other-profile")));
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn outer_job_recovery_accepts_windows_path_separator_variants() -> Result<()> {
        let root = std::env::temp_dir().join(format!("profile-paths-{}", uuid::Uuid::new_v4()));
        let session = root.join("comparison/resident-O-unique/session");
        let directory = root.join("profiles/slot-000");
        fs::create_dir_all(session.parent().context("Session parent")?)?;
        let session_path = crate::regression::excel_automation::power_shell_path(&session)?;
        let profile_path = crate::regression::excel_automation::power_shell_path(&directory)?;
        let marker = serde_json::json!({
            "owner_pid":1234, "owner_started_ms":5678,
            "lease_id":"unique-lease", "session":session_path
        });
        let receipt = serde_json::json!({
            "owner_pid":1234, "owner_started_ms":5678, "whole_job_exit_confirmed":true,
            "profile_leases":[{
                "lease_id":"unique-lease",
                "session":session_path,
                "profile_directory":profile_path,
            }]
        });
        fs::write(root.join("comparison/owned-job-exit-1234-5678.json"),
            serde_json::to_vec(&receipt)?)?;
        // PowerShell emits backslashes even when the pool environment used slashes.
        let slash_directory = PathBuf::from(directory.to_string_lossy().replace('\\', "/"));
        assert!(parent_job_exit_confirmed(&marker, &slash_directory));
        assert!(!parent_job_exit_confirmed(&marker, &root.join("other-profile")));
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Child probe invoked by profile_exclusion_holds_across_processes"]
    fn acquire_profile_in_child_process() -> Result<()> {
        let root = PathBuf::from(std::env::var_os("PROFILE_POOL_TEST_ROOT").context("Missing test pool")?);
        let output = PathBuf::from(std::env::var_os("PROFILE_POOL_TEST_OUTPUT").context("Missing test output")?);
        let lease = ProfileLease::acquire(&root)?;
        fs::write(output, lease.directory.to_string_lossy().as_bytes())?;
        lease.release_after_job_exit()
    }

    #[cfg(windows)]
    #[test]
    fn profile_exclusion_holds_across_processes() -> Result<()> {
        let root = std::env::temp_dir().join(format!("profile-processes-{}", uuid::Uuid::new_v4()));
        let pool = root.join("profiles");
        let output = root.join("child-profile.txt");
        let parent = ProfileLease::acquire(&pool)?;
        let first_directory = parent.directory.clone();
        let run_child = || -> Result<PathBuf> {
            let status = std::process::Command::new(std::env::current_exe()?)
                .args(["--exact", "regression::targeted_comparison::host::profile_pool::tests::acquire_profile_in_child_process", "--ignored"])
                .env("PROFILE_POOL_TEST_ROOT", &pool)
                .env("PROFILE_POOL_TEST_OUTPUT", &output)
                .status()?;
            ensure!(status.success(), "Child profile lease probe failed");
            Ok(PathBuf::from(fs::read_to_string(&output)?))
        };
        assert_ne!(run_child()?, first_directory);
        parent.release_after_job_exit()?;
        assert_eq!(run_child()?, first_directory);
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
