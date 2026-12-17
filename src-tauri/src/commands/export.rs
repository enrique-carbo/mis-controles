use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use mc_domain::{
    derive_dose_slots, AdherenceSummary, EventType, EventPayloadData, Profile, Sex,
};
use mc_export::{
    render_pdf, ReportDose, ReportMeasurement, ReportMedication, ReportModel, ReportNote,
    ReportSections,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, State};
use uuid::Uuid;

use crate::error::CommandError;
use crate::state::{vault_paths, AppState};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSectionsInput {
    #[serde(default = "default_true")]
    pub medications: bool,
    #[serde(default = "default_true")]
    pub adherence: bool,
    #[serde(default = "default_true")]
    pub measurements: bool,
    #[serde(default = "default_true")]
    pub notes: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReportInput {
    pub from: String,
    pub to: String,
    pub sections: ExportSectionsInput,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReportResult {
    pub path: String,
    pub filename: String,
    pub size_bytes: usize,
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate, CommandError> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| CommandError::new("invalid_date", format!("{field} inválida")))
}

fn format_date(date: NaiveDate) -> String {
    date.format("%d/%m/%Y").to_string()
}

fn format_datetime_local(dt: DateTime<Utc>, tz: Tz) -> String {
    dt.with_timezone(&tz)
        .format("%d/%m/%Y %H:%M")
        .to_string()
}

fn sex_label(sex: Option<Sex>) -> Option<String> {
    sex.map(|sex| match sex {
        Sex::Male => "Hombre".to_string(),
        Sex::Female => "Mujer".to_string(),
        Sex::Other => "Otro".to_string(),
    })
}

fn format_plain_number(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    }
}

fn build_report_model(
    profile: &Profile,
    members: &HashMap<Uuid, String>,
    medications: &[mc_domain::Medication],
    events: &[mc_domain::Event],
    from: NaiveDate,
    to: NaiveDate,
    sections: ReportSections,
) -> ReportModel {
    let membership_name = |id: Uuid| members.get(&id).cloned();

    let report_medications = medications
        .iter()
        .map(|medication| ReportMedication {
            name: medication.name.clone(),
            dosage: medication.dosage.clone(),
            schedule: medication.schedule_summary(),
            instructions: medication.instructions.clone(),
            prescriber: medication.prescriber.clone(),
            start_date: format_date(medication.start_date),
            end_date: medication.end_date.map(format_date),
        })
        .collect();

    let slots = derive_dose_slots(medications, events, from, to, Utc::now());
    let adherence = AdherenceSummary::from_slots(&slots);
    let medication_names: HashMap<Uuid, String> = medications
        .iter()
        .map(|medication| (medication.id, medication.name.clone()))
        .collect();
    let report_doses = slots
        .iter()
        .map(|slot| ReportDose {
            medication_name: medication_names
                .get(&slot.medication_id)
                .cloned()
                .unwrap_or_else(|| "Medicamento".to_string()),
            scheduled_at: format_datetime_local(slot.scheduled_at, profile.timezone),
            status: slot.status,
            dose: slot.expected_dose.clone(),
            recorded_by: slot.recorded_by.and_then(membership_name),
        })
        .collect();

    let mut report_measurements: Vec<(DateTime<Utc>, ReportMeasurement)> = Vec::new();
    let mut report_notes: Vec<(DateTime<Utc>, ReportNote)> = Vec::new();

    for event in events {
        let local_date = |dt: DateTime<Utc>| dt.with_timezone(&profile.timezone).date_naive();
        match (&event.event_type, &event.payload.data) {
            (EventType::Measurement, EventPayloadData::Measurement(data)) => {
                let date = local_date(data.measured_at);
                if date < from || date > to {
                    continue;
                }
                let (value, unit) = if !data.snapshot.sub_fields.is_empty() {
                    let parts = data
                        .snapshot
                        .sub_fields
                        .iter()
                        .map(|sub| {
                            data.values
                                .get(&sub.key)
                                .map(|value| format_plain_number(*value))
                                .unwrap_or_else(|| "—".to_string())
                        })
                        .collect::<Vec<_>>();
                    (
                        parts.join("/"),
                        data.snapshot
                            .sub_fields
                            .first()
                            .and_then(|sub| sub.unit.clone())
                            .or_else(|| data.snapshot.unit.clone()),
                    )
                } else {
                    (
                        data.values
                            .get("value")
                            .map(|value| format_plain_number(*value))
                            .unwrap_or_else(|| "—".to_string()),
                        data.snapshot.unit.clone(),
                    )
                };
                report_measurements.push((
                    data.measured_at,
                    ReportMeasurement {
                        label: data.snapshot.label.clone(),
                        value,
                        unit,
                        measured_at: format_datetime_local(data.measured_at, profile.timezone),
                        note: data.note.clone(),
                        recorded_by: membership_name(event.recorded_by),
                    },
                ));
            }
            (EventType::Note, EventPayloadData::Note { text }) => {
                let date = local_date(event.created_at);
                if date < from || date > to {
                    continue;
                }
                report_notes.push((
                    event.created_at,
                    ReportNote {
                        created_at: format_datetime_local(event.created_at, profile.timezone),
                        text: text.clone(),
                        recorded_by: membership_name(event.recorded_by),
                    },
                ));
            }
            _ => {}
        }
    }
    report_measurements.sort_by_key(|(when, _)| *when);
    report_notes.sort_by_key(|(when, _)| *when);

    ReportModel {
        profile_name: profile.display_name.clone(),
        sex_label: sex_label(profile.sex),
        birth_date: profile.birth_date.map(format_date),
        from_date: format_date(from),
        to_date: format_date(to),
        sections,
        medications: report_medications,
        doses: report_doses,
        adherence,
        measurements: report_measurements
            .into_iter()
            .map(|(_, item)| item)
            .collect(),
        notes: report_notes.into_iter().map(|(_, item)| item).collect(),
    }
}

