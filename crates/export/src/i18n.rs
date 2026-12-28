//! Traducciones del informe compartidas con el frontend.
//!
//! Los catálogos `locales/es.json` y `locales/en.json` son la única fuente de
//! textos y se incluyen en compilación. Si falta una clave en el idioma del
//! informe se cae al español y, para labels clínicos, al snapshot guardado.

use std::collections::HashMap;
use std::sync::LazyLock;

use mc_domain::{DoseSlotStatus, MedicationSchedule, ScheduledDose, Sex};
use serde_json::Value;

const ES_JSON: &str = include_str!("../../../locales/es.json");
const EN_JSON: &str = include_str!("../../../locales/en.json");

static ES_KEYS: LazyLock<HashMap<String, String>> = LazyLock::new(|| parse_locale(ES_JSON));
static EN_KEYS: LazyLock<HashMap<String, String>> = LazyLock::new(|| parse_locale(EN_JSON));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportLanguage {
    Es,
    En,
}

impl ReportLanguage {
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "es" => Some(Self::Es),
            "en" => Some(Self::En),
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Es => "es",
            Self::En => "en",
        }
    }

    fn keys(self) -> &'static HashMap<String, String> {
        match self {
            Self::Es => &ES_KEYS,
            Self::En => &EN_KEYS,
        }
    }
}

fn parse_locale(raw: &str) -> HashMap<String, String> {
    let value: Value = serde_json::from_str(raw).expect("catálogo locale JSON válido");
    let mut out = HashMap::new();
    flatten_value(&value, "", &mut out);
    out
}

fn flatten_value(value: &Value, prefix: &str, out: &mut HashMap<String, String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let full_key = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten_value(child, &full_key, out);
            }
        }
        Value::String(text) => {
            out.insert(prefix.to_string(), text.clone());
        }
        _ => {}
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ReportTranslator {
    language: ReportLanguage,
}

impl ReportTranslator {
    pub fn new(language: ReportLanguage) -> Self {
        Self { language }
    }

    pub fn language(&self) -> ReportLanguage {
        self.language
    }

    fn lookup(&self, key: &str) -> Option<&'static str> {
        self.language
            .keys()
            .get(key)
            .or_else(|| ES_KEYS.get(key))
            .map(String::as_str)
    }

    pub fn t(&self, key: &str) -> String {
        self.lookup(key).unwrap_or(key).to_string()
    }

    /// Resuelve un texto con placeholder `{name}`, por ejemplo `Cada {n} días`.
    pub fn template(&self, key: &str, placeholder: &str, value: &str) -> String {
        self.t(key).replace(placeholder, value)
    }

    /// Resuelve el label de una variable/componente usando su `label_key`.
    /// Si no existe en el catálogo, conserva el label del snapshot.
    pub fn label(&self, label_key: &str, snapshot_fallback: &str) -> String {
        self.lookup(label_key)
            .unwrap_or(snapshot_fallback)
            .to_string()
    }

    pub fn sex_label(&self, sex: Option<Sex>) -> Option<String> {
        sex.map(|sex| match sex {
            Sex::Male => self.t("profile.sexMale"),
            Sex::Female => self.t("profile.sexFemale"),
            Sex::Other => self.t("profile.sexOther"),
        })
    }

    pub fn status_label(&self, status: DoseSlotStatus) -> String {
        match status {
            DoseSlotStatus::Taken => self.t("doses.status.taken"),
            DoseSlotStatus::Late => self.t("doses.status.late"),
            DoseSlotStatus::Omitted => self.t("doses.status.omitted"),
            DoseSlotStatus::Pending => self.t("doses.status.pending"),
            DoseSlotStatus::Unrecorded => self.t("doses.status.unrecorded"),
        }
    }

    pub fn format_schedule(&self, schedule: &MedicationSchedule) -> String {
        match schedule {
            MedicationSchedule::Daily { times } => format!(
                "{} · {}",
                self.t("report.schedulePrefix.daily"),
                format_times(times)
            ),
            MedicationSchedule::EveryNDays { every_days, times } => format!(
                "{} · {}",
                self.template(
                    "report.schedulePrefix.everyNDays",
                    "{n}",
                    &every_days.to_string()
                ),
                format_times(times)
            ),
            MedicationSchedule::Weekly { days } => {
                const DAY_KEYS: [&str; 7] = [
                    "weekdays.mon",
                    "weekdays.tue",
                    "weekdays.wed",
                    "weekdays.thu",
                    "weekdays.fri",
                    "weekdays.sat",
                    "weekdays.sun",
                ];
                let parts = days
                    .iter()
                    .filter_map(|(weekday, times)| {
                        let day_key = DAY_KEYS.get(*weekday as usize)?;
                        Some(format!("{}: {}", self.t(day_key), format_times(times)))
                    })
                    .collect::<Vec<_>>();
                format!(
                    "{} · {}",
                    self.t("report.schedulePrefix.weekly"),
                    parts.join(" · ")
                )
            }
            MedicationSchedule::Single { time } => format!(
                "{} · {}",
                self.t("report.schedulePrefix.single"),
                time.format("%H:%M")
            ),
        }
    }
}

