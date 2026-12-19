//! Modelo semántico del informe, independiente de la plantilla de salida.

use mc_domain::{AdherenceSummary, DoseSlotStatus, MedicationSchedule, Sex};

use crate::i18n::ReportLanguage;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportSections {
    pub medications: bool,
    pub adherence: bool,
    pub measurements: bool,
    pub notes: bool,
}

impl ReportSections {
    pub fn any(&self) -> bool {
        self.medications || self.adherence || self.measurements || self.notes
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportMedication {
    pub name: String,
    pub dosage: Option<String>,
    pub schedule: MedicationSchedule,
    pub instructions: Option<String>,
    pub prescriber: Option<String>,
    /// Fecha ISO `YYYY-MM-DD`.
    pub start_date: String,
    /// Fecha ISO `YYYY-MM-DD`.
    pub end_date: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportDose {
    pub medication_name: String,
    /// Fecha/hora local ISO `YYYY-MM-DDTHH:MM`.
    pub scheduled_at: String,
    pub status: DoseSlotStatus,
    pub dose: Option<String>,
    pub recorded_by: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportMeasurement {
    pub variable_id: String,
    pub label_key: String,
    /// Label del snapshot; se usa sólo como fallback si falta la clave i18n.
    pub label: String,
    pub value: String,
    pub unit: Option<String>,
    /// Fecha/hora local ISO `YYYY-MM-DDTHH:MM`.
    pub measured_at: String,
    pub note: Option<String>,
    pub recorded_by: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportNote {
    /// Fecha/hora local ISO `YYYY-MM-DDTHH:MM`.
    pub created_at: String,
    pub text: String,
    pub recorded_by: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportModel {
    pub language: ReportLanguage,
    pub profile_name: String,
    pub sex: Option<Sex>,
    /// Fecha ISO `YYYY-MM-DD`.
    pub birth_date: Option<String>,
    /// Fecha ISO `YYYY-MM-DD`.
    pub from_date: String,
    /// Fecha ISO `YYYY-MM-DD`.
    pub to_date: String,
    pub sections: ReportSections,
    pub medications: Vec<ReportMedication>,
    pub doses: Vec<ReportDose>,
    pub adherence: AdherenceSummary,
    pub measurements: Vec<ReportMeasurement>,
    pub notes: Vec<ReportNote>,
}
