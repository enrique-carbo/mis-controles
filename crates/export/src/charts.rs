//! Gráficos vectoriales livianos para tendencias: SVG generado sin librerías
//! externas y embebido en el PDF vía Typst.

use chrono::NaiveDateTime;

use crate::i18n::ReportTranslator;
use crate::trends::TrendSeries;
use crate::{format_plain_number, format_report_date};

const CHART_WIDTH: f64 = 520.0;
const CHART_HEIGHT: f64 = 180.0;
const MARGIN_LEFT: f64 = 48.0;
const MARGIN_RIGHT: f64 = 16.0;
const MARGIN_TOP: f64 = 28.0;
const MARGIN_BOTTOM: f64 = 46.0;

fn escape_xml(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn point_timestamp(measured_at: &str) -> Option<i64> {
    NaiveDateTime::parse_from_str(measured_at, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(measured_at, "%Y-%m-%dT%H:%M:%S"))
        .ok()
        .map(|datetime| datetime.and_utc().timestamp())
}

fn point_date(measured_at: &str) -> String {
    let date = measured_at.split('T').next().unwrap_or(measured_at);
    format_report_date(date)
}

/// Genera un SVG autocontenido con ejes, línea, puntos y estadísticas
/// (mín/máx/último/promedio) para una serie con al menos un punto.
pub fn render_trend_svg(series: &TrendSeries, translator: &ReportTranslator) -> String {
    let plot_width = CHART_WIDTH - MARGIN_LEFT - MARGIN_RIGHT;
    let plot_bottom = CHART_HEIGHT - MARGIN_BOTTOM;
    let plot_height = plot_bottom - MARGIN_TOP;

    let point_count = series.points.len();
    let timestamps: Vec<Option<i64>> = series
        .points
        .iter()
        .map(|point| point_timestamp(&point.measured_at))
        .collect();
    let timed = timestamps.iter().all(Option::is_some);
    let (time_min, time_max) = if timed {
        let min = timestamps.iter().flatten().copied().min().unwrap_or(0);
        let max = timestamps.iter().flatten().copied().max().unwrap_or(0);
        (min, max)
    } else {
        (0, 0)
    };
    let use_time = timed && time_max > time_min;

    let x_for = |index: usize| -> f64 {
        if point_count <= 1 {
            return MARGIN_LEFT + plot_width / 2.0;
        }
        if use_time {
            let timestamp = timestamps[index].unwrap_or(time_min);
            MARGIN_LEFT + (timestamp - time_min) as f64 / (time_max - time_min) as f64 * plot_width
        } else {
            MARGIN_LEFT + index as f64 / (point_count - 1) as f64 * plot_width
        }
    };

    let (axis_min, axis_max) = match (series.axis_min, series.axis_max) {
        (Some(min), Some(max)) if max > min => (min, max),
        _ => {
            if (series.max - series.min).abs() < f64::EPSILON {
                let padding = if series.max.abs() > 0.0 {
                    (series.max.abs() * 0.1).max(1.0)
                } else {
                    1.0
                };
                (series.min - padding, series.max + padding)
            } else {
                let padding = (series.max - series.min) * 0.12;
                (series.min - padding, series.max + padding)
            }
        }
    };
    let y_for = |value: f64| -> f64 {
        MARGIN_TOP + (axis_max - value) / (axis_max - axis_min) * plot_height
    };

    let mut svg = String::new();
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {CHART_WIDTH:.0} {CHART_HEIGHT:.0}\" width=\"{CHART_WIDTH:.0}\" height=\"{CHART_HEIGHT:.0}\">"
    ));
    svg.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{CHART_WIDTH:.0}\" height=\"{CHART_HEIGHT:.0}\" fill=\"#ffffff\"/>"
    ));

    let title = match series
        .unit
        .as_deref()
        .filter(|unit| !unit.trim().is_empty())
    {
        Some(unit) => format!("{} ({})", series.label, unit),
        None => series.label.clone(),
    };
    svg.push_str(&format!(
        "<text x=\"{MARGIN_LEFT:.0}\" y=\"16\" font-family=\"Liberation Sans, sans-serif\" font-size=\"11\" font-weight=\"bold\" fill=\"#0f172a\">{}</text>",
        escape_xml(&title)
    ));

    for fraction in [0.0_f64, 0.5, 1.0] {
        let y = MARGIN_TOP + fraction * plot_height;
        let value = axis_max - fraction * (axis_max - axis_min);
        svg.push_str(&format!(
            "<line x1=\"{MARGIN_LEFT:.0}\" y1=\"{y:.1}\" x2=\"{:.0}\" y2=\"{y:.1}\" stroke=\"#e2e8f0\" stroke-width=\"0.7\"/>",
            CHART_WIDTH - MARGIN_RIGHT
        ));
        svg.push_str(&format!(
            "<text x=\"{:.0}\" y=\"{:.1}\" text-anchor=\"end\" font-family=\"Liberation Sans, sans-serif\" font-size=\"9\" fill=\"#64748b\">{}</text>",
            MARGIN_LEFT - 6.0,
            y + 3.0,
            escape_xml(&format_plain_number(value))
        ));
    }

    svg.push_str(&format!(
        "<line x1=\"{MARGIN_LEFT:.0}\" y1=\"{MARGIN_TOP:.0}\" x2=\"{MARGIN_LEFT:.0}\" y2=\"{plot_bottom:.1}\" stroke=\"#94a3b8\" stroke-width=\"0.8\"/>"
    ));
    svg.push_str(&format!(
        "<line x1=\"{MARGIN_LEFT:.0}\" y1=\"{plot_bottom:.1}\" x2=\"{:.0}\" y2=\"{plot_bottom:.1}\" stroke=\"#94a3b8\" stroke-width=\"0.8\"/>",
        CHART_WIDTH - MARGIN_RIGHT
    ));

    if point_count > 0 {
        let first_date = point_date(&series.points[0].measured_at);
        let last_date = point_date(&series.points[point_count - 1].measured_at);
        if point_count == 1 {
            svg.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"Liberation Sans, sans-serif\" font-size=\"8.5\" fill=\"#64748b\">{}</text>",
                x_for(0),
                plot_bottom + 13.0,
                escape_xml(&first_date)
            ));
        } else {
            svg.push_str(&format!(
                "<text x=\"{MARGIN_LEFT:.0}\" y=\"{:.1}\" text-anchor=\"start\" font-family=\"Liberation Sans, sans-serif\" font-size=\"8.5\" fill=\"#64748b\">{}</text>",
                plot_bottom + 13.0,
                escape_xml(&first_date)
            ));
            svg.push_str(&format!(
                "<text x=\"{:.0}\" y=\"{:.1}\" text-anchor=\"end\" font-family=\"Liberation Sans, sans-serif\" font-size=\"8.5\" fill=\"#64748b\">{}</text>",
                CHART_WIDTH - MARGIN_RIGHT,
                plot_bottom + 13.0,
                escape_xml(&last_date)
            ));
        }
    }

    let coordinates: Vec<(f64, f64)> = (0..point_count)
        .map(|index| (x_for(index), y_for(series.points[index].value)))
        .collect();
    if point_count >= 2 {
        let points_attribute = coordinates
            .iter()
            .map(|(x, y)| format!("{x:.1},{y:.1}"))
            .collect::<Vec<_>>()
            .join(" ");
        svg.push_str(&format!(
            "<polyline points=\"{points_attribute}\" fill=\"none\" stroke=\"#0f172a\" stroke-width=\"1.6\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>"
        ));
    }
    for (index, (x, y)) in coordinates.iter().enumerate() {
        let fill = if index == point_count.saturating_sub(1) {
            "#2563eb"
        } else {
            "#0f172a"
        };
        svg.push_str(&format!(
            "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"2.6\" fill=\"{fill}\"/>"
        ));
    }

    let stats = format!(
        "{} {} · {} {} · {} {} · {} {}",
        translator.t("report.stats.min"),
        format_plain_number(series.min),
        translator.t("report.stats.max"),
        format_plain_number(series.max),
        translator.t("report.stats.latest"),
        format_plain_number(series.latest),
        translator.t("report.stats.average"),
        format_plain_number(series.average)
    );
    svg.push_str(&format!(
        "<text x=\"{MARGIN_LEFT:.0}\" y=\"{:.0}\" font-family=\"Liberation Sans, sans-serif\" font-size=\"8.5\" fill=\"#475569\">{}</text>",
        CHART_HEIGHT - 9.0,
        escape_xml(&stats)
    ));
    svg.push_str("</svg>");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ReportLanguage;
    use crate::trends::TrendPoint;

    fn series(label: &str, unit: Option<&str>, points: Vec<(&str, f64)>) -> TrendSeries {
        let values: Vec<f64> = points.iter().map(|(_, value)| *value).collect();
        let min = values.iter().copied().fold(f64::INFINITY, f64::min);
        let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let latest = *values.last().unwrap();
        let average = values.iter().sum::<f64>() / values.len() as f64;
        TrendSeries {
            key: "test".into(),
            variable_id: "test".into(),
            component_key: None,
            label: label.into(),
            unit: unit.map(str::to_string),
            points: points
                .into_iter()
                .map(|(measured_at, value)| TrendPoint {
                    measured_at: measured_at.into(),
                    value,
                })
                .collect(),
            total_points: values.len(),
            min,
            max,
            latest,
            average,
            axis_min: None,
            axis_max: None,
        }
    }

    #[test]
    fn builds_valid_svg_with_axes_line_points_and_stats() {
        let tr = ReportTranslator::new(ReportLanguage::Es);
        let item = series(
            "Presión Arterial · Sistólica",
            Some("mmHg"),
            vec![
                ("2026-12-10T09:00", 120.0),
                ("2026-12-12T09:00", 130.0),
                ("2026-12-15T09:00", 125.0),
            ],
        );
        let svg = render_trend_svg(&item, &tr);
        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(svg.ends_with("</svg>"));
        assert!(svg.contains("Presión Arterial · Sistólica (mmHg)"));
        assert!(svg.contains("<polyline "));
        assert_eq!(svg.matches("<circle ").count(), 3);
        assert!(svg.contains("Mín 120"));
        assert!(svg.contains("Máx 130"));
        assert!(svg.contains("Último 125"));
        assert!(svg.contains("Promedio 125"));
        assert!(svg.contains("10/12/2026"));
        assert!(svg.contains("15/12/2026"));
        assert!(!svg.contains("<script"));
    }

    #[test]
    fn escapes_xml_labels_and_handles_single_or_flat_points() {
        let tr = ReportTranslator::new(ReportLanguage::En);
        let escaped = render_trend_svg(
            &series("A & B <x> \"q\"", None, vec![("2026-12-10T09:00", 5.0)]),
            &tr,
        );
        assert!(escaped.contains("A &amp; B &lt;x&gt; &quot;q&quot;"));
        assert!(!escaped.contains("<x>"));
        assert_eq!(escaped.matches("<circle ").count(), 1);
        assert!(!escaped.contains("<polyline "));

        // Serie plana con dos puntos del mismo valor: no debe producir NaN/infinitos.
        let flat = render_trend_svg(
            &series(
                "Pain",
                Some("/10"),
                vec![("2026-12-10T09:00", 4.0), ("2026-12-11T09:00", 4.0)],
            ),
            &tr,
        );
        assert!(!flat.contains("NaN"));
        assert!(!flat.contains("inf"));
        assert_eq!(flat.matches("<circle ").count(), 2);
    }

    #[test]
    fn uses_validation_axis_bounds_for_range_series() {
        let tr = ReportTranslator::new(ReportLanguage::En);
        let mut item = series(
            "Pain",
            Some("/10"),
            vec![("2026-12-10T09:00", 4.0), ("2026-12-11T09:00", 6.0)],
        );
        item.axis_min = Some(1.0);
        item.axis_max = Some(10.0);
        let svg = render_trend_svg(&item, &tr);
        // Las etiquetas del eje Y usan el rango de validación 1..10.
        assert!(svg.contains(">10</text>"));
        assert!(svg.contains(">1</text>"));
    }
}
