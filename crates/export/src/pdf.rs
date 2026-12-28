//! Renderizador PDF con Typst: plantilla localizada, sin metadatos.

use std::collections::HashMap;
use std::path::PathBuf;

use chrono::{Datelike, Timelike, Utc};
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Smart};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, pdf};

use crate::charts::render_trend_svg;
use crate::i18n::ReportTranslator;
use crate::model::ReportModel;
use crate::trends::build_trend_series;
use crate::{ExportError, format_plain_number, format_report_date, format_report_datetime};

const FONT_BYTES: &[u8] = include_bytes!("../assets/LiberationSans-Regular.ttf");
const FONT_FAMILY: &str = "Liberation Sans";

fn build_typst_document(model: &ReportModel) -> (String, Vec<(String, String)>) {
    let tr = ReportTranslator::new(model.language);
    let mut out = String::new();
    out.push_str("#set page(paper: \"a4\", margin: 1.4cm)\n");
    out.push_str(&format!(
        "#set text(font: \"{}\", size: 9.5pt, lang: \"{}\")\n",
        FONT_FAMILY,
        model.language.code()
    ));
    out.push_str("#set par(leading: 0.65em)\n");
    out.push_str("#let heading(body) = text(size: 13pt, weight: \"bold\", body)\n");
    out.push_str("#let subheading(body) = text(size: 10.5pt, weight: \"bold\", body)\n");
    out.push_str("#let hr = line(length: 100%, stroke: 0.5pt + luma(190))\n");
    out.push_str("#let muted(body) = text(size: 8.5pt, fill: luma(90), body)\n\n");

    out.push_str(&format!(
        "#text(size: 17pt, weight: \"bold\")[{}]\n",
        tr.t("report.title")
    ));
    out.push_str(&format!(
        "#v(2pt)\n#subheading[{}]\n",
        escape_typst(&model.profile_name)
    ));
    let mut meta_parts = Vec::new();
    if let Some(sex) = tr.sex_label(model.sex) {
        meta_parts.push(escape_typst(&sex));
    }
    if let Some(birth) = &model.birth_date {
        meta_parts.push(format!(
            "{}: {}",
            tr.t("report.birthDate"),
            escape_typst(&format_report_date(birth))
        ));
    }
    meta_parts.push(format!(
        "{}: {} – {}",
        tr.t("report.period"),
        escape_typst(&format_report_date(&model.from_date)),
        escape_typst(&format_report_date(&model.to_date))
    ));
    out.push_str(&format!("#muted[{}]\n", meta_parts.join(" · ")));
    out.push_str("#v(4pt)\n#hr\n#v(6pt)\n");

    if model.sections.medications {
        out.push_str(&format!(
            "#heading[{}]\n",
            tr.t("report.headings.medications")
        ));
        if model.medications.is_empty() {
            out.push_str(&format!("#muted[{}]\n\n", tr.t("report.noMedications")));
        } else {
            for medication in &model.medications {
                out.push_str(&format!("- *{}*", escape_typst(&medication.name)));
                if let Some(dosage) = &medication.dosage {
                    out.push_str(&format!(" — {}", escape_typst(dosage)));
                }
                out.push_str(&format!(
                    " · {}: {}",
                    tr.t("report.schedule"),
                    escape_typst(&tr.format_schedule(&medication.schedule))
                ));
                if medication.finalized {
                    out.push_str(&format!(" · {}", escape_typst(&tr.t("report.finalized"))));
                }
                out.push('\n');
                let mut details = Vec::new();
                if let Some(instructions) = &medication.instructions {
                    details.push(format!(
                        "{}: {}",
                        tr.t("report.instructions"),
                        escape_typst(instructions)
                    ));
                }
                if let Some(prescriber) = &medication.prescriber {
                    details.push(format!(
                        "{}: {}",
                        tr.t("report.prescriber"),
                        escape_typst(prescriber)
                    ));
                }
                details.push(format!(
                    "{}: {}",
                    tr.t("report.start"),
                    escape_typst(&format_report_date(&medication.start_date))
                ));
                if let Some(end_date) = &medication.end_date {
                    details.push(format!(
                        "{}: {}",
                        tr.t("report.end"),
                        escape_typst(&format_report_date(end_date))
                    ));
                }
                out.push_str(&format!("  #muted[{}]\n", details.join(" · ")));
            }
            out.push('\n');
        }
    }

    if model.sections.adherence {
        out.push_str(&format!(
            "#heading[{}]\n",
            tr.t("report.headings.adherence")
        ));
        out.push_str(&format!(
            "{}: *{}%* — {}: {}, {}: {}, {}: {}, {}: {}, {}: {}\n",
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
        if model.doses.is_empty() {
            out.push_str(&format!("#muted[{}]\n\n", tr.t("report.noDoses")));
        } else {
            for dose in &model.doses {
                out.push_str(&format!(
                    "- *{}* — {} — {}",
                    escape_typst(&format_report_datetime(&dose.scheduled_at)),
                    escape_typst(&dose.medication_name),
                    tr.status_label(dose.status)
                ));
                if let Some(dose_amount) = &dose.dose {
                    out.push_str(&format!(" ({})", escape_typst(dose_amount)));
                }
                if let Some(recorded_by) = &dose.recorded_by {
                    out.push_str(&format!(
                        " · {}: {}",
                        tr.t("report.recordedBy"),
                        escape_typst(recorded_by)
                    ));
                }
                out.push('\n');
            }
            out.push('\n');
        }
    }

    if model.sections.measurements {
        out.push_str(&format!(
            "#heading[{}]\n",
            tr.t("report.headings.measurements")
        ));
        if model.measurements.is_empty() {
            out.push_str(&format!("#muted[{}]\n\n", tr.t("report.noMeasurements")));
        } else {
            for measurement in &model.measurements {
                let label = tr.label(&measurement.label_key, &measurement.label);
                out.push_str(&format!(
                    "- *{}* — {}: {}",
                    escape_typst(&format_report_datetime(&measurement.measured_at)),
                    escape_typst(&label),
                    escape_typst(&measurement.value)
                ));
                if let Some(unit) = &measurement.unit {
                    out.push_str(&format!(" {}", escape_typst(unit)));
                }
                if let Some(recorded_by) = &measurement.recorded_by {
                    out.push_str(&format!(
                        " · {}: {}",
                        tr.t("report.recordedBy"),
                        escape_typst(recorded_by)
                    ));
                }
                out.push('\n');
                if let Some(note) = &measurement.note {
                    out.push_str(&format!(
                        "  #muted[{}: {}]\n",
                        tr.t("report.note"),
                        escape_typst(note)
                    ));
                }
            }
            out.push('\n');
        }
    }

    if model.sections.notes {
        out.push_str(&format!("#heading[{}]\n", tr.t("report.headings.notes")));
        if model.notes.is_empty() {
            out.push_str(&format!("#muted[{}]\n\n", tr.t("report.noNotes")));
        } else {
            for note in &model.notes {
                out.push_str(&format!(
                    "- *{}* — {}",
                    escape_typst(&format_report_datetime(&note.created_at)),
                    escape_typst(&note.text)
                ));
                if let Some(recorded_by) = &note.recorded_by {
                    out.push_str(&format!(
                        " · {}: {}",
                        tr.t("report.recordedBy"),
                        escape_typst(recorded_by)
                    ));
                }
                out.push('\n');
            }
        }
    }

    let mut charts: Vec<(String, String)> = Vec::new();
    if model.sections.trends {
        out.push_str(&format!("#heading[{}]\n", tr.t("report.headings.trends")));
        let series = build_trend_series(&model.measurements, &tr);
        if series.is_empty() {
            out.push_str(&format!("#muted[{}]\n\n", tr.t("report.noTrends")));
        } else {
            let mut chart_index = 0usize;
            for item in &series {
                if item.points.len() >= 2 {
                    let filename = format!("chart-{chart_index}.svg");
                    let svg = render_trend_svg(item, &tr);
                    out.push_str(&format!("#image(\"{filename}\", width: 100%)\n#v(2pt)\n"));
                    charts.push((filename, svg));
                    chart_index += 1;
                }
            }
            for item in series.iter().filter(|item| item.points.len() == 1) {
                let point = &item.points[0];
                let unit = item
                    .unit
                    .as_deref()
                    .map(|unit| format!(" {}", escape_typst(unit)))
                    .unwrap_or_default();
                out.push_str(&format!(
                    "- *{}*: {}{} — {}\n",
                    escape_typst(&item.label),
                    escape_typst(&format_plain_number(point.value)),
                    unit,
                    escape_typst(&format_report_datetime(&point.measured_at))
                ));
            }
            if chart_index > 0 || series.iter().any(|item| item.points.len() == 1) {
                out.push('\n');
            }
        }
    }

    out.push_str(&format!(
        "\n#v(8pt)\n#hr\n#muted[{}]\n",
        tr.t("report.disclaimer")
    ));
    (out, charts)
}

pub fn render_typst_source(model: &ReportModel) -> String {
    build_typst_document(model).0
}

fn escape_typst(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        if matches!(
            ch,
            '\\' | '/'
                | '['
                | ']'
                | '#'
                | '*'
                | '_'
                | '`'
                | '$'
                | '<'
                | '>'
                | '@'
                | '~'
                | '^'
                | '%'
                | '&'
                | '='
                | '+'
                | '-'
                | '"'
                | '\''
                | ':'
                | ';'
        ) {
            escaped.push('\\');
        }
        if ch == '\n' {
            escaped.push(' ');
        } else {
            escaped.push(ch);
        }
    }
    escaped
}

struct TypstWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    main: FileId,
    source: Source,
    fonts: Vec<Font>,
    files: HashMap<FileId, Bytes>,
}

