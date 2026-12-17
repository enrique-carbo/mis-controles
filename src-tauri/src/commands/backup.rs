use std::io::{Cursor, Read, Write};

use base64::Engine;
use chrono::Utc;
use mc_crypto::{open_dek, open_dek_with_recovery_phrase, seal_dek, validate_pin, Envelope};
use mc_db::Database;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, State};
use zeroize::Zeroizing;

use crate::commands::vault::{clear_keystore_entry, load_profile_and_member, SessionInfo};
use crate::error::CommandError;
use crate::state::{
    vault_paths, AppState, Session, BACKUP_FORMAT_VERSION, ENVELOPE_AAD, RECOVERY_AAD,
};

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

#[derive(Debug, Deserialize)]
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
    let _session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;

    if !paths.recovery.exists() {
        return Err(CommandError::new(
            "no_recovery",
            "generá primero la frase de recuperación para poder respaldar el vault",
        ));
    }

    let db_bytes = std::fs::read(&paths.database)?;
    let envelope_bytes = std::fs::read(&paths.envelope)?;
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
    writer
        .start_file("manifest.json", options)
        .map_err(|error| CommandError::new("zip_error", error.to_string()))?;
    writer.write_all(&manifest_bytes)?;
    writer
        .start_file("miscontroles.db", options)
        .map_err(|error| CommandError::new("zip_error", error.to_string()))?;
    writer.write_all(&db_bytes)?;
    writer
        .start_file("vault.envelope.json", options)
        .map_err(|error| CommandError::new("zip_error", error.to_string()))?;
    writer.write_all(&envelope_bytes)?;
    writer
        .start_file("admin_recovery.enc", options)
        .map_err(|error| CommandError::new("zip_error", error.to_string()))?;
    writer.write_all(&recovery_bytes)?;
    let cursor = writer
        .finish()
        .map_err(|error| CommandError::new("zip_error", error.to_string()))?;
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
    if manifest.format != BACKUP_FORMAT_VERSION {
        return Err(CommandError::new(
            "unsupported_backup",
            format!("versión de respaldo no soportada: {}", manifest.format),
        ));
    }

    let db_bytes = read_zip_entry(&mut archive, "miscontroles.db")?;
    let envelope_bytes = read_zip_entry(&mut archive, "vault.envelope.json")?;
    let recovery_bytes = read_zip_entry(&mut archive, "admin_recovery.enc")?;

    let (dek, envelope_to_write): (Zeroizing<[u8; 32]>, Vec<u8>) = match input.method {
        RestoreMethod::Pin => {
            let envelope: Envelope = serde_json::from_slice(&envelope_bytes)?;
            let dek = open_dek(&envelope, &input.secret, ENVELOPE_AAD)?;
            (dek, envelope_bytes)
        }
        RestoreMethod::Phrase => {
            let envelope: Envelope = serde_json::from_slice(&recovery_bytes)?;
            let dek = open_dek_with_recovery_phrase(&envelope, &input.secret, RECOVERY_AAD)?;
            let new_pin = input.new_pin.as_deref().ok_or_else(|| {
                CommandError::new("invalid_pin", "definí un PIN nuevo para recuperar el respaldo")
            })?;
            validate_pin(new_pin)?;
            let new_envelope = seal_dek(&dek, new_pin, ENVELOPE_AAD)?;
            (dek, serde_json::to_vec_pretty(&new_envelope)?)
        }
    };

    let existing = state.session.lock().await.take();
    if let Some(session) = existing {
        session.db.close().await;
    }

    let paths = vault_paths(&app)?;
    let temp_db = paths.database.with_extension("db.restore-tmp");
    std::fs::write(&temp_db, &db_bytes)?;

    // Validamos las credenciales/DEK y el contenido antes de reemplazar el vault local.
    let validation = Database::open(&temp_db, &dek).await;
    let validation = match validation {
        Ok(db) => {
            let result = load_profile_and_member(&db).await;
            db.close().await;
            result
        }
        Err(error) => {
            let _ = std::fs::remove_file(&temp_db);
            return Err(error.into());
        }
    };
    if let Err(error) = validation {
        let _ = std::fs::remove_file(&temp_db);
        return Err(error);
    }

    if paths.database.exists() {
        std::fs::remove_file(&paths.database)?;
    }
    std::fs::rename(&temp_db, &paths.database)?;
    std::fs::write(&paths.envelope, envelope_to_write)?;
    std::fs::write(&paths.recovery, recovery_bytes)?;

    let db = Database::open(&paths.database, &dek).await?;
    let (profile, member) = load_profile_and_member(&db).await?;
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
    Ok(info)
}
