use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, Duration, LocalResult, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::DomainError;

pub const DEFAULT_TOLERANCE_MINUTES: u16 = 60;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledDose {
    pub time: NaiveTime,
    /// Dosis específica para esta toma; si es `None` se usa `Medication.dosage`.
    #[serde(default)]
    pub dose: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MedicationSchedule {
    /// Todos los días, a las horas indicadas.
    Daily { times: Vec<ScheduledDose> },
    /// Días específicos de la semana (0 = lunes .. 6 = domingo).
    Weekly {
        #[serde(with = "weekday_map")]
        days: BTreeMap<u8, Vec<ScheduledDose>>,
    },
    /// Cada N días desde `Medication.start_date`.
    EveryNDays { every_days: u16, times: Vec<ScheduledDose> },
    /// Dosis única: una sola toma el día de inicio (tratamiento temporal de un día).
    Single { time: NaiveTime },
}

/// Serializa el mapa de días como claves string (JSON no admite claves numéricas).
mod weekday_map {
    use super::*;
    use serde::de::Error as _;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S>(
        map: &BTreeMap<u8, Vec<ScheduledDose>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let string_map: BTreeMap<String, &Vec<ScheduledDose>> = map
            .iter()
            .map(|(weekday, doses)| (weekday.to_string(), doses))
            .collect();
        string_map.serialize(serializer)
    }

    pub fn deserialize<'de, D>(
        deserializer: D,
    ) -> Result<BTreeMap<u8, Vec<ScheduledDose>>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw: BTreeMap<String, Vec<ScheduledDose>> = BTreeMap::deserialize(deserializer)?;
        let mut days = BTreeMap::new();
        for (weekday, doses) in raw {
            let weekday: u8 = weekday
                .parse()
                .map_err(|_| D::Error::custom(format!("día de semana inválido: {weekday}")))?;
            days.insert(weekday, doses);
        }
        Ok(days)
    }
}

impl MedicationSchedule {
    pub fn daily(times: Vec<NaiveTime>) -> Self {
        Self::Daily {
            times: times
                .into_iter()
                .map(|time| ScheduledDose { time, dose: None })
                .collect(),
        }
    }
}

/// Una toma esperada concreta derivada de la pauta para una fecha local.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoseOccurrence {
    pub scheduled_at: DateTime<Utc>,
    /// Dosis esperada (override de la pauta o dosis base del medicamento).
    pub dose: Option<String>,
}

/// Versión de la pauta de un medicamento vigente desde `effective_from`
/// (fecha local, inclusive). Permite editar la medicación sin reescribir el
/// historial de tomas esperadas de fechas anteriores.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MedicationRevision {
    pub effective_from: NaiveDate,
    pub dosage: Option<String>,
    pub schedule: MedicationSchedule,
    pub tolerance_minutes: u16,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Medication {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub name: String,
    /// Dosis base del medicamento (se usa cuando la toma no define un override).
    pub dosage: Option<String>,
    pub schedule: MedicationSchedule,
    /// Zona horaria IANA del perfil a la que se interpretan los horarios.
    pub timezone: Tz,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub prescriber: Option<String>,
    pub instructions: Option<String>,
    /// Minutos de gracia antes de considerar una toma como `late`.
    pub tolerance_minutes: u16,
    /// Etiqueta de color para la UI (opcional).
    pub color: Option<String>,
    /// `true` si es un tratamiento temporal con fecha de fin (ciclo único).
    #[serde(default)]
    pub is_temporary: bool,
    /// Momento de finalización manual. `None` = no finalizado manualmente.
    #[serde(default)]
    pub finished_at: Option<DateTime<Utc>>,
    /// Historial de versiones de la pauta (ordenado por `effective_from`).
    /// Vacío = medicamento legado sin versiones: se usan los campos actuales.
    #[serde(default)]
    pub revisions: Vec<MedicationRevision>,
}

struct EffectiveMedication<'a> {
    schedule: &'a MedicationSchedule,
    dosage: Option<&'a str>,
    start_date: NaiveDate,
    end_date: Option<NaiveDate>,
    tolerance_minutes: u16,
}

impl MedicationRevision {
    /// Crea una revisión con los datos de pauta actuales del medicamento.
    pub fn snapshot_of(medication: &Medication, effective_from: NaiveDate) -> Self {
        Self {
            effective_from,
            dosage: medication.dosage.clone(),
            schedule: medication.schedule.clone(),
            tolerance_minutes: medication.tolerance_minutes,
            start_date: medication.start_date,
            end_date: medication.end_date,
        }
    }
}

