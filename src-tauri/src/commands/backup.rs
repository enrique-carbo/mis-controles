use std::io::{Cursor, Read, Write};

use base64::Engine;
use chrono::Utc;
use mc_crypto::{open_dek, open_dek_with_recovery_phrase, seal_dek, validate_pin, Envelope};
use mc_db::Database;
use mc_domain::{Member, Profile, Role};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, State};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::commands::vault::{
    clear_keystore_entry, load_member_by_id, load_profile_and_member, SessionInfo,
};
use crate::error::CommandError;
use crate::state::{
    check_pin_lockout, member_envelope_aad, record_pin_failure, require_role,
    reset_pin_attempts, vault_paths, AppState, Session, BACKUP_FORMAT_VERSION, ENVELOPE_AAD,
    RECOVERY_AAD,
};

const LEGACY_BACKUP_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupManifest {
    format: u32,
    created_at: String,
    app: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    pub path: String,
    pub filename: String,
    pub size_bytes: usize,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestoreMethod {
    Pin,
    Phrase,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreBackupInput {
    pub backup_base64: String,
    pub method: RestoreMethod,
    pub secret: String,
    pub new_pin: Option<String>,
}

fn output_dir<R: Runtime>(app: &AppHandle<R>) -> Result<std::path::PathBuf, CommandError> {
    match app.path().download_dir() {
        Ok(dir) => Ok(dir),
        Err(_) => {
            let paths = vault_paths(app)?;
            let base = paths
                .database
                .parent()
                .map(|parent| parent.to_path_buf())
                .unwrap_or_else(|| std::path::PathBuf::from("."));
            Ok(base.join("exports"))
        }
    }
}

#[tauri::command]
pub async fn create_backup<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<BackupResult, CommandError> {
    let paths = vault_paths(&app)?;
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin])?;

    if !paths.recovery.exists() {
        return Err(CommandError::new(
            "no_recovery",
            "generá primero la frase de recuperación para poder respaldar el vault",
        ));
    }
    let member_envelopes = paths.member_envelopes();
    if member_envelopes.is_empty() {
        return Err(CommandError::new(
            "no_envelopes",
            "no se encontraron envelopes de miembros para respaldar",
        ));
    }

    let db_bytes = std::fs::read(&paths.database)?;
    let recovery_bytes = std::fs::read(&paths.recovery)?;
    let manifest = BackupManifest {
        format: BACKUP_FORMAT_VERSION,
        created_at: Utc::now().to_rfc3339(),
        app: "MisControles".to_string(),
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)?;

    let cursor = Cursor::new(Vec::new());
    let mut writer = zip::ZipWriter::new(cursor);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored);
    let zip_err = |error: zip::result::ZipError| CommandError::new("zip_error", error.to_string());

    writer.start_file("manifest.json", options).map_err(zip_err)?;
    writer.write_all(&manifest_bytes)?;
    writer.start_file("miscontroles.db", options).map_err(zip_err)?;
    writer.write_all(&db_bytes)?;
    writer
        .start_file("admin_recovery.enc", options)
        .map_err(zip_err)?;
    writer.write_all(&recovery_bytes)?;
    for (member_id, path) in &member_envelopes {
        let envelope_bytes = std::fs::read(path)?;
        writer
            .start_file(format!("members/member_{member_id}.enc"), options)
            .map_err(zip_err)?;
        writer.write_all(&envelope_bytes)?;
    }
    let cursor = writer.finish().map_err(zip_err)?;
    let zip_bytes = cursor.into_inner();

    let dir = output_dir(&app)?;
    std::fs::create_dir_all(&dir)?;
    let filename = format!(
        "respaldo-miscontroles-{}.zip",
        Utc::now().format("%Y%m%d-%H%M%S")
    );
    let path = dir.join(&filename);
    std::fs::write(&path, &zip_bytes)?;

    Ok(BackupResult {
        path: path.to_string_lossy().to_string(),
        filename,
        size_bytes: zip_bytes.len(),
    })
}

fn read_zip_entry(
    archive: &mut zip::ZipArchive<Cursor<Vec<u8>>>,
    name: &str,
) -> Result<Vec<u8>, CommandError> {
    let mut file = archive
        .by_name(name)
        .map_err(|_| CommandError::new("invalid_backup", format!("falta {name} en el respaldo")))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn read_member_envelopes(
    archive: &mut zip::ZipArchive<Cursor<Vec<u8>>>,
) -> Result<Vec<(Uuid, Vec<u8>)>, CommandError> {
    let mut envelopes = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| CommandError::new("invalid_backup", error.to_string()))?;
        let name = entry.name().to_string();
        if !name.starts_with("members/") || !name.ends_with(".enc") {
            continue;
        }
        let base = name.rsplit('/').next().unwrap_or_default();
        let Some(id_text) = base
            .strip_prefix("member_")
            .and_then(|rest| rest.strip_suffix(".enc"))
        else {
            continue;
        };
        let member_id = Uuid::parse_str(id_text)
            .map_err(|_| CommandError::new("invalid_backup", "envelope de miembro inválido"))?;
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        envelopes.push((member_id, bytes));
    }
    Ok(envelopes)
}

