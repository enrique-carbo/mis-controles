//! Datos de ejemplo compartidos por los tests de los renderizadores.

use std::collections::BTreeMap;

use chrono::NaiveTime;
use mc_domain::{
    AdherenceSummary, DoseSlotStatus, MeasurementInputType, MedicationSchedule, ScheduledDose, Sex,
};

use crate::{
    ReportDose, ReportLanguage, ReportMeasurement, ReportMeasurementComponent, ReportMedication,
    ReportModel, ReportNote, ReportNumericRange, ReportSections,
};

pub fn sample_model(language: ReportLanguage) -> ReportModel {
    let bp_components = vec![
        ReportMeasurementComponent {
            key: "sys".into(),
            label_key: "variables.blood_pressure.sys".into(),
            label: "Sistólica".into(),
            unit: Some("mmHg".into()),
        },
        ReportMeasurementComponent {
            key: "dia".into(),
            label_key: "variables.blood_pressure.dia".into(),
            label: "Diastólica".into(),
            unit: Some("mmHg".into()),
        },
    ];
    let bp = |sys: f64, dia: f64, measured_at: &str, note: Option<&str>| ReportMeasurement {
        variable_id: "blood_pressure".into(),
        label_key: "variables.blood_pressure.label".into(),
        label: "Presión Arterial".into(),
        input_type: MeasurementInputType::Composite,
        values: BTreeMap::from([("sys".to_string(), sys), ("dia".to_string(), dia)]),
        components: bp_components.clone(),
        validation: None,
        value: format!("{}/{dia}", sys as i64),
        unit: Some("mmHg".into()),
        measured_at: measured_at.into(),
        note: note.map(str::to_string),
        recorded_by: Some("Admin".into()),
    };
    let pain = |value: f64, measured_at: &str| ReportMeasurement {
        variable_id: "pain".into(),
        label_key: "variables.pain.label".into(),
        label: "Dolor".into(),
        input_type: MeasurementInputType::Range,
        values: BTreeMap::from([("value".to_string(), value)]),
        components: vec![],
        validation: Some(ReportNumericRange {
            min: 1.0,
            max: 10.0,
        }),
        value: format!("{value:.0}"),
        unit: Some("/10".into()),
        measured_at: measured_at.into(),
        note: None,
        recorded_by: Some("Admin".into()),
    };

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
            trends: true,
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
            finalized: false,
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
            unrecorded: 0,
        },
        measurements: vec![
            bp(
                120.0,
                80.0,
                "2026-12-10T09:05",
                Some("Con *símbolos* # y _guiones_ [x] | `código` > cita \\ barra"),
            ),
            pain(7.0, "2026-12-11T10:00"),
            bp(130.0, 85.0, "2026-12-12T09:00", None),
            pain(5.0, "2026-12-13T10:00"),
        ],
        notes: vec![ReportNote {
            created_at: "2026-12-10T09:10".into(),
            text: "Nota con $ y [corchetes]\nsegunda línea".into(),
            recorded_by: Some("Admin".into()),
        }],
    }
}
