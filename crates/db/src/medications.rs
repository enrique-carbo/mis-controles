use chrono::{NaiveDate, NaiveTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use crate::database::{dt_to_millis, opt_millis_to_dt, parse_tz, parse_uuid, Database};
use crate::error::DbError;
use mc_domain::{Medication, MedicationRevision, MedicationSchedule, ScheduledDose};

impl Database {
    /// Guarda el medicamento y registra/actualiza una revisión de pauta con
    /// vigencia desde `effective_from` (fecha local del perfil).
    pub async fn save_medication_version(
        &self,
        medication: &Medication,
        effective_from: NaiveDate,
    ) -> Result<(), DbError> {
        medication.validate()?;
        let now = Utc::now();
        let schedule_json = serde_json::to_string(&medication.schedule)?;
        let start_date = format_date(medication.start_date);
        let end_date = medication.end_date.map(format_date);
        let effective_from_text = format_date(effective_from);

        let mut tx = self.pool().begin().await?;
        sqlx::query(
            "INSERT INTO medications (
                id, profile_id, name, dosage, scheduled_times, timezone, start_date,
                end_date, prescriber, instructions, tolerance_minutes, color,
                is_temporary, finished_at, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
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
                is_temporary = excluded.is_temporary,
                finished_at = excluded.finished_at,
                updated_at = excluded.updated_at",
        )
        .bind(medication.id.to_string())
        .bind(medication.profile_id.to_string())
        .bind(&medication.name)
        .bind(&medication.dosage)
        .bind(&schedule_json)
        .bind(medication.timezone.name())
        .bind(&start_date)
        .bind(&end_date)
        .bind(&medication.prescriber)
        .bind(&medication.instructions)
        .bind(i64::from(medication.tolerance_minutes))
        .bind(&medication.color)
        .bind(i64::from(medication.is_temporary))
        .bind(medication.finished_at.map(dt_to_millis))
        .bind(dt_to_millis(now))
        .bind(dt_to_millis(now))
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO medication_revisions (
                medication_id, effective_from, dosage, schedule,
                tolerance_minutes, start_date, end_date, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(medication_id, effective_from) DO UPDATE SET
                dosage = excluded.dosage,
                schedule = excluded.schedule,
                tolerance_minutes = excluded.tolerance_minutes,
                start_date = excluded.start_date,
                end_date = excluded.end_date",
        )
        .bind(medication.id.to_string())
        .bind(effective_from_text)
        .bind(&medication.dosage)
        .bind(&schedule_json)
        .bind(i64::from(medication.tolerance_minutes))
        .bind(&start_date)
        .bind(&end_date)
        .bind(dt_to_millis(now))
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    pub async fn save_medication(&self, medication: &Medication) -> Result<(), DbError> {
        self.save_medication_version(medication, medication.start_date)
            .await
    }

    pub async fn get_medication(&self, id: Uuid) -> Result<Option<Medication>, DbError> {
        let row = sqlx::query(
            "SELECT id, profile_id, name, dosage, scheduled_times, timezone, start_date,
                    end_date, prescriber, instructions, tolerance_minutes, color,
                    is_temporary, finished_at
             FROM medications WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(self.pool())
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };
        let mut medication = row_to_medication(row)?;
        medication.revisions = self.load_revisions(id).await?;
        Ok(Some(medication))
    }

    pub async fn list_medications(&self, profile_id: Uuid) -> Result<Vec<Medication>, DbError> {
        let rows = sqlx::query(
            "SELECT id, profile_id, name, dosage, scheduled_times, timezone, start_date,
                    end_date, prescriber, instructions, tolerance_minutes, color,
                    is_temporary, finished_at
             FROM medications WHERE profile_id = ? ORDER BY name COLLATE NOCASE ASC",
        )
        .bind(profile_id.to_string())
        .fetch_all(self.pool())
        .await?;

        let mut medications = Vec::with_capacity(rows.len());
        for row in rows {
            let mut medication = row_to_medication(row)?;
            medication.revisions = self.load_revisions(medication.id).await?;
            medications.push(medication);
        }
        Ok(medications)
    }

    pub async fn list_medication_revisions(
        &self,
        medication_id: Uuid,
    ) -> Result<Vec<MedicationRevision>, DbError> {
        self.load_revisions(medication_id).await
    }

    async fn load_revisions(
        &self,
        medication_id: Uuid,
    ) -> Result<Vec<MedicationRevision>, DbError> {
        let rows = sqlx::query(
            "SELECT effective_from, dosage, schedule, tolerance_minutes,
                    start_date, end_date
             FROM medication_revisions
             WHERE medication_id = ?
             ORDER BY effective_from ASC",
        )
        .bind(medication_id.to_string())
        .fetch_all(self.pool())
        .await?;

        rows.into_iter().map(row_to_revision).collect()
    }

    /// Borra físicamente solo medicamentos sin historia de tomas (error de carga).
    pub async fn delete_medication(&self, id: Uuid) -> Result<bool, DbError> {
        let result = sqlx::query("DELETE FROM medications WHERE id = ?")
            .bind(id.to_string())
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }
}

fn format_date(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

fn parse_date(value: &str) -> Result<NaiveDate, DbError> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|error| DbError::InvalidData(format!("fecha inválida: {error}")))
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
    let is_temporary: i64 = row.try_get("is_temporary")?;
    let finished_at: Option<i64> = row.try_get("finished_at")?;

    let schedule = parse_schedule(&schedule_json)?;
    let start_date = parse_date(&start_date)?;
    let end_date = end_date.as_deref().map(parse_date).transpose()?;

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
        is_temporary: is_temporary != 0,
        finished_at: opt_millis_to_dt(finished_at)?,
        revisions: Vec::new(),
    })
}

fn row_to_revision(row: sqlx::sqlite::SqliteRow) -> Result<MedicationRevision, DbError> {
    let effective_from: String = row.try_get("effective_from")?;
    let dosage: Option<String> = row.try_get("dosage")?;
    let schedule_json: String = row.try_get("schedule")?;
    let tolerance_minutes: i64 = row.try_get("tolerance_minutes")?;
    let start_date: String = row.try_get("start_date")?;
    let end_date: Option<String> = row.try_get("end_date")?;

    Ok(MedicationRevision {
        effective_from: parse_date(&effective_from)?,
        dosage,
        schedule: parse_schedule(&schedule_json)?,
        tolerance_minutes: u16::try_from(tolerance_minutes).map_err(|_| {
            DbError::InvalidData(format!("tolerancia inválida: {tolerance_minutes}"))
        })?,
        start_date: parse_date(&start_date)?,
        end_date: end_date.as_deref().map(parse_date).transpose()?,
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
