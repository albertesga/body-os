//! One card per series: an assessment metric (one source and side) or the training
//! e1RM of one exercise. Values are compared at display precision so a difference
//! smaller than what the UI shows is never called a change.
//!
//! Change rule (decided by Tito, 2026-12-10): by the direction of the last change, with
//! the measurement-error verdict next to it when a verified datum exists
//! (`assessment::compare`), and "sin dato de fiabilidad" otherwise. Training e1RM uses
//! the stagnation rule of the performance-analytics skill (no e1RM improvement in the
//! last 3 sessions) and needs at least 4 sessions in the period.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::dimensions::DimensionId;
use super::period::PeriodRange;
use super::targets::{self, MetricTarget, TargetStatus};
use super::CardSource;
use crate::assessment::compare::{verdict, ErrorVerdict, Threshold};
use crate::assessment::{Direction, DisplayUnit, EvidenceClass, Side};

/// Sessions with e1RM in the period needed to classify training strength: the last
/// 3 sessions plus at least one earlier one to compare with.
pub const MIN_TRAINING_SESSIONS: usize = 4;
/// Sessions that make up the "recent" block of the stagnation rule.
pub const RECENT_SESSIONS: usize = 3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SeriesPoint {
    /// Local date `YYYY-MM-DD`.
    pub on: String,
    /// UTC instant, for ordering.
    pub at: String,
    /// SI units.
    pub value: f64,
    pub estimated: bool,
}

vocabulary!(
    ChangeClass {
        Improved => "improved",
        Maintained => "maintained",
        Worsened => "worsened",
        NeutralChange => "neutral-change",
        InsufficientData => "insufficient-data",
        NotMeasured => "not-measured",
    }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Change {
    /// current − previous at display precision, SI.
    pub abs: f64,
    /// Whole percent; None for ordinal units or a previous value of 0.
    pub pct: Option<i32>,
}

/// Training stagnation rule, with the numbers that explain it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrendBasis {
    pub sessions: u32,
    pub recent_best: Option<f64>,
    pub earlier_best: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PeriodDelta {
    pub previous: Option<SeriesPoint>,
    pub current: Option<SeriesPoint>,
    pub diff: Option<f64>,
    pub verdict: ErrorVerdict,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MetricCard {
    pub key: String,
    pub source: CardSource,
    /// metric_id or exercise_id.
    pub ref_id: String,
    pub side: Side,
    pub name: String,
    pub dimension: DimensionId,
    pub subdimension: String,
    pub display_unit: DisplayUnit,
    pub direction: Direction,
    pub evidence_class: EvidenceClass,
    /// Stored points inside the period, oldest first. Nothing else is drawn.
    pub points: Vec<SeriesPoint>,
    pub total_points: u32,
    /// Latest point in the period.
    pub current: Option<SeriesPoint>,
    /// Point just before `current` (it may be older than the period).
    pub previous: Option<SeriesPoint>,
    pub change: Option<Change>,
    /// Best of the whole history by direction; None for neutral metrics.
    pub best: Option<SeriesPoint>,
    pub classification: ChangeClass,
    pub verdict: ErrorVerdict,
    pub threshold: Option<Threshold>,
    pub trend: Option<TrendBasis>,
    pub target: Option<TargetStatus>,
    pub period_compare: Option<PeriodDelta>,
    /// Results of other measurement sources exist and are not in this series.
    pub other_sources_excluded: bool,
    /// Display and comparison step in SI (the load increment for e1RM).
    pub display_step_si: f64,
    /// Short citation of the threshold's source ("Markovic et al. 2004").
    pub threshold_source: Option<String>,
}

pub struct CardInput {
    pub key: String,
    pub source: CardSource,
    pub ref_id: String,
    pub side: Side,
    pub name: String,
    pub dimension: DimensionId,
    pub subdimension: String,
    pub unit: DisplayUnit,
    pub direction: Direction,
    pub evidence_class: EvidenceClass,
    /// Whole history of one source and side (no corrected results), any order.
    pub points: Vec<SeriesPoint>,
    pub threshold: Option<Threshold>,
    /// Training e1RM: load increment (values are already floored to it).
    pub increment_kg: Option<f64>,
    pub target: Option<MetricTarget>,
    pub other_sources_excluded: bool,
}

/// Display precision in SI units.
pub fn step_si(unit: DisplayUnit, increment_kg: Option<f64>) -> f64 {
    match unit {
        DisplayUnit::Kg => increment_kg.filter(|i| *i > 0.0).unwrap_or(0.1),
        DisplayUnit::Cm => 0.001,
        DisplayUnit::M | DisplayUnit::S => 0.01,
        DisplayUnit::MlKgMin => 0.1,
        DisplayUnit::Reps | DisplayUnit::Bpm | DisplayUnit::Deg | DisplayUnit::Level => 1.0,
    }
}

pub fn round_to(v: f64, step: f64) -> f64 {
    let r = (v / step).round() * step;
    // Trim binary noise (0.30000000000000004).
    (r * 1e6).round() / 1e6
}

pub fn better(a: f64, b: f64, dir: Direction) -> bool {
    match dir {
        Direction::LowerBetter => a < b,
        Direction::HigherBetter => a > b,
        Direction::Neutral => false,
    }
}

/// Direction used to classify: the metric's own, or for neutral metrics the one the
/// active target points to.
pub fn effective_direction(
    dir: Direction,
    target: Option<&MetricTarget>,
    reference: Option<f64>,
) -> Direction {
    if dir != Direction::Neutral {
        return dir;
    }
    match target {
        Some(t) => match t.baseline_si.or(reference) {
            Some(b) if t.value_si < b => Direction::LowerBetter,
            Some(b) if t.value_si > b => Direction::HigherBetter,
            _ => Direction::Neutral,
        },
        None => Direction::Neutral,
    }
}

/// Change at display precision (shared with reports).
pub fn change_of(cur: f64, prev: f64, unit: DisplayUnit, step: f64) -> Change {
    let abs = round_to(round_to(cur, step) - round_to(prev, step), step);
    let pct = (unit != DisplayUnit::Level && prev != 0.0)
        .then(|| (abs / prev.abs() * 100.0).round() as i32);
    Change { abs, pct }
}

/// A neutral metric (weight, waist…) takes its direction from the starting value. A target
/// set before the first measurement starts at the first one taken from that day on.
fn with_baseline(
    mut t: MetricTarget,
    all: &[SeriesPoint],
    dir: Direction,
    step: f64,
) -> MetricTarget {
    if dir == Direction::Neutral && t.baseline_si.is_none() {
        t.baseline_si = all
            .iter()
            .find(|p| p.at >= t.created_at)
            .or(all.last())
            .map(|p| round_to(p.value, step));
    }
    t
}

fn latest_in<'a>(pts: &'a [SeriesPoint], range: &PeriodRange) -> Option<&'a SeriesPoint> {
    pts.iter().rev().find(|p| range.contains(&p.on))
}

