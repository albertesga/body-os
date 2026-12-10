//! Comparison of a result with earlier ones, and whether a difference is within the
//! measurement error. Only results of the same metric, measurement source and side are
//! compared; corrected (superseded) results are left out by the caller.
//!
//! Measurement-error verdict: only with a verified point datum. MDC95 is used as is;
//! from a SEM or typical error, MDC95 = 1.96 × √2 × SEM (Mokkink et al. 2023, verified;
//! Hopkins 2000: typical error = within-subject SD = SEM); from a CV, the same in
//! relative terms on the reference value. Ranges and MDC90 never give a verdict, and
//! no threshold is invented.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    AssessmentCatalog, Direction, MeasurementSource, MetricDef, ReliabilityStatistic, Side,
    TimingMethod, ValueKind,
};
use crate::civil_date::{days_in_month, CivilDate};

/// 1.96 × √2.
pub const MDC95_FACTOR: f64 = 1.96 * std::f64::consts::SQRT_2;
/// Window before "N months ago" in which a result still counts.
pub const WINDOW_DAYS: i64 = 31;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Point {
    pub group_id: String,
    pub performed_at: String,
    pub performed_on: String,
    pub value: f64,
    pub source: MeasurementSource,
    pub side: Side,
    pub value_kind: ValueKind,
    pub timing_method: Option<TimingMethod>,
}

/// Both points carry a timing or measuring method and they differ.
pub fn timing_differs(a: &Point, b: &Point) -> bool {
    matches!((a.timing_method, b.timing_method), (Some(x), Some(y)) if x != y)
}

pub fn both_estimates(a: &Point, b: &Point) -> bool {
    a.value_kind == ValueKind::Estimated && b.value_kind == ValueKind::Estimated
}

vocabulary!(
    ReferenceKind {
        Last => "last",
        Best => "best",
        ThreeMonths => "three-months",
        SixMonths => "six-months",
        TwelveMonths => "twelve-months",
    }
);

vocabulary!(
    ErrorVerdict {
        Within => "within",
        Beyond => "beyond",
        Unknown => "unknown",
    }
);

/// Verified threshold used for the verdict, with where it comes from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Threshold {
    pub statistic: ReliabilityStatistic,
    pub datum: f64,
    /// MDC95 in SI units, or in % of the reference value when `relative`.
    pub mdc95: f64,
    pub relative: bool,
    pub population: String,
    pub source_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Reference {
    pub kind: ReferenceKind,
    pub point: Option<Point>,
    /// current − reference, SI.
    pub diff: Option<f64>,
    pub diff_pct: Option<f64>,
    pub verdict: ErrorVerdict,
    /// The current result is better than the reference (by the metric's direction).
    pub improved: Option<bool>,
    /// Different timing or measuring method: not directly comparable.
    pub timing_differs: bool,
    pub both_estimates: bool,
}

/// First verified point datum usable for a verdict, preferring MDC95, then SEM or
/// typical error, then CV.
pub fn threshold(def: &MetricDef, catalog: &AssessmentCatalog) -> Option<Threshold> {
    use ReliabilityStatistic::*;
    let pick = |stats: &[ReliabilityStatistic]| {
        def.reliability.iter().find(|r| {
            stats.contains(&r.statistic) && r.value.is_some() && catalog.is_verified(&r.source_id)
        })
    };
    let (r, mdc95, relative) = if let Some(r) = pick(&[Mdc95]) {
        (r, r.value?, false)
    } else if let Some(r) = pick(&[Sem, TypicalError]) {
        (r, r.value? * MDC95_FACTOR, false)
    } else {
        let r = pick(&[CvPercent])?;
        (r, r.value? * MDC95_FACTOR, true)
    };
    Some(Threshold {
        statistic: r.statistic,
        datum: r.value?,
        mdc95,
        relative,
        population: r.population.clone(),
        source_id: r.source_id.clone(),
    })
}

pub fn verdict(diff: f64, reference: f64, t: Option<&Threshold>) -> ErrorVerdict {
    let Some(t) = t else {
        return ErrorVerdict::Unknown;
    };
    let limit = if t.relative {
        reference.abs() * t.mdc95 / 100.0
    } else {
        t.mdc95
    };
    if diff.abs() <= limit {
        ErrorVerdict::Within
    } else {
        ErrorVerdict::Beyond
    }
}

/// `date` minus `months`, clamping the day to the target month's length.
pub fn months_before(date: CivilDate, months: u32) -> CivilDate {
    let (y, m, d) = date.ymd();
    let total = y * 12 + (m as i32 - 1) - months as i32;
    let (ty, tm) = (total.div_euclid(12), total.rem_euclid(12) as u32 + 1);
    CivilDate::from_ymd(ty, tm, d.min(days_in_month(ty, tm)))
        .unwrap_or_else(|| date.add_days(-30 * i64::from(months)))
}

