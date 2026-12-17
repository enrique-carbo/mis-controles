//! Export para el médico: `ReportModel`, `MdRenderer` (pendiente) y `PdfRenderer` (Typst).

use std::path::PathBuf;

use chrono::{Datelike, Timelike, Utc};
use mc_domain::{AdherenceSummary, DoseSlotStatus};
use thiserror::Error;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Smart};
use typst::syntax::{FileId, Source};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_pdf::{pdf, PdfOptions};

const FONT_BYTES: &[u8] = include_bytes!("../assets/LiberationSans-Regular.ttf");
const FONT_FAMILY: &str = "Liberation Sans";

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("error de Typst: {0}")]
    Typst(String),
    #[error("error generando PDF: {0}")]
    Pdf(String),
    #[error("el informe no tiene ninguna sección seleccionada")]
    EmptyReport,
}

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
    pub schedule: String,
    pub instructions: Option<String>,
    pub prescriber: Option<String>,
    pub start_date: String,
    pub end_date: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportDose {
    pub medication_name: String,
    pub scheduled_at: String,
    pub status: DoseSlotStatus,
    pub dose: Option<String>,
    pub recorded_by: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportMeasurement {
    pub label: String,
    pub value: String,
    pub unit: Option<String>,
    pub measured_at: String,
    pub note: Option<String>,
    pub recorded_by: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportNote {
    pub created_at: String,
    pub text: String,
    pub recorded_by: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportModel {
    pub profile_name: String,
    pub sex_label: Option<String>,
    pub birth_date: Option<String>,
    pub from_date: String,
    pub to_date: String,
    pub sections: ReportSections,
    pub medications: Vec<ReportMedication>,
    pub doses: Vec<ReportDose>,
    pub adherence: AdherenceSummary,
    pub measurements: Vec<ReportMeasurement>,
    pub notes: Vec<ReportNote>,
}

pub fn render_typst_source(model: &ReportModel) -> String {
    let mut out = String::new();
    out.push_str("#set page(paper: \"a4\", margin: 1.4cm)\n");
    out.push_str("#set text(font: \"");
    out.push_str(FONT_FAMILY);
    out.push_str("\", size: 9.5pt, lang: \"es\")\n");
    out.push_str("#set par(leading: 0.65em)\n");
    out.push_str("#let heading(body) = text(size: 13pt, weight: \"bold\", body)\n");
    out.push_str("#let subheading(body) = text(size: 10.5pt, weight: \"bold\", body)\n");
    out.push_str("#let hr = line(length: 100%, stroke: 0.5pt + luma(190))\n");
    out.push_str("#let muted(body) = text(size: 8.5pt, fill: luma(90), body)\n\n");

    out.push_str("#text(size: 17pt, weight: \"bold\")[Informe de MisControles]\n");
    out.push_str(&format!("#v(2pt)\n#subheading[{}]\n", escape(&model.profile_name)));
    let mut meta_parts = Vec::new();
    if let Some(sex) = &model.sex_label {
        meta_parts.push(escape(sex));
    }
    if let Some(birth) = &model.birth_date {
        meta_parts.push(format!("Fecha de nacimiento: {}", escape(birth)));
    }
    meta_parts.push(format!(
        "Período: {} al {}",
        escape(&model.from_date),
        escape(&model.to_date)
    ));
    out.push_str(&format!("#muted[{}]\n", meta_parts.join(" · ")));
    out.push_str("#v(4pt)\n#hr\n#v(6pt)\n");

    if model.sections.medications {
        out.push_str("#heading[Medicación]\n");
        if model.medications.is_empty() {
            out.push_str("#muted[Sin medicamentos cargados.]\n\n");
        } else {
            for medication in &model.medications {
                out.push_str(&format!("- *{}*", escape(&medication.name)));
                if let Some(dosage) = &medication.dosage {
                    out.push_str(&format!(" — {}", escape(dosage)));
                }
                out.push_str(&format!(" · Horarios: {}", escape(&medication.schedule)));
                out.push('\n');
                let mut details = Vec::new();
                if let Some(instructions) = &medication.instructions {
                    details.push(format!("Indicaciones: {}", escape(instructions)));
                }
                if let Some(prescriber) = &medication.prescriber {
                    details.push(format!("Prescriptor: {}", escape(prescriber)));
                }
                details.push(format!("Inicio: {}", escape(&medication.start_date)));
                if let Some(end) = &medication.end_date {
                    details.push(format!("Fin: {}", escape(end)));
                }
                out.push_str(&format!("  #muted[{}]\n", details.join(" · ")));
            }
            out.push('\n');
        }
    }

    if model.sections.adherence {
        out.push_str("#heading[Medicación administrada]\n");
        out.push_str(&format!(
            "Adherencia: *{}%* — tomadas: {}, tardías: {}, omitidas: {}, pendientes: {}\n",
            model.adherence.adherence_percent(),
            model.adherence.taken,
            model.adherence.late,
            model.adherence.omitted,
            model.adherence.pending
        ));
        if model.doses.is_empty() {
            out.push_str("#muted[Sin dosis registradas en el período.]\n\n");
        } else {
            for dose in &model.doses {
                let status = match dose.status {
                    DoseSlotStatus::Taken => "Tomada",
                    DoseSlotStatus::Late => "Tardía",
                    DoseSlotStatus::Omitted => "Omitida",
                    DoseSlotStatus::Pending => "Pendiente",
                };
                out.push_str(&format!(
                    "- *{}* — {} — {}",
                    escape(&dose.scheduled_at),
                    escape(&dose.medication_name),
                    status
                ));
                if let Some(dose_amount) = &dose.dose {
                    out.push_str(&format!(" ({}", escape(dose_amount)));
                    out.push(')');
                }
                if let Some(recorded_by) = &dose.recorded_by {
                    out.push_str(&format!(" · Registrado por: {}", escape(recorded_by)));
                }
                out.push('\n');
            }
            out.push('\n');
        }
    }

    if model.sections.measurements {
        out.push_str("#heading[Mediciones]\n");
        if model.measurements.is_empty() {
            out.push_str("#muted[Sin mediciones registradas en el período.]\n\n");
        } else {
            for measurement in &model.measurements {
                out.push_str(&format!(
                    "- *{}* — {}: {}",
                    escape(&measurement.measured_at),
                    escape(&measurement.label),
                    escape(&measurement.value)
                ));
                if let Some(unit) = &measurement.unit {
                    out.push_str(&format!(" {}", escape(unit)));
                }
                if let Some(recorded_by) = &measurement.recorded_by {
                    out.push_str(&format!(" · Registrado por: {}", escape(recorded_by)));
                }
                out.push('\n');
                if let Some(note) = &measurement.note {
                    out.push_str(&format!("  #muted[Nota: {}]\n", escape(note)));
                }
            }
            out.push('\n');
        }
    }

    if model.sections.notes {
        out.push_str("#heading[Notas]\n");
        if model.notes.is_empty() {
            out.push_str("#muted[Sin notas registradas en el período.]\n\n");
        } else {
            for note in &model.notes {
                out.push_str(&format!(
                    "- *{}* — {}",
                    escape(&note.created_at),
                    escape(&note.text)
                ));
                if let Some(recorded_by) = &note.recorded_by {
                    out.push_str(&format!(" · Registrado por: {}", escape(recorded_by)));
                }
                out.push('\n');
            }
        }
    }

    out.push_str("\n#v(8pt)\n#hr\n#muted[Documento generado localmente por MisControles. No constituye un dispositivo médico ni una recomendación clínica.]\n");
    out
}

fn escape(value: &str) -> String {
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
}

impl TypstWorld {
    fn new(source_text: String) -> Self {
        let source = Source::detached(source_text);
        let main = source.id();
        let fonts: Vec<Font> = Font::iter(Bytes::new(FONT_BYTES)).collect();
        let book = FontBook::from_fonts(fonts.iter());
        Self {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(book),
            main,
            source,
            fonts,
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
    let source = render_typst_source(model);
    let world = TypstWorld::new(source);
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

    fn sample_model() -> ReportModel {
        ReportModel {
            profile_name: "Paciente #1 *prueba*".into(),
            sex_label: Some("Mujer".into()),
            birth_date: Some("12/05/1960".into()),
            from_date: "01/12/2026".into(),
            to_date: "15/12/2026".into(),
            sections: ReportSections {
                medications: true,
                adherence: true,
                measurements: true,
                notes: true,
            },
            medications: vec![ReportMedication {
                name: "Enalapril".into(),
                dosage: Some("10 mg".into()),
                schedule: "09:00, 21:00".into(),
                instructions: Some("con comida".into()),
                prescriber: Some("Dra. Pérez".into()),
                start_date: "01/01/2026".into(),
                end_date: None,
            }],
            doses: vec![ReportDose {
                medication_name: "Enalapril".into(),
                scheduled_at: "10/12/2026 09:00".into(),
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
                label: "Presión Arterial".into(),
                value: "120/80".into(),
                unit: Some("mmHg".into()),
                measured_at: "10/12/2026 09:05".into(),
                note: Some("Con *símbolos* # y _guiones_".into()),
                recorded_by: Some("Admin".into()),
            }],
            notes: vec![ReportNote {
                created_at: "10/12/2026 09:10".into(),
                text: "Nota con $ y [corchetes]".into(),
                recorded_by: Some("Admin".into()),
            }],
        }
    }

    #[test]
    fn generates_typst_source_with_escaped_user_text() {
        let source = render_typst_source(&sample_model());
        assert!(source.contains("Informe de MisControles"));
        assert!(source.contains("\\#1 \\*prueba\\*"));
        assert!(source.contains("Paciente"));
    }

    #[test]
    fn renders_non_empty_pdf() {
        let pdf_bytes = render_pdf(&sample_model()).unwrap();
        assert!(pdf_bytes.starts_with(b"%PDF-"));
        assert!(pdf_bytes.len() > 1_000);
    }

    #[test]
    fn rejects_empty_sections() {
        let mut model = sample_model();
        model.sections = ReportSections {
            medications: false,
            adherence: false,
            measurements: false,
            notes: false,
        };
        assert!(matches!(render_pdf(&model), Err(ExportError::EmptyReport)));
    }
}
