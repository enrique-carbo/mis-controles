use std::str::FromStr;

use sqlx::Row;
use uuid::Uuid;

use crate::database::{dt_to_millis, millis_to_dt, opt_millis_to_dt, parse_uuid, Database};
use crate::error::DbError;
use mc_domain::{Member, Role};

impl Database {
    pub async fn insert_member(&self, member: &Member) -> Result<(), DbError> {
        sqlx::query(
            "INSERT INTO members (id, display_name, role, revoked_at, created_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(member.id.to_string())
        .bind(&member.display_name)
        .bind(member.role.as_str())
        .bind(member.revoked_at.map(dt_to_millis))
        .bind(dt_to_millis(member.created_at))
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn get_member(&self, id: Uuid) -> Result<Option<Member>, DbError> {
        let row = sqlx::query(
            "SELECT id, display_name, role, revoked_at, created_at FROM members WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(self.pool())
        .await?;

        row.map(row_to_member).transpose()
    }

    pub async fn list_members(&self) -> Result<Vec<Member>, DbError> {
        let rows = sqlx::query(
            "SELECT id, display_name, role, revoked_at, created_at FROM members ORDER BY created_at ASC",
        )
        .fetch_all(self.pool())
        .await?;

        rows.into_iter().map(row_to_member).collect()
    }

    pub async fn update_member_role(&self, id: Uuid, role: Role) -> Result<(), DbError> {
        sqlx::query("UPDATE members SET role = ? WHERE id = ?")
            .bind(role.as_str())
            .bind(id.to_string())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn revoke_member(&self, id: Uuid, revoked_at: chrono::DateTime<chrono::Utc>) -> Result<(), DbError> {
        sqlx::query("UPDATE members SET revoked_at = ? WHERE id = ?")
            .bind(dt_to_millis(revoked_at))
            .bind(id.to_string())
            .execute(self.pool())
            .await?;
        Ok(())
    }
}

fn row_to_member(row: sqlx::sqlite::SqliteRow) -> Result<Member, DbError> {
    let id: String = row.try_get("id")?;
    let display_name: String = row.try_get("display_name")?;
    let role: String = row.try_get("role")?;
    let revoked_at: Option<i64> = row.try_get("revoked_at")?;
    let created_at: i64 = row.try_get("created_at")?;
    Ok(Member {
        id: parse_uuid(&id)?,
        display_name,
        role: Role::from_str(&role).map_err(DbError::InvalidData)?,
        revoked_at: opt_millis_to_dt(revoked_at)?,
        created_at: millis_to_dt(created_at)?,
    })
}