fn format_times(times: &[ScheduledDose]) -> String {
    times
        .iter()
        .map(|scheduled| {
            let time = scheduled.time.format("%H:%M").to_string();
            match scheduled
                .dose
                .as_deref()
                .filter(|dose| !dose.trim().is_empty())
            {
                Some(dose) => format!("{time} ({dose})"),
                None => time,
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveTime;
    use mc_domain::MedicationSchedule;
    use std::collections::{BTreeMap, HashSet};

    #[test]
    fn es_and_en_catalogs_have_the_same_keys() {
        let es_keys: HashSet<&String> = ES_KEYS.keys().collect();
        let en_keys: HashSet<&String> = EN_KEYS.keys().collect();
        assert_eq!(es_keys, en_keys);
    }

    #[test]
    fn translates_report_texts_and_falls_back_to_snapshot() {
        let es = ReportTranslator::new(ReportLanguage::Es);
        let en = ReportTranslator::new(ReportLanguage::En);

        assert_eq!(es.t("report.title"), "Informe de MisControles");
        assert_eq!(en.t("report.title"), "MisControles Report");
        assert_eq!(
            es.label("variables.blood_pressure.label", "Presión Arterial"),
            "Presión Arterial"
        );
        assert_eq!(
            en.label("variables.blood_pressure.label", "Presión Arterial"),
            "Blood Pressure"
        );
        assert_eq!(
            en.label("variables.desconocida.label", "Snapshot"),
            "Snapshot"
        );
        assert_eq!(en.status_label(DoseSlotStatus::Taken), "Taken");
        assert_eq!(es.status_label(DoseSlotStatus::Omitted), "Omitida");
        assert_eq!(es.status_label(DoseSlotStatus::Unrecorded), "Sin registro");
        assert_eq!(en.status_label(DoseSlotStatus::Unrecorded), "Not recorded");
    }

    #[test]
    fn formats_schedules_in_the_report_language() {
        let time = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let daily = MedicationSchedule::daily(vec![time]);
        let single = MedicationSchedule::Single { time };
        let every_two = MedicationSchedule::EveryNDays {
            every_days: 2,
            times: vec![ScheduledDose {
                time,
                dose: Some("10 mg".into()),
            }],
        };
        let mut days = BTreeMap::new();
        days.insert(0, vec![ScheduledDose { time, dose: None }]);
        let weekly = MedicationSchedule::Weekly { days };

        let es = ReportTranslator::new(ReportLanguage::Es);
        let en = ReportTranslator::new(ReportLanguage::En);

        assert_eq!(es.format_schedule(&daily), "Diaria · 09:00");
        assert_eq!(en.format_schedule(&daily), "Daily · 09:00");
        assert_eq!(
            es.format_schedule(&every_two),
            "Cada 2 días · 09:00 (10 mg)"
        );
        assert_eq!(
            en.format_schedule(&every_two),
            "Every 2 days · 09:00 (10 mg)"
        );
        assert_eq!(es.format_schedule(&weekly), "Semanal · Lun: 09:00");
        assert_eq!(en.format_schedule(&weekly), "Weekly · Mon: 09:00");
        assert_eq!(es.format_schedule(&single), "Dosis única · 09:00");
        assert_eq!(en.format_schedule(&single), "Single dose · 09:00");
    }

    #[test]
    fn maps_language_codes() {
        assert_eq!(ReportLanguage::from_code("es"), Some(ReportLanguage::Es));
        assert_eq!(ReportLanguage::from_code("en"), Some(ReportLanguage::En));
        assert_eq!(ReportLanguage::from_code("fr"), None);
    }
}
