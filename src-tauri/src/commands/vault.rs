use std::str::FromStr;

use chrono::{NaiveDate, Utc};
use chrono_tz::Tz;
use mc_crypto::{
    generate_dek, generate_recovery_phrase, open_dek, open_dek_with_recovery_phrase, seal_dek,
    seal_dek_with_recovery_phrase, validate_pin, Envelope,
};
use mc_db::Database;
use mc_domain::{Member, Profile, Role, Sex};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::error::CommandError;
use crate::state::{
    vault_paths, AppState, Session, ENVELOPE_AAD, RECOVERY_AAD,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatus {
    pub initialized: bool,
    pub unlocked: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitVaultResult {
    pub session: SessionInfo,
    pub recovery_phrase: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub profile_id: String,
    pub display_name: String,
    pub timezone: String,
    pub sex: Option<Sex>,
    pub birth_date: Option<String>,
    pub member_id: String,
    pub role: String,
}

impl SessionInfo {
    pub fn from_session(session: &Session) -> Self {
        Self {
            profile_id: session.profile.id.to_string(),
            display_name: session.profile.display_name.clone(),
            timezone: session.profile.timezone.name().to_string(),
            sex: session.profile.sex,
            birth_date: session
                .profile
                .birth_date
                .map(|date| date.format("%Y-%m-%d").to_string()),
            member_id: session.member.id.to_string(),
            role: session.member.role.as_str().to_string(),
        }
    }
}

fn parse_birth_date(value: Option<String>) -> Result<Option<NaiveDate>, CommandError> {
    match value {
        Some(value) if !value.trim().is_empty() => NaiveDate::parse_from_str(&value, "%Y-%m-%d")
            .map(Some)
            .map_err(|_| CommandError::new("invalid_date", "fecha de nacimiento inválida")),
        _ => Ok(None),
    }
}

#[tauri::command]
pub async fn vault_status<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<VaultStatus, CommandError> {
    let paths = vault_paths(&app)?;
    let initialized = paths.envelope.exists() && paths.database.exists();
    let unlocked = state.session.lock().await.is_some();
    Ok(VaultStatus {
        initialized,
        unlocked,
    })
}

#[tauri::command]
pub async fn init_vault<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    pin: String,
    display_name: Option<String>,
    timezone: Option<String>,
    sex: Option<Sex>,
    birth_date: Option<String>,
) -> Result<InitVaultResult, CommandError> {
    let paths = vault_paths(&app)?;
    if paths.envelope.exists() || paths.database.exists() {
        return Err(CommandError::new(
            "already_initialized",
            "el vault ya existe",
        ));
    }

    let timezone_name = timezone.unwrap_or_else(|| "UTC".to_string());
    let tz = Tz::from_str(&timezone_name)
        .map_err(|_| CommandError::new("invalid_timezone", "zona horaria inválida"))?;

    let dek = Zeroizing::new(generate_dek());
    let envelope = seal_dek(&dek, &pin, ENVELOPE_AAD)?;
    let envelope_json = serde_json::to_string_pretty(&envelope)?;
    std::fs::write(&paths.envelope, envelope_json)?;

    let recovery_phrase = generate_recovery_phrase()?;
    let recovery_envelope =
        seal_dek_with_recovery_phrase(&dek, &recovery_phrase, RECOVERY_AAD)?;
    std::fs::write(
        &paths.recovery,
        serde_json::to_string_pretty(&recovery_envelope)?,
    )?;

    let db = Database::open(&paths.database, &dek).await?;

    let now = Utc::now();
    let profile = Profile {
        id: Uuid::now_v7(),
        display_name: display_name
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "Mis controles".to_string()),
        timezone: tz,
        sex,
        birth_date: parse_birth_date(birth_date)?,
        created_at: now,
    };
    let member = Member {
        id: Uuid::now_v7(),
        display_name: "Admin".to_string(),
        role: Role::Admin,
        revoked_at: None,
        created_at: now,
    };
    db.insert_profile(&profile).await?;
    db.insert_member(&member).await?;

    let session = Session {
        db,
        profile,
        member,
        dek,
    };
    let info = SessionInfo::from_session(&session);
    *state.session.lock().await = Some(session);
    Ok(InitVaultResult {
        session: info,
        recovery_phrase,
    })
}

