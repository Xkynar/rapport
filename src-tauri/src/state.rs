use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rapport_core::{Error as CoreError, Settings, Vault};
use serde::Serialize;

/// Errors sent to the UI as plain strings.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct CmdError(pub String);

impl From<CoreError> for CmdError {
    fn from(e: CoreError) -> Self {
        Self(e.to_string())
    }
}

impl From<tauri::Error> for CmdError {
    fn from(e: tauri::Error) -> Self {
        Self(e.to_string())
    }
}

pub type CmdResult<T> = Result<T, CmdError>;

pub struct AppState {
    pub vault: Mutex<Option<Vault>>,
    pub last_activity: Mutex<Instant>,
    pub idle_timeout: Mutex<Duration>,
    pub default_path: PathBuf,
    pub settings_path: PathBuf,
    pub settings: Mutex<Settings>,
    /// Whether the AI assistant listener has been started.
    pub ai_listening: AtomicBool,
}

impl AppState {
    pub fn new(default_path: PathBuf, settings_path: PathBuf) -> Self {
        let settings = Settings::load(&settings_path);
        Self {
            vault: Mutex::new(None),
            last_activity: Mutex::new(Instant::now()),
            idle_timeout: Mutex::new(Duration::from_secs(settings.idle_minutes * 60)),
            default_path,
            settings_path,
            settings: Mutex::new(settings),
            ai_listening: AtomicBool::new(false),
        }
    }

    pub fn touch(&self) {
        *self.last_activity.lock().unwrap() = Instant::now();
    }

    /// Runs `f` against the unlocked vault and counts it as activity.
    pub fn with_vault<T>(&self, f: impl FnOnce(&Vault) -> rapport_core::Result<T>) -> CmdResult<T> {
        let guard = self.vault.lock().unwrap();
        let vault = guard
            .as_ref()
            .ok_or_else(|| CmdError("vault is locked".into()))?;
        self.touch();
        Ok(f(vault)?)
    }

    /// Locks the vault; returns true if it was unlocked.
    pub fn lock(&self) -> bool {
        self.vault.lock().unwrap().take().is_some()
    }

    /// Locks if idle for longer than the timeout; returns true if it locked.
    pub fn lock_if_idle(&self) -> bool {
        let idle = self.last_activity.lock().unwrap().elapsed();
        let timeout = *self.idle_timeout.lock().unwrap();
        idle >= timeout && self.lock()
    }
}