pub fn build_card(
    input: CardInput,
    period: &PeriodRange,
    previous_period: Option<&PeriodRange>,
) -> MetricCard {
    let mut all = input.points;
    all.sort_by(|a, b| a.at.cmp(&b.at));
    let step = step_si(input.unit, input.increment_kg);
    let target = input
        .target
        .map(|t| with_baseline(t, &all, input.direction, step));
    let points: Vec<SeriesPoint> = all
        .iter()
        .filter(|p| period.contains(&p.on))
        .cloned()
        .collect();
    let current = points.last().cloned();
    let previous = current.as_ref().and_then(|c| {
        all.iter()
            .rev()
            .find(|p| p.at.as_str() < c.at.as_str())
            .cloned()
    });
    let change = match (&current, &previous) {
        (Some(c), Some(p)) => Some(change_of(c.value, p.value, input.unit, step)),
        _ => None,
    };
    let dir = effective_direction(
        input.direction,
        target.as_ref(),
        previous.as_ref().map(|p| p.value),
    );
    let best = (input.direction != Direction::Neutral)
        .then(|| {
            all.iter().cloned().reduce(|a, b| {
                if better(b.value, a.value, input.direction) {
                    b
                } else {
                    a
                }
            })
        })
        .flatten();
    let threshold = input.threshold;
    // The verdict uses the same rounded difference that is shown.
    let v = match (&change, &previous) {
        (Some(ch), Some(p)) => verdict(ch.abs, p.value, threshold.as_ref()),
        _ => ErrorVerdict::Unknown,
    };

    let (classification, trend) = match input.source {
        CardSource::Training => {
            let (class, basis) = training_trend(&points, dir);
            (class, Some(basis))
        }
        CardSource::Assessment => {
            let class = match (&current, &change) {
                (None, _) => ChangeClass::NotMeasured,
                (Some(_), None) => ChangeClass::InsufficientData,
                (Some(_), Some(ch)) if ch.abs == 0.0 || v == ErrorVerdict::Within => {
                    ChangeClass::Maintained
                }
                (Some(_), Some(ch)) => match dir {
                    Direction::Neutral => ChangeClass::NeutralChange,
                    d if better(ch.abs, 0.0, d) => ChangeClass::Improved,
                    _ => ChangeClass::Worsened,
                },
            };
            (class, None)
        }
    };

    let target = target.map(|t| {
        targets::status(
            t,
            current.as_ref().map(|c| round_to(c.value, step)),
            input.direction,
            step,
        )
    });

    let period_compare = previous_period.map(|prev| {
        let a = latest_in(&all, prev).cloned();
        let b = current.clone();
        let diff = match (&a, &b) {
            (Some(a), Some(b)) => Some(change_of(b.value, a.value, input.unit, step).abs),
            _ => None,
        };
        PeriodDelta {
            verdict: match (&a, diff) {
                (Some(a), Some(d)) if input.source == CardSource::Assessment => {
                    verdict(d, a.value, threshold.as_ref())
                }
                _ => ErrorVerdict::Unknown,
            },
            previous: a,
            current: b,
            diff,
        }
    });

    MetricCard {
        key: input.key,
        source: input.source,
        ref_id: input.ref_id,
        side: input.side,
        name: input.name,
        dimension: input.dimension,
        subdimension: input.subdimension,
        display_unit: input.unit,
        direction: input.direction,
        evidence_class: input.evidence_class,
        total_points: all.len() as u32,
        points,
        current,
        previous,
        change,
        best,
        classification,
        verdict: if input.source == CardSource::Training {
            ErrorVerdict::Unknown
        } else {
            v
        },
        threshold,
        trend,
        target,
        period_compare,
        other_sources_excluded: input.other_sources_excluded,
        display_step_si: step,
        threshold_source: None,
    }
}