#[tauri::command]
pub async fn unlock_vault<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    pin: String,
) -> Result<SessionInfo, CommandError> {
    let paths = vault_paths(&app)?;
    let envelope_json = std::fs::read_to_string(&paths.envelope).map_err(|_| {
        CommandError::new("not_initialized", "todavía no hay un vault configurado")
    })?;
    let envelope: Envelope = serde_json::from_str(&envelope_json)?;
    let dek = open_dek(&envelope, &pin, ENVELOPE_AAD)?;
    let db = Database::open(&paths.database, &dek).await?;
    let (profile, member) = load_profile_and_member(&db).await?;

    let session = Session {
        db,
        profile,
        member,
        dek,
    };
    let info = SessionInfo::from_session(&session);
    *state.session.lock().await = Some(session);
    Ok(info)
}

#[tauri::command]
pub async fn lock_vault(state: State<'_, AppState>) -> Result<(), CommandError> {
    let session = state.session.lock().await.take();
    if let Some(session) = session {
        session.db.close().await;
    }
    Ok(())
}

#[tauri::command]
pub async fn get_session(state: State<'_, AppState>) -> Result<SessionInfo, CommandError> {
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    Ok(SessionInfo::from_session(session))
}

#[tauri::command]
pub async fn update_profile(
    state: State<'_, AppState>,
    display_name: Option<String>,
    sex: Option<Sex>,
    birth_date: Option<String>,
) -> Result<SessionInfo, CommandError> {
    let mut guard = state.session.lock().await;
    let session = guard
        .as_mut()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;

    let trimmed_name = match display_name {
        Some(name) if !name.trim().is_empty() => Some(name.trim().to_string()),
        Some(_) => {
            return Err(CommandError::new(
                "validation_error",
                "el nombre del perfil no puede estar vacío",
            ));
        }
        None => None,
    };
    let parsed_birth = match birth_date {
        Some(value) if value.trim().is_empty() => Some(None),
        Some(value) => Some(Some(
            NaiveDate::parse_from_str(&value, "%Y-%m-%d")
                .map_err(|_| CommandError::new("invalid_date", "fecha de nacimiento inválida"))?,
        )),
        None => None,
    };

    session
        .db
        .update_profile(
            session.profile.id,
            trimmed_name.as_deref(),
            sex.map(Some),
            parsed_birth,
        )
        .await?;
    let profile = session
        .db
        .get_profile(session.profile.id)
        .await?
        .ok_or_else(|| CommandError::new("no_profile", "perfil no encontrado"))?;
    session.profile = profile;
    Ok(SessionInfo::from_session(session))
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) const KEYSTORE_ALIAS: &str = "miscontroles.dek.v1";

/// Guarda una copia de la DEK protegida por el Android Keystore (con autenticación
/// biométrica) para permitir desbloqueo rápido sin Argon2id.
#[tauri::command]
pub async fn enable_biometric_unlock<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    let dek_hex = Zeroizing::new(hex::encode(&*session.dek));
    drop(guard);

    #[cfg(target_os = "android")]
    {
        use tauri_plugin_keystore::{KeystoreExt, Prompt, StoreRequest};

        let prompt = Prompt {
            title: Some("Activar acceso rápido".to_string()),
            subtitle: Some("Confirmá con huella o rostro para guardar la clave del vault".to_string()),
            cancel_label: Some("Cancelar".to_string()),
            reason: None,
        };
        app.keystore()
            .store(StoreRequest {
                key: KEYSTORE_ALIAS.to_string(),
                value: dek_hex.to_string(),
                prompt: Some(prompt),
            })
            .await
            .map_err(|error| CommandError::new("keystore_error", error.to_string()))?;
        Ok(())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, dek_hex);
        Err(CommandError::new(
            "unavailable",
            "El desbloqueo con Keystore/biometría está disponible solo en Android",
        ))
    }
}

#[tauri::command]
pub async fn disable_biometric_unlock<R: Runtime>(
    app: AppHandle<R>,
) -> Result<(), CommandError> {
    #[cfg(target_os = "android")]
    {
        use tauri_plugin_keystore::{KeystoreExt, RemoveRequest};

        app.keystore()
            .remove(RemoveRequest {
                key: KEYSTORE_ALIAS.to_string(),
            })
            .await
            .map_err(|error| CommandError::new("keystore_error", error.to_string()))?;
        Ok(())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err(CommandError::new(
            "unavailable",
            "El desbloqueo con Keystore/biometría está disponible solo en Android",
        ))
    }
}