fn seal_member_bytes(
    dek: &[u8; 32],
    member_id: Uuid,
    pin: &str,
) -> Result<Vec<u8>, CommandError> {
    let envelope = seal_dek(dek, pin, &member_envelope_aad(&member_id.to_string()))?;
    Ok(serde_json::to_vec_pretty(&envelope)?)
}

async fn validate_restored_db(
    temp_db: &std::path::Path,
    dek: &[u8; 32],
) -> Result<(Profile, Member), CommandError> {
    let db = Database::open(temp_db, dek).await?;
    let result = load_profile_and_member(&db).await;
    db.close().await;
    result
}

#[tauri::command]
pub async fn restore_backup<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    input: RestoreBackupInput,
) -> Result<SessionInfo, CommandError> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(input.backup_base64.trim())
        .map_err(|_| CommandError::new("invalid_backup", "el archivo de respaldo no es válido"))?;
    let mut archive = zip::ZipArchive::new(Cursor::new(raw))
        .map_err(|error| CommandError::new("invalid_backup", error.to_string()))?;

    let manifest_bytes = read_zip_entry(&mut archive, "manifest.json")?;
    let manifest: BackupManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|_| CommandError::new("invalid_backup", "manifiesto inválido"))?;
    if manifest.format != BACKUP_FORMAT_VERSION
        && manifest.format != LEGACY_BACKUP_FORMAT_VERSION
    {
        return Err(CommandError::new(
            "unsupported_backup",
            format!("versión de respaldo no soportada: {}", manifest.format),
        ));
    }

    let paths = vault_paths(&app)?;
    let _pin_guard = state.pin_attempts.lock().await;
    if matches!(input.method, RestoreMethod::Pin) {
        check_pin_lockout(&paths)?;
    }
    let existing = state.session.lock().await.take();
    if let Some(session) = existing {
        session.db.close().await;
    }
    *state.pending_keystore_dek.lock().await = None;

    let db_bytes = read_zip_entry(&mut archive, "miscontroles.db")?;
    let recovery_bytes = read_zip_entry(&mut archive, "admin_recovery.enc")?;

    // (dek, member_id que inicia sesión, envelopes finales a escribir)
    let (dek, session_member_id, member_envelopes): (
        Zeroizing<[u8; 32]>,
        Uuid,
        Vec<(Uuid, Vec<u8>)>,
    ) = if manifest.format == LEGACY_BACKUP_FORMAT_VERSION {
        let legacy_envelope_bytes = read_zip_entry(&mut archive, "vault.envelope.json")?;
        let dek = match input.method {
            RestoreMethod::Pin => {
                let envelope: Envelope = serde_json::from_slice(&legacy_envelope_bytes)?;
                match open_dek(&envelope, &input.secret, ENVELOPE_AAD) {
                    Ok(dek) => dek,
                    Err(_) => {
                        record_pin_failure(&paths)?;
                        check_pin_lockout(&paths)?;
                        return Err(CommandError::new("invalid_pin", "PIN incorrecto"));
                    }
                }
            }
            RestoreMethod::Phrase => {
                let envelope: Envelope = serde_json::from_slice(&recovery_bytes)?;
                open_dek_with_recovery_phrase(&envelope, &input.secret, RECOVERY_AAD)?
            }
        };
        let temp_db = paths.database.with_extension("db.restore-tmp");
        std::fs::write(&temp_db, &db_bytes)?;
        let (_, admin) = match validate_restored_db(&temp_db, &dek).await {
            Ok(result) => result,
            Err(error) => {
                let _ = std::fs::remove_file(&temp_db);
                return Err(error);
            }
        };
        let new_pin = match input.method {
            RestoreMethod::Pin => input.secret.clone(),
            RestoreMethod::Phrase => {
                let new_pin = input.new_pin.clone().ok_or_else(|| {
                    CommandError::new("invalid_pin", "definí un PIN nuevo para recuperar el respaldo")
                })?;
                validate_pin(&new_pin)?;
                new_pin
            }
        };
        let bytes = seal_member_bytes(&dek, admin.id, &new_pin)?;
        let _ = std::fs::remove_file(&temp_db);
        (dek, admin.id, vec![(admin.id, bytes)])
    } else {
        let mut member_envelopes = read_member_envelopes(&mut archive)?;
        if member_envelopes.is_empty() {
            return Err(CommandError::new(
                "invalid_backup",
                "el respaldo no contiene envelopes de miembros",
            ));
        }
        let (dek, matched_member): (Zeroizing<[u8; 32]>, Option<Uuid>) = match input.method {
            RestoreMethod::Pin => {
                let mut matched = None;
                for (member_id, envelope_bytes) in &member_envelopes {
                    let Ok(envelope) = serde_json::from_slice::<Envelope>(envelope_bytes) else {
                        continue;
                    };
                    let aad = member_envelope_aad(&member_id.to_string());
                    if let Ok(dek) = open_dek(&envelope, &input.secret, &aad) {
                        matched = Some((dek, *member_id));
                        break;
                    }
                }
                let Some((dek, member_id)) = matched else {
                    record_pin_failure(&paths)?;
                    check_pin_lockout(&paths)?;
                    return Err(CommandError::new("invalid_pin", "PIN incorrecto"));
                };
                (dek, Some(member_id))
            }
            RestoreMethod::Phrase => {
                let envelope: Envelope = serde_json::from_slice(&recovery_bytes)?;
                let dek =
                    open_dek_with_recovery_phrase(&envelope, &input.secret, RECOVERY_AAD)?;
                (dek, None)
            }
        };

        let temp_db = paths.database.with_extension("db.restore-tmp");
        std::fs::write(&temp_db, &db_bytes)?;
        let (_, admin) = match validate_restored_db(&temp_db, &dek).await {
            Ok(result) => result,
            Err(error) => {
                let _ = std::fs::remove_file(&temp_db);
                return Err(error);
            }
        };
        let _ = std::fs::remove_file(&temp_db);

        let (session_member_id, member_envelopes) = match input.method {
            RestoreMethod::Pin => {
                let member_id = matched_member.ok_or_else(|| {
                    CommandError::new("invalid_backup", "no se identificó al miembro")
                })?;
                (member_id, member_envelopes)
            }
            RestoreMethod::Phrase => {
                let new_pin = input.new_pin.clone().ok_or_else(|| {
                    CommandError::new("invalid_pin", "definí un PIN nuevo para recuperar el respaldo")
                })?;
                validate_pin(&new_pin)?;
                let bytes = seal_member_bytes(&dek, admin.id, &new_pin)?;
                member_envelopes.retain(|(id, _)| *id != admin.id);
                member_envelopes.push((admin.id, bytes));
                (admin.id, member_envelopes)
            }
        };
        (dek, session_member_id, member_envelopes)
    };

    // Validación final con la DEK y la base temporal antes de reemplazar archivos.
    let temp_db = paths.database.with_extension("db.restore-tmp");
    std::fs::write(&temp_db, &db_bytes)?;
    if let Err(error) = validate_restored_db(&temp_db, &dek).await {
        let _ = std::fs::remove_file(&temp_db);
        return Err(error);
    }

    // Limpiar vault local anterior (envelopes y legado).
    for (_, path) in paths.member_envelopes() {
        let _ = std::fs::remove_file(path);
    }
    let _ = std::fs::remove_file(&paths.legacy_envelope);
    if paths.database.exists() {
        std::fs::remove_file(&paths.database)?;
    }
    std::fs::rename(&temp_db, &paths.database)?;

    std::fs::write(&paths.recovery, recovery_bytes)?;
    for (member_id, bytes) in &member_envelopes {
        std::fs::write(paths.member_envelope(*member_id), bytes)?;
    }

    let db = Database::open(&paths.database, &dek).await?;
    let profile = db
        .list_profiles()
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| CommandError::new("no_profile", "el vault no tiene perfiles"))?;
    let member = load_member_by_id(&db, session_member_id).await?;
    if member.revoked_at.is_some() {
        return Err(CommandError::new(
            "member_revoked",
            "el miembro restaurado está revocado",
        ));
    }
    // El respaldo restaurado puede tener otra DEK: invalidamos el desbloqueo
    // biométrico anterior para que se vuelva a activar con el vault restaurado.
    clear_keystore_entry(&app).await;

    let session = Session {
        db,
        profile,
        member,
        dek,
    };
    let info = SessionInfo::from_session(&session);
    *state.session.lock().await = Some(session);
    if matches!(input.method, RestoreMethod::Pin) {
        reset_pin_attempts(&paths);
    }
    Ok(info)
}
