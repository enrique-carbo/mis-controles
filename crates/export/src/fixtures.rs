//! Datos de ejemplo compartidos por los tests de los renderizadores.

use chrono::NaiveTime;
use mc_domain::{AdherenceSummary, DoseSlotStatus, MedicationSchedule, ScheduledDose, Sex};

use crate::{
    ReportDose, ReportLanguage, ReportMeasurement, ReportMedication, ReportModel, ReportNote,
    ReportSections,
};

pub fn sample_model(language: ReportLanguage) -> ReportModel {
    ReportModel {
        language,
        profile_name: "Paciente #1 *prueba*".into(),
        sex: Some(Sex::Female),
        birth_date: Some("1960-05-12".into()),
        from_date: "2026-12-01".into(),
        to_date: "2026-12-15".into(),
        sections: ReportSections {
            medications: true,
            adherence: true,
            measurements: true,
            notes: true,
        },
        medications: vec![ReportMedication {
            name: "Enalapril".into(),
            dosage: Some("10 mg".into()),
            schedule: MedicationSchedule::Daily {
                times: vec![
                    ScheduledDose {
                        time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                        dose: None,
                    },
                    ScheduledDose {
                        time: NaiveTime::from_hms_opt(21, 0, 0).unwrap(),
                        dose: None,
                    },
                ],
            },
            instructions: Some("con comida".into()),
            prescriber: Some("Dra. Pérez".into()),
            start_date: "2026-01-01".into(),
            end_date: None,
        }],
        doses: vec![ReportDose {
            medication_name: "Enalapril".into(),
            scheduled_at: "2026-12-10T09:00".into(),
            status: DoseSlotStatus::Taken,
            dose: Some("10 mg".into()),
            recorded_by: Some("Admin".into()),
        }],
        adherence: AdherenceSummary {
            expected: 1,
            taken: 1,
            late: 0,
            omitted: 0,
            pending: 0,
        },
        measurements: vec![ReportMeasurement {
            variable_id: "blood_pressure".into(),
            label_key: "variables.blood_pressure.label".into(),
            label: "Presión Arterial".into(),
            value: "120/80".into(),
            unit: Some("mmHg".into()),
            measured_at: "2026-12-10T09:05".into(),
            note: Some("Con *símbolos* # y _guiones_ [x] | `código` > cita \\ barra".into()),
            recorded_by: Some("Admin".into()),
        }],
        notes: vec![ReportNote {
            created_at: "2026-12-10T09:10".into(),
            text: "Nota con $ y [corchetes]\nsegunda línea".into(),
            recorded_by: Some("Admin".into()),
        }],
    }
}
