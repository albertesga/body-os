//! One report series: a single metric, source, side and timing method (assessment) or
//! the training e1RM of one exercise, never mixed. Builds the value of the period, the
//! comparisons with their honest state, the chart points and personal records.
//!
//! Value of a month: the latest valid result (assessment, as
//! `compare_assessment_months`) or the best session e1RM of the month (training,
//! already floored to the load increment). Values are rounded to display precision by
//! `classify`, which reuses the dashboard's change rule.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::period::Month;
use super::sections::ReportSectionId;
use super::status::{classify, Assessed, ReportStatus};
use crate::assessment::compare::Threshold;
use crate::assessment::{Direction, DisplayUnit, EvidenceClass, Side};
use crate::dashboard::card::{better, effective_direction};
use crate::dashboard::{CardSource, MetricTarget};

/// Measurements of a series in a year needed to state an annual trend
/// (performance-analytics: never conclude from 1–2 points).
pub const MIN_TREND_POINTS: usize = 3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReportPoint {
    /// Local date `YYYY-MM-DD`.
    pub on: String,
    /// UTC instant.
    pub at: String,
    /// SI units.
    pub value: f64,
    pub estimated: bool,
    /// Key of the source record in `Report::sources` (`table:id`).
    pub record: String,
}

vocabulary!(
    ValueRule { Latest => "latest", BestOfMonth => "best-of-month" }
);

vocabulary!(
    ReferenceId {
        PreviousMonth => "previous-month",
        ThreeMonths => "three-months",
        TwelveMonths => "twelve-months",
        PreviousYear => "previous-year",
        StartOfYear => "start-of-year",
    }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Comparison {
    pub reference: ReferenceId,
    /// Period of the reference (`YYYY-MM` or `YYYY`).
    pub label: String,
    pub point: Option<ReportPoint>,
    pub assessed: Assessed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SeriesMeta {
    pub key: String,
    pub source: CardSource,
    /// metric_id or exercise_id.
    pub ref_id: String,
    pub side: Side,
    pub name: String,
    pub section: ReportSectionId,
    pub subdimension: String,
    pub subdimension_name: String,
    pub unit: DisplayUnit,
    pub direction: Direction,
    pub evidence_class: EvidenceClass,
    pub value_rule: ValueRule,
    /// Display and comparison step in SI (the load increment for e1RM).
    pub display_step_si: f64,
    pub threshold: Option<Threshold>,
    /// Short citation of the threshold's source.
    pub threshold_source: Option<String>,
    /// Active target when the report was generated.
    pub target_si: Option<f64>,
    pub target_due: Option<String>,
    /// Results of other measurement sources or timing methods exist and are not here.
    pub other_sources_excluded: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MonthValue {
    pub month: String,
    pub point: Option<ReportPoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReportSeries {
    pub meta: SeriesMeta,
    /// Stored points drawn in the chart, oldest first (monthly: the 12 months before
    /// and the month; annual: the year). Nothing is interpolated.
    pub points: Vec<ReportPoint>,
    /// Points of the series inside the report period.
    pub points_in_period: u32,
    /// Value of the period (monthly: of the month; annual: last of the year).
    pub value: Option<ReportPoint>,
    pub comparisons: Vec<Comparison>,
    /// Annual only: value of each month.
    pub monthly_values: Vec<MonthValue>,
    /// Annual only: first → last of the year, or insufficient with < 3 points.
    pub trend: Option<Assessed>,
    /// Best of the period by direction; None for neutral metrics.
    pub best_in_period: Option<ReportPoint>,
}

pub struct SeriesInput {
    pub meta: SeriesMeta,
    /// Whole history of the series (no corrected results), any order.
    pub points: Vec<ReportPoint>,
    pub target: Option<MetricTarget>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RecordItem {
    pub series_key: String,
    pub name: String,
    pub section: ReportSectionId,
    pub source: CardSource,
    pub side: Side,
    pub unit: DisplayUnit,
    pub display_step_si: f64,
    pub value: ReportPoint,
    pub previous_best: ReportPoint,
    pub assessed: Assessed,
}

fn best_of<'a>(
    pts: impl Iterator<Item = &'a ReportPoint>,
    dir: Direction,
) -> Option<&'a ReportPoint> {
    // Ties keep the earliest point.
    pts.fold(None, |acc: Option<&ReportPoint>, p| match acc {
        Some(a) if !better(p.value, a.value, dir) => Some(a),
        _ => Some(p),
    })
}

fn latest<'a>(pts: impl Iterator<Item = &'a ReportPoint>) -> Option<&'a ReportPoint> {
    pts.fold(None, |acc: Option<&ReportPoint>, p| match acc {
        Some(a) if a.at >= p.at => Some(a),
        _ => Some(p),
    })
}

fn earliest<'a>(pts: impl Iterator<Item = &'a ReportPoint>) -> Option<&'a ReportPoint> {
    pts.fold(None, |acc: Option<&ReportPoint>, p| match acc {
        Some(a) if a.at <= p.at => Some(a),
        _ => Some(p),
    })
}