impl TypstWorld {
    fn new(source_text: String, charts: Vec<(String, String)>) -> Self {
        let source = Source::detached(source_text);
        let main = source.id();
        let fonts: Vec<Font> = Font::iter(Bytes::new(FONT_BYTES)).collect();
        let book = FontBook::from_fonts(fonts.iter());
        let files = charts
            .into_iter()
            .map(|(name, svg)| {
                let path = VirtualPath::new(&name).expect("nombre de gráfico válido");
                let id = FileId::new(RootedPath::new(VirtualRoot::Project, path));
                (id, Bytes::new(svg.into_bytes()))
            })
            .collect();
        Self {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(book),
            main,
            source,
            fonts,
            files,
        }
    }
}

impl World for TypstWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main {
            Ok(self.source.clone())
        } else {
            Err(FileError::NotFound(PathBuf::from("archivo no disponible")))
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main {
            Ok(Bytes::new(self.source.text().as_bytes().to_vec()))
        } else if let Some(bytes) = self.files.get(&id) {
            Ok(bytes.clone())
        } else {
            Err(FileError::NotFound(PathBuf::from("archivo no disponible")))
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        let now = Utc::now();
        Datetime::from_ymd_hms(
            now.year(),
            now.month() as u8,
            now.day() as u8,
            now.hour() as u8,
            now.minute() as u8,
            now.second() as u8,
        )
    }
}

