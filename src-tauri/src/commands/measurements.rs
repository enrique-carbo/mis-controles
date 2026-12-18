use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use mc_domain::{
    Event, EventType, MeasurementData, MeasurementInputType, MeasurementSnapshot, Role,
    SubFieldSnapshot, ValidationRange,
};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::error::CommandError;
use crate::state::{require_role, AppState};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationRangeInput {
    pub min: f64,
    pub max: f64,
    pub step: Option<f64>,
}

impl From<ValidationRangeInput> for ValidationRange {
    fn from(value: ValidationRangeInput) -> Self {
        Self {
            min: value.min,
            max: value.max,
            step: value.step,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubFieldSnapshotInput {
    pub key: String,
    pub label_key: String,
    pub label: String,
    pub unit: Option<String>,
    pub validation: Option<ValidationRangeInput>,
}

impl From<SubFieldSnapshotInput> for SubFieldSnapshot {
    fn from(value: SubFieldSnapshotInput) -> Self {
        Self {
            key: value.key,
            label_key: value.label_key,
            label: value.label,
            unit: value.unit,
            validation: value.validation.map(Into::into),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementSnapshotInput {
    pub variable_id: String,
    pub label_key: String,
    pub label: String,
    pub unit: Option<String>,
    pub input_type: MeasurementInputType,
    pub validation: Option<ValidationRangeInput>,
    #[serde(default)]
    pub sub_fields: Vec<SubFieldSnapshotInput>,
}

impl From<MeasurementSnapshotInput> for MeasurementSnapshot {
    fn from(value: MeasurementSnapshotInput) -> Self {
        Self {
            variable_id: value.variable_id,
            label_key: value.label_key,
            label: value.label,
            unit: value.unit,
            input_type: value.input_type,
            validation: value.validation.map(Into::into),
            sub_fields: value.sub_fields.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementEntryInput {
    pub variable_id: String,
    pub values: BTreeMap<String, f64>,
    pub snapshot: MeasurementSnapshotInput,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementLogInput {
    pub measured_at: DateTime<Utc>,
    pub note: Option<String>,
    pub entries: Vec<MeasurementEntryInput>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogMeasurementsResult {
    pub created: usize,
}

#[tauri::command]
pub async fn log_measurements(
    state: State<'_, AppState>,
    input: MeasurementLogInput,
) -> Result<LogMeasurementsResult, CommandError> {
    if input.entries.is_empty() {
        return Err(CommandError::new(
            "validation_error",
            "la medición debe tener al menos una variable",
        ));
    }
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin, Role::Editor])?;

    let now = Utc::now();
    let measured_at = input.measured_at;
    let note = input.note.filter(|value| !value.trim().is_empty());
    let mut events = Vec::with_capacity(input.entries.len());
    for entry in input.entries {
        let data = MeasurementData {
            variable_id: entry.variable_id,
            values: entry.values,
            measured_at,
            context: None,
            note: note.clone(),
            snapshot: entry.snapshot.into(),
        };
        let event = Event::measurement(session.profile.id, session.member.id, data, now)?;
        events.push(event);
    }
    session.db.insert_events(&events).await?;
    Ok(LogMeasurementsResult {
        created: events.len(),
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementSubFieldDto {
    pub key: String,
    pub label: String,
    pub unit: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementDto {
    pub event_id: String,
    pub variable_id: String,
    pub label_key: String,
    pub label: String,
    pub unit: Option<String>,
    pub input_type: MeasurementInputType,
    pub values: BTreeMap<String, f64>,
    pub sub_fields: Vec<MeasurementSubFieldDto>,
    pub measured_at: String,
    pub note: Option<String>,
}

#[tauri::command]
pub async fn list_measurements(
    state: State<'_, AppState>,
    from: Option<String>,
    to: Option<String>,
    variable_id: Option<String>,
) -> Result<Vec<MeasurementDto>, CommandError> {
    let from_date = from
        .as_deref()
        .map(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d"))
        .transpose()
        .map_err(|_| CommandError::new("invalid_date", "fecha desde inválida"))?;
    let to_date = to
        .as_deref()
        .map(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d"))
        .transpose()
        .map_err(|_| CommandError::new("invalid_date", "fecha hasta inválida"))?;
    if let (Some(from), Some(to)) = (from_date, to_date) {
        if to < from {
            return Err(CommandError::new(
                "invalid_range",
                "la fecha hasta no puede ser anterior a la fecha desde",
            ));
        }
    }

    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    let events = session.db.list_events(session.profile.id).await?;
    let timezone = session.profile.timezone;

    let mut measurements: Vec<MeasurementDto> = events
        .into_iter()
        .filter(|event| event.event_type == EventType::Measurement)
        .filter_map(|event| match event.payload.data {
            mc_domain::EventPayloadData::Measurement(data) => Some((event.id, data)),
            _ => None,
        })
        .filter(|(_, data)| {
            if let Some(variable_id) = &variable_id {
                if &data.variable_id != variable_id {
                    return false;
                }
            }
            let local_date = data.measured_at.with_timezone(&timezone).date_naive();
            if let Some(from) = from_date {
                if local_date < from {
                    return false;
                }
            }
            if let Some(to) = to_date {
                if local_date > to {
                    return false;
                }
            }
            true
        })
        .map(|(event_id, data)| MeasurementDto {
            event_id: event_id.to_string(),
            variable_id: data.variable_id.clone(),
            label_key: data.snapshot.label_key.clone(),
            label: data.snapshot.label.clone(),
            unit: data.snapshot.unit.clone(),
            input_type: data.snapshot.input_type,
            values: data.values,
            sub_fields: data
                .snapshot
                .sub_fields
                .iter()
                .map(|sub| MeasurementSubFieldDto {
                    key: sub.key.clone(),
                    label: sub.label.clone(),
                    unit: sub.unit.clone(),
                })
                .collect(),
            measured_at: data.measured_at.to_rfc3339(),
            note: data.note,
        })
        .collect();

    measurements.sort_by(|a, b| b.measured_at.cmp(&a.measured_at));
    Ok(measurements)
}
