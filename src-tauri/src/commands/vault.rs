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
    check_pin_lockout, member_envelope_aad, read_biometric_policy, record_pin_failure,
    reset_pin_attempts, vault_paths, write_biometric_policy, AppState, BiometricUnlockPolicy,
    Session, ENVELOPE_AAD, RECOVERY_AAD,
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
    pub member_name: String,
    pub role: Role,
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
            member_name: session.member.display_name.clone(),
            role: session.member.role,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberChoice {
    pub id: String,
    pub display_name: String,
    pub role: Role,
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum KeystoreUnlockResult {
    Unlocked { session: SessionInfo },
    ChooseMember { members: Vec<MemberChoice> },
}

fn parse_birth_date(value: Option<String>) -> Result<Option<NaiveDate>, CommandError> {
    match value {
        Some(value) if !value.trim().is_empty() => NaiveDate::parse_from_str(&value, "%Y-%m-%d")
            .map(Some)
            .map_err(|_| CommandError::new("invalid_date", "fecha de nacimiento inválida")),
        _ => Ok(None),
    }
}

pub(crate) fn write_member_envelope(
    paths: &crate::state::VaultPaths,
    member_id: Uuid,
    dek: &[u8; 32],
    pin: &str,
) -> Result<(), CommandError> {
    let envelope = seal_dek(dek, pin, &member_envelope_aad(&member_id.to_string()))?;
    std::fs::write(
        paths.member_envelope(member_id),
        serde_json::to_string_pretty(&envelope)?,
    )?;
    Ok(())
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

pub(crate) async fn load_member_by_id(
    db: &Database,
    member_id: Uuid,
) -> Result<Member, CommandError> {
    db.get_member(member_id)
        .await?
        .ok_or_else(|| CommandError::new("no_member", "miembro no encontrado"))
}

async fn build_session(
    db: Database,
    member: Member,
    dek: Zeroizing<[u8; 32]>,
) -> Result<Session, CommandError> {
    let profile = db
        .list_profiles()
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| CommandError::new("no_profile", "el vault no tiene perfiles"))?;
    Ok(Session {
        db,
        profile,
        member,
        dek,
    })
}

#[tauri::command]
pub async fn vault_status<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<VaultStatus, CommandError> {
    let paths = vault_paths(&app)?;
    let initialized = paths.database.exists() && paths.has_any_envelope();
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
    if paths.has_any_envelope() || paths.database.exists() {
        return Err(CommandError::new(
            "already_initialized",
            "el vault ya existe",
        ));
    }

    let timezone_name = timezone.unwrap_or_else(|| "UTC".to_string());
    let tz = Tz::from_str(&timezone_name)
        .map_err(|_| CommandError::new("invalid_timezone", "zona horaria inválida"))?;

    validate_pin(&pin)?;
    let dek = Zeroizing::new(generate_dek());

    let recovery_phrase = generate_recovery_phrase()?;
    let recovery_envelope =
        seal_dek_with_recovery_phrase(&dek, &recovery_phrase, RECOVERY_AAD)?;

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

    write_member_envelope(&paths, member.id, &dek, &pin)?;
    std::fs::write(
        &paths.recovery,
        serde_json::to_string_pretty(&recovery_envelope)?,
    )?;

    let session = Session {
        db,
        profile,
        member,
        dek,
    };
    let info = SessionInfo::from_session(&session);
    *state.session.lock().await = Some(session);
    reset_pin_attempts(&paths);
    Ok(InitVaultResult {
        session: info,
        recovery_phrase,
    })
}

/// Desbloquea por PIN sin tocar el estado global ni el rate limiting: prueba
/// el envelope legado (migrándolo) y luego los envelopes de miembros.
pub(crate) async fn unlock_with_pin(
    paths: &crate::state::VaultPaths,
    pin: &str,
) -> Result<Session, CommandError> {
    // Compatibilidad Fase 1: vault.envelope.json único del Admin.
    if paths.legacy_envelope.exists() {
        if let Ok(envelope_json) = std::fs::read_to_string(&paths.legacy_envelope) {
            if let Ok(envelope) = serde_json::from_str::<Envelope>(&envelope_json) {
                if let Ok(dek) = open_dek(&envelope, pin, ENVELOPE_AAD) {
                    let db = Database::open(&paths.database, &dek).await?;
                    let (profile, member) = load_profile_and_member(&db).await?;
                    write_member_envelope(paths, member.id, &dek, pin)?;
                    let _ = std::fs::remove_file(&paths.legacy_envelope);
                    return Ok(Session {
                        db,
                        profile,
                        member,
                        dek,
                    });
                }
            }
        }
    }

    // Miembros múltiples: probar el PIN contra cada envelope.
    for (member_id, path) in paths.member_envelopes() {
        let Ok(envelope_json) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(envelope) = serde_json::from_str::<Envelope>(&envelope_json) else {
            continue;
        };
        let aad = member_envelope_aad(&member_id);
        let Ok(dek) = open_dek(&envelope, pin, &aad) else {
            continue;
        };
        let Ok(member_uuid) = Uuid::parse_str(&member_id) else {
            continue;
        };
        let db = Database::open(&paths.database, &dek).await?;
        let member = load_member_by_id(&db, member_uuid).await?;
        if member.revoked_at.is_some() {
            return Err(CommandError::new(
                "member_revoked",
                "este miembro fue revocado",
            ));
        }
        return build_session(db, member, dek).await;
    }

    Err(CommandError::new("invalid_pin", "PIN incorrecto"))
}

#[tauri::command]
pub async fn unlock_vault<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    pin: String,
) -> Result<SessionInfo, CommandError> {
    let paths = vault_paths(&app)?;
    let _pin_guard = state.pin_attempts.lock().await;
    check_pin_lockout(&paths)?;

    match unlock_with_pin(&paths, &pin).await {
        Ok(session) => {
            let info = SessionInfo::from_session(&session);
            *state.session.lock().await = Some(session);
            *state.pending_keystore_dek.lock().await = None;
            reset_pin_attempts(&paths);
            Ok(info)
        }
        Err(error) => {
            if error.code == "invalid_pin" {
                record_pin_failure(&paths)?;
                check_pin_lockout(&paths)?;
            }
            Err(error)
        }
    }
}

