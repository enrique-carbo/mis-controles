//! Renderizador Markdown del informe (sin gráficos embebidos).

use crate::i18n::ReportTranslator;
use crate::model::ReportModel;
use crate::trends::build_trend_series;
use crate::{ExportError, format_plain_number, format_report_date, format_report_datetime};

/// Escapa caracteres con significado en Markdown y colapsa saltos de línea para
/// que una nota o nombre no pueda inyectar títulos, listas, tablas o HTML.
pub fn escape_markdown(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' | '#' | '*' | '_' | '[' | ']' | '|' | '`' | '>' | '~' | '<' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            '\r' => {}
            '\n' => escaped.push(' '),
            _ => escaped.push(ch),
        }
    }
    escaped
}

pub fn render_markdown(model: &ReportModel) -> Result<String, ExportError> {
    if !model.sections.any() {
        return Err(ExportError::EmptyReport);
    }
    let tr = ReportTranslator::new(model.language);
    let mut out = String::new();

    out.push_str(&format!("# {}\n\n", tr.t("report.title")));

    out.push_str(&format!(
        "**{}:** {}\n",
        tr.t("report.patient"),
        escape_markdown(&model.profile_name)
    ));
    if let Some(sex) = tr.sex_label(model.sex) {
        out.push_str(&format!("**{}:** {}\n", tr.t("profile.sex"), sex));
    }
    if let Some(birth_date) = &model.birth_date {
        out.push_str(&format!(
            "**{}:** {}\n",
            tr.t("report.birthDate"),
            format_report_date(birth_date)
        ));
    }
    out.push_str(&format!(
        "**{}:** {} – {}\n",
        tr.t("report.period"),
        format_report_date(&model.from_date),
        format_report_date(&model.to_date)
    ));
    out.push_str("\n---\n");

    if model.sections.medications {
        out.push_str(&format!("\n## {}\n\n", tr.t("report.headings.medications")));
        if model.medications.is_empty() {
            out.push_str(&format!("{}\n", tr.t("report.noMedications")));
        } else {
            for medication in &model.medications {
                let mut line = format!("- **{}**", escape_markdown(&medication.name));
                if let Some(dosage) = &medication.dosage {
                    line.push_str(&format!(" — {}", escape_markdown(dosage)));
                }
                line.push_str(&format!(
                    " · {}: {}",
                    tr.t("report.schedule"),
                    escape_markdown(&tr.format_schedule(&medication.schedule))
                ));
                if medication.finalized {
                    line.push_str(&format!(" · {}", escape_markdown(&tr.t("report.finalized"))));
                }
                out.push_str(&line);
                out.push('\n');

                let mut details = Vec::new();
                if let Some(instructions) = &medication.instructions {
                    details.push(format!(
                        "{}: {}",
                        tr.t("report.instructions"),
                        escape_markdown(instructions)
                    ));
                }
                if let Some(prescriber) = &medication.prescriber {
                    details.push(format!(
                        "{}: {}",
                        tr.t("report.prescriber"),
                        escape_markdown(prescriber)
                    ));
                }
                details.push(format!(
                    "{}: {}",
                    tr.t("report.start"),
                    format_report_date(&medication.start_date)
                ));
                if let Some(end_date) = &medication.end_date {
                    details.push(format!(
                        "{}: {}",
                        tr.t("report.end"),
                        format_report_date(end_date)
                    ));
                }
                out.push_str(&format!("  - {}\n", details.join(" · ")));
            }
        }
    }

    if model.sections.adherence {
        out.push_str(&format!("\n## {}\n\n", tr.t("report.headings.adherence")));
        out.push_str(&format!(
            "**{}:** {}% — {}: {}, {}: {}, {}: {}, {}: {}, {}: {}\n",
            tr.t("report.adherence"),
            model.adherence.adherence_percent(),
            tr.t("report.taken"),
            model.adherence.taken,
            tr.t("report.late"),
            model.adherence.late,
            tr.t("report.omitted"),
            model.adherence.omitted,
            tr.t("report.unrecorded"),
            model.adherence.unrecorded,
            tr.t("report.pending"),
            model.adherence.pending
        ));
        out.push('\n');
        if model.doses.is_empty() {
            out.push_str(&format!("{}\n", tr.t("report.noDoses")));
        } else {
            for dose in &model.doses {
                let mut line = format!(
                    "- **{}** — {} — {}",
                    format_report_datetime(&dose.scheduled_at),
                    escape_markdown(&dose.medication_name),
                    tr.status_label(dose.status)
                );
                if let Some(dose_amount) = &dose.dose {
                    line.push_str(&format!(" ({})", escape_markdown(dose_amount)));
                }
                if let Some(recorded_by) = &dose.recorded_by {
                    line.push_str(&format!(
                        " · {}: {}",
                        tr.t("report.recordedBy"),
                        escape_markdown(recorded_by)
                    ));
                }
                out.push_str(&line);
                out.push('\n');
            }
        }
    }

    if model.sections.measurements {
        out.push_str(&format!(
            "\n## {}\n\n",
            tr.t("report.headings.measurements")
        ));
        if model.measurements.is_empty() {
            out.push_str(&format!("{}\n", tr.t("report.noMeasurements")));
        } else {
            for measurement in &model.measurements {
                let label = tr.label(&measurement.label_key, &measurement.label);
                let mut line = format!(
                    "- **{}** — {}: {}",
                    format_report_datetime(&measurement.measured_at),
                    escape_markdown(&label),
                    escape_markdown(&measurement.value)
                );
                if let Some(unit) = &measurement.unit {
                    line.push_str(&format!(" {}", escape_markdown(unit)));
                }
                if let Some(recorded_by) = &measurement.recorded_by {
                    line.push_str(&format!(
                        " · {}: {}",
                        tr.t("report.recordedBy"),
                        escape_markdown(recorded_by)
                    ));
                }
                out.push_str(&line);
                out.push('\n');
                if let Some(note) = &measurement.note {
                    out.push_str(&format!(
                        "  - {}: {}\n",
                        tr.t("report.note"),
                        escape_markdown(note)
                    ));
                }
            }
        }
    }

    if model.sections.trends {
        out.push_str(&format!("\n## {}\n\n", tr.t("report.headings.trends")));
        let series = build_trend_series(&model.measurements, &tr);
        if series.is_empty() {
            out.push_str(&format!("{}\n", tr.t("report.noTrends")));
        } else {
            for item in &series {
                let mut heading = format!("### {}", escape_markdown(&item.label));
                if let Some(unit) = item.unit.as_deref().filter(|unit| !unit.trim().is_empty()) {
                    heading.push_str(&format!(" ({})", escape_markdown(unit)));
                }
                out.push_str(&heading);
                out.push_str("\n\n");
                out.push_str(&format!(
                    "**{}:** {} · **{}:** {} · **{}:** {} · **{}:** {} · **{}:** {}\n\n",
                    tr.t("report.stats.min"),
                    format_plain_number(item.min),
                    tr.t("report.stats.max"),
                    format_plain_number(item.max),
                    tr.t("report.stats.latest"),
                    format_plain_number(item.latest),
                    tr.t("report.stats.average"),
                    format_plain_number(item.average),
                    tr.t("report.stats.points"),
                    item.total_points
                ));
                out.push_str(&format!(
                    "| {} | {} | {} |\n| --- | ---: | --- |\n",
                    tr.t("report.date"),
                    tr.t("report.value"),
                    tr.t("report.unit")
                ));
                let unit_cell = item
                    .unit
                    .as_deref()
                    .filter(|unit| !unit.trim().is_empty())
                    .map(escape_markdown)
                    .unwrap_or_else(|| "—".to_string());
                for point in &item.points {
                    out.push_str(&format!(
                        "| {} | {} | {} |\n",
                        format_report_datetime(&point.measured_at),
                        format_plain_number(point.value),
                        unit_cell
                    ));
                }
                out.push('\n');
            }
        }
    }

    if model.sections.notes {
        out.push_str(&format!("\n## {}\n\n", tr.t("report.headings.notes")));
        if model.notes.is_empty() {
            out.push_str(&format!("{}\n", tr.t("report.noNotes")));
        } else {
            for note in &model.notes {
                let mut line = format!(
                    "- **{}** — {}",
                    format_report_datetime(&note.created_at),
                    escape_markdown(&note.text)
                );
                if let Some(recorded_by) = &note.recorded_by {
                    line.push_str(&format!(
                        " · {}: {}",
                        tr.t("report.recordedBy"),
                        escape_markdown(recorded_by)
                    ));
                }
                out.push_str(&line);
                out.push('\n');
            }
        }
    }

    out.push_str("\n---\n\n");
    out.push_str(&format!(
        "_{}_\n",
        escape_markdown(&tr.t("report.disclaimer"))
    ));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ReportLanguage;
    use crate::fixtures::sample_model;
    use crate::model::ReportSections;

    #[test]
    fn renders_spanish_and_english_markdown() {
        let es = render_markdown(&sample_model(ReportLanguage::Es)).unwrap();
        assert!(es.contains("# Informe de MisControles"));
        assert!(es.contains("## Medicación"));
        assert!(!es.contains("Horas"));
        assert!(es.contains("Diaria · 09:00, 21:00"));
        assert!(es.contains("Presión Arterial"));
        assert!(es.contains("Tomada"));
        assert!(es.contains("Registrado por: Admin"));
        assert!(es.contains("sin registro: 0"));

        let en = render_markdown(&sample_model(ReportLanguage::En)).unwrap();
        assert!(en.contains("# MisControles Report"));
        assert!(en.contains("## Medications"));
        assert!(en.contains("## Medication administered"));
        assert!(en.contains("Daily · 09:00, 21:00"));
        assert!(en.contains("Blood Pressure"));
        assert!(en.contains("Taken"));
        assert!(en.contains("Recorded by: Admin"));
        assert!(en.contains("not recorded: 0"));
        assert!(en.contains("Female"));
        assert!(!en.contains("Presión Arterial"));
    }

    #[test]
    fn marks_finalized_medications() {
        let mut model = sample_model(ReportLanguage::Es);
        model.medications[0].finalized = true;
        let md = render_markdown(&model).unwrap();
        assert!(md.contains("· Finalizado"));

        let mut model = sample_model(ReportLanguage::En);
        model.medications[0].finalized = true;
        let md = render_markdown(&model).unwrap();
        assert!(md.contains("· Finished"));
    }

    #[test]
    fn escapes_markdown_syntax_and_newlines() {
        assert_eq!(
            escape_markdown("# *a* _b_ [c] | `d` > e \\ f\n## g"),
            "\\# \\*a\\* \\_b\\_ \\[c\\] \\| \\`d\\` \\> e \\\\ f \\#\\# g"
        );
        let md = render_markdown(&sample_model(ReportLanguage::Es)).unwrap();
        assert!(md.contains("Paciente \\#1 \\*prueba\\*"));
        assert!(md.contains("Con \\*símbolos\\* \\# y \\_guiones\\_"));
        assert!(md.contains("Nota con $ y \\[corchetes\\] segunda línea"));
        assert!(!md.contains("\n## g"));
    }

    #[test]
    fn omits_unselected_sections_and_never_embeds_graphics() {
        let mut model = sample_model(ReportLanguage::En);
        model.sections = ReportSections {
            medications: false,
            adherence: false,
            measurements: false,
            trends: false,
            notes: true,
        };
        let md = render_markdown(&model).unwrap();
        assert!(!md.contains("## Medications"));
        assert!(!md.contains("## Medication administered"));
        assert!(!md.contains("## Measurements"));
        assert!(md.contains("## Notes"));
        assert!(!md.contains("!["));
        assert!(!md.contains("<svg"));
        assert!(!md.contains("data:image"));
    }

    #[test]
    fn renders_trend_tables_without_images_or_graphics() {
        let es = render_markdown(&sample_model(ReportLanguage::Es)).unwrap();
        assert!(es.contains("## Tendencias"));
        assert!(es.contains("### Presión Arterial · Sistólica (mmHg)"));
        assert!(es.contains("### Presión Arterial · Diastólica (mmHg)"));
        assert!(es.contains("### Dolor (/10)"));
        assert!(es.contains("| Fecha | Valor | Unidad |"));
        assert!(es.contains("| 10/12/2026 09:05 | 120 | mmHg |"));
        assert!(es.contains("| 13/12/2026 10:00 | 5 | /10 |"));
        assert!(es.contains("Promedio"));

        let en = render_markdown(&sample_model(ReportLanguage::En)).unwrap();
        assert!(en.contains("## Trends"));
        assert!(en.contains("### Blood Pressure · Systolic (mmHg)"));
        assert!(en.contains("| Date | Value | Unit |"));
        assert!(en.contains("Average"));

        for markdown in [es, en] {
            assert!(!markdown.contains("!["));
            assert!(!markdown.contains("<svg"));
            assert!(!markdown.contains("data:image"));
        }
    }

    #[test]
    fn constant_height_is_not_rendered_as_trend() {
        use crate::fixtures::sample_model;
        use mc_domain::MeasurementInputType;

        let mut model = sample_model(ReportLanguage::Es);
        model.sections = ReportSections {
            medications: false,
            adherence: false,
            measurements: false,
            trends: true,
            notes: false,
        };
        let components = vec![];
        model.measurements = ["2026-12-10T09:00", "2026-12-12T09:00"]
            .into_iter()
            .map(|measured_at| crate::ReportMeasurement {
                variable_id: "height".into(),
                label_key: "variables.height.label".into(),
                label: "Talla".into(),
                input_type: MeasurementInputType::Number,
                values: [("value".to_string(), 170.0)].into_iter().collect(),
                components: components.clone(),
                validation: None,
                value: "170".into(),
                unit: Some("cm".into()),
                measured_at: measured_at.into(),
                note: None,
                recorded_by: None,
            })
            .collect();
        let md = render_markdown(&model).unwrap();
        assert!(md.contains("Sin datos suficientes para gráficos de tendencia."));
        assert!(!md.contains("### Talla"));
        assert!(!md.contains("| Fecha | Valor | Unidad |"));
    }

    #[test]
    fn rejects_a_report_without_sections() {
        let mut model = sample_model(ReportLanguage::Es);
        model.sections = ReportSections {
            medications: false,
            adherence: false,
            measurements: false,
            trends: false,
            notes: false,
        };
        assert!(matches!(
            render_markdown(&model),
            Err(ExportError::EmptyReport)
        ));
    }
}
