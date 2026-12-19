use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::DomainError;
use crate::measurement::MeasurementData;
use crate::medication::Medication;

pub const CURRENT_PAYLOAD_VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoseStatus {
    Taken,
    Omitted,
    Late,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventType {
    MedicationDose,
    Measurement,
    Note,
    Correction,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventPayloadData {
    MedicationDose {
        medication_id: Uuid,
        reason: Option<String>,
        #[serde(default)]
        dose: Option<String>,
    },
    Measurement(MeasurementData),
    Note {
        text: String,
    },
    Correction {
        reason: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EventPayload {
    pub version: u16,
    pub data: EventPayloadData,
}

impl EventPayload {
    pub fn new(data: EventPayloadData) -> Self {
        Self {
            version: CURRENT_PAYLOAD_VERSION,
            data,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub event_type: EventType,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub administered_at: Option<DateTime<Utc>>,
    pub status: Option<DoseStatus>,
    pub recorded_by: Uuid,
    pub created_at: DateTime<Utc>,
    pub corrects_event_id: Option<Uuid>,
    pub payload: EventPayload,
}

impl Event {
    /// Registra una toma (`taken` o `late` según la tolerancia de la pauta).
    #[allow(clippy::too_many_arguments)]
    pub fn medication_taken(
        medication: &Medication,
        scheduled_at: DateTime<Utc>,
        administered_at: DateTime<Utc>,
        recorded_by: Uuid,
        created_at: DateTime<Utc>,
    ) -> Result<Self, DomainError> {
        if recorded_by.is_nil() {
            return Err(DomainError::InvalidEvent(
                "el miembro que registra no puede estar vacío".into(),
            ));
        }
        let status = medication.classify_dose(scheduled_at, administered_at)?;
        let dose = medication
            .dose_for_instant(scheduled_at)
            .ok_or(DomainError::DoseNotScheduled)?;
        Ok(Self {
            id: Uuid::now_v7(),
            profile_id: medication.profile_id,
            event_type: EventType::MedicationDose,
            scheduled_at: Some(scheduled_at),
            administered_at: Some(administered_at),
            status: Some(status),
            recorded_by,
            created_at,
            corrects_event_id: None,
            payload: EventPayload::new(EventPayloadData::MedicationDose {
                medication_id: medication.id,
                reason: None,
                dose,
            }),
        })
    }

    /// Registra una omisión explícita de la dosis.
    pub fn medication_omitted(
        medication: &Medication,
        scheduled_at: DateTime<Utc>,
        recorded_by: Uuid,
        created_at: DateTime<Utc>,
        reason: Option<String>,
    ) -> Result<Self, DomainError> {
        if recorded_by.is_nil() {
            return Err(DomainError::InvalidEvent(
                "el miembro que registra no puede estar vacío".into(),
            ));
        }
        let dose = medication
            .dose_for_instant(scheduled_at)
            .ok_or(DomainError::DoseNotScheduled)?;
        Ok(Self {
            id: Uuid::now_v7(),
            profile_id: medication.profile_id,
            event_type: EventType::MedicationDose,
            scheduled_at: Some(scheduled_at),
            administered_at: None,
            status: Some(DoseStatus::Omitted),
            recorded_by,
            created_at,
            corrects_event_id: None,
            payload: EventPayload::new(EventPayloadData::MedicationDose {
                medication_id: medication.id,
                reason,
                dose,
            }),
        })
    }

    /// Crea un evento de corrección que referencia a un evento original.
    pub fn correction(
        profile_id: Uuid,
        recorded_by: Uuid,
        corrects_event_id: Uuid,
        status: Option<DoseStatus>,
        administered_at: Option<DateTime<Utc>>,
        reason: Option<String>,
        created_at: DateTime<Utc>,
    ) -> Result<Self, DomainError> {
        if profile_id.is_nil() || recorded_by.is_nil() || corrects_event_id.is_nil() {
            return Err(DomainError::InvalidEvent(
                "faltan ids obligatorios en la corrección".into(),
            ));
        }
        Ok(Self {
            id: Uuid::now_v7(),
            profile_id,
            event_type: EventType::Correction,
            scheduled_at: None,
            administered_at,
            status,
            recorded_by,
            created_at,
            corrects_event_id: Some(corrects_event_id),
            payload: EventPayload::new(EventPayloadData::Correction { reason }),
        })
    }

    /// Crea una nota clínica libre (texto obligatorio, sin fechas pautadas).
    pub fn note(
        profile_id: Uuid,
        recorded_by: Uuid,
        text: impl Into<String>,
        created_at: DateTime<Utc>,
    ) -> Result<Self, DomainError> {
        if profile_id.is_nil() || recorded_by.is_nil() {
            return Err(DomainError::InvalidEvent(
                "faltan ids obligatorios en la nota".into(),
            ));
        }
        let text = text.into().trim().to_string();
        if text.is_empty() {
            return Err(DomainError::InvalidEvent(
                "el texto de la nota no puede estar vacío".into(),
            ));
        }
        Ok(Self {
            id: Uuid::now_v7(),
            profile_id,
            event_type: EventType::Note,
            scheduled_at: None,
            administered_at: None,
            status: None,
            recorded_by,
            created_at,
            corrects_event_id: None,
            payload: EventPayload::new(EventPayloadData::Note { text }),
        })
    }

    pub fn medication_id(&self) -> Option<Uuid> {
        match &self.payload.data {
            EventPayloadData::MedicationDose { medication_id, .. } => Some(*medication_id),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn validates_note_text_and_ids() {
        let created_at = Utc.with_ymd_and_hms(2026, 12, 19, 12, 0, 0).unwrap();
        let profile_id = Uuid::now_v7();
        let member_id = Uuid::now_v7();
        let event = Event::note(profile_id, member_id, "  Observación  ", created_at).unwrap();
        assert_eq!(event.event_type, EventType::Note);
        assert_eq!(event.recorded_by, member_id);
        assert_eq!(
            event.payload.data,
            EventPayloadData::Note {
                text: "Observación".into()
            }
        );
        assert!(matches!(
            Event::note(profile_id, member_id, "   ", created_at),
            Err(DomainError::InvalidEvent(_))
        ));
        assert!(matches!(
            Event::note(Uuid::nil(), member_id, "texto", created_at),
            Err(DomainError::InvalidEvent(_))
        ));
    }
}
