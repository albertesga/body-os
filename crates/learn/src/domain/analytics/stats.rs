//! Statistics for period comparisons: Wilson score intervals, Newcombe's hybrid-score interval for a
//! difference of two independent proportions, and the trend decision rule.
//!
//! TODO(verify): Newcombe's hybrid score formulas below follow the commonly published form of
//! method 10 ([NEWCOMBE-1998], Stat Med 17:873–890); check them against the original paper.
//! The minimum number of observations is a configurable product convention, not scientific data.

use serde::Serialize;
use ts_rs::TS;

/// Two-sided 95 % normal quantile (convention; fixed for now).
pub const Z_95: f64 = 1.959_963_984_540_054;

/// Default minimum comparable observations per period (product convention, configurable).
pub const DEFAULT_MIN_OBSERVATIONS: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export, export_to = "learn/")]
pub struct Interval {
    pub low: f64,
    pub high: f64,
}

/// Wilson score interval for a binomial proportion. `None` when there are no observations.
pub fn wilson(successes: u32, n: u32) -> Option<Interval> {
    if n == 0 || successes > n {
        return None;
    }
    let n_f = f64::from(n);
    let p = f64::from(successes) / n_f;
    let z2 = Z_95 * Z_95;
    let denom = 1.0 + z2 / n_f;
    let centre = (p + z2 / (2.0 * n_f)) / denom;
    let half = Z_95 * (p * (1.0 - p) / n_f + z2 / (4.0 * n_f * n_f)).sqrt() / denom;
    Some(Interval {
        low: (centre - half).max(0.0),
        high: (centre + half).min(1.0),
    })
}

/// Newcombe hybrid-score interval for `p_current - p_previous` (independent samples).
pub fn newcombe_difference(
    cur_successes: u32,
    cur_n: u32,
    prev_successes: u32,
    prev_n: u32,
) -> Option<Interval> {
    let a = wilson(cur_successes, cur_n)?;
    let b = wilson(prev_successes, prev_n)?;
    let p1 = f64::from(cur_successes) / f64::from(cur_n);
    let p2 = f64::from(prev_successes) / f64::from(prev_n);
    let d = p1 - p2;
    let low = d - ((p1 - a.low).powi(2) + (b.high - p2).powi(2)).sqrt();
    let high = d + ((a.high - p1).powi(2) + (p2 - b.low).powi(2)).sqrt();
    Some(Interval { low, high })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum Trend {
    /// Not enough comparable observations in one of the periods: no direction is claimed.
    Insufficient,
    /// Enough data, but the interval of the difference includes 0.
    NoDetectableChange,
    Improvement,
    Decline,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ProportionComparison {
    pub current_successes: u32,
    pub current_n: u32,
    pub previous_successes: u32,
    pub previous_n: u32,
    pub current_rate: Option<f64>,
    pub previous_rate: Option<f64>,
    /// Absolute change in percentage points (0..1 scale), when both rates exist.
    pub absolute_change: Option<f64>,
    pub difference_interval: Option<Interval>,
    pub trend: Trend,
    pub min_observations: u32,
}

/// Compares a proportion across two periods. A direction is only reported when both periods reach
/// `min_observations` and the difference interval excludes 0.
pub fn compare_proportions(
    cur_successes: u32,
    cur_n: u32,
    prev_successes: u32,
    prev_n: u32,
    min_observations: u32,
) -> ProportionComparison {
    let rate = |s: u32, n: u32| (n > 0).then(|| f64::from(s) / f64::from(n));
    let current_rate = rate(cur_successes, cur_n);
    let previous_rate = rate(prev_successes, prev_n);
    let absolute_change = match (current_rate, previous_rate) {
        (Some(c), Some(p)) => Some(c - p),
        _ => None,
    };
    let difference_interval = newcombe_difference(cur_successes, cur_n, prev_successes, prev_n);
    let enough = cur_n >= min_observations && prev_n >= min_observations;
    let trend = match (enough, difference_interval) {
        (true, Some(iv)) if iv.low > 0.0 => Trend::Improvement,
        (true, Some(iv)) if iv.high < 0.0 => Trend::Decline,
        (true, Some(_)) => Trend::NoDetectableChange,
        _ => Trend::Insufficient,
    };
    ProportionComparison {
        current_successes: cur_successes,
        current_n: cur_n,
        previous_successes: prev_successes,
        previous_n: prev_n,
        current_rate,
        previous_rate,
        absolute_change,
        difference_interval,
        trend,
        min_observations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wilson_handles_empty_and_invalid() {
        assert!(wilson(0, 0).is_none());
        assert!(wilson(5, 4).is_none());
    }

    #[test]
    fn wilson_known_value() {
        // 8/10 at 95 %: widely tabulated Wilson interval ≈ [0.490, 0.943].
        let iv = wilson(8, 10).unwrap();
        assert!((iv.low - 0.490).abs() < 0.002, "{iv:?}");
        assert!((iv.high - 0.943).abs() < 0.002, "{iv:?}");
    }

    #[test]
    fn wilson_stays_within_unit_interval() {
        let iv = wilson(10, 10).unwrap();
        assert!(iv.high <= 1.0 && iv.low > 0.6);
        let iv = wilson(0, 10).unwrap();
        assert!(iv.low >= 0.0 && iv.high < 0.4);
    }

    #[test]
    fn small_samples_are_insufficient_even_with_big_jump() {
        let c = compare_proportions(7, 10, 3, 5, 10);
        assert_eq!(c.trend, Trend::Insufficient);
        let c = compare_proportions(4, 5, 3, 5, 10);
        assert_eq!(c.trend, Trend::Insufficient);
        assert!((c.absolute_change.unwrap() - 0.2).abs() < 1e-9);
    }

    #[test]
    fn large_clear_difference_is_improvement() {
        let c = compare_proportions(72, 90, 48, 80, 10);
        assert_eq!(c.trend, Trend::Improvement);
        assert!(c.difference_interval.unwrap().low > 0.0);
    }

    #[test]
    fn large_decline_is_reported() {
        let c = compare_proportions(48, 80, 72, 90, 10);
        assert_eq!(c.trend, Trend::Decline);
    }

    #[test]
    fn small_change_with_enough_data_is_not_detectable() {
        let c = compare_proportions(41, 60, 40, 60, 10);
        assert_eq!(c.trend, Trend::NoDetectableChange);
    }

    #[test]
    fn empty_previous_period_is_insufficient() {
        let c = compare_proportions(8, 10, 0, 0, 10);
        assert_eq!(c.trend, Trend::Insufficient);
        assert!(c.absolute_change.is_none());
    }
}
