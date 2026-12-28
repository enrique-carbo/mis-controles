use std::collections::HashMap;

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use mc_domain::{
    derive_dose_slots, AdherenceSummary, DoseSlotStatus, DoseStatus, Event, Medication,
    MedicationSchedule, Role, ScheduledDose,
};
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

use crate::error::CommandError;
use crate::state::{require_role, AppState};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledDoseDto {
    pub time: String,
    #[serde(default)]
    pub dose: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum MedicationScheduleDto {
    Daily {
        times: Vec<ScheduledDoseDto>,
    },
    Weekly {
        days: BTreeMap<String, Vec<ScheduledDoseDto>>,
    },
    EveryNDays {
        every_days: u16,
        times: Vec<ScheduledDoseDto>,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MedicationDto {
    pub id: String,
    pub profile_id: String,
    pub name: String,
    pub dosage: Option<String>,
    pub schedule: MedicationScheduleDto,
    pub schedule_summary: String,
    pub timezone: String,
    pub start_date: String,
    pub end_date: Option<String>,
    pub prescriber: Option<String>,
    pub instructions: Option<String>,
    pub tolerance_minutes: u16,
    pub color: Option<String>,
    pub is_temporary: bool,
    pub archived_at: Option<String>,
}

fn dose_dto(scheduled: &ScheduledDose) -> ScheduledDoseDto {
    ScheduledDoseDto {
        time: scheduled.time.format("%H:%M").to_string(),
        dose: scheduled.dose.clone(),
    }
}

fn schedule_to_dto(schedule: &MedicationSchedule) -> MedicationScheduleDto {
    match schedule {
        MedicationSchedule::Daily { times } => MedicationScheduleDto::Daily {
            times: times.iter().map(dose_dto).collect(),
        },
        MedicationSchedule::Weekly { days } => MedicationScheduleDto::Weekly {
            days: days
                .iter()
                .map(|(weekday, times)| {
                    (
                        weekday.to_string(),
                        times.iter().map(dose_dto).collect(),
                    )
                })
                .collect(),
        },
        MedicationSchedule::EveryNDays { every_days, times } => {
            MedicationScheduleDto::EveryNDays {
                every_days: *every_days,
                times: times.iter().map(dose_dto).collect(),
            }
        }
    }
}

fn parse_dose_dto(dto: &ScheduledDoseDto) -> Result<ScheduledDose, CommandError> {
    Ok(ScheduledDose {
        time: parse_time(&dto.time)?,
        dose: dto
            .dose
            .clone()
            .filter(|dose| !dose.trim().is_empty())
            .map(|dose| dose.trim().to_string()),
    })
}

fn schedule_from_dto(dto: &MedicationScheduleDto) -> Result<MedicationSchedule, CommandError> {
    match dto {
        MedicationScheduleDto::Daily { times } => Ok(MedicationSchedule::Daily {
            times: times
                .iter()
                .map(parse_dose_dto)
                .collect::<Result<Vec<_>, _>>()?,
        }),
        MedicationScheduleDto::Weekly { days } => Ok(MedicationSchedule::Weekly {
            days: days
                .iter()
                .map(|(weekday, times)| {
                    let weekday: u8 = weekday.parse().map_err(|_| {
                        CommandError::new(
                            "invalid_schedule",
                            format!("día de la semana inválido: {weekday}"),
                        )
                    })?;
                    Ok((
                        weekday,
                        times
                            .iter()
                            .map(parse_dose_dto)
                            .collect::<Result<Vec<_>, CommandError>>()?,
                    ))
                })
                .collect::<Result<BTreeMap<_, _>, CommandError>>()?,
        }),
        MedicationScheduleDto::EveryNDays { every_days, times } => {
            Ok(MedicationSchedule::EveryNDays {
                every_days: *every_days,
                times: times
                    .iter()
                    .map(parse_dose_dto)
                    .collect::<Result<Vec<_>, _>>()?,
            })
        }
    }
}

impl From<&Medication> for MedicationDto {
    fn from(medication: &Medication) -> Self {
        Self {
            id: medication.id.to_string(),
            profile_id: medication.profile_id.to_string(),
            name: medication.name.clone(),
            dosage: medication.dosage.clone(),
            schedule: schedule_to_dto(&medication.schedule),
            schedule_summary: medication.schedule_summary(),
            timezone: medication.timezone.name().to_string(),
            start_date: medication.start_date.format("%Y-%m-%d").to_string(),
            end_date: medication
                .end_date
                .map(|date| date.format("%Y-%m-%d").to_string()),
            prescriber: medication.prescriber.clone(),
            instructions: medication.instructions.clone(),
            tolerance_minutes: medication.tolerance_minutes,
            color: medication.color.clone(),
            is_temporary: medication.is_temporary,
            archived_at: medication
                .archived_at
                .map(|archived_at| archived_at.to_rfc3339()),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MedicationInput {
    pub id: Option<String>,
    pub name: String,
    pub dosage: Option<String>,
    pub schedule: MedicationScheduleDto,
    pub start_date: String,
    pub end_date: Option<String>,
    pub prescriber: Option<String>,
    pub instructions: Option<String>,
    pub tolerance_minutes: Option<u16>,
    pub color: Option<String>,
    pub is_temporary: Option<bool>,
}

fn parse_uuid(value: &str, field: &str) -> Result<Uuid, CommandError> {
    Uuid::parse_str(value)
        .map_err(|_| CommandError::new("invalid_id", format!("{field} inválido")))
}

fn parse_time(value: &str) -> Result<NaiveTime, CommandError> {
    NaiveTime::parse_from_str(value, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(value, "%H:%M:%S"))
        .map_err(|_| CommandError::new("invalid_time", format!("hora inválida: {value}")))
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate, CommandError> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| CommandError::new("invalid_date", format!("{field} inválida")))
}

fn parse_datetime(value: &str) -> Result<DateTime<Utc>, CommandError> {
    DateTime::parse_from_rfc3339(value)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|_| CommandError::new("invalid_datetime", format!("fecha/hora inválida: {value}")))
}

#[tauri::command]
pub async fn list_medications(
    state: State<'_, AppState>,
) -> Result<Vec<MedicationDto>, CommandError> {
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    let meds = session.db.list_medications(session.profile.id).await?;
    Ok(meds.iter().map(MedicationDto::from).collect())
}

#[tauri::command]
pub async fn save_medication(
    state: State<'_, AppState>,
    input: MedicationInput,
) -> Result<MedicationDto, CommandError> {
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin])?;

    let is_edit = input.id.is_some();
    let id = match input.id.as_deref() {
        Some(value) => parse_uuid(value, "id")?,
        None => Uuid::now_v7(),
    };
    let existing = if is_edit {
        session.db.get_medication(id).await?
    } else {
        None
    };
    if existing.as_ref().is_some_and(|medication| medication.is_archived()) {
        return Err(CommandError::new(
            "archived",
            "el medicamento está archivado; reactivalo antes de editarlo",
        ));
    }
    let archived_at = existing.and_then(|medication| medication.archived_at);
    let schedule = schedule_from_dto(&input.schedule)?;

    let medication = Medication {
        id,
        profile_id: session.profile.id,
        name: input.name.trim().to_string(),
        dosage: input.dosage.filter(|value| !value.trim().is_empty()),
        schedule,
        timezone: session.profile.timezone,
        start_date: parse_date(&input.start_date, "fecha de inicio")?,
        end_date: input
            .end_date
            .filter(|value| !value.trim().is_empty())
            .map(|value| parse_date(&value, "fecha de fin"))
            .transpose()?,
        prescriber: input.prescriber.filter(|value| !value.trim().is_empty()),
        instructions: input.instructions.filter(|value| !value.trim().is_empty()),
        tolerance_minutes: input.tolerance_minutes.unwrap_or(60),
        color: input.color.filter(|value| !value.trim().is_empty()),
        is_temporary: input.is_temporary.unwrap_or(false),
        archived_at,
        revisions: Vec::new(),
    };
    medication.validate()?;
    // En una edición, la nueva versión de la pauta rige desde hoy (fecha local
    // del perfil). Las fechas anteriores conservan su revisión histórica.
    let effective_from = if input.id.is_some() {
        Utc::now()
            .with_timezone(&session.profile.timezone)
            .date_naive()
    } else {
        medication.start_date
    };
    session
        .db
        .save_medication_version(&medication, effective_from)
        .await?;
    Ok(MedicationDto::from(&medication))
}

#[tauri::command]
pub async fn archive_medication(
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, CommandError> {
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin])?;
    let id = parse_uuid(&id, "id")?;
    let medication = session
        .db
        .get_medication(id)
        .await?
        .ok_or_else(|| CommandError::new("not_found", "medicamento no encontrado"))?;
    if medication.profile_id != session.profile.id {
        return Err(CommandError::new("forbidden", "el medicamento es de otro perfil"));
    }
    Ok(session.db.archive_medication(id, Utc::now()).await?)
}

#[tauri::command]
pub async fn reactivate_medication(
    state: State<'_, AppState>,
    id: String,
) -> Result<MedicationDto, CommandError> {
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin])?;
    let id = parse_uuid(&id, "id")?;
    let mut medication = session
        .db
        .get_medication(id)
        .await?
        .ok_or_else(|| CommandError::new("not_found", "medicamento no encontrado"))?;
    if medication.profile_id != session.profile.id {
        return Err(CommandError::new("forbidden", "el medicamento es de otro perfil"));
    }
    if medication.is_temporary {
        return Err(CommandError::new(
            "temporary_treatment",
            "un tratamiento temporal finalizado no se reactiva; agregá un medicamento nuevo",
        ));
    }
    let today = Utc::now()
        .with_timezone(&session.profile.timezone)
        .date_naive();
    medication.archived_at = None;
    medication.end_date = None;
    medication.validate()?;
    session
        .db
        .save_medication_version(&medication, today)
        .await?;
    Ok(MedicationDto::from(&medication))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DoseSlotDto {
    pub medication_id: String,
    pub medication_name: String,
    pub scheduled_at: String,
    pub status: DoseSlotStatus,
    pub overdue: bool,
    pub expected_dose: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdherenceDto {
    pub expected: usize,
    pub taken: usize,
    pub late: usize,
    pub omitted: usize,
    pub pending: usize,
    pub unrecorded: usize,
    pub adherence_percent: u8,
}

impl From<AdherenceSummary> for AdherenceDto {
    fn from(summary: AdherenceSummary) -> Self {
        Self {
            expected: summary.expected,
            taken: summary.taken,
            late: summary.late,
            omitted: summary.omitted,
            pending: summary.pending,
            unrecorded: summary.unrecorded,
            adherence_percent: summary.adherence_percent(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyDosesDto {
    pub date: String,
    pub slots: Vec<DoseSlotDto>,
    pub summary: AdherenceDto,
}

async fn build_slots(
    session: &crate::state::Session,
    from: NaiveDate,
    to: NaiveDate,
    include_archived: bool,
) -> Result<(Vec<DoseSlotDto>, AdherenceSummary), CommandError> {
    let mut meds = session.db.list_medications(session.profile.id).await?;
    if !include_archived {
        meds.retain(|medication| !medication.is_archived());
    }
    let events = session.db.list_events(session.profile.id).await?;
    let slots = derive_dose_slots(&meds, &events, from, to, Utc::now());
    let names: HashMap<Uuid, String> = meds
        .iter()
        .map(|medication| (medication.id, medication.name.clone()))
        .collect();
    let slot_dtos = slots
        .iter()
        .map(|slot| DoseSlotDto {
            medication_id: slot.medication_id.to_string(),
            medication_name: names
                .get(&slot.medication_id)
                .cloned()
                .unwrap_or_else(|| "Medicamento".to_string()),
            scheduled_at: slot.scheduled_at.to_rfc3339(),
            status: slot.status,
            overdue: slot.overdue,
            expected_dose: slot.expected_dose.clone(),
        })
        .collect();
    let summary = AdherenceSummary::from_slots(&slots);
    Ok((slot_dtos, summary))
}

#[tauri::command]
pub async fn get_daily_doses(
    state: State<'_, AppState>,
    date: String,
) -> Result<DailyDosesDto, CommandError> {
    let day = parse_date(&date, "fecha")?;
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    let (slots, summary) = build_slots(session, day, day, false).await?;
    Ok(DailyDosesDto {
        date,
        slots,
        summary: summary.into(),
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DoseRangeDto {
    pub slots: Vec<DoseSlotDto>,
    pub summary: AdherenceDto,
}

#[tauri::command]
pub async fn get_dose_range(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> Result<DoseRangeDto, CommandError> {
    let from_date = parse_date(&from, "fecha desde")?;
    let to_date = parse_date(&to, "fecha hasta")?;
    if to_date < from_date {
        return Err(CommandError::new(
            "invalid_range",
            "la fecha hasta no puede ser anterior a la fecha desde",
        ));
    }
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    let (slots, summary) = build_slots(session, from_date, to_date, true).await?;
    Ok(DoseRangeDto {
        slots,
        summary: summary.into(),
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DoseActionResult {
    pub event_id: String,
    pub status: DoseStatus,
}

#[tauri::command]
pub async fn record_dose_taken(
    state: State<'_, AppState>,
    medication_id: String,
    scheduled_at: String,
) -> Result<DoseActionResult, CommandError> {
    let medication_id = parse_uuid(&medication_id, "medicationId")?;
    let scheduled_at = parse_datetime(&scheduled_at)?;
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin, Role::Editor])?;
    let medication = session
        .db
        .get_medication(medication_id)
        .await?
        .ok_or_else(|| CommandError::new("not_found", "medicamento no encontrado"))?;
    if medication.profile_id != session.profile.id {
        return Err(CommandError::new("forbidden", "el medicamento es de otro perfil"));
    }
    if medication.is_archived() {
        return Err(CommandError::new("archived", "el medicamento está archivado"));
    }
    let now = Utc::now();
    let event = Event::medication_taken(
        &medication,
        scheduled_at,
        now,
        session.member.id,
        now,
    )?;
    session.db.insert_event(&event).await?;
    Ok(DoseActionResult {
        event_id: event.id.to_string(),
        status: event.status.unwrap_or(DoseStatus::Taken),
    })
}

#[tauri::command]
pub async fn record_dose_omitted(
    state: State<'_, AppState>,
    medication_id: String,
    scheduled_at: String,
    reason: Option<String>,
) -> Result<DoseActionResult, CommandError> {
    let medication_id = parse_uuid(&medication_id, "medicationId")?;
    let scheduled_at = parse_datetime(&scheduled_at)?;
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin, Role::Editor])?;
    let medication = session
        .db
        .get_medication(medication_id)
        .await?
        .ok_or_else(|| CommandError::new("not_found", "medicamento no encontrado"))?;
    if medication.profile_id != session.profile.id {
        return Err(CommandError::new("forbidden", "el medicamento es de otro perfil"));
    }
    if medication.is_archived() {
        return Err(CommandError::new("archived", "el medicamento está archivado"));
    }
    let now = Utc::now();
    let event = Event::medication_omitted(
        &medication,
        scheduled_at,
        session.member.id,
        now,
        reason.filter(|value| !value.trim().is_empty()),
    )?;
    session.db.insert_event(&event).await?;
    Ok(DoseActionResult {
        event_id: event.id.to_string(),
        status: DoseStatus::Omitted,
    })
}
