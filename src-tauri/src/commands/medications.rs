use std::collections::HashMap;

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use mc_db::Database;
use mc_domain::{
    derive_dose_slots, AdherenceSummary, DoseSlotStatus, DoseStatus, Event, Medication,
    MedicationSchedule, Profile, Role, ScheduledDose,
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
    Single {
        time: String,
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
    pub finished_at: Option<String>,
    pub has_doses: bool,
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
        MedicationSchedule::Single { time } => MedicationScheduleDto::Single {
            time: time.format("%H:%M").to_string(),
        },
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
        MedicationScheduleDto::Single { time } => Ok(MedicationSchedule::Single {
            time: parse_time(time)?,
        }),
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
            finished_at: medication
                .finished_at
                .map(|finished_at| finished_at.to_rfc3339()),
            has_doses: false,
        }
    }
}

fn medication_dto(medication: &Medication, has_doses: bool) -> MedicationDto {
    let mut dto = MedicationDto::from(medication);
    dto.has_doses = has_doses;
    dto
}

async fn medication_has_doses(
    db: &Database,
    profile_id: Uuid,
    id: Uuid,
) -> Result<bool, CommandError> {
    Ok(db.medication_ids_with_doses(profile_id).await?.contains(&id))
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
    let with_doses = session
        .db
        .medication_ids_with_doses(session.profile.id)
        .await?;
    Ok(meds
        .iter()
        .map(|medication| medication_dto(medication, with_doses.contains(&medication.id)))
        .collect())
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
    if existing.as_ref().is_some_and(|medication| medication.is_finished()) {
        return Err(CommandError::new(
            "finished",
            "el medicamento está finalizado; reactivalo antes de editarlo",
        ));
    }
    let finished_at = existing.and_then(|medication| medication.finished_at);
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
        finished_at,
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
    let has_doses = if is_edit {
        medication_has_doses(&session.db, session.profile.id, id).await?
    } else {
        false
    };
    Ok(medication_dto(&medication, has_doses))
}

async fn load_profile_medication(
    db: &Database,
    profile_id: Uuid,
    id: Uuid,
) -> Result<Medication, CommandError> {
    let medication = db
        .get_medication(id)
        .await?
        .ok_or_else(|| CommandError::new("not_found", "medicamento no encontrado"))?;
    if medication.profile_id != profile_id {
        return Err(CommandError::new("forbidden", "el medicamento es de otro perfil"));
    }
    Ok(medication)
}

/// Cierra un tratamiento en el momento: lo pasa a Finalizados y lo saca de Hoy.
async fn finish_medication_op(
    db: &Database,
    profile: &Profile,
    id: Uuid,
    now: DateTime<Utc>,
) -> Result<Medication, CommandError> {
    let mut medication = load_profile_medication(db, profile.id, id).await?;
    if medication.is_finished() {
        return Err(CommandError::new(
            "already_finished",
            "el medicamento ya está finalizado",
        ));
    }
    let today = now.with_timezone(&profile.timezone).date_naive();
    let end = today.max(medication.start_date);
    if medication.end_date.is_none_or(|current| current > end) {
        medication.end_date = Some(end);
    }
    medication.finished_at = Some(now);
    medication.validate()?;
    db.save_medication_version(&medication, today).await?;
    Ok(medication)
}

async fn delete_medication_op(
    db: &Database,
    profile: &Profile,
    id: Uuid,
) -> Result<bool, CommandError> {
    let _medication = load_profile_medication(db, profile.id, id).await?;
    if medication_has_doses(db, profile.id, id).await? {
        return Err(CommandError::new(
            "has_history",
            "el medicamento ya tiene tomas registradas; solo se puede finalizar",
        ));
    }
    Ok(db.delete_medication(id).await?)
}

async fn reactivate_medication_op(
    db: &Database,
    profile: &Profile,
    id: Uuid,
    today: NaiveDate,
) -> Result<Medication, CommandError> {
    let mut medication = load_profile_medication(db, profile.id, id).await?;
    if medication.is_temporary {
        return Err(CommandError::new(
            "temporary_treatment",
            "un tratamiento temporal finalizado no se reactiva; agregá un medicamento nuevo",
        ));
    }
    medication.finished_at = None;
    medication.end_date = None;
    medication.validate()?;
    db.save_medication_version(&medication, today).await?;
    Ok(medication)
}

#[tauri::command]
pub async fn finish_medication(
    state: State<'_, AppState>,
    id: String,
) -> Result<MedicationDto, CommandError> {
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin])?;
    let id = parse_uuid(&id, "id")?;
    let medication = finish_medication_op(&session.db, &session.profile, id, Utc::now()).await?;
    let has_doses = medication_has_doses(&session.db, session.profile.id, id).await?;
    Ok(medication_dto(&medication, has_doses))
}