impl Medication {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.id.is_nil() {
            return Err(DomainError::InvalidMedication(
                "el id no puede estar vacío".into(),
            ));
        }
        if self.profile_id.is_nil() {
            return Err(DomainError::InvalidMedication(
                "el perfil no puede estar vacío".into(),
            ));
        }
        if self.name.trim().is_empty() {
            return Err(DomainError::InvalidMedication(
                "el nombre no puede estar vacío".into(),
            ));
        }
        self.validate_schedule()?;
        if self.end_date.is_some_and(|end| end < self.start_date) {
            return Err(DomainError::InvalidMedication(
                "la fecha de fin no puede ser anterior al inicio".into(),
            ));
        }
        if self.is_temporary && self.end_date.is_none() {
            return Err(DomainError::InvalidMedication(
                "un tratamiento temporal debe tener fecha de fin".into(),
            ));
        }
        if matches!(self.schedule, MedicationSchedule::Single { .. })
            && (!self.is_temporary || self.end_date != Some(self.start_date))
        {
            return Err(DomainError::InvalidMedication(
                "la dosis única debe ser un tratamiento temporal de un solo día (inicio igual a fin)"
                    .into(),
            ));
        }
        Ok(())
    }

    fn validate_schedule(&self) -> Result<(), DomainError> {
        match &self.schedule {
            MedicationSchedule::Daily { times } => {
                if times.is_empty() {
                    return Err(DomainError::InvalidMedication(
                        "la pauta debe tener al menos un horario".into(),
                    ));
                }
            }
            MedicationSchedule::Weekly { days } => {
                if days.is_empty() {
                    return Err(DomainError::InvalidMedication(
                        "la pauta semanal debe tener al menos un día".into(),
                    ));
                }
                for (weekday, times) in days {
                    if *weekday > 6 {
                        return Err(DomainError::InvalidMedication(
                            "día de la semana inválido (0 = lunes .. 6 = domingo)".into(),
                        ));
                    }
                    if times.is_empty() {
                        return Err(DomainError::InvalidMedication(
                            "cada día seleccionado debe tener al menos un horario".into(),
                        ));
                    }
                }
            }
            MedicationSchedule::EveryNDays { every_days, times } => {
                if *every_days == 0 {
                    return Err(DomainError::InvalidMedication(
                        "la frecuencia cada N días debe ser mayor a cero".into(),
                    ));
                }
                if times.is_empty() {
                    return Err(DomainError::InvalidMedication(
                        "la pauta debe tener al menos un horario".into(),
                    ));
                }
            }
            MedicationSchedule::Single { .. } => {}
        }
        Ok(())
    }

    pub fn grace_period(&self) -> Duration {
        Duration::minutes(i64::from(self.tolerance_minutes))
    }

    fn effective_for_date(&self, date: NaiveDate) -> Option<EffectiveMedication<'_>> {
        if self.revisions.is_empty() {
            return Some(EffectiveMedication {
                schedule: &self.schedule,
                dosage: self.dosage.as_deref(),
                start_date: self.start_date,
                end_date: self.end_date,
                tolerance_minutes: self.tolerance_minutes,
            });
        }
        self.revisions
            .iter()
            .filter(|revision| revision.effective_from <= date)
            .max_by_key(|revision| revision.effective_from)
            .map(|revision| EffectiveMedication {
                schedule: &revision.schedule,
                dosage: revision.dosage.as_deref(),
                start_date: revision.start_date,
                end_date: revision.end_date,
                tolerance_minutes: revision.tolerance_minutes,
            })
    }

    pub fn is_active_on(&self, date: NaiveDate) -> bool {
        let Some(effective) = self.effective_for_date(date) else {
            return false;
        };
        date >= effective.start_date
            && effective.end_date.is_none_or(|end| date <= end)
    }

    pub fn is_finished(&self) -> bool {
        self.finished_at.is_some()
    }

    fn raw_doses_for_local_date(&self, date: NaiveDate) -> Vec<ScheduledDose> {
        let Some(effective) = self.effective_for_date(date) else {
            return Vec::new();
        };
        match effective.schedule {
            MedicationSchedule::Daily { times } => times.clone(),
            MedicationSchedule::Weekly { days } => {
                let weekday = date.weekday().num_days_from_monday() as u8;
                days.get(&weekday).cloned().unwrap_or_default()
            }
            MedicationSchedule::EveryNDays { every_days, times } => {
                let days_since_start = (date - effective.start_date).num_days();
                if days_since_start >= 0
                    && days_since_start % i64::from(*every_days) == 0
                {
                    times.clone()
                } else {
                    Vec::new()
                }
            }
            MedicationSchedule::Single { time } => {
                if date == effective.start_date {
                    vec![ScheduledDose {
                        time: *time,
                        dose: None,
                    }]
                } else {
                    Vec::new()
                }
            }
        }
    }

    /// Tomas pautadas para una fecha local del perfil, con la dosis resuelta.
    ///
    /// Usa la revisión de pauta vigente para esa fecha. En cambios de horario
    /// (DST), una hora inexistente se omite y una hora ambigua se resuelve
    /// tomando la primera ocurrencia.
    pub fn scheduled_doses_for_local_date(&self, date: NaiveDate) -> Vec<DoseOccurrence> {
        if !self.is_active_on(date) {
            return Vec::new();
        }
        // Un medicamento archivado conserva su historia hasta el día del
        // archivado (inclusive) y deja de generar dosis para fechas posteriores.
        if let Some(finished_at) = self.finished_at {
            let finished_on = finished_at.with_timezone(&self.timezone).date_naive();
            if date > finished_on {
                return Vec::new();
            }
        }
        let Some(effective) = self.effective_for_date(date) else {
            return Vec::new();
        };
        let base_dosage = effective.dosage.map(str::to_string);
        let mut occurrences: Vec<DoseOccurrence> = self
            .raw_doses_for_local_date(date)
            .into_iter()
            .filter_map(|scheduled| {
                let scheduled_at =
                    resolve_local_datetime(self.timezone, date, scheduled.time)?;
                let dose = scheduled
                    .dose
                    .filter(|dose| !dose.trim().is_empty())
                    .or_else(|| base_dosage.clone());
                Some(DoseOccurrence {
                    scheduled_at,
                    dose,
                })
            })
            .collect();
        occurrences.sort_by_key(|occurrence| occurrence.scheduled_at);
        occurrences
    }

    /// Instantes UTC de las dosis pautadas para una fecha local (sin dosis).
    pub fn dose_instants_for_local_date(&self, date: NaiveDate) -> Vec<DateTime<Utc>> {
        self.scheduled_doses_for_local_date(date)
            .into_iter()
            .map(|occurrence| occurrence.scheduled_at)
            .collect()
    }

    pub fn dose_for_instant(&self, scheduled_at: DateTime<Utc>) -> Option<Option<String>> {
        let local_date = scheduled_at.with_timezone(&self.timezone).date_naive();
        self.scheduled_doses_for_local_date(local_date)
            .into_iter()
            .find(|occurrence| occurrence.scheduled_at == scheduled_at)
            .map(|occurrence| occurrence.dose)
    }

    /// Valida que `scheduled_at` corresponda a una dosis de esta pauta y calcula
    /// si la toma registrada en `administered_at` llega tarde.
    pub fn classify_dose(
        &self,
        scheduled_at: DateTime<Utc>,
        administered_at: DateTime<Utc>,
    ) -> Result<crate::event::DoseStatus, DomainError> {
        if !self.matches_scheduled_instant(scheduled_at) {
            return Err(DomainError::DoseNotScheduled);
        }
        let local_date = scheduled_at.with_timezone(&self.timezone).date_naive();
        let tolerance_minutes = self
            .effective_for_date(local_date)
            .map(|effective| effective.tolerance_minutes)
            .unwrap_or(self.tolerance_minutes);
        let grace = Duration::minutes(i64::from(tolerance_minutes));
        if administered_at > scheduled_at + grace {
            Ok(crate::event::DoseStatus::Late)
        } else {
            Ok(crate::event::DoseStatus::Taken)
        }
    }

    pub fn matches_scheduled_instant(&self, scheduled_at: DateTime<Utc>) -> bool {
        self.dose_for_instant(scheduled_at).is_some()
    }

    pub fn schedule_summary(&self) -> String {
        fn format_times(times: &[ScheduledDose], base_dosage: Option<&str>) -> String {
            times
                .iter()
                .map(|scheduled| {
                    let time = scheduled.time.format("%H:%M").to_string();
                    let dose = scheduled
                        .dose
                        .as_deref()
                        .filter(|dose| !dose.trim().is_empty())
                        .or(base_dosage);
                    match dose {
                        Some(dose) => format!("{time} ({dose})"),
                        None => time,
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        }

        let base = self.dosage.as_deref();
        match &self.schedule {
            MedicationSchedule::Daily { times } => format_times(times, base),
            MedicationSchedule::EveryNDays { every_days, times } => format!(
                "Cada {} días · {}",
                every_days,
                format_times(times, base)
            ),
            MedicationSchedule::Weekly { days } => {
                const NAMES: [&str; 7] = ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"];
                let mut parts = Vec::new();
                for (weekday, times) in days {
                    if let Some(name) = NAMES.get(*weekday as usize) {
                        parts.push(format!("{}: {}", name, format_times(times, base)));
                    }
                }
                format!("Semanal · {}", parts.join(" · "))
            }
            MedicationSchedule::Single { time } => format!(
                "Dosis única · {}",
                format_times(
                    &[ScheduledDose {
                        time: *time,
                        dose: None,
                    }],
                    base
                )
            ),
        }
    }
}

fn resolve_local_datetime(
    timezone: Tz,
    date: NaiveDate,
    time: NaiveTime,
) -> Option<DateTime<Utc>> {
    match timezone.from_local_datetime(&date.and_time(time)) {
        LocalResult::Single(dt) => Some(dt.with_timezone(&Utc)),
        LocalResult::Ambiguous(first, second) => Some(first.min(second).with_timezone(&Utc)),
        LocalResult::None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn scheduled(time: (u32, u32), dose: Option<&str>) -> ScheduledDose {
        ScheduledDose {
            time: NaiveTime::from_hms_opt(time.0, time.1, 0).unwrap(),
            dose: dose.map(str::to_string),
        }
    }

    fn sample_medication(timezone: Tz) -> Medication {
        Medication {
            id: Uuid::now_v7(),
            profile_id: Uuid::now_v7(),
            name: "Omeprazol".into(),
            dosage: Some("20 mg".into()),
            schedule: MedicationSchedule::Daily {
                times: vec![scheduled((9, 0), None), scheduled((21, 0), None)],
            },
            timezone,
            start_date: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            end_date: None,
            prescriber: None,
            instructions: Some("en ayunas".into()),
            tolerance_minutes: DEFAULT_TOLERANCE_MINUTES,
            color: Some("#3b82f6".into()),
            is_temporary: false,
            finished_at: None,
            revisions: Vec::new(),
        }
    }

    #[test]
    fn validates_required_fields() {
        let mut med = sample_medication(chrono_tz::America::Argentina::Buenos_Aires);
        med.schedule = MedicationSchedule::Daily { times: vec![] };
        assert!(matches!(
            med.validate(),
            Err(DomainError::InvalidMedication(_))
        ));

        let mut med = sample_medication(chrono_tz::America::Argentina::Buenos_Aires);
        med.end_date = Some(NaiveDate::from_ymd_opt(2025, 12, 31).unwrap());
        assert!(matches!(
            med.validate(),
            Err(DomainError::InvalidMedication(_))
        ));
    }

    #[test]
    fn derives_daily_instants_in_profile_timezone() {
        let tz = chrono_tz::America::Argentina::Buenos_Aires;
        let med = sample_medication(tz);
        let instants =
            med.dose_instants_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 10).unwrap());
        assert_eq!(instants.len(), 2);
        assert_eq!(
            instants[0],
            Utc.with_ymd_and_hms(2026, 3, 10, 12, 0, 0).unwrap()
        );
        assert_eq!(
            instants[1],
            Utc.with_ymd_and_hms(2026, 3, 11, 0, 0, 0).unwrap()
        );
    }

    #[test]
    fn respects_start_and_end_dates() {
        let tz = chrono_tz::America::Argentina::Buenos_Aires;
        let mut med = sample_medication(tz);
        med.end_date = Some(NaiveDate::from_ymd_opt(2026, 1, 10).unwrap());
        assert!(med
            .dose_instants_for_local_date(NaiveDate::from_ymd_opt(2025, 12, 31).unwrap())
            .is_empty());
        assert!(!med
            .dose_instants_for_local_date(NaiveDate::from_ymd_opt(2026, 1, 10).unwrap())
            .is_empty());
        assert!(med
            .dose_instants_for_local_date(NaiveDate::from_ymd_opt(2026, 1, 11).unwrap())
            .is_empty());
    }

    #[test]
    fn skips_nonexistent_local_time_on_dst_gap() {
        let tz = chrono_tz::America::New_York;
        let mut med = sample_medication(tz);
        med.schedule = MedicationSchedule::Daily {
            times: vec![scheduled((2, 30), None)],
        };
        // 2026-03-08: 02:30 no existe en America/New_York (salto 02:00 -> 03:00).
        let instants =
            med.dose_instants_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 8).unwrap());
        assert!(instants.is_empty());
        let instants =
            med.dose_instants_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 9).unwrap());
        assert_eq!(instants.len(), 1);
    }

    #[test]
    fn classifies_taken_and_late_with_tolerance() {
        let tz = chrono_tz::America::Argentina::Buenos_Aires;
        let med = sample_medication(tz);
        let scheduled_at = med.dose_instants_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 10).unwrap())
            [0];

        assert_eq!(
            med.classify_dose(scheduled_at, scheduled_at + Duration::minutes(60))
                .unwrap(),
            crate::event::DoseStatus::Taken
        );
        assert_eq!(
            med.classify_dose(scheduled_at, scheduled_at + Duration::minutes(61))
                .unwrap(),
            crate::event::DoseStatus::Late
        );
        assert_eq!(
            med.classify_dose(scheduled_at + Duration::minutes(1), scheduled_at).unwrap_err(),
            DomainError::DoseNotScheduled
        );
    }

    #[test]
    fn weekly_schedule_supports_days_and_dose_overrides() {
        let tz = chrono_tz::America::Argentina::Buenos_Aires;
        let mut med = sample_medication(tz);
        med.dosage = None;
        med.schedule = MedicationSchedule::Weekly {
            days: BTreeMap::from([
                (0, vec![scheduled((9, 0), Some("1 mg"))]), // lunes
                (2, vec![scheduled((9, 0), Some("1 mg"))]), // miércoles
                (1, vec![scheduled((9, 0), Some("2 mg"))]), // martes
                (3, vec![scheduled((9, 0), Some("2 mg"))]),
                (4, vec![scheduled((9, 0), Some("2 mg"))]),
                (5, vec![scheduled((9, 0), Some("2 mg"))]),
                (6, vec![scheduled((9, 0), Some("2 mg"))]),
            ]),
        };
        // 2026-03-09 es lunes, 2026-03-10 martes, 2026-03-11 miércoles.
        let monday = med.scheduled_doses_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 9).unwrap());
        let tuesday = med.scheduled_doses_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 10).unwrap());
        let wednesday =
            med.scheduled_doses_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 11).unwrap());
        assert_eq!(monday[0].dose.as_deref(), Some("1 mg"));
        assert_eq!(tuesday[0].dose.as_deref(), Some("2 mg"));
        assert_eq!(wednesday[0].dose.as_deref(), Some("1 mg"));
        assert!(med.schedule_summary().contains("Lun"));
    }

    #[test]
    fn every_n_days_uses_start_date_as_anchor() {
        let tz = chrono_tz::America::Argentina::Buenos_Aires;
        let mut med = sample_medication(tz);
        med.start_date = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        med.schedule = MedicationSchedule::EveryNDays {
            every_days: 2,
            times: vec![scheduled((9, 0), Some("1 mg"))],
        };
        let day0 = med.scheduled_doses_for_local_date(med.start_date);
        let day1 = med.scheduled_doses_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 11).unwrap());
        let day2 = med.scheduled_doses_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 12).unwrap());
        assert_eq!(day0.len(), 1);
        assert_eq!(day0[0].dose.as_deref(), Some("1 mg"));
        assert!(day1.is_empty());
        assert_eq!(day2.len(), 1);
    }

    #[test]
    fn uses_revision_effective_for_each_date() {
        let tz = chrono_tz::America::Argentina::Buenos_Aires;
        let mut med = sample_medication(tz);
        let old_revision = MedicationRevision {
            effective_from: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            dosage: Some("10 mg".into()),
            schedule: MedicationSchedule::Daily {
                times: vec![scheduled((9, 0), None)],
            },
            tolerance_minutes: 60,
            start_date: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            end_date: None,
        };
        let new_revision = MedicationRevision {
            effective_from: NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
            dosage: Some("20 mg".into()),
            schedule: MedicationSchedule::Daily {
                times: vec![scheduled((9, 0), None), scheduled((21, 0), None)],
            },
            tolerance_minutes: 30,
            start_date: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            end_date: None,
        };
        med.dosage = Some("20 mg".into());
        med.schedule = new_revision.schedule.clone();
        med.tolerance_minutes = 30;
        med.revisions = vec![old_revision, new_revision];

        let before = med.scheduled_doses_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 9).unwrap());
        assert_eq!(before.len(), 1);
        assert_eq!(before[0].dose.as_deref(), Some("10 mg"));

        let after = med.scheduled_doses_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 10).unwrap());
        assert_eq!(after.len(), 2);
        assert_eq!(after[0].dose.as_deref(), Some("20 mg"));

        // La tolerancia de la revisión vigente (30 min) se usa para `late`.
        let administered = after[0].scheduled_at + Duration::minutes(45);
        assert_eq!(
            med.classify_dose(after[0].scheduled_at, administered).unwrap(),
            crate::event::DoseStatus::Late
        );
        let before_administered = before[0].scheduled_at + Duration::minutes(45);
        assert_eq!(
            med.classify_dose(before[0].scheduled_at, before_administered)
                .unwrap(),
            crate::event::DoseStatus::Taken
        );
    }

    #[test]
    fn weekly_skips_days_without_doses() {
        let tz = chrono_tz::America::Argentina::Buenos_Aires;
        let mut med = sample_medication(tz);
        med.schedule = MedicationSchedule::Weekly {
            days: BTreeMap::from([(0, vec![scheduled((9, 0), None)])]),
        };
        // Martes no tiene toma.
        assert!(med
            .scheduled_doses_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 10).unwrap())
            .is_empty());
    }

    #[test]
    fn single_dose_generates_one_dose_only_on_start_day() {
        let tz = chrono_tz::America::Argentina::Buenos_Aires;
        let mut med = sample_medication(tz);
        let day = NaiveDate::from_ymd_opt(2026, 4, 15).unwrap();
        med.schedule = MedicationSchedule::Single {
            time: NaiveTime::from_hms_opt(10, 30, 0).unwrap(),
        };
        med.is_temporary = true;
        med.start_date = day;
        med.end_date = Some(day);
        assert!(med.validate().is_ok());

        let doses = med.scheduled_doses_for_local_date(day);
        assert_eq!(doses.len(), 1);
        assert!(med
            .scheduled_doses_for_local_date(day.pred_opt().unwrap())
            .is_empty());
        assert!(med
            .scheduled_doses_for_local_date(day.succ_opt().unwrap())
            .is_empty());

        // Debe ser temporal y de un solo día (inicio == fin).
        med.end_date = Some(day.succ_opt().unwrap());
        assert!(med.validate().is_err());
        med.end_date = Some(day);
        med.is_temporary = false;
        assert!(med.validate().is_err());
    }

    #[test]
    fn same_day_temporary_is_active_only_that_day() {
        let tz = chrono_tz::America::Argentina::Buenos_Aires;
        let mut med = sample_medication(tz);
        let day = NaiveDate::from_ymd_opt(2026, 4, 15).unwrap();
        med.is_temporary = true;
        med.start_date = day;
        med.end_date = Some(day);
        assert!(med.validate().is_ok());
        assert_eq!(med.scheduled_doses_for_local_date(day).len(), 2);
        assert!(med
            .scheduled_doses_for_local_date(day.succ_opt().unwrap())
            .is_empty());
        assert!(med
            .scheduled_doses_for_local_date(day.pred_opt().unwrap())
            .is_empty());
    }

    #[test]
    fn finished_keeps_history_up_to_finish_date() {
        let tz = chrono_tz::America::Argentina::Buenos_Aires;
        let mut med = sample_medication(tz);
        med.finished_at = Some(Utc.with_ymd_and_hms(2026, 3, 10, 12, 0, 0).unwrap());
        assert!(med.is_finished());
        assert_eq!(
            med.scheduled_doses_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 9).unwrap())
                .len(),
            2
        );
        assert_eq!(
            med.scheduled_doses_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 10).unwrap())
                .len(),
            2
        );
        assert!(med
            .scheduled_doses_for_local_date(NaiveDate::from_ymd_opt(2026, 3, 11).unwrap())
            .is_empty());
    }
}
