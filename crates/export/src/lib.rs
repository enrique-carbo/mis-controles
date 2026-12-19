//! Exportación del informe clínico: `ReportModel` v2 semántico, traducciones
//! compartidas con la UI, `MdRenderer` y `PdfRenderer` (Typst).

mod i18n;
mod markdown;
mod model;
mod pdf;

#[cfg(test)]
mod fixtures;

use chrono::{NaiveDate, NaiveDateTime};
use thiserror::Error;

pub use i18n::{ReportLanguage, ReportTranslator};
pub use markdown::{escape_markdown, render_markdown};
pub use model::*;
pub use pdf::{render_pdf, render_typst_source};

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("error de Typst: {0}")]
    Typst(String),
    #[error("error generando PDF: {0}")]
    Pdf(String),
    #[error("el informe no tiene ninguna sección seleccionada")]
    EmptyReport,
}

/// Formatea una fecha ISO `YYYY-MM-DD` para mostrar en el informe.
pub fn format_report_date(value: &str) -> String {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(|date| date.format("%d/%m/%Y").to_string())
        .unwrap_or_else(|_| value.to_string())
}

/// Formatea una fecha/hora local ISO `YYYY-MM-DDTHH:MM` para el informe.
pub fn format_report_datetime(value: &str) -> String {
    NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S"))
        .map(|datetime| datetime.format("%d/%m/%Y %H:%M").to_string())
        .unwrap_or_else(|_| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_iso_dates_and_datetimes_for_reports() {
        assert_eq!(format_report_date("2026-12-01"), "01/12/2026");
        assert_eq!(
            format_report_datetime("2026-12-10T09:05"),
            "10/12/2026 09:05"
        );
        // Valores raros se conservan sin romper el render.
        assert_eq!(format_report_date("sin-fecha"), "sin-fecha");
    }
}
