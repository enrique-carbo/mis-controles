use std::collections::HashSet;

use sqlx::Row;
use uuid::Uuid;

use crate::database::{dt_to_millis, millis_to_dt, opt_millis_to_dt, parse_uuid, Database};
use crate::error::DbError;
use mc_domain::{DoseStatus, Event, EventPayload, EventPayloadData, EventType};

impl Database {
    pub async fn insert_event(&self, event: &Event) -> Result<(), DbError> {
        insert_event_with_executor(self.pool(), event).await
    }

    pub async fn insert_events(&self, events: &[Event]) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        for event in events {
            insert_event_with_executor(&mut *tx, event).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn get_event(&self, id: Uuid) -> Result<Option<Event>, DbError> {
        let row = sqlx::query(
            "SELECT id, profile_id, event_type, scheduled_at, administered_at, status,
                    recorded_by, created_at, corrects_event_id, payload_version, payload
             FROM events WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(self.pool())
        .await?;

        row.map(row_to_event).transpose()
    }

    /// IDs de medicamentos que tienen al menos una toma/omisión registrada.
    /// Consulta solo payloads de eventos de dosis para no cargar todo el historial.
    pub async fn medication_ids_with_doses(
        &self,
        profile_id: Uuid,
    ) -> Result<HashSet<Uuid>, DbError> {
        let rows = sqlx::query(
            "SELECT payload FROM events
             WHERE profile_id = ? AND event_type = 'medication_dose'",
        )
        .bind(profile_id.to_string())
        .fetch_all(self.pool())
        .await?;

        let mut ids = HashSet::new();
        for row in rows {
            let payload: String = row.try_get("payload")?;
            if let Ok(payload) = serde_json::from_str::<EventPayload>(&payload) {
                if let EventPayloadData::MedicationDose { medication_id, .. } = payload.data {
                    ids.insert(medication_id);
                }
            }
        }
        Ok(ids)
    }

    /// Lista eventos de un perfil ordenados por `created_at` ascendente.
    pub async fn list_events(&self, profile_id: Uuid) -> Result<Vec<Event>, DbError> {
        let rows = sqlx::query(
            "SELECT id, profile_id, event_type, scheduled_at, administered_at, status,
                    recorded_by, created_at, corrects_event_id, payload_version, payload
             FROM events WHERE profile_id = ? ORDER BY created_at ASC, id ASC",
        )
        .bind(profile_id.to_string())
        .fetch_all(self.pool())
        .await?;

        rows.into_iter().map(row_to_event).collect()
    }
}

async fn insert_event_with_executor<'e, E>(
    executor: E,
    event: &Event,
) -> Result<(), DbError>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let payload = serde_json::to_string(&event.payload)?;
    sqlx::query(
        "INSERT INTO events (
            id, profile_id, event_type, scheduled_at, administered_at, status,
            recorded_by, created_at, corrects_event_id, payload_version, payload
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(event.id.to_string())
    .bind(event.profile_id.to_string())
    .bind(event_type_to_str(event.event_type))
    .bind(event.scheduled_at.map(dt_to_millis))
    .bind(event.administered_at.map(dt_to_millis))
    .bind(event.status.map(status_to_str))
    .bind(event.recorded_by.to_string())
    .bind(dt_to_millis(event.created_at))
    .bind(event.corrects_event_id.map(|id| id.to_string()))
    .bind(i64::from(event.payload.version))
    .bind(payload)
    .execute(executor)
    .await?;
    Ok(())
}

fn row_to_event(row: sqlx::sqlite::SqliteRow) -> Result<Event, DbError> {
    let id: String = row.try_get("id")?;
    let profile_id: String = row.try_get("profile_id")?;
    let event_type: String = row.try_get("event_type")?;
    let scheduled_at: Option<i64> = row.try_get("scheduled_at")?;
    let administered_at: Option<i64> = row.try_get("administered_at")?;
    let status: Option<String> = row.try_get("status")?;
    let recorded_by: String = row.try_get("recorded_by")?;
    let created_at: i64 = row.try_get("created_at")?;
    let corrects_event_id: Option<String> = row.try_get("corrects_event_id")?;
    let payload_version: i64 = row.try_get("payload_version")?;
    let payload_json: String = row.try_get("payload")?;
    let payload: EventPayload = serde_json::from_str(&payload_json)?;
    let expected_version = u16::try_from(payload_version).map_err(|_| {
        DbError::InvalidData(format!("versión de payload inválida: {payload_version}"))
    })?;
    if payload.version != expected_version {
        return Err(DbError::InvalidData(format!(
            "la versión del payload ({}) no coincide con la columna ({expected_version})",
            payload.version
        )));
    }

    Ok(Event {
        id: parse_uuid(&id)?,
        profile_id: parse_uuid(&profile_id)?,
        event_type: event_type_from_str(&event_type)?,
        scheduled_at: opt_millis_to_dt(scheduled_at)?,
        administered_at: opt_millis_to_dt(administered_at)?,
        status: status.as_deref().map(status_from_str).transpose()?,
        recorded_by: parse_uuid(&recorded_by)?,
        created_at: millis_to_dt(created_at)?,
        corrects_event_id: corrects_event_id.as_deref().map(parse_uuid).transpose()?,
        payload,
    })
}

fn event_type_to_str(event_type: EventType) -> &'static str {
    match event_type {
        EventType::MedicationDose => "medication_dose",
        EventType::Measurement => "measurement",
        EventType::Note => "note",
        EventType::Correction => "correction",
    }
}

fn event_type_from_str(value: &str) -> Result<EventType, DbError> {
    match value {
        "medication_dose" => Ok(EventType::MedicationDose),
        "measurement" => Ok(EventType::Measurement),
        "note" => Ok(EventType::Note),
        "correction" => Ok(EventType::Correction),
        other => Err(DbError::InvalidData(format!("tipo de evento inválido: {other}"))),
    }
}

fn status_to_str(status: DoseStatus) -> &'static str {
    match status {
        DoseStatus::Taken => "taken",
        DoseStatus::Omitted => "omitted",
        DoseStatus::Late => "late",
    }
}

fn status_from_str(value: &str) -> Result<DoseStatus, DbError> {
    match value {
        "taken" => Ok(DoseStatus::Taken),
        "omitted" => Ok(DoseStatus::Omitted),
        "late" => Ok(DoseStatus::Late),
        other => Err(DbError::InvalidData(format!("estado inválido: {other}"))),
    }
}

