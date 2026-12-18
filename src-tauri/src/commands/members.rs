use chrono::Utc;
use mc_crypto::validate_pin;
use mc_domain::{Member, Role};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State};
use uuid::Uuid;

use crate::commands::vault::write_member_envelope;
use crate::error::CommandError;
use crate::state::{require_role, vault_paths, AppState};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberDto {
    pub id: String,
    pub display_name: String,
    pub role: Role,
    pub revoked_at: Option<String>,
    pub created_at: String,
}

impl From<&Member> for MemberDto {
    fn from(member: &Member) -> Self {
        Self {
            id: member.id.to_string(),
            display_name: member.display_name.clone(),
            role: member.role,
            revoked_at: member.revoked_at.map(|dt| dt.to_rfc3339()),
            created_at: member.created_at.to_rfc3339(),
        }
    }
}

fn parse_member_id(value: &str) -> Result<Uuid, CommandError> {
    Uuid::parse_str(value).map_err(|_| CommandError::new("invalid_id", "miembro inválido"))
}

#[tauri::command]
pub async fn list_members(state: State<'_, AppState>) -> Result<Vec<MemberDto>, CommandError> {
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    let members = session.db.list_members().await?;
    Ok(members.iter().map(MemberDto::from).collect())
}

#[tauri::command]
pub async fn create_member<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    display_name: String,
    role: Role,
    pin: String,
) -> Result<MemberDto, CommandError> {
    let name = display_name.trim().to_string();
    if name.is_empty() {
        return Err(CommandError::new(
            "validation_error",
            "el nombre del miembro no puede estar vacío",
        ));
    }
    validate_pin(&pin)?;

    let paths = vault_paths(&app)?;
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin])?;

    let member = Member {
        id: Uuid::now_v7(),
        display_name: name,
        role,
        revoked_at: None,
        created_at: Utc::now(),
    };
    let envelope_path = paths.member_envelope(member.id);
    write_member_envelope(&paths, member.id, &session.dek, &pin)?;
    if let Err(error) = session.db.insert_member(&member).await {
        let _ = std::fs::remove_file(&envelope_path);
        return Err(error.into());
    }
    Ok(MemberDto::from(&member))
}

#[tauri::command]
pub async fn update_member_role(
    state: State<'_, AppState>,
    member_id: String,
    role: Role,
) -> Result<MemberDto, CommandError> {
    let member_uuid = parse_member_id(&member_id)?;
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin])?;
    if session.member.id == member_uuid {
        return Err(CommandError::new(
            "validation_error",
            "no podés cambiar tu propio rol",
        ));
    }
    let target = session
        .db
        .get_member(member_uuid)
        .await?
        .ok_or_else(|| CommandError::new("no_member", "miembro no encontrado"))?;
    if target.revoked_at.is_some() {
        return Err(CommandError::new(
            "member_revoked",
            "el miembro está revocado",
        ));
    }
    if target.role == Role::Admin && role != Role::Admin {
        let active_admins = session
            .db
            .list_members()
            .await?
            .into_iter()
            .filter(|m| m.role == Role::Admin && m.revoked_at.is_none())
            .count();
        if active_admins <= 1 {
            return Err(CommandError::new(
                "last_admin",
                "el vault debe conservar al menos un Admin activo",
            ));
        }
    }
    session.db.update_member_role(member_uuid, role).await?;
    let updated = session
        .db
        .get_member(member_uuid)
        .await?
        .ok_or_else(|| CommandError::new("no_member", "miembro no encontrado"))?;
    Ok(MemberDto::from(&updated))
}

#[tauri::command]
pub async fn reset_member_pin<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    member_id: String,
    new_pin: String,
) -> Result<(), CommandError> {
    let member_uuid = parse_member_id(&member_id)?;
    validate_pin(&new_pin)?;
    let paths = vault_paths(&app)?;
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin])?;
    let target = session
        .db
        .get_member(member_uuid)
        .await?
        .ok_or_else(|| CommandError::new("no_member", "miembro no encontrado"))?;
    if target.revoked_at.is_some() {
        return Err(CommandError::new(
            "member_revoked",
            "el miembro está revocado",
        ));
    }
    write_member_envelope(&paths, member_uuid, &session.dek, &new_pin)?;
    Ok(())
}

#[tauri::command]
pub async fn revoke_member<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    member_id: String,
) -> Result<MemberDto, CommandError> {
    let member_uuid = parse_member_id(&member_id)?;
    let paths = vault_paths(&app)?;
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin])?;
    if session.member.id == member_uuid {
        return Err(CommandError::new(
            "validation_error",
            "no podés revocar tu propio miembro",
        ));
    }
    let target = session
        .db
        .get_member(member_uuid)
        .await?
        .ok_or_else(|| CommandError::new("no_member", "miembro no encontrado"))?;
    if target.revoked_at.is_some() {
        return Err(CommandError::new(
            "member_revoked",
            "el miembro ya está revocado",
        ));
    }
    if target.role == Role::Admin {
        let active_admins = session
            .db
            .list_members()
            .await?
            .into_iter()
            .filter(|m| m.role == Role::Admin && m.revoked_at.is_none())
            .count();
        if active_admins <= 1 {
            return Err(CommandError::new(
                "last_admin",
                "el vault debe conservar al menos un Admin activo",
            ));
        }
    }
    let now = Utc::now();
    session.db.revoke_member(member_uuid, now).await?;
    let _ = std::fs::remove_file(paths.member_envelope(member_uuid));
    let updated = Member {
        revoked_at: Some(now),
        ..target
    };
    Ok(MemberDto::from(&updated))
}
