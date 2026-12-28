use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use mc_domain::{AdherenceSummary, EventPayloadData, EventType, Profile, Role, derive_dose_slots};
use mc_export::{
    ReportDose, ReportLanguage, ReportMeasurement, ReportMeasurementComponent, ReportMedication,
    ReportModel, ReportNote, ReportNumericRange, ReportSections, render_markdown, render_pdf,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, State};
use uuid::Uuid;

use crate::error::CommandError;
use crate::state::{AppState, Session, require_role, vault_paths};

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
    pub trends: bool,
    #[serde(default = "default_true")]
    pub notes: bool,
}

fn default_true() -> bool {
    true
}

fn default_language() -> String {
    "es".to_string()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReportInput {
    pub from: String,
    pub to: String,
    pub sections: ExportSectionsInput,
    #[serde(default = "default_language")]
    pub language: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReportFile {
    pub path: String,
    pub filename: String,
    pub size_bytes: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReportResult {
    pub pdf: ExportReportFile,
    pub markdown: ExportReportFile,
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate, CommandError> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| CommandError::new("invalid_date", format!("{field} inválida")))
}

fn parse_language(value: &str) -> Result<ReportLanguage, CommandError> {
    ReportLanguage::from_code(value)
        .ok_or_else(|| CommandError::new("validation_error", "idioma de informe inválido"))
}

fn iso_date(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

fn iso_datetime_local(dt: DateTime<Utc>, tz: Tz) -> String {
    dt.with_timezone(&tz).format("%Y-%m-%dT%H:%M").to_string()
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

#[allow(clippy::too_many_arguments)]
fn build_report_model(
    profile: &Profile,
    members: &HashMap<Uuid, String>,
    medications: &[mc_domain::Medication],
    events: &[mc_domain::Event],
    from: NaiveDate,
    to: NaiveDate,
    sections: ReportSections,
    language: ReportLanguage,
) -> ReportModel {
    let membership_name = |id: Uuid| members.get(&id).cloned();

    let today_local = Utc::now()
        .with_timezone(&profile.timezone)
        .date_naive();
    let report_medications = medications
        .iter()
        .map(|medication| ReportMedication {
            name: medication.name.clone(),
            dosage: medication.dosage.clone(),
            schedule: medication.schedule.clone(),
            instructions: medication.instructions.clone(),
            prescriber: medication.prescriber.clone(),
            start_date: iso_date(medication.start_date),
            end_date: medication.end_date.map(iso_date),
            finalized: medication.archived_at.is_some()
                || medication.end_date.is_some_and(|end| end < today_local),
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
                .unwrap_or_else(|| "—".to_string()),
            scheduled_at: iso_datetime_local(slot.scheduled_at, profile.timezone),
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
                        variable_id: data.variable_id.clone(),
                        label_key: data.snapshot.label_key.clone(),
                        label: data.snapshot.label.clone(),
                        input_type: data.snapshot.input_type,
                        values: data.values.clone(),
                        components: data
                            .snapshot
                            .sub_fields
                            .iter()
                            .map(|sub| ReportMeasurementComponent {
                                key: sub.key.clone(),
                                label_key: sub.label_key.clone(),
                                label: sub.label.clone(),
                                unit: sub.unit.clone(),
                            })
                            .collect(),
                        validation: data.snapshot.validation.as_ref().map(|range| {
                            ReportNumericRange {
                                min: range.min,
                                max: range.max,
                            }
                        }),
                        value,
                        unit,
                        measured_at: iso_datetime_local(data.measured_at, profile.timezone),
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
                        created_at: iso_datetime_local(event.created_at, profile.timezone),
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
        language,
        profile_name: profile.display_name.clone(),
        sex: profile.sex,
        birth_date: profile.birth_date.map(iso_date),
        from_date: iso_date(from),
        to_date: iso_date(to),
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

fn output_dir<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, CommandError> {
    match app.path().download_dir() {
        Ok(dir) => Ok(dir),
        Err(_) => {
            let paths = vault_paths(app)?;
            let base = paths
                .database
                .parent()
                .map(|parent| parent.to_path_buf())
                .unwrap_or_else(|| PathBuf::from("."));
            Ok(base.join("exports"))
        }
    }
}

pub(crate) fn write_export_files(
    output_dir: &Path,
    model: &ReportModel,
) -> Result<ExportReportResult, CommandError> {
    let pdf_bytes =
        render_pdf(model).map_err(|error| CommandError::new("export_error", error.to_string()))?;
    let markdown = render_markdown(model)
        .map_err(|error| CommandError::new("export_error", error.to_string()))?;
    let markdown_bytes = markdown.into_bytes();

    std::fs::create_dir_all(output_dir)?;
    let base = format!(
        "informe-miscontroles-{}-a-{}",
        model.from_date, model.to_date
    );
    let pdf_filename = format!("{base}.pdf");
    let markdown_filename = format!("{base}.md");
    let pdf_path = output_dir.join(&pdf_filename);
    let markdown_path = output_dir.join(&markdown_filename);
    std::fs::write(&pdf_path, &pdf_bytes)?;
    std::fs::write(&markdown_path, &markdown_bytes)?;

    Ok(ExportReportResult {
        pdf: ExportReportFile {
            path: pdf_path.to_string_lossy().to_string(),
            filename: pdf_filename,
            size_bytes: pdf_bytes.len(),
        },
        markdown: ExportReportFile {
            path: markdown_path.to_string_lossy().to_string(),
            filename: markdown_filename,
            size_bytes: markdown_bytes.len(),
        },
    })
}

pub(crate) async fn export_report_for_session(
    session: &Session,
    input: ExportReportInput,
    output_dir: &Path,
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
        trends: input.sections.trends,
        notes: input.sections.notes,
    };
    if !sections.any() {
        return Err(CommandError::new(
            "empty_sections",
            "seleccioná al menos una sección para exportar",
        ));
    }
    let language = parse_language(&input.language)?;
    // Sólo un Admin activo puede generar informes PDF/Markdown.
    require_role(session, &[Role::Admin])?;

    let profile = &session.profile;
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
        profile,
        &members,
        &medications,
        &events,
        from,
        to,
        sections,
        language,
    );
    write_export_files(output_dir, &model)
}

#[tauri::command]
pub async fn export_report<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    input: ExportReportInput,
) -> Result<ExportReportResult, CommandError> {
    let output_dir = output_dir(&app)?;
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    export_report_for_session(session, input, &output_dir).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    use chrono::{NaiveTime, TimeZone};
    use chrono_tz::America::Argentina::Buenos_Aires;
    use mc_db::Database;
    use mc_domain::{
        DEFAULT_TOLERANCE_MINUTES, Event, EventPayload, EventPayloadData, MeasurementData,
        MeasurementInputType, MeasurementSnapshot, Medication, MedicationSchedule, Member, Profile,
        ScheduledDose, Sex, SubFieldSnapshot,
    };
    use zeroize::Zeroizing;

    fn sections(
        medications: bool,
        adherence: bool,
        measurements: bool,
        trends: bool,
        notes: bool,
    ) -> ExportSectionsInput {
        ExportSectionsInput {
            medications,
            adherence,
            measurements,
            trends,
            notes,
        }
    }

    fn input(
        from: &str,
        to: &str,
        sections: ExportSectionsInput,
        language: &str,
    ) -> ExportReportInput {
        ExportReportInput {
            from: from.into(),
            to: to.into(),
            sections,
            language: language.into(),
        }
    }

    async fn seed_export_vault(dir: &Path, role: Role) -> Session {
        let dek = [11u8; 32];
        let db = Database::open(dir.join("miscontroles.db"), &dek)
            .await
            .unwrap();
        let created_at = Utc.with_ymd_and_hms(2026, 12, 18, 12, 0, 0).unwrap();
        let profile = Profile {
            id: Uuid::now_v7(),
            display_name: "Paciente Export".into(),
            timezone: Buenos_Aires,
            sex: Some(Sex::Female),
            birth_date: Some(NaiveDate::from_ymd_opt(1960, 5, 12).unwrap()),
            created_at,
        };
        let member = Member {
            id: Uuid::now_v7(),
            display_name: if role == Role::Viewer {
                "Lector".into()
            } else {
                "Admin".into()
            },
            role,
            revoked_at: None,
            created_at,
        };
        db.insert_profile(&profile).await.unwrap();
        db.insert_member(&member).await.unwrap();

        let medication = Medication {
            id: Uuid::now_v7(),
            profile_id: profile.id,
            name: "Enalapril".into(),
            dosage: Some("10 mg".into()),
            schedule: MedicationSchedule::Daily {
                times: vec![ScheduledDose {
                    time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                    dose: None,
                }],
            },
            timezone: Buenos_Aires,
            start_date: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            end_date: None,
            prescriber: Some("Dra. Pérez".into()),
            instructions: Some("con comida".into()),
            tolerance_minutes: DEFAULT_TOLERANCE_MINUTES,
            color: None,
            is_temporary: false,
            archived_at: None,
            revisions: vec![],
        };
        db.save_medication(&medication).await.unwrap();

        let scheduled_at = Utc.with_ymd_and_hms(2026, 12, 10, 12, 0, 0).unwrap();
        let dose_event = Event::medication_taken(
            &medication,
            scheduled_at,
            scheduled_at,
            member.id,
            created_at,
        )
        .unwrap();
        db.insert_event(&dose_event).await.unwrap();

        let measurement = MeasurementData {
            variable_id: "blood_pressure".into(),
            values: BTreeMap::from([("sys".to_string(), 120.0), ("dia".to_string(), 80.0)]),
            measured_at: Utc.with_ymd_and_hms(2026, 12, 10, 12, 5, 0).unwrap(),
            context: None,
            note: Some("Con *símbolos* en nota".into()),
            snapshot: MeasurementSnapshot {
                variable_id: "blood_pressure".into(),
                label_key: "variables.blood_pressure.label".into(),
                label: "Presión Arterial".into(),
                unit: None,
                input_type: MeasurementInputType::Composite,
                validation: None,
                sub_fields: vec![
                    SubFieldSnapshot {
                        key: "sys".into(),
                        label_key: "variables.blood_pressure.sys".into(),
                        label: "Sistólica".into(),
                        unit: Some("mmHg".into()),
                        validation: None,
                    },
                    SubFieldSnapshot {
                        key: "dia".into(),
                        label_key: "variables.blood_pressure.dia".into(),
                        label: "Diastólica".into(),
                        unit: Some("mmHg".into()),
                        validation: None,
                    },
                ],
            },
        };
        let measurement_event =
            Event::measurement(profile.id, member.id, measurement.clone(), created_at).unwrap();
        db.insert_event(&measurement_event).await.unwrap();

        let mut second_measurement = measurement;
        second_measurement.values =
            BTreeMap::from([("sys".to_string(), 130.0), ("dia".to_string(), 85.0)]);
        second_measurement.measured_at = Utc.with_ymd_and_hms(2026, 12, 12, 12, 0, 0).unwrap();
        second_measurement.note = None;
        let second_event =
            Event::measurement(profile.id, member.id, second_measurement, created_at).unwrap();
        db.insert_event(&second_event).await.unwrap();

        // Medición fuera del rango solicitado (30/11): no debe aparecer.
        let outside = MeasurementData {
            variable_id: "glucose".into(),
            values: BTreeMap::from([("value".to_string(), 110.0)]),
            measured_at: Utc.with_ymd_and_hms(2026, 11, 30, 12, 0, 0).unwrap(),
            context: None,
            note: None,
            snapshot: MeasurementSnapshot {
                variable_id: "glucose".into(),
                label_key: "variables.glucose.label".into(),
                label: "Glucemia".into(),
                unit: Some("mg/dL".into()),
                input_type: MeasurementInputType::Number,
                validation: None,
                sub_fields: vec![],
            },
        };
        let outside_event = Event::measurement(profile.id, member.id, outside, created_at).unwrap();
        db.insert_event(&outside_event).await.unwrap();

        let note_event = Event {
            id: Uuid::now_v7(),
            profile_id: profile.id,
            event_type: EventType::Note,
            scheduled_at: None,
            administered_at: None,
            status: None,
            recorded_by: member.id,
            created_at: Utc.with_ymd_and_hms(2026, 12, 10, 13, 0, 0).unwrap(),
            corrects_event_id: None,
            payload: EventPayload::new(EventPayloadData::Note {
                text: "Nota de export".into(),
            }),
        };
        db.insert_event(&note_event).await.unwrap();

        Session {
            db,
            profile,
            member,
            dek: Zeroizing::new(dek),
        }
    }

    #[tokio::test]
    async fn admin_can_export_pdf_and_markdown_in_requested_language() {
        let vault_dir = tempfile::tempdir().unwrap();
        let out_dir = tempfile::tempdir().unwrap();
        let session = seed_export_vault(vault_dir.path(), Role::Admin).await;

        let result = export_report_for_session(
            &session,
            input(
                "2026-12-01",
                "2026-12-15",
                sections(true, true, true, true, true),
                "en",
            ),
            out_dir.path(),
        )
        .await
        .unwrap();

        assert_eq!(
            result.pdf.filename,
            "informe-miscontroles-2026-12-01-a-2026-12-15.pdf"
        );
        assert_eq!(
            result.markdown.filename,
            "informe-miscontroles-2026-12-01-a-2026-12-15.md"
        );
        let pdf_bytes = std::fs::read(&result.pdf.path).unwrap();
        assert!(pdf_bytes.starts_with(b"%PDF-"));
        assert_eq!(result.pdf.size_bytes, pdf_bytes.len());

        let md = std::fs::read_to_string(&result.markdown.path).unwrap();
        assert_eq!(result.markdown.size_bytes, md.len());
        assert!(md.contains("# MisControles Report"));
        assert!(md.contains("## Medications"));
        assert!(md.contains("Daily · 09:00"));
        assert!(md.contains("Blood Pressure"));
        assert!(md.contains("Taken"));
        assert!(md.contains("Recorded by: Admin"));
        assert!(md.contains("Nota de export"));
        assert!(md.contains("## Trends"));
        assert!(md.contains("### Blood Pressure · Systolic (mmHg)"));
        assert!(md.contains("| Date | Value | Unit |"));
        assert!(md.contains("| 12/12/2026 09:00 | 130 | mmHg |"));
        // La medición del 30/11 queda fuera del rango 01–15/12.
        assert!(!md.contains("Glucemia"));
        assert!(!md.contains("110"));

        session.db.close().await;
    }

    #[tokio::test]
    async fn respects_selected_sections_and_spanish_language() {
        let vault_dir = tempfile::tempdir().unwrap();
        let out_dir = tempfile::tempdir().unwrap();
        let session = seed_export_vault(vault_dir.path(), Role::Admin).await;

        let result = export_report_for_session(
            &session,
            input(
                "2026-12-01",
                "2026-12-15",
                sections(false, false, false, false, true),
                "es",
            ),
            out_dir.path(),
        )
        .await
        .unwrap();
        let md = std::fs::read_to_string(&result.markdown.path).unwrap();
        assert!(md.contains("# Informe de MisControles"));
        assert!(md.contains("## Notas"));
        assert!(md.contains("Nota de export"));
        assert!(!md.contains("## Medicación"));
        assert!(!md.contains("## Mediciones"));
        assert!(!md.contains("## Tendencias"));
        assert!(!md.contains("Enalapril"));
        assert!(std::path::Path::new(&result.pdf.path).exists());

        let out_dir_es = tempfile::tempdir().unwrap();
        let result = export_report_for_session(
            &session,
            input(
                "2026-12-01",
                "2026-12-15",
                sections(false, false, true, false, false),
                "es",
            ),
            out_dir_es.path(),
        )
        .await
        .unwrap();
        let md = std::fs::read_to_string(&result.markdown.path).unwrap();
        assert!(md.contains("Presión Arterial"));
        assert!(md.contains("120/80"));
        assert!(!md.contains("Blood Pressure"));

        session.db.close().await;
    }

    #[tokio::test]
    async fn rejects_invalid_range_empty_sections_and_language() {
        let vault_dir = tempfile::tempdir().unwrap();
        let out_dir = tempfile::tempdir().unwrap();
        let session = seed_export_vault(vault_dir.path(), Role::Admin).await;

        let error = export_report_for_session(
            &session,
            input(
                "2026-12-15",
                "2026-12-01",
                sections(true, true, true, true, true),
                "en",
            ),
            out_dir.path(),
        )
        .await
        .unwrap_err();
        assert_eq!(error.code, "invalid_range");

        let error = export_report_for_session(
            &session,
            input(
                "2026-12-01",
                "2026-12-15",
                sections(false, false, false, false, false),
                "en",
            ),
            out_dir.path(),
        )
        .await
        .unwrap_err();
        assert_eq!(error.code, "empty_sections");

        let error = export_report_for_session(
            &session,
            input(
                "2026-12-01",
                "2026-12-15",
                sections(true, true, true, true, true),
                "fr",
            ),
            out_dir.path(),
        )
        .await
        .unwrap_err();
        assert_eq!(error.code, "validation_error");

        session.db.close().await;
    }

    #[tokio::test]
    async fn editor_and_viewer_cannot_export_reports() {
        for role in [Role::Editor, Role::Viewer] {
            let vault_dir = tempfile::tempdir().unwrap();
            let out_dir = tempfile::tempdir().unwrap();
            let session = seed_export_vault(vault_dir.path(), role).await;
            let error = export_report_for_session(
                &session,
                input(
                    "2026-12-01",
                    "2026-12-15",
                    sections(true, true, true, true, true),
                    "es",
                ),
                out_dir.path(),
            )
            .await
            .unwrap_err();
            assert_eq!(error.code, "forbidden");
            assert_eq!(std::fs::read_dir(out_dir.path()).unwrap().count(), 0);
            session.db.close().await;
        }
    }
}