fn better(a: f64, b: f64, dir: Direction) -> bool {
    match dir {
        Direction::LowerBetter => a < b,
        _ => a > b,
    }
}

fn on(p: &Point) -> Option<CivilDate> {
    CivilDate::parse(&p.performed_on)
}

/// References for `current` among `history` (same metric; filtered here by source and
/// side; must not contain superseded results).
pub fn references(
    current: &Point,
    history: &[Point],
    direction: Direction,
    t: Option<&Threshold>,
) -> Vec<Reference> {
    let earlier: Vec<&Point> = history
        .iter()
        .filter(|p| {
            p.group_id != current.group_id
                && p.source == current.source
                && p.side == current.side
                && p.performed_at.as_str() < current.performed_at.as_str()
        })
        .collect();
    let latest = |pts: &mut dyn Iterator<Item = &&Point>| {
        pts.max_by(|a, b| a.performed_at.cmp(&b.performed_at))
            .map(|p| (*p).clone())
    };
    let last = latest(&mut earlier.iter());
    let best = earlier
        .iter()
        .copied()
        .reduce(|a, b| {
            if better(b.value, a.value, direction) {
                b
            } else {
                a
            }
        })
        .cloned();
    let ago = |months: u32| {
        let today = on(current)?;
        let end = months_before(today, months);
        let start = end.add_days(-WINDOW_DAYS);
        latest(
            &mut earlier
                .iter()
                .filter(|p| on(p).is_some_and(|d| d >= start && d <= end)),
        )
    };
    let make = |kind, point: Option<Point>| {
        let diff = point.as_ref().map(|p| current.value - p.value);
        Reference {
            kind,
            diff_pct: point
                .as_ref()
                .filter(|p| p.value != 0.0)
                .map(|p| (current.value - p.value) / p.value.abs() * 100.0),
            verdict: match &point {
                Some(p) => verdict(current.value - p.value, p.value, t),
                None => ErrorVerdict::Unknown,
            },
            improved: match (&point, direction) {
                (_, Direction::Neutral) | (None, _) => None,
                (Some(p), d) => Some(better(current.value, p.value, d)),
            },
            timing_differs: point.as_ref().is_some_and(|p| timing_differs(current, p)),
            both_estimates: point.as_ref().is_some_and(|p| both_estimates(current, p)),
            point,
            diff,
        }
    };
    vec![
        make(ReferenceKind::Last, last),
        make(ReferenceKind::Best, best),
        make(ReferenceKind::ThreeMonths, ago(3)),
        make(ReferenceKind::SixMonths, ago(6)),
        make(ReferenceKind::TwelveMonths, ago(12)),
    ]
}

/// Latest point of a `YYYY-MM` month for one source and side.
pub fn latest_in_month<'a>(
    points: &'a [Point],
    month: &str,
    source: MeasurementSource,
    side: Side,
) -> Option<&'a Point> {
    points
        .iter()
        .filter(|p| p.performed_on.starts_with(month) && p.source == source && p.side == side)
        .max_by(|a, b| a.performed_at.cmp(&b.performed_at))
}