#[tauri::command]
pub async fn delete_medication(
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, CommandError> {
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    require_role(session, &[Role::Admin])?;
    let id = parse_uuid(&id, "id")?;
    delete_medication_op(&session.db, &session.profile, id).await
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
    let today = Utc::now()
        .with_timezone(&session.profile.timezone)
        .date_naive();
    let medication = reactivate_medication_op(&session.db, &session.profile, id, today).await?;
    let has_doses = medication_has_doses(&session.db, session.profile.id, id).await?;
    Ok(medication_dto(&medication, has_doses))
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
    include_finished: bool,
) -> Result<(Vec<DoseSlotDto>, AdherenceSummary), CommandError> {
    let mut meds = session.db.list_medications(session.profile.id).await?;
    if !include_finished {
        meds.retain(|medication| !medication.is_finished());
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
    if medication.is_finished() {
        return Err(CommandError::new("finished", "el medicamento está finalizado"));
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
    if medication.is_finished() {
        return Err(CommandError::new("finished", "el medicamento está finalizado"));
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

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use chrono_tz::UTC;
    use mc_domain::{Member, Profile};
    use uuid::Uuid;

    async fn test_db() -> (tempfile::TempDir, Database) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("medications.db");
        let db = Database::open(&path, &[7u8; 32]).await.unwrap();
        (dir, db)
    }

    async fn seed_profile(db: &Database) -> (Profile, Member) {
        let created_at = Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap();
        let profile = Profile {
            id: Uuid::now_v7(),
            display_name: "Paciente".into(),
            timezone: UTC,
            sex: None,
            birth_date: None,
            created_at,
        };
        let member = Member {
            id: Uuid::now_v7(),
            display_name: "Admin".into(),
            role: Role::Admin,
            revoked_at: None,
            created_at,
        };
        db.insert_profile(&profile).await.unwrap();
        db.insert_member(&member).await.unwrap();
        (profile, member)
    }

    fn sample_medication(profile_id: Uuid) -> Medication {
        Medication {
            id: Uuid::now_v7(),
            profile_id,
            name: "Enalapril".into(),
            dosage: Some("10 mg".into()),
            schedule: MedicationSchedule::Daily {
                times: vec![ScheduledDose {
                    time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                    dose: None,
                }],
            },
            timezone: UTC,
            start_date: NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
            end_date: None,
            prescriber: None,
            instructions: None,
            tolerance_minutes: 60,
            color: None,
            is_temporary: false,
            finished_at: None,
            revisions: Vec::new(),
        }
    }

    async fn slot_count(
        db: &Database,
        id: Uuid,
        from: NaiveDate,
        to: NaiveDate,
    ) -> usize {
        let med = db.get_medication(id).await.unwrap().unwrap();
        derive_dose_slots(&[med], &[], from, to, Utc::now()).len()
    }

    #[tokio::test]
    async fn finish_then_reactivate_preserves_gap_without_doses() {
        let (_dir, db) = test_db().await;
        let (profile, _) = seed_profile(&db).await;
        let med = sample_medication(profile.id);
        db.save_medication(&med).await.unwrap();

        let finish_at = Utc.with_ymd_and_hms(2026, 3, 10, 12, 0, 0).unwrap();
        let finished = finish_medication_op(&db, &profile, med.id, finish_at)
            .await
            .unwrap();
        assert!(finished.finished_at.is_some());
        assert_eq!(
            finished.end_date,
            Some(NaiveDate::from_ymd_opt(2026, 3, 10).unwrap())
        );

        // Días 9 y 10 activos; del 11 al 16, sin dosis.
        assert_eq!(
            slot_count(
                &db,
                med.id,
                NaiveDate::from_ymd_opt(2026, 3, 9).unwrap(),
                NaiveDate::from_ymd_opt(2026, 3, 16).unwrap()
            )
            .await,
            2
        );

        let reactivate_at = NaiveDate::from_ymd_opt(2026, 3, 15).unwrap();
        let reactivated = reactivate_medication_op(&db, &profile, med.id, reactivate_at)
            .await
            .unwrap();
        assert!(reactivated.finished_at.is_none());
        assert!(reactivated.end_date.is_none());

        // 9, 10, 15 y 16 activos; el hueco 11–14 no genera dosis fantasma.
        assert_eq!(
            slot_count(
                &db,
                med.id,
                NaiveDate::from_ymd_opt(2026, 3, 9).unwrap(),
                NaiveDate::from_ymd_opt(2026, 3, 16).unwrap()
            )
            .await,
            4
        );
    }

    #[tokio::test]
    async fn temporary_treatment_cannot_be_reactivated() {
        let (_dir, db) = test_db().await;
        let (profile, _) = seed_profile(&db).await;
        let mut med = sample_medication(profile.id);
        med.is_temporary = true;
        med.end_date = Some(NaiveDate::from_ymd_opt(2026, 3, 3).unwrap());
        db.save_medication(&med).await.unwrap();

        let error = reactivate_medication_op(
            &db,
            &profile,
            med.id,
            NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
        )
        .await
        .unwrap_err();
        assert_eq!(error.code, "temporary_treatment");
    }

    #[tokio::test]
    async fn delete_is_allowed_only_without_dose_events() {
        let (_dir, db) = test_db().await;
        let (profile, member) = seed_profile(&db).await;

        let unused = sample_medication(profile.id);
        db.save_medication(&unused).await.unwrap();
        assert!(delete_medication_op(&db, &profile, unused.id)
            .await
            .unwrap());
        assert!(db.get_medication(unused.id).await.unwrap().is_none());

        let used = sample_medication(profile.id);
        db.save_medication(&used).await.unwrap();
        let scheduled_at = Utc.with_ymd_and_hms(2026, 3, 10, 9, 0, 0).unwrap();
        let event = Event::medication_taken(
            &used,
            scheduled_at,
            scheduled_at,
            member.id,
            scheduled_at,
        )
        .unwrap();
        db.insert_event(&event).await.unwrap();

        let error = delete_medication_op(&db, &profile, used.id)
            .await
            .unwrap_err();
        assert_eq!(error.code, "has_history");
        assert!(db.get_medication(used.id).await.unwrap().is_some());
    }
}