fn rule_dir(dir: Direction) -> Direction {
    if dir == Direction::Neutral {
        Direction::HigherBetter
    } else {
        dir
    }
}

/// Value of a month under the series' rule.
pub fn month_value(
    points: &[ReportPoint],
    month: Month,
    rule: ValueRule,
    dir: Direction,
) -> Option<&ReportPoint> {
    let in_month = points.iter().filter(move |p| month.contains(&p.on));
    match rule {
        ValueRule::Latest => latest(in_month),
        ValueRule::BestOfMonth => best_of(in_month, rule_dir(dir)),
    }
}

fn in_year(p: &ReportPoint, year: i32) -> bool {
    p.on.get(..4) == Some(format!("{year:04}").as_str())
}

/// Last value of a year: the latest point, or the best of the last month with data.
fn year_last(
    points: &[ReportPoint],
    year: i32,
    rule: ValueRule,
    dir: Direction,
) -> Option<&ReportPoint> {
    match rule {
        ValueRule::Latest => latest(points.iter().filter(|p| in_year(p, year))),
        ValueRule::BestOfMonth => (1..=12)
            .rev()
            .find_map(|m| month_value(points, Month { year, month: m }, rule, dir)),
    }
}

fn year_first(
    points: &[ReportPoint],
    year: i32,
    rule: ValueRule,
    dir: Direction,
) -> Option<&ReportPoint> {
    match rule {
        ValueRule::Latest => earliest(points.iter().filter(|p| in_year(p, year))),
        ValueRule::BestOfMonth => {
            (1..=12).find_map(|m| month_value(points, Month { year, month: m }, rule, dir))
        }
    }
}

fn compare(
    meta: &SeriesMeta,
    target: Option<&MetricTarget>,
    current: &ReportPoint,
    reference: ReferenceId,
    label: String,
    point: Option<&ReportPoint>,
) -> Comparison {
    let assessed = match point {
        Some(p) => {
            let dir = effective_direction(meta.direction, target, Some(p.value));
            let mut a = classify(
                current.value,
                p.value,
                meta.unit,
                meta.display_step_si,
                dir,
                meta.threshold.as_ref(),
            );
            // A neutral metric only gets a direction from its target (dashboard rule).
            a.toward_target = meta.direction == Direction::Neutral
                && matches!(a.status, ReportStatus::Improved | ReportStatus::Worsened);
            a
        }
        None => Assessed::insufficient(),
    };
    Comparison {
        reference,
        label,
        point: point.cloned(),
        assessed,
    }
}

fn sorted(mut pts: Vec<ReportPoint>) -> Vec<ReportPoint> {
    pts.sort_by(|a, b| a.at.cmp(&b.at));
    pts
}