pub fn is_month(s: &str) -> bool {
    s.len() == 7 && CivilDate::parse(&format!("{s}-01")).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: &str, on: &str, value: f64) -> Point {
        Point {
            group_id: id.into(),
            performed_at: format!("{on}T08:00:00Z"),
            performed_on: on.into(),
            value,
            source: MeasurementSource::Field,
            side: Side::None,
            value_kind: ValueKind::Measured,
            timing_method: None,
        }
    }

    #[test]
    fn different_timing_method_is_flagged() {
        let mut a = p("a", "2026-11-01", 3.10);
        a.timing_method = Some(TimingMethod::Photocells);
        let mut cur = p("b", "2026-12-01", 3.05);
        cur.timing_method = Some(TimingMethod::Stopwatch);
        let r = references(&cur, &[a.clone()], Direction::LowerBetter, None);
        assert!(r[0].timing_differs);
        cur.timing_method = Some(TimingMethod::Photocells);
        let r = references(&cur, &[a], Direction::LowerBetter, None);
        assert!(!r[0].timing_differs);
    }

    #[test]
    fn both_estimates_only_when_both_are() {
        let mut a = p("a", "2026-11-01", 50.0);
        a.value_kind = ValueKind::Estimated;
        let mut cur = p("b", "2026-12-01", 52.0);
        cur.value_kind = ValueKind::Estimated;
        let r = references(&cur, &[a.clone()], Direction::HigherBetter, None);
        assert!(r[0].both_estimates);
        cur.value_kind = ValueKind::Measured;
        let r = references(&cur, &[a], Direction::HigherBetter, None);
        assert!(!r[0].both_estimates);
    }

    #[test]
    fn sprint_lower_is_better() {
        let h = vec![
            p("a", "2026-09-01", 1.95),
            p("b", "2026-10-01", 1.90),
            p("c", "2026-11-01", 1.93),
        ];
        let cur = p("d", "2026-12-01", 1.91);
        let r = references(&cur, &h, Direction::LowerBetter, None);
        assert_eq!(r[0].point.as_ref().unwrap().group_id, "c");
        assert_eq!(r[1].point.as_ref().unwrap().value, 1.90);
        assert!((r[1].diff.unwrap() - 0.01).abs() < 1e-9);
        assert_eq!(r[1].improved, Some(false));
        assert_eq!(r[1].verdict, ErrorVerdict::Unknown);
    }

    #[test]
    fn no_data_twelve_months_ago() {
        let h = vec![p("a", "2026-07-10", 1.0)];
        let cur = p("b", "2026-12-10", 1.1);
        let r = references(&cur, &h, Direction::HigherBetter, None);
        assert!(r[4].point.is_none());
        assert_eq!(r[4].verdict, ErrorVerdict::Unknown);
    }

    #[test]
    fn three_month_window() {
        let h = vec![p("a", "2026-08-02", 1.0), p("b", "2026-08-20", 1.2)];
        let cur = p("c", "2026-12-10", 1.3);
        let r = references(&cur, &h, Direction::HigherBetter, None);
        assert_eq!(r[2].point.as_ref().unwrap().group_id, "b");
    }

    #[test]
    fn other_source_and_side_are_not_compared() {
        let mut w = p("a", "2026-11-01", 50.0);
        w.source = MeasurementSource::Wearable;
        let mut l = p("b", "2026-11-02", 0.1);
        l.side = Side::Left;
        let cur = p("c", "2026-12-01", 45.0);
        let r = references(&cur, &[w, l], Direction::HigherBetter, None);
        assert!(r.iter().all(|x| x.point.is_none()));
    }

    #[test]
    fn verdict_with_mdc_and_without() {
        let t = Threshold {
            statistic: ReliabilityStatistic::Mdc95,
            datum: 1.5,
            mdc95: 1.5,
            relative: false,
            population: "x".into(),
            source_id: "y".into(),
        };
        assert_eq!(verdict(1.0, 10.0, Some(&t)), ErrorVerdict::Within);
        assert_eq!(verdict(2.0, 10.0, Some(&t)), ErrorVerdict::Beyond);
        assert_eq!(verdict(2.0, 10.0, None), ErrorVerdict::Unknown);
    }

    #[test]
    fn cmj_range_gives_no_threshold() {
        let c = AssessmentCatalog::bundled();
        assert!(threshold(c.metric("countermovement-jump").unwrap(), c).is_none());
    }

    #[test]
    fn hop_uses_published_mdc95_and_knee_to_wall_uses_sem() {
        let c = AssessmentCatalog::bundled();
        let hop = threshold(c.metric("single-leg-hop").unwrap(), c).unwrap();
        assert_eq!(hop.statistic, ReliabilityStatistic::Mdc95);
        assert!((hop.mdc95 - 0.1278).abs() < 1e-9);
        let ktw = threshold(c.metric("knee-to-wall").unwrap(), c).unwrap();
        assert_eq!(ktw.statistic, ReliabilityStatistic::Sem);
        assert!((ktw.mdc95 - 0.0047 * MDC95_FACTOR).abs() < 1e-12);
        // 505: typical error preferred over CV.
        let t505 = threshold(c.metric("cod-505").unwrap(), c).unwrap();
        assert_eq!(t505.statistic, ReliabilityStatistic::TypicalError);
    }

    #[test]
    fn relative_threshold_uses_reference() {
        let t = Threshold {
            statistic: ReliabilityStatistic::CvPercent,
            datum: 2.0,
            mdc95: 2.0 * MDC95_FACTOR,
            relative: true,
            population: "x".into(),
            source_id: "y".into(),
        };
        // 5.54 % of 10 = 0.554
        assert_eq!(verdict(0.5, 10.0, Some(&t)), ErrorVerdict::Within);
        assert_eq!(verdict(0.6, 10.0, Some(&t)), ErrorVerdict::Beyond);
    }

    #[test]
    fn months_before_clamps_day() {
        let d = CivilDate::parse("2026-05-31").unwrap();
        assert_eq!(months_before(d, 3).to_string(), "2026-02-28");
        assert_eq!(
            months_before(CivilDate::parse("2026-02-10").unwrap(), 12).to_string(),
            "2025-02-10"
        );
    }

    #[test]
    fn month_latest() {
        let pts = vec![
            p("a", "2026-10-03", 1.0),
            p("b", "2026-10-20", 2.0),
            p("c", "2026-12-01", 3.0),
        ];
        assert_eq!(
            latest_in_month(&pts, "2026-10", MeasurementSource::Field, Side::None)
                .unwrap()
                .group_id,
            "b"
        );
        assert!(latest_in_month(&pts, "2026-11", MeasurementSource::Field, Side::None).is_none());
        assert!(is_month("2026-10") && !is_month("2026-13"));
    }
}
