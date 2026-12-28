use std::collections::HashMap;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::event::{DoseStatus, Event, EventType};
use crate::medication::Medication;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoseSlotStatus {
    Pending,
    Taken,
    Late,
    Omitted,
    Unrecorded,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoseSlot {
    pub medication_id: Uuid,
    pub scheduled_at: DateTime<Utc>,
    pub status: DoseSlotStatus,
    /// `true` si sigue pendiente y ya pasó `scheduled_at + tolerancia`.
    pub overdue: bool,
    /// Miembro que registró el evento vigente (si hay registro).
    pub recorded_by: Option<Uuid>,
    /// Dosis esperada según la pauta (override o dosis base).
    pub expected_dose: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdherenceSummary {
    pub expected: usize,
    pub taken: usize,
    pub late: usize,
    pub omitted: usize,
    pub pending: usize,
    pub unrecorded: usize,
}

impl AdherenceSummary {
    pub fn from_slots(slots: &[DoseSlot]) -> Self {
        let mut summary = Self::default();
        for slot in slots {
            summary.expected += 1;
            match slot.status {
                DoseSlotStatus::Taken => summary.taken += 1,
                DoseSlotStatus::Late => summary.late += 1,
                DoseSlotStatus::Omitted => summary.omitted += 1,
                DoseSlotStatus::Pending => summary.pending += 1,
                DoseSlotStatus::Unrecorded => summary.unrecorded += 1,
            }
        }
        summary
    }

    /// Porcentaje entero de dosis registradas (tomadas o tardías) sobre el total.
    pub fn adherence_percent(&self) -> u8 {
        if self.expected == 0 {
            return 0;
        }
        let recorded = self.taken + self.late;
        ((recorded * 100) / self.expected) as u8
    }
}

/// Deriva las dosis esperadas y su estado para un rango de fechas locales.
///
/// Solo se consideran eventos `MedicationDose` no corregidos; una corrección
/// posterior reemplaza `status`/`administered_at` del evento original.
pub fn derive_dose_slots(
    medications: &[Medication],
    events: &[Event],
    from_date: NaiveDate,
    to_date: NaiveDate,
    now: DateTime<Utc>,
) -> Vec<DoseSlot> {
    let effective = effective_dose_events(events);
    let mut by_slot: HashMap<(Uuid, DateTime<Utc>), (DoseStatus, DateTime<Utc>, Uuid)> =
        HashMap::new();
    for event in &effective {
        if let (Some(medication_id), Some(scheduled_at), Some(status)) =
            (event.medication_id(), event.scheduled_at, event.status)
        {
            let key = (medication_id, scheduled_at);
            // El evento más reciente (por created_at) gana para el mismo slot.
            by_slot
                .entry(key)
                .and_modify(|current| {
                    if event.created_at >= current.1 {
                        *current = (status, event.created_at, event.recorded_by);
                    }
                })
                .or_insert((status, event.created_at, event.recorded_by));
        }
    }

    let mut slots = Vec::new();
    let mut date = from_date;
    while date <= to_date {
        for medication in medications {
            for occurrence in medication.scheduled_doses_for_local_date(date) {
                let scheduled_at = occurrence.scheduled_at;
                let recorded = by_slot.get(&(medication.id, scheduled_at));
                let status = match recorded.map(|(status, _, _)| *status) {
                    Some(DoseStatus::Taken) => DoseSlotStatus::Taken,
                    Some(DoseStatus::Late) => DoseSlotStatus::Late,
                    Some(DoseStatus::Omitted) => DoseSlotStatus::Omitted,
                    None if now > scheduled_at + Duration::hours(24) => DoseSlotStatus::Unrecorded,
                    None => DoseSlotStatus::Pending,
                };
                let overdue = status == DoseSlotStatus::Pending
                    && now > scheduled_at + medication.grace_period();
                slots.push(DoseSlot {
                    medication_id: medication.id,
                    scheduled_at,
                    status,
                    overdue,
                    recorded_by: recorded.map(|(_, _, member_id)| *member_id),
                    expected_dose: occurrence.dose,
                });
            }
        }
        let Some(next) = date.succ_opt() else {
            break;
        };
        date = next;
    }
    slots.sort_by_key(|slot| (slot.scheduled_at, slot.medication_id));
    slots
}

/// Devuelve los eventos de dosis con las correcciones aplicadas.
fn effective_dose_events(events: &[Event]) -> Vec<Event> {
    let mut corrections_by_target: HashMap<Uuid, &Event> = HashMap::new();
    for event in events {
        if event.event_type == EventType::Correction {
            if let Some(target) = event.corrects_event_id {
                corrections_by_target
                    .entry(target)
                    .and_modify(|current| {
                        if event.created_at >= current.created_at {
                            *current = event;
                        }
                    })
                    .or_insert(event);
            }
        }
    }

    events
        .iter()
        .filter(|event| event.event_type == EventType::MedicationDose)
        .map(|event| {
            let mut resolved = event.clone();
            if let Some(correction) = corrections_by_target.get(&event.id) {
                if correction.status.is_some() {
                    resolved.status = correction.status;
                }
                if correction.administered_at.is_some() {
                    resolved.administered_at = correction.administered_at;
                }
            }
            resolved
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::medication::DEFAULT_TOLERANCE_MINUTES;
    use chrono::{Duration, NaiveTime, TimeZone};
    use chrono_tz::America::Argentina::Buenos_Aires;

    fn medication() -> Medication {
        Medication {
            id: Uuid::now_v7(),
            profile_id: Uuid::now_v7(),
            name: "Enalapril".into(),
            dosage: Some("10 mg".into()),
            schedule: crate::medication::MedicationSchedule::daily(vec![
                NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                NaiveTime::from_hms_opt(21, 0, 0).unwrap(),
            ]),
            timezone: Buenos_Aires,
            start_date: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            end_date: None,
            prescriber: None,
            instructions: None,
            tolerance_minutes: DEFAULT_TOLERANCE_MINUTES,
            color: None,
            is_temporary: false,
            finished_at: None,
            revisions: Vec::new(),
        }
    }

    #[test]
    fn derives_pending_doses_and_marks_overdue() {
        let med = medication();
        let date = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        let morning = Utc.with_ymd_and_hms(2026, 3, 10, 12, 0, 0).unwrap(); // 09:00 local
        let now = morning + Duration::minutes(90);
        let slots = derive_dose_slots(&[med], &[], date, date, now);
        assert_eq!(slots.len(), 2);
        assert_eq!(slots[0].status, DoseSlotStatus::Pending);
        assert_eq!(slots[0].expected_dose.as_deref(), Some("10 mg"));
        assert!(slots[0].overdue);
        assert_eq!(slots[1].status, DoseSlotStatus::Pending);
        assert!(!slots[1].overdue);
    }

    #[test]
    fn records_taken_late_and_omitted_events() {
        let med = medication();
        let date = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        let instants = med.dose_instants_for_local_date(date);
        let member = Uuid::now_v7();
        let now = instants[1] + Duration::minutes(10);

        let taken = Event::medication_taken(
            &med,
            instants[0],
            instants[0] + Duration::minutes(20),
            member,
            instants[0] + Duration::minutes(20),
        )
        .unwrap();
        let late = Event::medication_taken(
            &med,
            instants[1],
            instants[1] + Duration::minutes(75),
            member,
            instants[1] + Duration::minutes(75),
        )
        .unwrap();
        assert_eq!(taken.status, Some(DoseStatus::Taken));
        assert_eq!(late.status, Some(DoseStatus::Late));

        let omitted = Event::medication_omitted(
            &med,
            instants[0],
            member,
            instants[0] + Duration::minutes(25),
            Some("olvido".into()),
        )
        .unwrap();
        assert_eq!(omitted.status, Some(DoseStatus::Omitted));

        // La omisión registrada después gana sobre la toma para el mismo slot.
        let slots = derive_dose_slots(
            &[med.clone()],
            &[taken, omitted, late.clone()],
            date,
            date,
            now,
        );
        assert_eq!(slots[0].status, DoseSlotStatus::Omitted);
        assert_eq!(slots[1].status, DoseSlotStatus::Late);

        let summary = AdherenceSummary::from_slots(&slots);
        assert_eq!(summary.expected, 2);
        assert_eq!(summary.omitted, 1);
        assert_eq!(summary.late, 1);
        assert_eq!(summary.adherence_percent(), 50);
    }

    #[test]
    fn marks_unrecorded_after_24_hours() {
        let med = medication();
        let date = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        let morning = Utc.with_ymd_and_hms(2026, 3, 10, 12, 0, 0).unwrap(); // 09:00 local

        // En el límite exacto de 24 h todavía no pasó a "Sin registro".
        let at_limit = derive_dose_slots(
            &[med.clone()],
            &[],
            date,
            date,
            morning + Duration::hours(24),
        );
        assert_eq!(at_limit[0].status, DoseSlotStatus::Pending);
        assert!(at_limit[0].overdue);

        let after_limit = derive_dose_slots(
            &[med],
            &[],
            date,
            date,
            morning + Duration::hours(24) + Duration::minutes(1),
        );
        assert_eq!(after_limit[0].status, DoseSlotStatus::Unrecorded);
        assert!(!after_limit[0].overdue);
        // La segunda dosis (21:00 local) todavía no superó 24 h.
        assert_eq!(after_limit[1].status, DoseSlotStatus::Pending);
        assert!(after_limit[1].overdue);

        let summary = AdherenceSummary::from_slots(&after_limit);
        assert_eq!(summary.expected, 2);
        assert_eq!(summary.unrecorded, 1);
        assert_eq!(summary.pending, 1);
        assert_eq!(summary.adherence_percent(), 0);
    }

    #[test]
    fn correction_overrides_original_event() {
        let med = medication();
        let date = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        let instant = med.dose_instants_for_local_date(date)[0];
        let member = Uuid::now_v7();
        let taken = Event::medication_taken(
            &med,
            instant,
            instant + Duration::minutes(10),
            member,
            instant + Duration::minutes(10),
        )
        .unwrap();
        let correction = Event::correction(
            med.profile_id,
            member,
            taken.id,
            Some(DoseStatus::Omitted),
            None,
            Some("no se administró".into()),
            instant + Duration::minutes(30),
        )
        .unwrap();
        let slots = derive_dose_slots(
            &[med],
            &[taken, correction],
            date,
            date,
            instant + Duration::minutes(40),
        );
        assert_eq!(slots[0].status, DoseSlotStatus::Omitted);
    }

    #[test]
    fn validates_dose_belongs_to_schedule() {
        let med = medication();
        let date = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        let instant = med.dose_instants_for_local_date(date)[0];
        let wrong = instant + Duration::minutes(5);
        assert!(Event::medication_taken(&med, wrong, wrong, Uuid::now_v7(), wrong,).is_err());
    }
}
