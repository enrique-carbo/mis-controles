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
        }
        Ok(())
    }

    pub fn grace_period(&self) -> Duration {
        Duration::minutes(i64::from(self.tolerance_minutes))
    }

    pub fn is_active_on(&self, date: NaiveDate) -> bool {
        date >= self.start_date && self.end_date.is_none_or(|end| date <= end)
    }

    pub fn is_temporary(&self) -> bool {
        self.end_date.is_some()
    }

    fn raw_doses_for_local_date(&self, date: NaiveDate) -> Vec<&ScheduledDose> {
        match &self.schedule {
            MedicationSchedule::Daily { times } => times.iter().collect(),
            MedicationSchedule::Weekly { days } => {
                let weekday = date.weekday().num_days_from_monday() as u8;
                days.get(&weekday)
                    .map(|times| times.iter().collect())
                    .unwrap_or_default()
            }
            MedicationSchedule::EveryNDays { every_days, times } => {
                let days_since_start = (date - self.start_date).num_days();
                if days_since_start >= 0
                    && days_since_start % i64::from(*every_days) == 0
                {
                    times.iter().collect()
                } else {
                    Vec::new()
                }
            }
        }
    }

    /// Tomas pautadas para una fecha local del perfil, con la dosis resuelta.
    ///
    /// En cambios de horario (DST), una hora inexistente se omite y una hora
    /// ambigua se resuelve tomando la primera ocurrencia.
    pub fn scheduled_doses_for_local_date(&self, date: NaiveDate) -> Vec<DoseOccurrence> {
        if !self.is_active_on(date) {
            return Vec::new();
        }
        let mut occurrences: Vec<DoseOccurrence> = self
            .raw_doses_for_local_date(date)
            .into_iter()
            .filter_map(|scheduled| {
                let scheduled_at =
                    resolve_local_datetime(self.timezone, date, scheduled.time)?;
                let dose = scheduled
                    .dose
                    .clone()
                    .filter(|dose| !dose.trim().is_empty())
                    .or_else(|| self.dosage.clone());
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
        if administered_at > scheduled_at + self.grace_period() {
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
}