/// Monthly series; None when the series has no value in the month.
pub fn build_monthly(input: SeriesInput, month: Month) -> Option<ReportSeries> {
    let SeriesInput {
        meta,
        points,
        target,
    } = input;
    let all = sorted(points);
    let rule = meta.value_rule;
    let value = month_value(&all, month, rule, meta.direction)?.clone();
    let comparisons = [
        (ReferenceId::PreviousMonth, 1),
        (ReferenceId::ThreeMonths, 3),
        (ReferenceId::TwelveMonths, 12),
    ]
    .into_iter()
    .map(|(id, n)| {
        let m = month.minus(n);
        let p = month_value(&all, m, rule, meta.direction);
        compare(&meta, target.as_ref(), &value, id, m.to_string(), p)
    })
    .collect();
    let first = format!("{}-01", month.minus(12));
    let last = month.span().to.to_string();
    let chart: Vec<ReportPoint> = all
        .iter()
        .filter(|p| p.on >= first && p.on <= last)
        .cloned()
        .collect();
    let in_period: Vec<&ReportPoint> = all.iter().filter(|p| month.contains(&p.on)).collect();
    let best_in_period = (meta.direction != Direction::Neutral)
        .then(|| best_of(in_period.iter().copied(), meta.direction).cloned())
        .flatten();
    Some(ReportSeries {
        points_in_period: in_period.len() as u32,
        meta,
        points: chart,
        value: Some(value),
        comparisons,
        monthly_values: vec![],
        trend: None,
        best_in_period,
    })
}

/// Annual series; None when the series has no point in the year.
pub fn build_annual(input: SeriesInput, year: i32) -> Option<ReportSeries> {
    let SeriesInput {
        meta,
        points,
        target,
    } = input;
    let all = sorted(points);
    let rule = meta.value_rule;
    let year_pts: Vec<ReportPoint> = all.iter().filter(|p| in_year(p, year)).cloned().collect();
    if year_pts.is_empty() {
        return None;
    }
    let value = year_last(&all, year, rule, meta.direction)?.clone();
    let first = year_first(&all, year, rule, meta.direction).cloned();
    let prev_year = year_last(&all, year - 1, rule, meta.direction);
    let comparisons = vec![
        compare(
            &meta,
            target.as_ref(),
            &value,
            ReferenceId::PreviousYear,
            format!("{:04}", year - 1),
            prev_year,
        ),
        compare(
            &meta,
            target.as_ref(),
            &value,
            ReferenceId::StartOfYear,
            format!("{year:04}"),
            first.as_ref().filter(|f| f.at != value.at),
        ),
    ];
    let trend = if year_pts.len() >= MIN_TREND_POINTS {
        comparisons[1].assessed.clone()
    } else {
        Assessed::insufficient()
    };
    let monthly_values = (1..=12)
        .map(|m| {
            let month = Month { year, month: m };
            MonthValue {
                month: month.to_string(),
                point: month_value(&all, month, rule, meta.direction).cloned(),
            }
        })
        .collect();
    let best_in_period = (meta.direction != Direction::Neutral)
        .then(|| best_of(year_pts.iter(), meta.direction).cloned())
        .flatten();
    Some(ReportSeries {
        points_in_period: year_pts.len() as u32,
        meta,
        points: year_pts,
        value: Some(value),
        comparisons,
        monthly_values,
        trend: Some(trend),
        best_in_period,
    })
}

