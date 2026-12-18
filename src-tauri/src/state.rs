use std::path::PathBuf;

use mc_db::Database;
use mc_domain::{Member, Profile, Role};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};
use tokio::sync::Mutex;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::error::CommandError;

/// AAD legado del archivo único `vault.envelope.json` (Fase 1).
pub const ENVELOPE_AAD: &str = "envelope:member:admin|vault:default";
pub const RECOVERY_AAD: &str = "recovery:member:admin|vault:default";
pub const BACKUP_FORMAT_VERSION: u32 = 2;

pub fn member_envelope_aad(member_id: &str) -> String {
    format!("envelope:member:{member_id}|vault:default")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BiometricUnlockPolicy {
    Disabled,
    AdminOnly,
    AnyMember,
}

impl Default for BiometricUnlockPolicy {
    fn default() -> Self {
        Self::AdminOnly
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct DevicePolicyFile {
    #[serde(default)]
    biometric_unlock: Option<BiometricUnlockPolicy>,
}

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
    /// DEK recuperada por Keystore cuando la política es `any_member` y falta
    /// identificar al miembro con su PIN.
    pub pending_keystore_dek: Mutex<Option<Zeroizing<[u8; 32]>>>,
}

pub struct VaultPaths {
    pub dir: PathBuf,
    pub legacy_envelope: PathBuf,
    pub recovery: PathBuf,
    pub database: PathBuf,
    pub policy: PathBuf,
}

impl VaultPaths {
    pub fn member_envelope(&self, member_id: Uuid) -> PathBuf {
        self.dir.join(format!("member_{member_id}.enc"))
    }

    /// Pares (member_id, path) de envelopes por miembro presentes en disco.
    pub fn member_envelopes(&self) -> Vec<(String, PathBuf)> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut result = Vec::new();
        for entry in entries.flatten() {
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if let Some(id) = name
                .strip_prefix("member_")
                .and_then(|rest| rest.strip_suffix(".enc"))
            {
                if Uuid::parse_str(id).is_ok() {
                    result.push((id.to_string(), entry.path()));
                }
            }
        }
        result.sort();
        result
    }

    pub fn has_any_envelope(&self) -> bool {
        self.legacy_envelope.exists() || !self.member_envelopes().is_empty()
    }
}

pub fn vault_paths<R: Runtime>(app: &AppHandle<R>) -> Result<VaultPaths, CommandError> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|error| CommandError::new("path_error", error.to_string()))?;
    std::fs::create_dir_all(&dir)?;
    Ok(VaultPaths {
        legacy_envelope: dir.join("vault.envelope.json"),
        recovery: dir.join("admin_recovery.enc"),
        database: dir.join("miscontroles.db"),
        policy: dir.join("device_policy.json"),
        dir,
    })
}

pub fn read_biometric_policy(paths: &VaultPaths) -> BiometricUnlockPolicy {
    let Ok(json) = std::fs::read_to_string(&paths.policy) else {
        return BiometricUnlockPolicy::default();
    };
    serde_json::from_str::<DevicePolicyFile>(&json)
        .ok()
        .and_then(|file| file.biometric_unlock)
        .unwrap_or_default()
}

pub fn write_biometric_policy(
    paths: &VaultPaths,
    policy: BiometricUnlockPolicy,
) -> Result<(), CommandError> {
    let file = DevicePolicyFile {
        biometric_unlock: Some(policy),
    };
    std::fs::write(&paths.policy, serde_json::to_string_pretty(&file)?)?;
    Ok(())
}

pub fn require_role(session: &Session, allowed: &[Role]) -> Result<(), CommandError> {
    if session.member.revoked_at.is_some() || !allowed.contains(&session.member.role) {
        return Err(CommandError::new(
            "forbidden",
            "tu rol no permite realizar esta acción",
        ));
    }
    Ok(())
}
