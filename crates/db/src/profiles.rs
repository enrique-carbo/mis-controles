use std::str::FromStr;

use chrono::NaiveDate;
use sqlx::Row;
use uuid::Uuid;

use crate::database::{dt_to_millis, millis_to_dt, parse_tz, parse_uuid, Database};
use crate::error::DbError;
use mc_domain::{Profile, Sex};

impl Database {
    pub async fn insert_profile(&self, profile: &Profile) -> Result<(), DbError> {
        sqlx::query(
            "INSERT INTO profiles (id, display_name, timezone, sex, birth_date, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(profile.id.to_string())
        .bind(&profile.display_name)
        .bind(profile.timezone.name())
        .bind(profile.sex.map(|sex| sex.as_str()))
        .bind(profile.birth_date.map(|date| date.format("%Y-%m-%d").to_string()))
        .bind(dt_to_millis(profile.created_at))
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn update_profile(
        &self,
        id: Uuid,
        display_name: Option<&str>,
        sex: Option<Option<Sex>>,
        birth_date: Option<Option<NaiveDate>>,
    ) -> Result<(), DbError> {
        if let Some(name) = display_name {
            sqlx::query("UPDATE profiles SET display_name = ? WHERE id = ?")
                .bind(name)
                .bind(id.to_string())
                .execute(self.pool())
                .await?;
        }
        if let Some(sex) = sex {
            sqlx::query("UPDATE profiles SET sex = ? WHERE id = ?")
                .bind(sex.map(|value| value.as_str()))
                .bind(id.to_string())
                .execute(self.pool())
                .await?;
        }
        if let Some(birth_date) = birth_date {
            sqlx::query("UPDATE profiles SET birth_date = ? WHERE id = ?")
                .bind(birth_date.map(|date| date.format("%Y-%m-%d").to_string()))
                .bind(id.to_string())
                .execute(self.pool())
                .await?;
        }
        Ok(())
    }

    pub async fn get_profile(&self, id: Uuid) -> Result<Option<Profile>, DbError> {
        let row = sqlx::query(
            "SELECT id, display_name, timezone, sex, birth_date, created_at
             FROM profiles WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(self.pool())
        .await?;

        row.map(row_to_profile).transpose()
    }

    pub async fn list_profiles(&self) -> Result<Vec<Profile>, DbError> {
        let rows = sqlx::query(
            "SELECT id, display_name, timezone, sex, birth_date, created_at
             FROM profiles ORDER BY created_at ASC",
        )
        .fetch_all(self.pool())
        .await?;

        rows.into_iter().map(row_to_profile).collect()
    }
}

fn row_to_profile(row: sqlx::sqlite::SqliteRow) -> Result<Profile, DbError> {
    let id: String = row.try_get("id")?;
    let display_name: String = row.try_get("display_name")?;
    let timezone: String = row.try_get("timezone")?;
    let sex: Option<String> = row.try_get("sex")?;
    let birth_date: Option<String> = row.try_get("birth_date")?;
    let created_at: i64 = row.try_get("created_at")?;

    let sex = sex
        .as_deref()
        .map(Sex::from_str)
        .transpose()
        .map_err(DbError::InvalidData)?;
    let birth_date = birth_date
        .as_deref()
        .map(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d"))
        .transpose()
        .map_err(|error| DbError::InvalidData(format!("fecha de nacimiento inválida: {error}")))?;

    Ok(Profile {
        id: parse_uuid(&id)?,
        display_name,
        timezone: parse_tz(&timezone)?,
        sex,
        birth_date,
        created_at: millis_to_dt(created_at)?,
    })
}