/// Desbloquea el vault recuperando la DEK del Android Keystore tras la
/// autenticación biométrica. No requiere PIN ni Argon2id.
#[tauri::command]
pub async fn unlock_vault_with_keystore<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<SessionInfo, CommandError> {
    #[cfg(target_os = "android")]
    {
        use tauri_plugin_keystore::{KeystoreExt, Prompt, RetrieveRequest};

        let paths = vault_paths(&app)?;
        if !paths.envelope.exists() || !paths.database.exists() {
            return Err(CommandError::new(
                "not_initialized",
                "todavía no hay un vault configurado",
            ));
        }
        let response = app
            .keystore()
            .retrieve(RetrieveRequest {
                key: KEYSTORE_ALIAS.to_string(),
                prompt: Some(Prompt {
                    title: Some("Desbloquear MisControles".to_string()),
                    subtitle: Some("Usá tu huella o rostro".to_string()),
                    cancel_label: Some("Usar PIN".to_string()),
                    reason: None,
                }),
            })
            .await
            .map_err(|error| CommandError::new("keystore_error", error.to_string()))?;
        let hex_value = response.value.ok_or_else(|| {
            CommandError::new(
                "keystore_empty",
                "No hay desbloqueo biométrico configurado en este dispositivo",
            )
        })?;
        let bytes = hex::decode(hex_value.trim())
            .map_err(|_| CommandError::new("keystore_error", "clave guardada inválida"))?;
        let dek: [u8; 32] = bytes
            .try_into()
            .map_err(|_| CommandError::new("keystore_error", "clave guardada inválida"))?;
        let dek = Zeroizing::new(dek);

        let existing = state.session.lock().await.take();
        if let Some(session) = existing {
            session.db.close().await;
        }

        let db = Database::open(&paths.database, &dek).await?;
        let (profile, member) = load_profile_and_member(&db).await?;
        let session = Session {
            db,
            profile,
            member,
            dek,
        };
        let info = SessionInfo::from_session(&session);
        *state.session.lock().await = Some(session);
        Ok(info)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, state);
        Err(CommandError::new(
            "unavailable",
            "El desbloqueo con Keystore/biometría está disponible solo en Android",
        ))
    }
}

#[cfg(target_os = "android")]
pub(crate) async fn clear_keystore_entry<R: Runtime>(app: &AppHandle<R>) {
    use tauri_plugin_keystore::{KeystoreExt, RemoveRequest};

    let _ = app
        .keystore()
        .remove(RemoveRequest {
            key: KEYSTORE_ALIAS.to_string(),
        })
        .await;
}

#[cfg(not(target_os = "android"))]
pub(crate) async fn clear_keystore_entry<R: Runtime>(_app: &AppHandle<R>) {}

/// Genera una nueva frase BIP-39 para el vault desbloqueado y la guarda envuelta.
#[tauri::command]
pub async fn regenerate_recovery_phrase<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    let paths = vault_paths(&app)?;
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    let phrase = generate_recovery_phrase()?;
    let envelope = seal_dek_with_recovery_phrase(&session.dek, &phrase, RECOVERY_AAD)?;
    std::fs::write(&paths.recovery, serde_json::to_string_pretty(&envelope)?)?;
    Ok(phrase)
}

pub(crate) async fn load_profile_and_member(
    db: &Database,
) -> Result<(Profile, Member), CommandError> {
    let profile = db
        .list_profiles()
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| CommandError::new("no_profile", "el vault no tiene perfiles"))?;
    let member = db
        .list_members()
        .await?
        .into_iter()
        .find(|member| member.role == Role::Admin && member.revoked_at.is_none())
        .ok_or_else(|| CommandError::new("no_member", "el vault no tiene un admin activo"))?;
    Ok((profile, member))
}

/// Recupera el vault local usando la frase BIP-39 del Admin y define un PIN nuevo.
#[tauri::command]
pub async fn recover_vault_with_phrase<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    phrase: String,
    new_pin: String,
) -> Result<SessionInfo, CommandError> {
    let paths = vault_paths(&app)?;
    if !paths.recovery.exists() || !paths.database.exists() {
        return Err(CommandError::new(
            "no_recovery",
            "no hay una frase de recuperación configurada para este vault",
        ));
    }
    validate_pin(&new_pin)?;
    let envelope_json = std::fs::read_to_string(&paths.recovery)?;
    let envelope: Envelope = serde_json::from_str(&envelope_json)?;
    let dek = open_dek_with_recovery_phrase(&envelope, &phrase, RECOVERY_AAD)?;

    let existing = state.session.lock().await.take();
    if let Some(session) = existing {
        session.db.close().await;
    }

    let db = Database::open(&paths.database, &dek).await?;
    let (profile, member) = load_profile_and_member(&db).await?;

    let new_envelope = seal_dek(&dek, &new_pin, ENVELOPE_AAD)?;
    std::fs::write(
        &paths.envelope,
        serde_json::to_string_pretty(&new_envelope)?,
    )?;

    let session = Session {
        db,
        profile,
        member,
        dek,
    };
    let info = SessionInfo::from_session(&session);
    *state.session.lock().await = Some(session);
    Ok(info)
}