/// "Markovic et al. 2004" from the catalog's author list and year.
/// An organisation ("American College of Sports Medicine") is kept whole.
pub fn short_citation(authors: &str, year: u32) -> String {
    let first_author = authors.split(',').next().unwrap_or("").trim();
    let words: Vec<&str> = first_author.split_whitespace().collect();
    let is_person =
        words.len() == 2 && words[1].len() <= 3 && words[1].chars().all(|c| c.is_ascii_uppercase());
    let name = if is_person { words[0] } else { first_author };
    let many = authors.contains(',') || authors.contains("et al");
    format!("{name}{} {year}", if many { " et al." } else { "" })
}

/// Stagnation rule on the e1RM sessions of the period (oldest first).
pub fn training_trend(points: &[SeriesPoint], dir: Direction) -> (ChangeClass, TrendBasis) {
    let n = points.len();
    let max = |s: &[SeriesPoint]| s.iter().map(|p| p.value).reduce(f64::max);
    let mut basis = TrendBasis {
        sessions: n as u32,
        recent_best: None,
        earlier_best: None,
    };
    if n == 0 {
        return (ChangeClass::NotMeasured, basis);
    }
    if n < MIN_TRAINING_SESSIONS {
        return (ChangeClass::InsufficientData, basis);
    }
    let (earlier, recent) = points.split_at(n - RECENT_SESSIONS);
    basis.recent_best = max(recent);
    basis.earlier_best = max(earlier);
    let (r, e) = (
        basis.recent_best.unwrap_or(0.0),
        basis.earlier_best.unwrap_or(0.0),
    );
    let class = if r == e {
        ChangeClass::Maintained
    } else if better(
        r,
        e,
        if dir == Direction::Neutral {
            Direction::HigherBetter
        } else {
            dir
        },
    ) {
        ChangeClass::Improved
    } else {
        ChangeClass::Worsened
    };
    (class, basis)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::civil_date::CivilDate;
    use crate::dashboard::period::PeriodKind;
    use crate::dashboard::targets::TargetKind;

    pub(crate) fn pt(on: &str, value: f64) -> SeriesPoint {
        SeriesPoint {
            on: on.into(),
            at: format!("{on}T10:00:00Z"),
            value,
            estimated: false,
        }
    }

    pub(crate) fn input(unit: DisplayUnit, dir: Direction, pts: Vec<SeriesPoint>) -> CardInput {
        CardInput {
            key: "assessment:x:none".into(),
            source: CardSource::Assessment,
            ref_id: "x".into(),
            side: Side::None,
            name: "X".into(),
            dimension: DimensionId::SpeedAgility,
            subdimension: "sprint".into(),
            unit,
            direction: dir,
            evidence_class: EvidenceClass::Personal,
            points: pts,
            threshold: None,
            increment_kg: None,
            target: None,
            other_sources_excluded: false,
        }
    }

    pub(crate) fn period(kind: PeriodKind) -> PeriodRange {
        PeriodRange::current(kind, CivilDate::parse("2026-12-10").unwrap())
    }

    #[test]
    fn sprint_card_values() {
        let c = build_card(
            input(
                DisplayUnit::S,
                Direction::LowerBetter,
                vec![
                    pt("2026-10-01", 1.95),
                    pt("2026-11-01", 1.90),
                    pt("2026-12-01", 1.93),
                ],
            ),
            &period(PeriodKind::All),
            None,
        );
        assert_eq!(c.current.as_ref().unwrap().value, 1.93);
        assert_eq!(c.previous.as_ref().unwrap().value, 1.90);
        assert_eq!(
            c.change,
            Some(Change {
                abs: 0.03,
                pct: Some(2)
            })
        );
        assert_eq!(c.best.as_ref().unwrap().value, 1.90);
        assert_eq!(c.classification, ChangeClass::Worsened);
        assert_eq!(c.verdict, ErrorVerdict::Unknown);
    }

    #[test]
    fn improvement_without_reliability_is_by_direction() {
        let c = build_card(
            input(
                DisplayUnit::S,
                Direction::LowerBetter,
                vec![pt("2026-11-01", 1.93), pt("2026-12-01", 1.88)],
            ),
            &period(PeriodKind::All),
            None,
        );
        assert_eq!(c.classification, ChangeClass::Improved);
        assert_eq!(c.verdict, ErrorVerdict::Unknown);
    }

    #[test]
    fn short_citation_names_first_author() {
        assert_eq!(
            short_citation("Markovic G, Dizdar D", 2004),
            "Markovic et al. 2004"
        );
        assert_eq!(short_citation("Nuzzo JL", 2024), "Nuzzo 2024");
        assert_eq!(short_citation("Riebe D, et al.", 2015), "Riebe et al. 2015");
        assert_eq!(
            short_citation("American College of Sports Medicine", 2021),
            "American College of Sports Medicine 2021"
        );
    }

    #[test]
    fn within_verified_error_is_maintained() {
        let mut i = input(
            DisplayUnit::Cm,
            Direction::HigherBetter,
            vec![pt("2026-11-01", 0.110), pt("2026-12-01", 0.115)],
        );
        i.threshold = Some(Threshold {
            statistic: crate::assessment::ReliabilityStatistic::Sem,
            datum: 0.0047,
            mdc95: 0.0047 * crate::assessment::compare::MDC95_FACTOR,
            relative: false,
            population: "p".into(),
            source_id: "s".into(),
        });
        let c = build_card(i, &period(PeriodKind::All), None);
        assert_eq!(c.verdict, ErrorVerdict::Within);
        assert_eq!(c.classification, ChangeClass::Maintained);
    }

    #[test]
    fn change_below_display_precision_is_maintained() {
        let c = build_card(
            input(
                DisplayUnit::Kg,
                Direction::HigherBetter,
                vec![pt("2026-11-01", 40.02), pt("2026-12-01", 40.04)],
            ),
            &period(PeriodKind::All),
            None,
        );
        assert_eq!(c.change.as_ref().unwrap().abs, 0.0);
        assert_eq!(c.classification, ChangeClass::Maintained);
    }

    #[test]
    fn ordinal_unit_has_no_percent() {
        let c = build_card(
            input(
                DisplayUnit::Level,
                Direction::HigherBetter,
                vec![pt("2026-11-01", 2.0), pt("2026-12-01", 3.0)],
            ),
            &period(PeriodKind::All),
            None,
        );
        assert_eq!(
            c.change,
            Some(Change {
                abs: 1.0,
                pct: None
            })
        );
    }

    #[test]
    fn neutral_metric_has_no_best_and_no_verdict_of_improvement() {
        let c = build_card(
            input(
                DisplayUnit::Kg,
                Direction::Neutral,
                vec![pt("2026-11-01", 75.0), pt("2026-12-01", 74.2)],
            ),
            &period(PeriodKind::All),
            None,
        );
        assert!(c.best.is_none());
        assert_eq!(c.classification, ChangeClass::NeutralChange);
        assert_eq!(c.change.as_ref().unwrap().abs, -0.8);
    }

    #[test]
    fn neutral_metric_with_target_takes_its_direction() {
        let mut i = input(
            DisplayUnit::Kg,
            Direction::Neutral,
            vec![pt("2026-11-01", 75.0), pt("2026-12-01", 74.2)],
        );
        i.target = Some(MetricTarget {
            id: 1,
            kind: TargetKind::Assessment,
            ref_id: "body-mass".into(),
            side: Side::None,
            value_si: 72.0,
            baseline_si: Some(76.0),
            due_date: None,
            created_at: "2026-10-01T00:00:00Z".into(),
            archived_at: None,
        });
        let c = build_card(i, &period(PeriodKind::All), None);
        assert_eq!(c.classification, ChangeClass::Improved);
    }

    #[test]
    fn single_point_is_insufficient_and_empty_period_is_not_measured() {
        let one = build_card(
            input(
                DisplayUnit::Cm,
                Direction::Neutral,
                vec![pt("2026-12-01", 0.82)],
            ),
            &period(PeriodKind::All),
            None,
        );
        assert_eq!(one.classification, ChangeClass::InsufficientData);
        assert_eq!(one.points.len(), 1);
        let none = build_card(
            input(
                DisplayUnit::Cm,
                Direction::Neutral,
                vec![pt("2025-01-01", 0.82)],
            ),
            &period(PeriodKind::OneMonth),
            None,
        );
        assert_eq!(none.classification, ChangeClass::NotMeasured);
        assert!(none.points.is_empty());
        assert_eq!(none.total_points, 1);
    }

    #[test]
    fn period_filter_keeps_only_stored_points_in_range() {
        let c = build_card(
            input(
                DisplayUnit::MlKgMin,
                Direction::HigherBetter,
                vec![
                    pt("2026-02-01", 45.0),
                    pt("2026-07-01", 46.0),
                    pt("2026-11-01", 47.0),
                ],
            ),
            &period(PeriodKind::SixMonths),
            None,
        );
        let dates: Vec<&str> = c.points.iter().map(|p| p.on.as_str()).collect();
        assert_eq!(dates, ["2026-07-01", "2026-11-01"]);
        // The previous value can be older than the period.
        let c3 = build_card(
            input(
                DisplayUnit::MlKgMin,
                Direction::HigherBetter,
                vec![pt("2026-02-01", 45.0), pt("2026-11-01", 47.0)],
            ),
            &period(PeriodKind::ThreeMonths),
            None,
        );
        assert_eq!(c3.previous.unwrap().on, "2026-02-01");
    }

    #[test]
    fn compare_with_previous_period() {
        let p = period(PeriodKind::ThreeMonths);
        let prev = p.previous().unwrap();
        let c = build_card(
            input(
                DisplayUnit::Cm,
                Direction::HigherBetter,
                vec![pt("2026-07-20", 0.38), pt("2026-11-18", 0.41)],
            ),
            &p,
            Some(&prev),
        );
        let d = c.period_compare.unwrap();
        assert_eq!(d.previous.unwrap().value, 0.38);
        assert_eq!(d.current.unwrap().value, 0.41);
        assert_eq!(d.diff, Some(0.03));
        let missing = build_card(
            input(
                DisplayUnit::Cm,
                Direction::HigherBetter,
                vec![pt("2026-11-18", 0.41)],
            ),
            &p,
            Some(&prev),
        );
        assert!(missing.period_compare.unwrap().previous.is_none());
    }

    fn training(values: &[f64]) -> CardInput {
        let mut i = input(
            DisplayUnit::Kg,
            Direction::HigherBetter,
            values
                .iter()
                .enumerate()
                .map(|(k, v)| pt(&format!("2026-11-{:02}", k + 1), *v))
                .collect(),
        );
        i.source = CardSource::Training;
        i.increment_kg = Some(2.5);
        i
    }

    #[test]
    fn training_needs_four_sessions() {
        let c = build_card(
            training(&[100.0, 102.5, 105.0]),
            &period(PeriodKind::All),
            None,
        );
        assert_eq!(c.classification, ChangeClass::InsufficientData);
    }

    #[test]
    fn training_stagnation_rule() {
        let c = build_card(
            training(&[100.0, 105.0, 105.0, 102.5, 105.0]),
            &period(PeriodKind::All),
            None,
        );
        assert_eq!(c.classification, ChangeClass::Maintained);
        let t = c.trend.unwrap();
        assert_eq!((t.recent_best, t.earlier_best), (Some(105.0), Some(105.0)));
        let up = build_card(
            training(&[100.0, 102.5, 105.0, 107.5]),
            &period(PeriodKind::All),
            None,
        );
        assert_eq!(up.classification, ChangeClass::Improved);
        assert_eq!(up.verdict, ErrorVerdict::Unknown);
    }
}