/// A personal record of the period: the best value of the period beats the best before
/// `period_start` (local date). A first-ever value is not a record (nothing to beat).
pub fn record(
    series: &ReportSeries,
    history: &[ReportPoint],
    period_start: &str,
) -> Option<RecordItem> {
    let meta = &series.meta;
    if meta.direction == Direction::Neutral {
        return None;
    }
    let best = series.best_in_period.as_ref()?;
    let before = best_of(
        history.iter().filter(|p| p.on.as_str() < period_start),
        meta.direction,
    )?;
    if !better(best.value, before.value, meta.direction) {
        return None;
    }
    let assessed = classify(
        best.value,
        before.value,
        meta.unit,
        meta.display_step_si,
        meta.direction,
        meta.threshold.as_ref(),
    );
    // Equal at display precision is not a record either.
    if assessed.status == super::status::ReportStatus::NoChange {
        return None;
    }
    Some(RecordItem {
        series_key: meta.key.clone(),
        name: meta.name.clone(),
        section: meta.section,
        source: meta.source,
        side: meta.side,
        unit: meta.unit,
        display_step_si: meta.display_step_si,
        value: best.clone(),
        previous_best: before.clone(),
        assessed,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::assessment::ReliabilityStatistic;
    use crate::report::status::ReportStatus;

    pub(crate) fn rp(on: &str, value: f64) -> ReportPoint {
        ReportPoint {
            on: on.into(),
            at: format!("{on}T10:00:00Z"),
            value,
            estimated: false,
            record: format!("assessment_measurement:{on}"),
        }
    }

    pub(crate) fn meta(unit: DisplayUnit, dir: Direction, step: f64) -> SeriesMeta {
        SeriesMeta {
            key: "assessment:x:none".into(),
            source: CardSource::Assessment,
            ref_id: "x".into(),
            side: Side::None,
            name: "X".into(),
            section: ReportSectionId::BodyComposition,
            subdimension: "weight".into(),
            subdimension_name: "Peso".into(),
            unit,
            direction: dir,
            evidence_class: EvidenceClass::Personal,
            value_rule: ValueRule::Latest,
            display_step_si: step,
            threshold: None,
            threshold_source: None,
            target_si: None,
            target_due: None,
            other_sources_excluded: false,
        }
    }

    fn m(s: &str) -> Month {
        Month::parse(s).unwrap()
    }

    #[test]
    fn three_references_with_abs_and_pct() {
        let s = build_monthly(
            SeriesInput {
                meta: meta(DisplayUnit::Kg, Direction::Neutral, 0.1),
                points: vec![
                    rp("2025-11-20", 76.0),
                    rp("2026-08-15", 75.1),
                    rp("2026-10-12", 74.8),
                    rp("2026-11-03", 74.9),
                    rp("2026-11-28", 74.2),
                ],
                target: None,
            },
            m("2026-11"),
        )
        .unwrap();
        assert_eq!(s.value.as_ref().unwrap().on, "2026-11-28");
        assert_eq!(s.points_in_period, 2);
        let c: Vec<(Option<f64>, Option<i32>, ReportStatus)> = s
            .comparisons
            .iter()
            .map(|c| (c.assessed.abs, c.assessed.pct, c.assessed.status))
            .collect();
        assert_eq!(
            c,
            vec![
                (Some(-0.6), Some(-1), ReportStatus::NeutralChange),
                (Some(-0.9), Some(-1), ReportStatus::NeutralChange),
                (Some(-1.8), Some(-2), ReportStatus::NeutralChange),
            ]
        );
        assert_eq!(s.comparisons[1].label, "2026-08");
        // Chart: from 2025-11-01 to the end of the month.
        assert_eq!(s.points.len(), 5);
        assert!(s.best_in_period.is_none());
    }

    #[test]
    fn missing_reference_is_insufficient() {
        let s = build_monthly(
            SeriesInput {
                meta: meta(DisplayUnit::Kg, Direction::HigherBetter, 0.1),
                points: vec![rp("2026-10-02", 44.0), rp("2026-11-25", 46.0)],
                target: None,
            },
            m("2026-11"),
        )
        .unwrap();
        assert_eq!(s.comparisons[0].assessed.status, ReportStatus::Improved);
        assert!(!s.comparisons[0].assessed.reliability_known);
        assert_eq!(
            s.comparisons[1].assessed.status,
            ReportStatus::InsufficientData
        );
        assert_eq!(s.comparisons[1].assessed.abs, None);
    }

    #[test]
    fn latest_of_month_is_the_value() {
        let s = build_monthly(
            SeriesInput {
                meta: meta(DisplayUnit::Kg, Direction::HigherBetter, 0.1),
                points: vec![rp("2026-11-25", 46.0), rp("2026-11-02", 44.0)],
                target: None,
            },
            m("2026-11"),
        )
        .unwrap();
        assert_eq!(s.value.unwrap().value, 46.0);
    }

    #[test]
    fn training_uses_best_session_of_month() {
        let mut mt = meta(DisplayUnit::Kg, Direction::HigherBetter, 2.5);
        mt.value_rule = ValueRule::BestOfMonth;
        let s = build_monthly(
            SeriesInput {
                meta: mt,
                points: vec![
                    rp("2026-11-03", 100.0),
                    rp("2026-11-10", 105.0),
                    rp("2026-11-24", 102.5),
                ],
                target: None,
            },
            m("2026-11"),
        )
        .unwrap();
        assert_eq!(s.value.unwrap().value, 105.0);
    }

    #[test]
    fn no_value_in_month_gives_no_series() {
        assert!(build_monthly(
            SeriesInput {
                meta: meta(DisplayUnit::Kg, Direction::HigherBetter, 0.1),
                points: vec![rp("2026-10-02", 44.0)],
                target: None,
            },
            m("2026-11"),
        )
        .is_none());
    }

    #[test]
    fn neutral_metric_with_target_is_judged_toward_it() {
        let t = MetricTarget {
            id: 1,
            kind: crate::dashboard::TargetKind::Assessment,
            ref_id: "x".into(),
            side: Side::None,
            value_si: 72.0,
            baseline_si: Some(76.0),
            due_date: None,
            created_at: "2026-01-01T00:00:00Z".into(),
            archived_at: None,
        };
        let s = build_monthly(
            SeriesInput {
                meta: meta(DisplayUnit::Kg, Direction::Neutral, 0.1),
                points: vec![rp("2026-10-12", 74.8), rp("2026-11-28", 74.2)],
                target: Some(t),
            },
            m("2026-11"),
        )
        .unwrap();
        assert_eq!(s.comparisons[0].assessed.status, ReportStatus::Improved);
        assert!(s.comparisons[0].assessed.toward_target);
        assert_eq!(
            crate::report::format::assessed_label(&s.comparisons[0].assessed),
            "Hacia tu objetivo · sin dato de fiabilidad"
        );
    }

    #[test]
    fn annual_trend_needs_three_points() {
        let mk = |pts| {
            build_annual(
                SeriesInput {
                    meta: meta(DisplayUnit::MlKgMin, Direction::HigherBetter, 0.1),
                    points: pts,
                    target: None,
                },
                2026,
            )
            .unwrap()
        };
        let two = mk(vec![rp("2026-02-01", 45.0), rp("2026-10-01", 48.0)]);
        assert_eq!(
            two.trend.as_ref().unwrap().status,
            ReportStatus::InsufficientData
        );
        // The comparison itself is still shown.
        assert_eq!(two.comparisons[1].assessed.status, ReportStatus::Improved);
        let three = mk(vec![
            rp("2026-02-01", 45.0),
            rp("2026-06-01", 46.0),
            rp("2026-10-01", 48.0),
        ]);
        assert_eq!(three.trend.unwrap().status, ReportStatus::Improved);
        assert_eq!(three.monthly_values.len(), 12);
        assert!(three.monthly_values[1].point.is_some());
        assert!(three.monthly_values[2].point.is_none());
    }

    #[test]
    fn year_against_previous_year() {
        let s = build_annual(
            SeriesInput {
                meta: meta(DisplayUnit::M, Direction::HigherBetter, 0.01),
                points: vec![
                    rp("2025-03-01", 2300.0),
                    rp("2025-11-01", 2400.0),
                    rp("2026-04-01", 2500.0),
                    rp("2026-11-01", 2650.0),
                ],
                target: None,
            },
            2026,
        )
        .unwrap();
        let c = &s.comparisons[0];
        assert_eq!(c.label, "2025");
        assert_eq!(c.assessed.abs, Some(250.0));
        assert_eq!(c.assessed.pct, Some(10));
        assert_eq!(c.assessed.status, ReportStatus::Improved);
        assert!(!c.assessed.reliability_known);
        assert_eq!(s.best_in_period.unwrap().value, 2650.0);
    }

    #[test]
    fn record_within_error_is_flagged() {
        let mut mt = meta(DisplayUnit::Cm, Direction::HigherBetter, 0.001);
        mt.threshold = Some(Threshold {
            statistic: ReliabilityStatistic::Mdc95,
            datum: 0.015,
            mdc95: 0.015,
            relative: false,
            population: "p".into(),
            source_id: "s".into(),
        });
        let history = vec![rp("2026-09-01", 0.38), rp("2026-11-10", 0.39)];
        let s = build_monthly(
            SeriesInput {
                meta: mt,
                points: history.clone(),
                target: None,
            },
            m("2026-11"),
        )
        .unwrap();
        let r = record(&s, &history, "2026-11-01").unwrap();
        assert_eq!(r.assessed.status, ReportStatus::PossiblyNotSignificant);
        // First-ever value is not a record.
        let only = vec![rp("2026-11-10", 0.39)];
        let s2 = build_monthly(
            SeriesInput {
                meta: meta(DisplayUnit::Cm, Direction::HigherBetter, 0.001),
                points: only.clone(),
                target: None,
            },
            m("2026-11"),
        )
        .unwrap();
        assert!(record(&s2, &only, "2026-11-01").is_none());
    }
}
