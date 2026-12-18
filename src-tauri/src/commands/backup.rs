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
    reset_pin_attempts, vault_paths, AppState, Session, VaultPaths, BACKUP_FORMAT_VERSION,
    ENVELOPE_AAD, RECOVERY_AAD,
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

/// Arma el `.zip` de respaldo (formato 2) con DB cifrada, recuperación y todos
/// los envelopes de miembros.
pub(crate) fn create_backup_archive(paths: &VaultPaths) -> Result<Vec<u8>, CommandError> {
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
    Ok(cursor.into_inner())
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

    let zip_bytes = create_backup_archive(&paths)?;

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

/// Restaura un backup sobre `paths` (reemplaza DB/envelopes/recovery locales).
/// No toca el estado global, Keystore ni rate limiting: eso lo maneja el comando.
pub(crate) async fn restore_backup_core(
    paths: &VaultPaths,
    raw: Vec<u8>,
    input: &RestoreBackupInput,
) -> Result<Session, CommandError> {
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
                open_dek(&envelope, &input.secret, ENVELOPE_AAD)
                    .map_err(|_| CommandError::new("invalid_pin", "PIN incorrecto"))?
            }
            RestoreMethod::Phrase => {
                let envelope: Envelope = serde_json::from_slice(&recovery_bytes)?;
                open_dek_with_recovery_phrase(&envelope, &input.secret, RECOVERY_AAD)?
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
        let bytes = seal_member_bytes(&dek, admin.id, &new_pin)?;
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
    Ok(Session {
        db,
        profile,
        member,
        dek,
    })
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
    let paths = vault_paths(&app)?;
    let is_pin = matches!(input.method, RestoreMethod::Pin);
    let _pin_guard = state.pin_attempts.lock().await;
    if is_pin {
        check_pin_lockout(&paths)?;
    }
    let existing = state.session.lock().await.take();
    if let Some(session) = existing {
        session.db.close().await;
    }
    *state.pending_keystore_dek.lock().await = None;

    match restore_backup_core(&paths, raw, &input).await {
        Ok(session) => {
            let info = SessionInfo::from_session(&session);
            *state.session.lock().await = Some(session);
            // El respaldo restaurado puede tener otra DEK: invalidamos el
            // desbloqueo biométrico anterior.
            clear_keystore_entry(&app).await;
            if is_pin {
                reset_pin_attempts(&paths);
            }
            Ok(info)
        }
        Err(error) => {
            if is_pin && error.code == "invalid_pin" {
                record_pin_failure(&paths)?;
                check_pin_lockout(&paths)?;
            }
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, TimeZone, Utc};
    use chrono_tz::America::Argentina::Buenos_Aires;
    use mc_crypto::generate_recovery_phrase;
    use mc_domain::{Profile, Sex};
    use std::path::Path;

    use crate::commands::members::{
        create_member_op, reset_member_pin_op, revoke_member_op, update_member_role_op,
    };
    use crate::commands::vault::{unlock_with_pin, write_member_envelope};

    const PHRASE: &str =
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    fn test_paths(dir: &Path) -> VaultPaths {
        std::fs::create_dir_all(dir).unwrap();
        VaultPaths {
            legacy_envelope: dir.join("vault.envelope.json"),
            recovery: dir.join("admin_recovery.enc"),
            database: dir.join("miscontroles.db"),
            policy: dir.join("device_policy.json"),
            pin_attempts: dir.join("pin_attempts.json"),
            dir: dir.to_path_buf(),
        }
    }

    async fn seed_vault(
        paths: &VaultPaths,
        dek: &[u8; 32],
        admin_pin: &str,
        editor: Option<(&str, &str)>,
        phrase: &str,
    ) -> (Uuid, Option<Uuid>) {
        let db = Database::open(&paths.database, dek).await.unwrap();
        let now = Utc.with_ymd_and_hms(2026, 12, 18, 12, 0, 0).unwrap();
        let profile = Profile {
            id: Uuid::now_v7(),
            display_name: "Paciente de Prueba".into(),
            timezone: Buenos_Aires,
            sex: Some(Sex::Female),
            birth_date: Some(NaiveDate::from_ymd_opt(1960, 5, 12).unwrap()),
            created_at: now,
        };
        let admin = Member {
            id: Uuid::now_v7(),
            display_name: "Admin".into(),
            role: Role::Admin,
            revoked_at: None,
            created_at: now,
        };
        db.insert_profile(&profile).await.unwrap();
        db.insert_member(&admin).await.unwrap();
        let editor_id = if let Some((name, pin)) = editor {
            let member = create_member_op(&db, paths, dek, name, Role::Editor, pin)
                .await
                .unwrap();
            Some(member.id)
        } else {
            None
        };
        db.close().await;

        write_member_envelope(paths, admin.id, dek, admin_pin).unwrap();
        let recovery = seal_dek(dek, phrase, RECOVERY_AAD).unwrap();
        std::fs::write(
            &paths.recovery,
            serde_json::to_string_pretty(&recovery).unwrap(),
        )
        .unwrap();
        (admin.id, editor_id)
    }

    fn make_legacy_v1_zip(paths: &VaultPaths, dek: &[u8; 32], pin: &str) -> Vec<u8> {
        let legacy = seal_dek(dek, pin, ENVELOPE_AAD).unwrap();
        let recovery = seal_dek(dek, PHRASE, RECOVERY_AAD).unwrap();
        let manifest = BackupManifest {
            format: LEGACY_BACKUP_FORMAT_VERSION,
            created_at: "2026-12-18T00:00:00Z".into(),
            app: "MisControles".into(),
        };
        let db_bytes = std::fs::read(&paths.database).unwrap();
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer.start_file("manifest.json", options).unwrap();
        writer
            .write_all(&serde_json::to_vec_pretty(&manifest).unwrap())
            .unwrap();
        writer.start_file("miscontroles.db", options).unwrap();
        writer.write_all(&db_bytes).unwrap();
        writer.start_file("vault.envelope.json", options).unwrap();
        writer
            .write_all(&serde_json::to_vec_pretty(&legacy).unwrap())
            .unwrap();
        writer.start_file("admin_recovery.enc", options).unwrap();
        writer
            .write_all(&serde_json::to_vec_pretty(&recovery).unwrap())
            .unwrap();
        writer.finish().unwrap().into_inner()
    }

    fn restore_input(method: RestoreMethod, secret: &str, new_pin: Option<&str>) -> RestoreBackupInput {
        RestoreBackupInput {
            backup_base64: String::new(),
            method,
            secret: secret.to_string(),
            new_pin: new_pin.map(str::to_string),
        }
    }

    #[tokio::test]
    async fn backup_restore_v2_with_member_pin_and_phrase() {
        let src_dir = tempfile::tempdir().unwrap();
        let src = test_paths(src_dir.path());
        let dek = [7u8; 32];
        let admin_pin = "123456";
        let editor_pin = "654321";
        let (admin_id, editor_id) = seed_vault(
            &src,
            &dek,
            admin_pin,
            Some(("Cuidadora", editor_pin)),
            PHRASE,
        )
        .await;
        let editor_id = editor_id.unwrap();
        let archive = create_backup_archive(&src).unwrap();

        // Restaurar con PIN del Editor: la sesión queda como ese miembro.
        let dest1_dir = tempfile::tempdir().unwrap();
        let dest1 = test_paths(dest1_dir.path());
        let session = restore_backup_core(
            &dest1,
            archive.clone(),
            &restore_input(RestoreMethod::Pin, editor_pin, None),
        )
        .await
        .unwrap();
        assert_eq!(session.member.id, editor_id);
        assert_eq!(session.member.role, Role::Editor);
        assert!(dest1.member_envelope(admin_id).exists());
        assert!(dest1.member_envelope(editor_id).exists());
        let admin_session = unlock_with_pin(&dest1, admin_pin).await.unwrap();
        assert_eq!(admin_session.member.id, admin_id);
        let editor_session = unlock_with_pin(&dest1, editor_pin).await.unwrap();
        assert_eq!(editor_session.member.id, editor_id);

        // PIN incorrecto no reemplaza el vault destino.
        let dest_bad_dir = tempfile::tempdir().unwrap();
        let dest_bad = test_paths(dest_bad_dir.path());
        let error = restore_backup_core(
            &dest_bad,
            archive.clone(),
            &restore_input(RestoreMethod::Pin, "000000", None),
        )
        .await
        .unwrap_err();
        assert_eq!(error.code, "invalid_pin");
        assert!(!dest_bad.database.exists());

        // Restaurar con frase + PIN nuevo: reenvuelve solo el envelope del Admin.
        let dest2_dir = tempfile::tempdir().unwrap();
        let dest2 = test_paths(dest2_dir.path());
        let session = restore_backup_core(
            &dest2,
            archive,
            &restore_input(RestoreMethod::Phrase, PHRASE, Some("999999")),
        )
        .await
        .unwrap();
        assert_eq!(session.member.id, admin_id);
        assert!(unlock_with_pin(&dest2, "999999").await.is_ok());
        assert!(unlock_with_pin(&dest2, admin_pin).await.is_err());
        let editor_session = unlock_with_pin(&dest2, editor_pin).await.unwrap();
        assert_eq!(editor_session.member.id, editor_id);
    }

    #[tokio::test]
    async fn restores_legacy_v1_backup_and_migrates_envelopes() {
        let src_dir = tempfile::tempdir().unwrap();
        let src = test_paths(src_dir.path());
        let dek = [9u8; 32];
        let admin_pin = "123456";
        let (admin_id, _) = seed_vault(&src, &dek, admin_pin, None, PHRASE).await;
        // El backup v1 tenía vault.envelope.json legado, no member_<id>.enc.
        let legacy_envelope = seal_dek(&dek, admin_pin, ENVELOPE_AAD).unwrap();
        std::fs::write(
            &src.legacy_envelope,
            serde_json::to_string_pretty(&legacy_envelope).unwrap(),
        )
        .unwrap();
        std::fs::remove_file(src.member_envelope(admin_id)).unwrap();
        let v1_zip = make_legacy_v1_zip(&src, &dek, admin_pin);

        let dest1_dir = tempfile::tempdir().unwrap();
        let dest1 = test_paths(dest1_dir.path());
        let session = restore_backup_core(
            &dest1,
            v1_zip.clone(),
            &restore_input(RestoreMethod::Pin, admin_pin, None),
        )
        .await
        .unwrap();
        assert_eq!(session.member.id, admin_id);
        assert!(dest1.member_envelope(admin_id).exists());
        assert!(!dest1.legacy_envelope.exists());
        assert!(unlock_with_pin(&dest1, admin_pin).await.is_ok());

        let dest2_dir = tempfile::tempdir().unwrap();
        let dest2 = test_paths(dest2_dir.path());
        let session = restore_backup_core(
            &dest2,
            v1_zip,
            &restore_input(RestoreMethod::Phrase, PHRASE, Some("777777")),
        )
        .await
        .unwrap();
        assert_eq!(session.member.id, admin_id);
        assert!(dest2.member_envelope(admin_id).exists());
        assert!(!dest2.legacy_envelope.exists());
        assert!(unlock_with_pin(&dest2, "777777").await.is_ok());
    }

    #[tokio::test]
    async fn unlocking_legacy_vault_migrates_envelope_file() {
        let dir = tempfile::tempdir().unwrap();
        let paths = test_paths(dir.path());
        let dek = [11u8; 32];
        let pin = "123456";
        let db = Database::open(&paths.database, &dek).await.unwrap();
        let now = Utc.with_ymd_and_hms(2026, 12, 18, 12, 0, 0).unwrap();
        let profile = Profile {
            id: Uuid::now_v7(),
            display_name: "Legacy".into(),
            timezone: Buenos_Aires,
            sex: None,
            birth_date: None,
            created_at: now,
        };
        let admin = Member {
            id: Uuid::now_v7(),
            display_name: "Admin".into(),
            role: Role::Admin,
            revoked_at: None,
            created_at: now,
        };
        db.insert_profile(&profile).await.unwrap();
        db.insert_member(&admin).await.unwrap();
        db.close().await;
        let legacy = seal_dek(&dek, pin, ENVELOPE_AAD).unwrap();
        std::fs::write(
            &paths.legacy_envelope,
            serde_json::to_string_pretty(&legacy).unwrap(),
        )
        .unwrap();

        let session = unlock_with_pin(&paths, pin).await.unwrap();
        assert_eq!(session.member.id, admin.id);
        assert!(!paths.legacy_envelope.exists());
        assert!(paths.member_envelope(admin.id).exists());
        let again = unlock_with_pin(&paths, pin).await.unwrap();
        assert_eq!(again.member.id, admin.id);
        assert_eq!(unlock_with_pin(&paths, "000000").await.unwrap_err().code, "invalid_pin");
    }

    #[tokio::test]
    async fn member_operations_reflect_in_unlock_and_roles() {
        let dir = tempfile::tempdir().unwrap();
        let paths = test_paths(dir.path());
        let dek = [13u8; 32];
        let admin_pin = "123456";
        let (admin_id, _) = seed_vault(&paths, &dek, admin_pin, None, PHRASE).await;

        let admin_session = unlock_with_pin(&paths, admin_pin).await.unwrap();
        let admin = admin_session.member.clone();
        assert_eq!(admin.id, admin_id);

        let editor =
            create_member_op(&admin_session.db, &paths, &admin_session.dek, "Cuidador", Role::Editor, "654321")
                .await
                .unwrap();
        let editor_session = unlock_with_pin(&paths, "654321").await.unwrap();
        assert_eq!(editor_session.member.id, editor.id);
        assert_eq!(editor_session.member.role, Role::Editor);

        // Cambiar PIN: el anterior deja de servir.
        reset_member_pin_op(
            &admin_session.db,
            &paths,
            &admin_session.dek,
            editor.id,
            "111222",
        )
        .await
        .unwrap();
        assert_eq!(
            unlock_with_pin(&paths, "654321").await.unwrap_err().code,
            "invalid_pin"
        );
        assert_eq!(
            unlock_with_pin(&paths, "111222").await.unwrap().member.id,
            editor.id
        );

        // Rol y validaciones.
        let updated = update_member_role_op(&admin_session.db, &admin, editor.id, Role::Viewer)
            .await
            .unwrap();
        assert_eq!(updated.role, Role::Viewer);
        assert_eq!(
            update_member_role_op(&admin_session.db, &admin, admin.id, Role::Editor)
                .await
                .unwrap_err()
                .code,
            "validation_error"
        );
        assert_eq!(
            update_member_role_op(&admin_session.db, &editor, admin.id, Role::Viewer)
                .await
                .unwrap_err()
                .code,
            "forbidden"
        );

        // Revocar: borra envelope y el miembro no puede volver a entrar.
        let revoked = revoke_member_op(&admin_session.db, &paths, &admin, editor.id)
            .await
            .unwrap();
        assert!(revoked.revoked_at.is_some());
        assert!(!paths.member_envelope(editor.id).exists());
        assert_eq!(
            unlock_with_pin(&paths, "111222").await.unwrap_err().code,
            "invalid_pin"
        );
        assert!(admin_session
            .db
            .get_member(editor.id)
            .await
            .unwrap()
            .unwrap()
            .revoked_at
            .is_some());
        assert_eq!(
            revoke_member_op(&admin_session.db, &paths, &admin, admin.id)
                .await
                .unwrap_err()
                .code,
            "validation_error"
        );
    }

    #[test]
    fn recovery_phrase_is_valid_bip39() {
        // La frase usada en los tests debe ser BIP-39 válida.
        assert_eq!(
            mc_crypto::normalize_recovery_phrase(PHRASE).unwrap(),
            PHRASE
        );
        assert_eq!(generate_recovery_phrase().unwrap().split_whitespace().count(), 12);
    }
}