pub fn render_pdf(model: &ReportModel) -> Result<Vec<u8>, ExportError> {
    if !model.sections.any() {
        return Err(ExportError::EmptyReport);
    }
    let (source, charts) = build_typst_document(model);
    let world = TypstWorld::new(source, charts);
    let warned = typst::compile::<PagedDocument>(&world);
    let document = warned.output.map_err(|errors| {
        ExportError::Typst(
            errors
                .into_iter()
                .map(|diagnostic| diagnostic.message.to_string())
                .collect::<Vec<_>>()
                .join("; "),
        )
    })?;
    let options = PdfOptions {
        creator: Smart::Custom(None),
        timestamp: None,
        ..Default::default()
    };
    pdf(&document, &options).map_err(|errors| {
        ExportError::Pdf(
            errors
                .into_iter()
                .map(|diagnostic| diagnostic.message.to_string())
                .collect::<Vec<_>>()
                .join("; "),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ReportLanguage;
    use crate::fixtures::sample_model;
    use crate::model::ReportSections;
    use mc_domain::DoseSlotStatus;

    fn pdf_contains(pdf: &[u8], needle: &str) -> bool {
        pdf.windows(needle.len())
            .any(|window| window == needle.as_bytes())
    }

    #[test]
    fn renders_spanish_and_english_typst_sources() {
        let es = render_typst_source(&sample_model(ReportLanguage::Es));
        assert!(es.contains("Informe de MisControles"));
        assert!(es.contains("\\#1 \\*prueba\\*"));
        assert!(es.contains("lang: \"es\""));
        assert!(es.contains("Medicación administrada"));
        assert!(es.contains("Presión Arterial"));
        assert!(es.contains("Registrado por: Admin"));

        let en = render_typst_source(&sample_model(ReportLanguage::En));
        assert!(en.contains("MisControles Report"));
        assert!(en.contains("lang: \"en\""));
        assert!(en.contains("Medication administered"));
        assert!(en.contains("Blood Pressure"));
        assert!(en.contains("Daily"));
        assert!(en.contains("09\\:00, 21\\:00"));
        assert!(en.contains("Recorded by: Admin"));
        assert!(!en.contains("Presión Arterial"));
        assert!(es.contains("Tendencias"));
        assert!(en.contains("Trends"));
        assert!(en.contains("#image(\"chart-0.svg\", width: 100%)"));
        assert!(en.contains("#image(\"chart-2.svg\", width: 100%)"));
    }

    #[test]
    fn renders_valid_pdf_in_both_languages_without_metadata() {
        for language in [ReportLanguage::Es, ReportLanguage::En] {
            let pdf = render_pdf(&sample_model(language)).unwrap();
            assert!(pdf.starts_with(b"%PDF-"));
            assert!(pdf.len() > 1_000);
            for field in ["CreationDate", "ModDate", "Producer", "Creator", "Author"] {
                assert!(
                    !pdf_contains(&pdf, field),
                    "el PDF no debe incluir metadato {field}"
                );
            }
        }
    }

    #[test]
    fn omits_unselected_sections() {
        let mut model = sample_model(ReportLanguage::En);
        model.sections = ReportSections {
            medications: false,
            adherence: false,
            measurements: false,
            trends: false,
            notes: true,
        };
        let source = render_typst_source(&model);
        assert!(!source.contains("Medications"));
        assert!(!source.contains("Medication administered"));
        assert!(!source.contains("Measurements"));
        assert!(source.contains("Notes"));
        assert!(render_pdf(&model).is_ok());
    }

    #[test]
    fn escapes_measurement_notes_and_statuses() {
        let mut model = sample_model(ReportLanguage::Es);
        model.doses[0].status = DoseSlotStatus::Late;
        model.notes[0].text = "Texto con # [corchete] y $".into();
        let source = render_typst_source(&model);
        assert!(source.contains("\\# \\[corchete\\] y \\$"));
        assert!(source.contains("Tardía"));
    }

    #[test]
    fn renders_single_point_trends_as_values_without_charts() {
        let mut model = sample_model(ReportLanguage::En);
        model.measurements.truncate(1);
        let source = render_typst_source(&model);
        assert!(!source.contains("#image("));
        assert!(source.contains("Blood Pressure · Systolic"));
        assert!(source.contains("120"));
        let pdf = render_pdf(&model).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
    }

    #[test]
    fn shows_no_trends_message_when_no_measurements_exist() {
        let mut model = sample_model(ReportLanguage::Es);
        model.measurements.clear();
        let source = render_typst_source(&model);
        assert!(source.contains("Sin datos suficientes para gráficos de tendencia."));
        assert!(!source.contains("#image("));
        assert!(render_pdf(&model).is_ok());
    }

    #[test]
    fn constant_height_is_not_rendered_as_pdf_chart() {
        use mc_domain::MeasurementInputType;

        let mut model = sample_model(ReportLanguage::Es);
        model.sections = ReportSections {
            medications: false,
            adherence: false,
            measurements: false,
            trends: true,
            notes: false,
        };
        model.measurements = ["2026-12-10T09:00", "2026-12-12T09:00"]
            .into_iter()
            .map(|measured_at| crate::ReportMeasurement {
                variable_id: "height".into(),
                label_key: "variables.height.label".into(),
                label: "Talla".into(),
                input_type: MeasurementInputType::Number,
                values: [("value".to_string(), 170.0)].into_iter().collect(),
                components: vec![],
                validation: None,
                value: "170".into(),
                unit: Some("cm".into()),
                measured_at: measured_at.into(),
                note: None,
                recorded_by: None,
            })
            .collect();
        let source = render_typst_source(&model);
        assert!(source.contains("Sin datos suficientes para gráficos de tendencia."));
        assert!(!source.contains("#image("));
    }

    #[test]
    fn rejects_empty_sections() {
        let mut model = sample_model(ReportLanguage::Es);
        model.sections = ReportSections {
            medications: false,
            adherence: false,
            measurements: false,
            trends: false,
            notes: false,
        };
        assert!(matches!(render_pdf(&model), Err(ExportError::EmptyReport)));
    }
}
