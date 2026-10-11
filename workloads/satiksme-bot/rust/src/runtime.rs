//! Observed active-runtime state. The private analyzer remains in its own Go worker.
use crate::time::Time;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CatalogStatus {
    pub loaded: bool,
    pub loaded_from_fallback: bool,
    pub generated_at: Time,
    pub last_refresh_attempt: Time,
    pub last_refresh_success: Time,
    pub last_refresh_error: String,
    pub stop_count: usize,
    pub route_count: usize,
}
#[derive(Clone, Default)]
pub struct Runtime {
    pub started_at: Time,
    pub commit: Option<&'static str>,
    pub build_time: Option<&'static str>,
    pub dirty: Option<&'static str>,
    pub release_id: Option<&'static str>,
    pub source_sha256: Option<&'static str>,
    pub analyzer_dry_run: bool,
    pub web_enabled: bool,
    pub web_listening: bool,
    pub web_bind_addr: String,
    pub last_fatal_error: String,
    pub telegram_success: Time,
    pub telegram_error_at: Time,
    pub telegram_errors: usize,
    pub telegram_error: String,
    pub telegram_update_id: i64,
    pub dump_pending: i64,
    pub dump_success: Time,
    pub dump_error: String,
    pub dump_attempt: Time,
}
impl Runtime {
    pub fn baked<'a>(value: Option<&'a str>, default: &'a str) -> &'a str {
        value.unwrap_or(default)
    }
    pub fn telegram_success(&mut self, at: Time, update_id: i64) {
        self.telegram_success = at.utc();
        self.telegram_errors = 0;
        self.telegram_error_at = Time::default();
        self.telegram_error.clear();
        self.telegram_update_id = update_id;
    }
    pub fn telegram_error(&mut self, at: Time, error: String) {
        if !at.is_zero() {
            self.telegram_error_at = at.utc();
        }
        self.telegram_errors += 1;
        self.telegram_error = error;
    }
    pub fn dump_attempt(&mut self, at: Time, pending: i64) {
        self.dump_attempt = at.utc();
        self.dump_pending = pending;
    }
    pub fn dump_success(&mut self, at: Time, pending: i64) {
        self.dump_attempt(at, pending);
        self.dump_success = at.utc();
        self.dump_error.clear();
    }
    pub fn dump_error(&mut self, at: Time, pending: i64, error: String) {
        self.dump_attempt(at, pending);
        self.dump_error = error;
    }
}

pub fn acquire_lock(path: &std::path::Path) -> crate::Result<std::fs::File> {
    use std::{
        io::Write,
        os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    };
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o755)
            .create(parent)
            .map_err(|e| format!("create lock dir: {e}"))?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o644)
        .open(path)
        .map_err(|e| format!("open lock file: {e}"))?;
    file.try_lock().map_err(|e| match e {
        std::fs::TryLockError::WouldBlock => {
            "another satiksme-bot instance is already running".into()
        }
        std::fs::TryLockError::Error(e) => format!("acquire lock: {e}"),
    })?;
    let _ = file.set_len(0);
    let _ = writeln!(file, "{}", std::process::id());
    Ok(file)
}