#[tauri::command]
pub async fn lock_vault(state: State<'_, AppState>) -> Result<(), CommandError> {
    let session = state.session.lock().await.take();
    if let Some(session) = session {
        session.db.close().await;
    }
    *state.pending_keystore_dek.lock().await = None;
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
    crate::state::require_role(session, &[Role::Admin])?;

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
    let paths = vault_paths(&app)?;
    if read_biometric_policy(&paths) == BiometricUnlockPolicy::Disabled {
        return Err(CommandError::new(
            "forbidden",
            "el desbloqueo biométrico está deshabilitado en este dispositivo",
        ));
    }
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    crate::state::require_role(session, &[Role::Admin])?;
    let dek_hex = Zeroizing::new(hex::encode(&*session.dek));
    drop(guard);

    #[cfg(target_os = "android")]
    {
        use tauri_plugin_keystore::{KeystoreExt, Prompt, StoreRequest};

        let prompt = Prompt {
            title: Some("Activar acceso rápido".to_string()),
            subtitle: Some(
                "Confirmá con huella o rostro para guardar la clave del vault".to_string(),
            ),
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
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    {
        let guard = state.session.lock().await;
        let session = guard
            .as_ref()
            .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
        crate::state::require_role(session, &[Role::Admin])?;
    }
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
/// autenticación biométrica. Según `device_policy.biometric_unlock`:
/// - `admin_only`: entra directo como Admin.
/// - `any_member`: devuelve la lista de miembros y exige `complete_keystore_unlock`
///   con miembro + PIN (la biometría no identifica persona).
/// - `disabled`: rechaza.
#[tauri::command]
pub async fn unlock_vault_with_keystore<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<KeystoreUnlockResult, CommandError> {
    let paths = vault_paths(&app)?;
    let policy = read_biometric_policy(&paths);
    if policy == BiometricUnlockPolicy::Disabled {
        return Err(CommandError::new(
            "forbidden",
            "el desbloqueo biométrico está deshabilitado en este dispositivo",
        ));
    }

    #[cfg(target_os = "android")]
    {
        use tauri_plugin_keystore::{KeystoreExt, Prompt, RetrieveRequest};

        if !paths.has_any_envelope() || !paths.database.exists() {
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
        let members = db.list_members().await?;
        let active: Vec<Member> = members
            .into_iter()
            .filter(|member| member.revoked_at.is_none())
            .collect();

        if policy == BiometricUnlockPolicy::AdminOnly {
            let admin = active
                .iter()
                .find(|member| member.role == Role::Admin)
                .cloned()
                .ok_or_else(|| CommandError::new("no_member", "no hay un admin activo"))?;
            let session = build_session(db, admin, dek).await?;
            let info = SessionInfo::from_session(&session);
            *state.session.lock().await = Some(session);
            *state.pending_keystore_dek.lock().await = None;
            Ok(KeystoreUnlockResult::Unlocked { session: info })
        } else {
            db.close().await;
            *state.pending_keystore_dek.lock().await = Some(dek);
            Ok(KeystoreUnlockResult::ChooseMember {
                members: active
                    .into_iter()
                    .map(|member| MemberChoice {
                        id: member.id.to_string(),
                        display_name: member.display_name,
                        role: member.role,
                    })
                    .collect(),
            })
        }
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

/// Segunda parte de `any_member`: verifica miembro + PIN contra su envelope y
/// confirma que la DEK coincide con la recuperada del Keystore.
#[tauri::command]
pub async fn complete_keystore_unlock<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    member_id: String,
    pin: String,
) -> Result<SessionInfo, CommandError> {
    let paths = vault_paths(&app)?;
    let _pin_guard = state.pin_attempts.lock().await;
    check_pin_lockout(&paths)?;
    let policy = read_biometric_policy(&paths);
    if policy == BiometricUnlockPolicy::Disabled {
        return Err(CommandError::new(
            "forbidden",
            "el desbloqueo biométrico está deshabilitado en este dispositivo",
        ));
    }
    let pending = state
        .pending_keystore_dek
        .lock()
        .await
        .clone()
        .ok_or_else(|| {
            CommandError::new(
                "keystore_pending_missing",
                "no hay un desbloqueo biométrico pendiente",
            )
        })?;
    let member_uuid = Uuid::parse_str(&member_id)
        .map_err(|_| CommandError::new("invalid_id", "miembro inválido"))?;
    let envelope_path = paths.member_envelope(member_uuid);
    let envelope_json = std::fs::read_to_string(&envelope_path).map_err(|_| {
        CommandError::new("no_member", "el miembro no tiene envelope en este dispositivo")
    })?;
    let envelope: Envelope = serde_json::from_str(&envelope_json)?;
    let dek = match open_dek(&envelope, &pin, &member_envelope_aad(&member_id)) {
        Ok(dek) => dek,
        Err(error) => {
            record_pin_failure(&paths)?;
            check_pin_lockout(&paths)?;
            return Err(error.into());
        }
    };
    if *dek != *pending {
        record_pin_failure(&paths)?;
        check_pin_lockout(&paths)?;
        return Err(CommandError::new(
            "invalid_pin",
            "el PIN no corresponde a este vault",
        ));
    }

    let db = Database::open(&paths.database, &dek).await?;
    let member = load_member_by_id(&db, member_uuid).await?;
    if member.revoked_at.is_some() {
        return Err(CommandError::new(
            "member_revoked",
            "este miembro fue revocado",
        ));
    }
    if policy == BiometricUnlockPolicy::AdminOnly && member.role != Role::Admin {
        return Err(CommandError::new(
            "forbidden",
            "la política solo permite desbloqueo biométrico para Admin",
        ));
    }
    let session = build_session(db, member, dek).await?;
    let info = SessionInfo::from_session(&session);
    *state.session.lock().await = Some(session);
    *state.pending_keystore_dek.lock().await = None;
    reset_pin_attempts(&paths);
    Ok(info)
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

#[tauri::command]
pub async fn get_biometric_policy<R: Runtime>(
    app: AppHandle<R>,
) -> Result<BiometricUnlockPolicy, CommandError> {
    let paths = vault_paths(&app)?;
    Ok(read_biometric_policy(&paths))
}

#[tauri::command]
pub async fn set_biometric_policy<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    policy: BiometricUnlockPolicy,
) -> Result<BiometricUnlockPolicy, CommandError> {
    {
        let guard = state.session.lock().await;
        let session = guard
            .as_ref()
            .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
        crate::state::require_role(session, &[Role::Admin])?;
    }
    let paths = vault_paths(&app)?;
    write_biometric_policy(&paths, policy)?;
    if policy == BiometricUnlockPolicy::Disabled {
        clear_keystore_entry(&app).await;
    }
    Ok(policy)
}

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
    crate::state::require_role(session, &[Role::Admin])?;
    let phrase = generate_recovery_phrase()?;
    let envelope = seal_dek_with_recovery_phrase(&session.dek, &phrase, RECOVERY_AAD)?;
    std::fs::write(&paths.recovery, serde_json::to_string_pretty(&envelope)?)?;
    Ok(phrase)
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
    *state.pending_keystore_dek.lock().await = None;

    let db = Database::open(&paths.database, &dek).await?;
    let (profile, member) = load_profile_and_member(&db).await?;

    // Reescribe el envelope del Admin con el PIN nuevo y limpia el archivo legado.
    write_member_envelope(&paths, member.id, &dek, &new_pin)?;
    let _ = std::fs::remove_file(&paths.legacy_envelope);

    let session = Session {
        db,
        profile,
        member,
        dek,
    };
    let info = SessionInfo::from_session(&session);
    *state.session.lock().await = Some(session);
    reset_pin_attempts(&paths);
    Ok(info)
}
