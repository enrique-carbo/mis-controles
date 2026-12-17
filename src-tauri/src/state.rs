use std::path::PathBuf;

use mc_db::Database;
use mc_domain::{Member, Profile};
use tauri::{AppHandle, Manager, Runtime};
use tokio::sync::Mutex;
use zeroize::Zeroizing;

use crate::error::CommandError;

pub const ENVELOPE_AAD: &str = "envelope:member:admin|vault:default";
pub const RECOVERY_AAD: &str = "recovery:member:admin|vault:default";
pub const BACKUP_FORMAT_VERSION: u32 = 1;

pub struct Session {
    pub db: Database,
    pub profile: Profile,
    pub member: Member,
    /// DEK en memoria solo mientras el vault está desbloqueado.
    pub dek: Zeroizing<[u8; 32]>,
}

#[derive(Default)]
pub struct AppState {
    pub session: Mutex<Option<Session>>,
}

pub struct VaultPaths {
    pub envelope: PathBuf,
    pub recovery: PathBuf,
    pub database: PathBuf,
}

pub fn vault_paths<R: Runtime>(app: &AppHandle<R>) -> Result<VaultPaths, CommandError> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|error| CommandError::new("path_error", error.to_string()))?;
    std::fs::create_dir_all(&dir)?;
    Ok(VaultPaths {
        envelope: dir.join("vault.envelope.json"),
        recovery: dir.join("admin_recovery.enc"),
        database: dir.join("miscontroles.db"),
    })
}
