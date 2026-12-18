use chrono::Utc;
use mc_crypto::validate_pin;
use mc_db::Database;
use mc_domain::{Member, Role};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State};
use uuid::Uuid;

use crate::commands::vault::write_member_envelope;
use crate::error::CommandError;
use crate::state::{require_role, vault_paths, AppState, VaultPaths};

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

fn require_actor_admin(actor: &Member) -> Result<(), CommandError> {
    if actor.role != Role::Admin || actor.revoked_at.is_some() {
        return Err(CommandError::new(
            "forbidden",
            "solo un Admin activo puede gestionar miembros",
        ));
    }
    Ok(())
}

async fn active_admin_count(db: &Database) -> Result<usize, CommandError> {
    Ok(db
        .list_members()
        .await?
        .into_iter()
        .filter(|member| member.role == Role::Admin && member.revoked_at.is_none())
        .count())
}

/// Crea un miembro, su envelope y su registro en DB (sin chequeo de rol).
pub(crate) async fn create_member_op(
    db: &Database,
    paths: &VaultPaths,
    dek: &[u8; 32],
    display_name: &str,
    role: Role,
    pin: &str,
) -> Result<Member, CommandError> {
    let name = display_name.trim().to_string();
    if name.is_empty() {
        return Err(CommandError::new(
            "validation_error",
            "el nombre del miembro no puede estar vacío",
        ));
    }
    validate_pin(pin)?;

    let member = Member {
        id: Uuid::now_v7(),
        display_name: name,
        role,
        revoked_at: None,
        created_at: Utc::now(),
    };
    let envelope_path = paths.member_envelope(member.id);
    write_member_envelope(paths, member.id, dek, pin)?;
    if let Err(error) = db.insert_member(&member).await {
        let _ = std::fs::remove_file(&envelope_path);
        return Err(error.into());
    }
    Ok(member)
}

/// Reenvuelve la DEK con un PIN nuevo para el miembro activo indicado.
pub(crate) async fn reset_member_pin_op(
    db: &Database,
    paths: &VaultPaths,
    dek: &[u8; 32],
    member_id: Uuid,
    new_pin: &str,
) -> Result<(), CommandError> {
    validate_pin(new_pin)?;
    let target = db
        .get_member(member_id)
        .await?
        .ok_or_else(|| CommandError::new("no_member", "miembro no encontrado"))?;
    if target.revoked_at.is_some() {
        return Err(CommandError::new(
            "member_revoked",
            "el miembro está revocado",
        ));
    }
    write_member_envelope(paths, member_id, dek, new_pin)?;
    Ok(())
}

pub(crate) async fn update_member_role_op(
    db: &Database,
    actor: &Member,
    member_id: Uuid,
    role: Role,
) -> Result<Member, CommandError> {
    require_actor_admin(actor)?;
    if actor.id == member_id {
        return Err(CommandError::new(
            "validation_error",
            "no podés cambiar tu propio rol",
        ));
    }
    let target = db
        .get_member(member_id)
        .await?
        .ok_or_else(|| CommandError::new("no_member", "miembro no encontrado"))?;
    if target.revoked_at.is_some() {
        return Err(CommandError::new(
            "member_revoked",
            "el miembro está revocado",
        ));
    }
    if target.role == Role::Admin && role != Role::Admin && active_admin_count(db).await? <= 1 {
        return Err(CommandError::new(
            "last_admin",
            "el vault debe conservar al menos un Admin activo",
        ));
    }
    db.update_member_role(member_id, role).await?;
    db.get_member(member_id)
        .await?
        .ok_or_else(|| CommandError::new("no_member", "miembro no encontrado"))
}

pub(crate) async fn revoke_member_op(
    db: &Database,
    paths: &VaultPaths,
    actor: &Member,
    member_id: Uuid,
) -> Result<Member, CommandError> {
    require_actor_admin(actor)?;
    if actor.id == member_id {
        return Err(CommandError::new(
            "validation_error",
            "no podés revocar tu propio miembro",
        ));
    }
    let target = db
        .get_member(member_id)
        .await?
        .ok_or_else(|| CommandError::new("no_member", "miembro no encontrado"))?;
    if target.revoked_at.is_some() {
        return Err(CommandError::new(
            "member_revoked",
            "el miembro ya está revocado",
        ));
    }
    if target.role == Role::Admin && active_admin_count(db).await? <= 1 {
        return Err(CommandError::new(
            "last_admin",
            "el vault debe conservar al menos un Admin activo",
        ));
    }
    let now = Utc::now();
    db.revoke_member(member_id, now).await?;
    let _ = std::fs::remove_file(paths.member_envelope(member_id));
    Ok(Member {
        revoked_at: Some(now),
        ..target
    })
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
    let paths = vault_paths(&app)?;
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin])?;
    let member = create_member_op(
        &session.db,
        &paths,
        &session.dek,
        &display_name,
        role,
        &pin,
    )
    .await?;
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
    let updated =
        update_member_role_op(&session.db, &session.member, member_uuid, role).await?;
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
    let paths = vault_paths(&app)?;
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin])?;
    reset_member_pin_op(
        &session.db,
        &paths,
        &session.dek,
        member_uuid,
        &new_pin,
    )
    .await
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
    let updated = revoke_member_op(&session.db, &paths, &session.member, member_uuid).await?;
    Ok(MemberDto::from(&updated))
}
