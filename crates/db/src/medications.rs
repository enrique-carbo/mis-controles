use chrono::{NaiveDate, NaiveTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use crate::database::{dt_to_millis, parse_tz, parse_uuid, Database};
use crate::error::DbError;
use mc_domain::{Medication, MedicationSchedule, ScheduledDose};

impl Database {
    pub async fn save_medication(&self, medication: &Medication) -> Result<(), DbError> {
        medication.validate()?;
        let now = Utc::now();
        let scheduled_times = serde_json::to_string(&medication.schedule)?;
        let start_date = medication.start_date.format("%Y-%m-%d").to_string();
        let end_date = medication
            .end_date
            .map(|date| date.format("%Y-%m-%d").to_string());

        sqlx::query(
            "INSERT INTO medications (
                id, profile_id, name, dosage, scheduled_times, timezone, start_date,
                end_date, prescriber, instructions, tolerance_minutes, color,
                created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                profile_id = excluded.profile_id,
                name = excluded.name,
                dosage = excluded.dosage,
                scheduled_times = excluded.scheduled_times,
                timezone = excluded.timezone,
                start_date = excluded.start_date,
                end_date = excluded.end_date,
                prescriber = excluded.prescriber,
                instructions = excluded.instructions,
                tolerance_minutes = excluded.tolerance_minutes,
                color = excluded.color,
                updated_at = excluded.updated_at",
        )
        .bind(medication.id.to_string())
        .bind(medication.profile_id.to_string())
        .bind(&medication.name)
        .bind(&medication.dosage)
        .bind(scheduled_times)
        .bind(medication.timezone.name())
        .bind(start_date)
        .bind(end_date)
        .bind(&medication.prescriber)
        .bind(&medication.instructions)
        .bind(i64::from(medication.tolerance_minutes))
        .bind(&medication.color)
        .bind(dt_to_millis(now))
        .bind(dt_to_millis(now))
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn get_medication(&self, id: Uuid) -> Result<Option<Medication>, DbError> {
        let row = sqlx::query(
            "SELECT id, profile_id, name, dosage, scheduled_times, timezone, start_date,
                    end_date, prescriber, instructions, tolerance_minutes, color
             FROM medications WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(self.pool())
        .await?;

        row.map(row_to_medication).transpose()
    }

    pub async fn list_medications(&self, profile_id: Uuid) -> Result<Vec<Medication>, DbError> {
        let rows = sqlx::query(
            "SELECT id, profile_id, name, dosage, scheduled_times, timezone, start_date,
                    end_date, prescriber, instructions, tolerance_minutes, color
             FROM medications WHERE profile_id = ? ORDER BY name COLLATE NOCASE ASC",
        )
        .bind(profile_id.to_string())
        .fetch_all(self.pool())
        .await?;

        rows.into_iter().map(row_to_medication).collect()
    }

    pub async fn delete_medication(&self, id: Uuid) -> Result<bool, DbError> {
        let result = sqlx::query("DELETE FROM medications WHERE id = ?")
            .bind(id.to_string())
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }
}

fn row_to_medication(row: sqlx::sqlite::SqliteRow) -> Result<Medication, DbError> {
    let id: String = row.try_get("id")?;
    let profile_id: String = row.try_get("profile_id")?;
    let name: String = row.try_get("name")?;
    let dosage: Option<String> = row.try_get("dosage")?;
    let schedule_json: String = row.try_get("scheduled_times")?;
    let timezone: String = row.try_get("timezone")?;
    let start_date: String = row.try_get("start_date")?;
    let end_date: Option<String> = row.try_get("end_date")?;
    let prescriber: Option<String> = row.try_get("prescriber")?;
    let instructions: Option<String> = row.try_get("instructions")?;
    let tolerance_minutes: i64 = row.try_get("tolerance_minutes")?;
    let color: Option<String> = row.try_get("color")?;

    let schedule = parse_schedule(&schedule_json)?;
    let start_date = NaiveDate::parse_from_str(&start_date, "%Y-%m-%d")
        .map_err(|error| DbError::InvalidData(format!("fecha inválida: {error}")))?;
    let end_date = end_date
        .map(|value| NaiveDate::parse_from_str(&value, "%Y-%m-%d"))
        .transpose()
        .map_err(|error| DbError::InvalidData(format!("fecha inválida: {error}")))?;

    Ok(Medication {
        id: parse_uuid(&id)?,
        profile_id: parse_uuid(&profile_id)?,
        name,
        dosage,
        schedule,
        timezone: parse_tz(&timezone)?,
        start_date,
        end_date,
        prescriber,
        instructions,
        tolerance_minutes: u16::try_from(tolerance_minutes).map_err(|_| {
            DbError::InvalidData(format!("tolerancia inválida: {tolerance_minutes}"))
        })?,
        color,
    })
}

/// Acepta el formato nuevo (`MedicationSchedule`) y el legado (lista de horarios diarios).
fn parse_schedule(json: &str) -> Result<MedicationSchedule, DbError> {
    if let Ok(schedule) = serde_json::from_str::<MedicationSchedule>(json) {
        return Ok(schedule);
    }
    let legacy_times: Vec<NaiveTime> = serde_json::from_str(json)?;
    Ok(MedicationSchedule::Daily {
        times: legacy_times
            .into_iter()
            .map(|time| ScheduledDose { time, dose: None })
            .collect(),
    })
}