#[tauri::command]
pub async fn export_report_pdf<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    input: ExportReportInput,
) -> Result<ExportReportResult, CommandError> {
    let from = parse_date(&input.from, "fecha desde")?;
    let to = parse_date(&input.to, "fecha hasta")?;
    if to < from {
        return Err(CommandError::new(
            "invalid_range",
            "la fecha hasta no puede ser anterior a la fecha desde",
        ));
    }
    let sections = ReportSections {
        medications: input.sections.medications,
        adherence: input.sections.adherence,
        measurements: input.sections.measurements,
        notes: input.sections.notes,
    };
    if !sections.any() {
        return Err(CommandError::new(
            "empty_sections",
            "seleccioná al menos una sección para exportar",
        ));
    }

    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;

    let profile = session.profile.clone();
    let members: HashMap<Uuid, String> = session
        .db
        .list_members()
        .await?
        .into_iter()
        .map(|member| (member.id, member.display_name))
        .collect();
    let medications = session.db.list_medications(profile.id).await?;
    let events = session.db.list_events(profile.id).await?;
    let model = build_report_model(
        &profile,
        &members,
        &medications,
        &events,
        from,
        to,
        sections,
    );
    let pdf_bytes = render_pdf(&model).map_err(|error| CommandError::new("export_error", error.to_string()))?;

    let filename = format!(
        "informe-miscontroles-{}-a-{}.pdf",
        from.format("%Y-%m-%d"),
        to.format("%Y-%m-%d")
    );
    let output_dir = match app.path().download_dir() {
        Ok(dir) => dir,
        Err(_) => {
            let paths = vault_paths(&app)?;
            let base = paths
                .database
                .parent()
                .map(|parent| parent.to_path_buf())
                .unwrap_or_else(|| std::path::PathBuf::from("."));
            base.join("exports")
        }
    };
    std::fs::create_dir_all(&output_dir)?;
    let path = output_dir.join(&filename);
    std::fs::write(&path, &pdf_bytes)?;

    Ok(ExportReportResult {
        path: path.to_string_lossy().to_string(),
        filename,
        size_bytes: pdf_bytes.len(),
    })
}
