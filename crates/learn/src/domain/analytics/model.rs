//! Indicator model shared by the analytics queries and the UI. Every indicator declares what kind
//! of evidence it is (consumption, recall, application or activity); kinds are never mixed.
use serde::Serialize;
use ts_rs::TS;

use super::stats::ProportionComparison;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum IndicatorKind {
    /// Exposure: content captured or watched. Not learning by itself.
    Consumption,
    /// Retrieval outcomes (reviews, practice attempts).
    Recall,
    /// Use of knowledge in production or in the real world.
    Application,
    /// Sessions, time and consistency.
    Activity,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(export, export_to = "learn/")]
pub enum IndicatorValue {
    Count {
        current: i64,
        previous: Option<i64>,
        absolute_change: Option<i64>,
    },
    Proportion {
        comparison: ProportionComparison,
    },
    /// The source of this indicator has no records (or is not available yet): not zero.
    NoData,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Indicator {
    pub key: String,
    pub label: String,
    pub kind: IndicatorKind,
    pub unit: String,
    pub description: String,
    pub value: IndicatorValue,
}

pub fn count_value(current: i64, previous: Option<i64>) -> IndicatorValue {
    IndicatorValue::Count {
        current,
        previous,
        absolute_change: previous.map(|p| current - p),
    }
}

/// Ordinal rubric results of one capability dimension. Shown as a distribution and a median;
/// never averaged into a single score. A personal rubric is not an externally validated measure.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct RubricDistribution {
    pub dimension_key: String,
    pub dimension_label: String,
    pub n: u32,
    /// Counts in five equal ratio bands: 0–20 %, …, 80–100 %.
    pub bands: [u32; 5],
    pub median: Option<f64>,
}

/// Fixed note attached to every rubric result.
pub const RUBRIC_NOTE: &str =
    "Evaluación personal con rúbrica; no es una medida validada externamente.";

pub fn rubric_bands(ratios: &[f64]) -> [u32; 5] {
    let mut bands = [0u32; 5];
    for r in ratios {
        let i = ((r.clamp(0.0, 1.0) * 5.0).floor() as usize).min(4);
        bands[i] += 1;
    }
    bands
}

pub fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let mid = v.len() / 2;
    Some(if v.len() % 2 == 1 {
        v[mid]
    } else {
        (v[mid - 1] + v[mid]) / 2.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_cover_edges() {
        assert_eq!(rubric_bands(&[0.0, 0.19, 0.2, 0.99, 1.0]), [2, 1, 0, 0, 2]);
    }

    #[test]
    fn median_even_odd_empty() {
        assert_eq!(median(&[]), None);
        assert_eq!(median(&[0.5, 0.1, 0.9]), Some(0.5));
        assert!((median(&[0.2, 0.4]).unwrap() - 0.3).abs() < 1e-12);
    }

    #[test]
    fn change_is_absolute_and_optional() {
        match count_value(5, Some(3)) {
            IndicatorValue::Count {
                absolute_change, ..
            } => assert_eq!(absolute_change, Some(2)),
            _ => panic!(),
        }
        match count_value(5, None) {
            IndicatorValue::Count {
                absolute_change, ..
            } => assert_eq!(absolute_change, None),
            _ => panic!(),
        }
    }
}
