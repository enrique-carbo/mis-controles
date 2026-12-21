//! Series de tendencia derivadas de mediciones, sin interpretación clínica.

use mc_domain::MeasurementInputType;

use crate::i18n::ReportTranslator;
use crate::model::ReportMeasurement;

/// Límites para mantener el PDF/Markdown acotados.
pub const MAX_TREND_SERIES: usize = 10;
pub const MAX_TREND_POINTS: usize = 24;

/// Variables constantes (se cargan una vez): no generan tendencia ni gráfico.
/// Se incluye `label_key` como fallback para mediciones históricas.
const CONSTANT_VARIABLE_IDS: &[&str] = &["height"];
const CONSTANT_LABEL_KEYS: &[&str] = &["variables.height.label"];

fn is_trend_variable(measurement: &ReportMeasurement) -> bool {
    !CONSTANT_VARIABLE_IDS.contains(&measurement.variable_id.as_str())
        && !CONSTANT_LABEL_KEYS.contains(&measurement.label_key.as_str())
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrendPoint {
    /// Fecha/hora local ISO `YYYY-MM-DDTHH:MM`.
    pub measured_at: String,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrendSeries {
    pub key: String,
    pub variable_id: String,
    pub component_key: Option<String>,
    pub label: String,
    pub unit: Option<String>,
    pub points: Vec<TrendPoint>,
    pub total_points: usize,
    pub min: f64,
    pub max: f64,
    pub latest: f64,
    pub average: f64,
    pub axis_min: Option<f64>,
    pub axis_max: Option<f64>,
}

struct Accumulator {
    key: String,
    variable_id: String,
    component_key: Option<String>,
    label: String,
    unit: Option<String>,
    points: Vec<TrendPoint>,
    axis_min: Option<f64>,
    axis_max: Option<f64>,
}

impl Accumulator {
    fn finish(mut self) -> Option<TrendSeries> {
        if self.points.is_empty() {
            return None;
        }
        self.points
            .sort_by(|a, b| a.measured_at.cmp(&b.measured_at));
        let total_points = self.points.len();
        let min = self
            .points
            .iter()
            .map(|point| point.value)
            .fold(f64::INFINITY, f64::min);
        let max = self
            .points
            .iter()
            .map(|point| point.value)
            .fold(f64::NEG_INFINITY, f64::max);
        let latest = self.points.last().map(|point| point.value).unwrap_or(0.0);
        let average =
            self.points.iter().map(|point| point.value).sum::<f64>() / total_points as f64;
        let points = downsample_points(&self.points, MAX_TREND_POINTS);
        Some(TrendSeries {
            key: self.key,
            variable_id: self.variable_id,
            component_key: self.component_key,
            label: self.label,
            unit: self.unit,
            points,
            total_points,
            min,
            max,
            latest,
            average,
            axis_min: self.axis_min,
            axis_max: self.axis_max,
        })
    }
}

/// Reduce una serie preservando el primer y último punto y repartiendo el resto.
pub fn downsample_points(points: &[TrendPoint], max_points: usize) -> Vec<TrendPoint> {
    if max_points == 0 || points.is_empty() {
        return Vec::new();
    }
    if points.len() <= max_points {
        return points.to_vec();
    }
    if max_points == 1 {
        return vec![points[0].clone()];
    }
    let last_index = points.len() - 1;
    let mut out = Vec::with_capacity(max_points);
    let mut previous_index: Option<usize> = None;
    for step in 0..max_points {
        let index = ((step as f64 * last_index as f64) / (max_points - 1) as f64).round() as usize;
        let index = index.min(last_index);
        if previous_index != Some(index) {
            out.push(points[index].clone());
            previous_index = Some(index);
        }
    }
    out
}

/// Construye series agrupadas por variable/componente:
/// - simples y de rango: una serie por variable;
/// - compuestas: una serie por componente (p. ej. sistólica/diastólica).
pub fn build_trend_series(
    measurements: &[ReportMeasurement],
    translator: &ReportTranslator,
) -> Vec<TrendSeries> {
    let mut series: Vec<Accumulator> = Vec::new();
    let mut index_by_key: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();

    let mut push_point = |acc: &mut Vec<Accumulator>,
                          key: String,
                          variable_id: &str,
                          component_key: Option<String>,
                          label: String,
                          unit: Option<String>,
                          point: TrendPoint,
                          axis: Option<(f64, f64)>| {
        let index = if let Some(index) = index_by_key.get(&key) {
            *index
        } else {
            let index = acc.len();
            index_by_key.insert(key.clone(), index);
            acc.push(Accumulator {
                key,
                variable_id: variable_id.to_string(),
                component_key,
                label,
                unit,
                points: Vec::new(),
                axis_min: axis.map(|(min, _)| min),
                axis_max: axis.map(|(_, max)| max),
            });
            index
        };
        acc[index].points.push(point);
    };

    for measurement in measurements {
        if !is_trend_variable(measurement) {
            continue;
        }
        match measurement.input_type {
            MeasurementInputType::Composite => {
                let variable_label = translator.label(&measurement.label_key, &measurement.label);
                for component in &measurement.components {
                    let Some(value) = measurement.values.get(&component.key) else {
                        continue;
                    };
                    let component_label = translator.label(&component.label_key, &component.label);
                    let label = format!("{variable_label} · {component_label}");
                    let key = format!("{}:{}", measurement.variable_id, component.key);
                    push_point(
                        &mut series,
                        key,
                        &measurement.variable_id,
                        Some(component.key.clone()),
                        label,
                        component.unit.clone().or_else(|| measurement.unit.clone()),
                        TrendPoint {
                            measured_at: measurement.measured_at.clone(),
                            value: *value,
                        },
                        None,
                    );
                }
            }
            MeasurementInputType::Number | MeasurementInputType::Range => {
                let Some(value) = measurement.values.get("value") else {
                    continue;
                };
                let label = translator.label(&measurement.label_key, &measurement.label);
                let axis = if measurement.input_type == MeasurementInputType::Range {
                    measurement
                        .validation
                        .as_ref()
                        .map(|range| (range.min, range.max))
                } else {
                    None
                };
                push_point(
                    &mut series,
                    measurement.variable_id.clone(),
                    &measurement.variable_id,
                    None,
                    label,
                    measurement.unit.clone(),
                    TrendPoint {
                        measured_at: measurement.measured_at.clone(),
                        value: *value,
                    },
                    axis,
                );
            }
        }
    }

    series
        .into_iter()
        .filter_map(Accumulator::finish)
        .take(MAX_TREND_SERIES)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ReportLanguage;
    use crate::model::{ReportMeasurementComponent, ReportNumericRange};

    fn measurement(
        variable_id: &str,
        label_key: &str,
        label: &str,
        input_type: MeasurementInputType,
        values: &[(&str, f64)],
        measured_at: &str,
        unit: Option<&str>,
        validation: Option<(f64, f64)>,
        components: Vec<ReportMeasurementComponent>,
    ) -> ReportMeasurement {
        ReportMeasurement {
            variable_id: variable_id.into(),
            label_key: label_key.into(),
            label: label.into(),
            input_type,
            values: values.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            components,
            validation: validation.map(|(min, max)| ReportNumericRange { min, max }),
            value: String::new(),
            unit: unit.map(str::to_string),
            measured_at: measured_at.into(),
            note: None,
            recorded_by: None,
        }
    }

    fn bp_component(key: &str, label_key: &str, label: &str) -> ReportMeasurementComponent {
        ReportMeasurementComponent {
            key: key.into(),
            label_key: label_key.into(),
            label: label.into(),
            unit: Some("mmHg".into()),
        }
    }

    #[test]
    fn builds_simple_series_sorted_with_stats_and_downsampling() {
        let tr = ReportTranslator::new(ReportLanguage::En);
        let mut measurements: Vec<ReportMeasurement> = (0..30)
            .map(|index| {
                let day = 1 + index / 2;
                let hour = if index % 2 == 0 { "08" } else { "20" };
                measurement(
                    "glucose",
                    "variables.glucose.label",
                    "Glucemia",
                    MeasurementInputType::Number,
                    &[("value", 100.0 + index as f64)],
                    &format!("2026-12-{day:02}T{hour}:00"),
                    Some("mg/dL"),
                    None,
                    vec![],
                )
            })
            .collect();
        measurements.reverse(); // desordenadas: el builder debe ordenar

        let series = build_trend_series(&measurements, &tr);
        assert_eq!(series.len(), 1);
        let glucose = &series[0];
        assert_eq!(glucose.label, "Blood Glucose");
        assert_eq!(glucose.component_key, None);
        assert_eq!(glucose.total_points, 30);
        assert_eq!(glucose.points.len(), MAX_TREND_POINTS);
        assert_eq!(
            glucose.points.first().unwrap().measured_at,
            "2026-12-01T08:00"
        );
        assert_eq!(
            glucose.points.last().unwrap().measured_at,
            "2026-12-15T20:00"
        );
        assert_eq!(glucose.min, 100.0);
        assert_eq!(glucose.max, 129.0);
        assert_eq!(glucose.latest, 129.0);
        assert!((glucose.average - 114.5).abs() < 1e-9);
        assert!(
            glucose
                .points
                .windows(2)
                .all(|pair| { pair[0].measured_at <= pair[1].measured_at })
        );
    }

    #[test]
    fn splits_composite_measurements_into_one_series_per_component() {
        let tr = ReportTranslator::new(ReportLanguage::Es);
        let components = vec![
            bp_component("sys", "variables.blood_pressure.sys", "Sistólica"),
            bp_component("dia", "variables.blood_pressure.dia", "Diastólica"),
        ];
        let measurements = vec![
            measurement(
                "blood_pressure",
                "variables.blood_pressure.label",
                "Presión Arterial",
                MeasurementInputType::Composite,
                &[("sys", 120.0), ("dia", 80.0)],
                "2026-12-10T09:00",
                None,
                None,
                components.clone(),
            ),
            measurement(
                "blood_pressure",
                "variables.blood_pressure.label",
                "Presión Arterial",
                MeasurementInputType::Composite,
                &[("sys", 130.0), ("dia", 85.0)],
                "2026-12-12T09:00",
                None,
                None,
                components,
            ),
        ];

        let series = build_trend_series(&measurements, &tr);
        assert_eq!(series.len(), 2);
        assert_eq!(series[0].component_key.as_deref(), Some("sys"));
        assert_eq!(series[0].label, "Presión Arterial · Sistólica");
        assert_eq!(series[0].unit.as_deref(), Some("mmHg"));
        assert_eq!(
            series[0].points.iter().map(|p| p.value).collect::<Vec<_>>(),
            vec![120.0, 130.0]
        );
        assert_eq!(series[1].component_key.as_deref(), Some("dia"));
        assert_eq!(series[1].label, "Presión Arterial · Diastólica");
        assert_eq!(
            series[1].points.iter().map(|p| p.value).collect::<Vec<_>>(),
            vec![80.0, 85.0]
        );
    }

    #[test]
    fn range_series_keeps_validation_axis_and_single_points_are_valid() {
        let tr = ReportTranslator::new(ReportLanguage::En);
        let measurements = vec![measurement(
            "pain",
            "variables.pain.label",
            "Dolor",
            MeasurementInputType::Range,
            &[("value", 7.0)],
            "2026-12-10T09:00",
            Some("/10"),
            Some((1.0, 10.0)),
            vec![],
        )];
        let series = build_trend_series(&measurements, &tr);
        assert_eq!(series.len(), 1);
        assert_eq!(series[0].label, "Pain");
        assert_eq!(series[0].points.len(), 1);
        assert_eq!(series[0].axis_min, Some(1.0));
        assert_eq!(series[0].axis_max, Some(10.0));
        assert_eq!(series[0].latest, 7.0);
        assert_eq!(series[0].average, 7.0);
    }

    #[test]
    fn excludes_constant_height_from_trends() {
        let tr = ReportTranslator::new(ReportLanguage::Es);
        let measurements = vec![
            measurement(
                "height",
                "variables.height.label",
                "Talla",
                MeasurementInputType::Number,
                &[("value", 170.0)],
                "2026-12-10T09:00",
                Some("cm"),
                None,
                vec![],
            ),
            measurement(
                "height",
                "variables.height.label",
                "Talla",
                MeasurementInputType::Number,
                &[("value", 171.0)],
                "2026-12-12T09:00",
                Some("cm"),
                None,
                vec![],
            ),
            measurement(
                "weight",
                "variables.weight.label",
                "Peso",
                MeasurementInputType::Number,
                &[("value", 70.0)],
                "2026-12-10T09:00",
                Some("kg"),
                None,
                vec![],
            ),
            measurement(
                "legacy_height",
                "variables.height.label",
                "Talla",
                MeasurementInputType::Number,
                &[("value", 170.0)],
                "2026-12-10T09:00",
                Some("cm"),
                None,
                vec![],
            ),
        ];

        let series = build_trend_series(&measurements, &tr);
        assert_eq!(series.len(), 1);
        assert_eq!(series[0].variable_id, "weight");
        assert_eq!(series[0].label, "Peso");
    }

    #[test]
    fn skips_empty_and_limits_number_of_series() {
        let tr = ReportTranslator::new(ReportLanguage::Es);
        let mut measurements = Vec::new();
        for variable_index in 0..(MAX_TREND_SERIES + 3) {
            for point_index in 0..2 {
                measurements.push(measurement(
                    &format!("var_{variable_index}"),
                    "variables.desconocida.label",
                    &format!("Var {variable_index}"),
                    MeasurementInputType::Number,
                    &[("value", point_index as f64 + 1.0)],
                    &format!("2026-12-1{point_index}T09:00"),
                    None,
                    None,
                    vec![],
                ));
            }
        }
        // Una medición sin valor numérico no debe crear una serie.
        measurements.push(measurement(
            "empty",
            "variables.mood.label",
            "Ánimo",
            MeasurementInputType::Number,
            &[],
            "2026-12-10T09:00",
            None,
            None,
            vec![],
        ));

        let series = build_trend_series(&measurements, &tr);
        assert_eq!(series.len(), MAX_TREND_SERIES);
        assert!(series.iter().all(|item| item.points.len() == 2));
        assert_eq!(series[0].label, "Var 0");
    }

    #[test]
    fn downsample_preserves_endpoints_and_handles_small_inputs() {
        let points: Vec<TrendPoint> = (0..10)
            .map(|i| TrendPoint {
                measured_at: format!("2026-12-{:02}T09:00", i + 1),
                value: i as f64,
            })
            .collect();
        assert_eq!(downsample_points(&points, 0).len(), 0);
        assert_eq!(downsample_points(&points, 1).len(), 1);
        assert_eq!(downsample_points(&points, 10).len(), 10);
        let reduced = downsample_points(&points, 4);
        assert_eq!(reduced.len(), 4);
        assert_eq!(reduced.first().unwrap().value, 0.0);
        assert_eq!(reduced.last().unwrap().value, 9.0);
        assert_eq!(
            reduced.iter().map(|p| p.value).collect::<Vec<_>>(),
            vec![0.0, 3.0, 6.0, 9.0]
        );
    }
}
