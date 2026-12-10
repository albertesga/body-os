//! The five honest states of a comparison (prompt 8), derived from the dashboard's
//! change rule (`dashboard::card`, decided by Tito) and the measurement-error verdict
//! of `assessment::compare`. Nothing here re-implements rounding, direction or the
//! verdict: it only splits the dashboard's "maintained" into "no change" (zero at
//! display precision) and "possibly not significant" (within a verified MDC95).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::assessment::compare::{verdict, ErrorVerdict, Threshold};
use crate::assessment::{Direction, DisplayUnit};
use crate::dashboard::card::{better, change_of};

vocabulary!(
    ReportStatus {
        InsufficientData => "insufficient-data",
        NoChange => "no-change",
        PossiblyNotSignificant => "possibly-not-significant",
        Improved => "improved",
        Worsened => "worsened",
        NeutralChange => "neutral-change",
    }
);

/// Status with the numbers that explain it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Assessed {
    pub status: ReportStatus,
    /// current − reference at display precision, SI.
    pub abs: Option<f64>,
    /// Whole percent; None for ordinal units or a reference of 0.
    pub pct: Option<i32>,
    /// A verified threshold gave the verdict. False: "sin dato de fiabilidad".
    pub reliability_known: bool,
    /// Neutral metric (weight, waist…) judged only against its target: it reads
    /// "Hacia/Lejos de tu objetivo", never improvement or deterioration.
    #[serde(default)]
    pub toward_target: bool,
}

impl Assessed {
    pub fn insufficient() -> Self {
        Self {
            status: ReportStatus::InsufficientData,
            abs: None,
            pct: None,
            reliability_known: false,
            toward_target: false,
        }
    }
}

/// Classifies `current` against `reference` (both SI). `dir` is the effective
/// direction (`dashboard::card::effective_direction`).
pub fn classify(
    current: f64,
    reference: f64,
    unit: DisplayUnit,
    step: f64,
    dir: Direction,
    threshold: Option<&Threshold>,
) -> Assessed {
    let ch = change_of(current, reference, unit, step);
    let v = verdict(ch.abs, reference, threshold);
    let status = if ch.abs == 0.0 {
        ReportStatus::NoChange
    } else if v == ErrorVerdict::Within {
        ReportStatus::PossiblyNotSignificant
    } else {
        match dir {
            Direction::Neutral => ReportStatus::NeutralChange,
            d if better(ch.abs, 0.0, d) => ReportStatus::Improved,
            _ => ReportStatus::Worsened,
        }
    };
    Assessed {
        status,
        abs: Some(ch.abs),
        pct: ch.pct,
        reliability_known: v != ErrorVerdict::Unknown,
        toward_target: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assessment::ReliabilityStatistic;

    fn mdc(v: f64) -> Threshold {
        Threshold {
            statistic: ReliabilityStatistic::Mdc95,
            datum: v,
            mdc95: v,
            relative: false,
            population: "test".into(),
            source_id: "src".into(),
        }
    }

    #[test]
    fn within_error_is_possibly_not_significant() {
        // CMJ 38.0 → 39.0 cm with MDC95 1.5 cm.
        let a = classify(
            0.39,
            0.38,
            DisplayUnit::Cm,
            0.001,
            Direction::HigherBetter,
            Some(&mdc(0.015)),
        );
        assert_eq!(a.status, ReportStatus::PossiblyNotSignificant);
        assert!(a.reliability_known);
    }

    #[test]
    fn beyond_error_is_improved() {
        let a = classify(
            0.41,
            0.38,
            DisplayUnit::Cm,
            0.001,
            Direction::HigherBetter,
            Some(&mdc(0.015)),
        );
        assert_eq!(a.status, ReportStatus::Improved);
        assert!(a.reliability_known);
        assert_eq!(a.abs, Some(0.03));
        assert_eq!(a.pct, Some(8));
    }

    #[test]
    fn without_reliability_by_direction_with_flag() {
        let a = classify(
            46.0,
            44.0,
            DisplayUnit::Kg,
            0.1,
            Direction::HigherBetter,
            None,
        );
        assert_eq!(a.status, ReportStatus::Improved);
        assert!(!a.reliability_known);
        let w = classify(
            1.93,
            1.88,
            DisplayUnit::S,
            0.01,
            Direction::LowerBetter,
            None,
        );
        assert_eq!(w.status, ReportStatus::Worsened);
    }

    #[test]
    fn equal_at_display_precision_is_no_change() {
        let a = classify(74.24, 74.21, DisplayUnit::Kg, 0.1, Direction::Neutral, None);
        assert_eq!(a.status, ReportStatus::NoChange);
        assert_eq!(a.abs, Some(0.0));
    }

    #[test]
    fn neutral_metric_is_not_judged() {
        let a = classify(74.2, 76.0, DisplayUnit::Kg, 0.1, Direction::Neutral, None);
        assert_eq!(a.status, ReportStatus::NeutralChange);
        assert_eq!(a.abs, Some(-1.8));
        assert_eq!(a.pct, Some(-2));
    }

    #[test]
    fn ordinal_units_have_no_percent() {
        let a = classify(
            4.0,
            3.0,
            DisplayUnit::Level,
            1.0,
            Direction::HigherBetter,
            None,
        );
        assert_eq!(a.pct, None);
        assert_eq!(a.abs, Some(1.0));
    }
}
