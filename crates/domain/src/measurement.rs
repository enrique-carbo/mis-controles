use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::DomainError;
use crate::event::{Event, EventPayload, EventPayloadData, EventType};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementInputType {
    Number,
    Composite,
    Range,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ValidationRange {
    pub min: f64,
    pub max: f64,
    pub step: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SubFieldSnapshot {
    pub key: String,
    pub label_key: String,
    pub label: String,
    pub unit: Option<String>,
    pub validation: Option<ValidationRange>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeasurementSnapshot {
    pub variable_id: String,
    pub label_key: String,
    pub label: String,
    pub unit: Option<String>,
    pub input_type: MeasurementInputType,
    pub validation: Option<ValidationRange>,
    pub sub_fields: Vec<SubFieldSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeasurementData {
    pub variable_id: String,
    pub values: BTreeMap<String, f64>,
    /// Momento medido (elegido por el usuario); `created_at` del evento es la carga.
    pub measured_at: DateTime<Utc>,
    pub context: Option<String>,
    pub note: Option<String>,
    pub snapshot: MeasurementSnapshot,
}

impl MeasurementData {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.variable_id.trim().is_empty() {
            return Err(DomainError::InvalidEvent(
                "la variable de medición no puede estar vacía".into(),
            ));
        }
        if self.variable_id != self.snapshot.variable_id {
            return Err(DomainError::InvalidEvent(
                "el snapshot no corresponde a la variable".into(),
            ));
        }
        if self.values.is_empty() {
            return Err(DomainError::InvalidEvent(
                "la medición debe tener al menos un valor".into(),
            ));
        }
        for (key, value) in &self.values {
            if key.trim().is_empty() {
                return Err(DomainError::InvalidEvent(
                    "el componente de medición no puede estar vacío".into(),
                ));
            }
            if !value.is_finite() {
                return Err(DomainError::InvalidEvent(format!(
                    "el valor de '{key}' no es un número finito"
                )));
            }
        }

        match self.snapshot.input_type {
            MeasurementInputType::Number | MeasurementInputType::Range => {
                if self.values.len() != 1 || !self.values.contains_key("value") {
                    return Err(DomainError::InvalidEvent(
                        "las mediciones simples requieren únicamente el valor 'value'".into(),
                    ));
                }
                let value = self.values["value"];
                check_validation("value", value, self.snapshot.validation.as_ref())?;
            }
            MeasurementInputType::Composite => {
                if self.snapshot.sub_fields.is_empty() {
                    return Err(DomainError::InvalidEvent(
                        "una medición compuesta requiere subFields en el snapshot".into(),
                    ));
                }
                if self.values.len() != self.snapshot.sub_fields.len() {
                    return Err(DomainError::InvalidEvent(
                        "faltan componentes o hay componentes extra en la medición".into(),
                    ));
                }
                for sub in &self.snapshot.sub_fields {
                    let Some(value) = self.values.get(&sub.key) else {
                        return Err(DomainError::InvalidEvent(format!(
                            "falta el componente '{}'",
                            sub.key
                        )));
                    };
                    check_validation(&sub.key, *value, sub.validation.as_ref())?;
                }
            }
        }

        Ok(())
    }
}

fn check_validation(
    key: &str,
    value: f64,
    validation: Option<&ValidationRange>,
) -> Result<(), DomainError> {
    let Some(range) = validation else {
        return Ok(());
    };
    if value < range.min || value > range.max {
        return Err(DomainError::InvalidEvent(format!(
            "el valor de '{key}' está fuera del rango permitido ({}..={})",
            range.min, range.max
        )));
    }
    Ok(())
}

impl Event {
    pub fn measurement(
        profile_id: Uuid,
        recorded_by: Uuid,
        data: MeasurementData,
        created_at: DateTime<Utc>,
    ) -> Result<Self, DomainError> {
        if profile_id.is_nil() || recorded_by.is_nil() {
            return Err(DomainError::InvalidEvent(
                "faltan ids obligatorios en la medición".into(),
            ));
        }
        data.validate()?;
        Ok(Self {
            id: Uuid::now_v7(),
            profile_id,
            event_type: EventType::Measurement,
            scheduled_at: None,
            administered_at: None,
            status: None,
            recorded_by,
            created_at,
            corrects_event_id: None,
            payload: EventPayload::new(EventPayloadData::Measurement(data)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn snapshot(input_type: MeasurementInputType) -> MeasurementSnapshot {
        match input_type {
            MeasurementInputType::Number => MeasurementSnapshot {
                variable_id: "glucose".into(),
                label_key: "variables.glucose".into(),
                label: "Glucemia".into(),
                unit: Some("mg/dL".into()),
                input_type,
                validation: Some(ValidationRange {
                    min: 20.0,
                    max: 600.0,
                    step: Some(1.0),
                }),
                sub_fields: vec![],
            },
            MeasurementInputType::Range => MeasurementSnapshot {
                variable_id: "pain".into(),
                label_key: "variables.pain".into(),
                label: "Dolor".into(),
                unit: Some("/10".into()),
                input_type,
                validation: Some(ValidationRange {
                    min: 0.0,
                    max: 10.0,
                    step: Some(1.0),
                }),
                sub_fields: vec![],
            },
            MeasurementInputType::Composite => MeasurementSnapshot {
                variable_id: "blood_pressure".into(),
                label_key: "variables.blood_pressure.label".into(),
                label: "Presión Arterial".into(),
                unit: None,
                input_type,
                validation: None,
                sub_fields: vec![
                    SubFieldSnapshot {
                        key: "sys".into(),
                        label_key: "variables.blood_pressure.sys".into(),
                        label: "Sistólica".into(),
                        unit: Some("mmHg".into()),
                        validation: Some(ValidationRange {
                            min: 50.0,
                            max: 250.0,
                            step: None,
                        }),
                    },
                    SubFieldSnapshot {
                        key: "dia".into(),
                        label_key: "variables.blood_pressure.dia".into(),
                        label: "Diastólica".into(),
                        unit: Some("mmHg".into()),
                        validation: Some(ValidationRange {
                            min: 30.0,
                            max: 150.0,
                            step: None,
                        }),
                    },
                ],
            },
        }
    }

    fn data(input_type: MeasurementInputType, values: &[(&str, f64)]) -> MeasurementData {
        MeasurementData {
            variable_id: snapshot(input_type).variable_id,
            values: values.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            measured_at: Utc.with_ymd_and_hms(2026, 3, 10, 12, 0, 0).unwrap(),
            context: None,
            note: None,
            snapshot: snapshot(input_type),
        }
    }

    #[test]
    fn accepts_valid_number_and_range() {
        let glucose = data(MeasurementInputType::Number, &[("value", 110.0)]);
        assert!(glucose.validate().is_ok());
        let pain = data(MeasurementInputType::Range, &[("value", 4.0)]);
        assert!(pain.validate().is_ok());
    }

    #[test]
    fn rejects_non_finite_and_out_of_range() {
        let nan = data(MeasurementInputType::Number, &[("value", f64::NAN)]);
        assert!(matches!(nan.validate(), Err(DomainError::InvalidEvent(_))));
        let low = data(MeasurementInputType::Number, &[("value", 5.0)]);
        assert!(matches!(low.validate(), Err(DomainError::InvalidEvent(_))));
        let high_pain = data(MeasurementInputType::Range, &[("value", 11.0)]);
        assert!(matches!(
            high_pain.validate(),
            Err(DomainError::InvalidEvent(_))
        ));
    }

    #[test]
    fn composite_requires_all_subfields() {
        let valid = data(
            MeasurementInputType::Composite,
            &[("sys", 120.0), ("dia", 80.0)],
        );
        assert!(valid.validate().is_ok());

        let missing = data(MeasurementInputType::Composite, &[("sys", 120.0)]);
        assert!(matches!(
            missing.validate(),
            Err(DomainError::InvalidEvent(_))
        ));

        let extra = data(
            MeasurementInputType::Composite,
            &[("sys", 120.0), ("dia", 80.0), ("pulse", 70.0)],
        );
        assert!(matches!(extra.validate(), Err(DomainError::InvalidEvent(_))));

        let out_of_range = data(
            MeasurementInputType::Composite,
            &[("sys", 300.0), ("dia", 80.0)],
        );
        assert!(matches!(
            out_of_range.validate(),
            Err(DomainError::InvalidEvent(_))
        ));
    }

    #[test]
    fn builds_measurement_event_with_versioned_snapshot() {
        let profile_id = Uuid::now_v7();
        let member_id = Uuid::now_v7();
        let created_at = Utc.with_ymd_and_hms(2026, 3, 10, 12, 5, 0).unwrap();
        let event = Event::measurement(
            profile_id,
            member_id,
            data(MeasurementInputType::Composite, &[("sys", 120.0), ("dia", 80.0)]),
            created_at,
        )
        .unwrap();
        assert_eq!(event.event_type, EventType::Measurement);
        assert_eq!(event.profile_id, profile_id);
        assert_eq!(event.recorded_by, member_id);
        assert_eq!(event.payload.version, crate::event::CURRENT_PAYLOAD_VERSION);
        assert!(matches!(
            event.payload.data,
            EventPayloadData::Measurement(_)
        ));
    }

    #[test]
    fn rejects_mismatched_snapshot_and_missing_ids() {
        let mut mismatched = data(MeasurementInputType::Number, &[("value", 110.0)]);
        mismatched.variable_id = "other".into();
        assert!(matches!(
            mismatched.validate(),
            Err(DomainError::InvalidEvent(_))
        ));

        let created_at = Utc.with_ymd_and_hms(2026, 3, 10, 12, 5, 0).unwrap();
        assert!(Event::measurement(
            Uuid::nil(),
            Uuid::now_v7(),
            data(MeasurementInputType::Number, &[("value", 110.0)]),
            created_at,
        )
        .is_err());
    }
}
