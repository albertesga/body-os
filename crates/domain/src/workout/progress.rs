//! Progress of one exercise over time and comparison of two periods. Only sessions
//! of the same `exercise_id` are ever combined (see `e1rm`). With fewer than three
//! sessions nothing is said about trends (performance-analytics skill).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::e1rm::{self, METRIC_VERSION};
use super::marks::RecordKind;
use super::SetValues;

/// Minimum sessions to talk about a trend or a difference between periods.
pub const MIN_SESSIONS_FOR_TREND: u32 = 3;

/// Completed working data of one exercise in one closed session.
#[derive(Debug, Clone, PartialEq)]
pub struct ExerciseSessionData {
    pub session_id: u32,
    pub started_at: String,
    /// Completed sets (warm-ups included; they are filtered here).
    pub sets: Vec<SetValues>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExercisePoint {
    /// Closed workout it comes from; `None` for marks written down by hand.
    pub session_id: Option<u32>,
    /// Mark written by hand that gives the values, when it comes from one.
    pub mark_id: Option<u32>,
    pub started_at: String,
    /// Estimate rounded down to the increment; `None` without valid sets.
    pub e1rm_kg: Option<f64>,
    pub e1rm_without_rir: bool,
    /// Why there is no e1RM (shown instead of a number).
    pub e1rm_excluded: Option<e1rm::E1rmExclusion>,
    pub best_load_kg: Option<f64>,
    pub best_load_reps: Option<u32>,
    pub max_reps: Option<u32>,
    pub max_duration_s: Option<u32>,
    pub total_reps: u32,
    pub working_sets: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExerciseProgress {
    pub exercise_id: String,
    pub external_load: bool,
    /// What its evolution is about: load, repetitions or time.
    pub kind: RecordKind,
    pub increment_kg: f64,
    pub points: Vec<ExercisePoint>,
    pub enough_for_trend: bool,
    pub metric_version: u32,
}

fn working(sets: &[SetValues]) -> impl Iterator<Item = &SetValues> {
    sets.iter().filter(|s| !s.is_warmup)
}

/// Heaviest working set (ties: more reps).
fn best_load(sets: &[SetValues]) -> Option<(f64, u32)> {
    working(sets)
        .filter_map(|s| Some((s.load_kg.filter(|l| *l > 0.0)?, s.reps.unwrap_or(0))))
        .max_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
}

pub fn point(d: &ExerciseSessionData, external: bool, increment_kg: f64) -> ExercisePoint {
    let est = e1rm::best(&d.sets, external);
    let best = best_load(&d.sets);
    ExercisePoint {
        session_id: Some(d.session_id),
        mark_id: None,
        started_at: d.started_at.clone(),
        e1rm_kg: est.map(|e| e1rm::floor_to(e.value_kg, increment_kg)),
        e1rm_without_rir: est.is_some_and(|e| e.without_rir),
        e1rm_excluded: e1rm::exclusion(&d.sets, external),
        best_load_kg: best.map(|b| b.0),
        best_load_reps: best.map(|b| b.1),
        max_reps: working(&d.sets).filter_map(|s| s.reps).max(),
        max_duration_s: working(&d.sets).filter_map(|s| s.duration_s).max(),
        total_reps: working(&d.sets).filter_map(|s| s.reps).sum(),
        working_sets: working(&d.sets).count() as u32,
    }
}

/// Points in chronological order (input order is kept; storage sorts by start).
pub fn exercise_progress(
    exercise_id: &str,
    sessions: &[ExerciseSessionData],
    external: bool,
    kind: RecordKind,
    increment_kg: f64,
) -> ExerciseProgress {
    let points: Vec<ExercisePoint> = sessions
        .iter()
        .filter(|d| working(&d.sets).next().is_some())
        .map(|d| point(d, external, increment_kg))
        .collect();
    ExerciseProgress {
        exercise_id: exercise_id.to_string(),
        external_load: external,
        kind,
        increment_kg,
        enough_for_trend: points.len() as u32 >= MIN_SESSIONS_FOR_TREND,
        points,
        metric_version: METRIC_VERSION,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LoadAtReps {
    pub reps: u32,
    pub load_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PeriodStats {
    pub sessions: u32,
    pub best_e1rm_kg: Option<f64>,
    /// Heaviest load for each repetition count logged, by reps.
    pub best_load_by_reps: Vec<LoadAtReps>,
    pub max_reps: Option<u32>,
    pub total_reps: u32,
    /// Σ load × reps of working sets; only comparable within the exercise.
    pub tonnage_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PeriodComparison {
    pub exercise_id: String,
    pub external_load: bool,
    pub first: PeriodStats,
    pub second: PeriodStats,
    /// second − first; `None` if either period has no estimate.
    pub e1rm_delta_kg: Option<f64>,
    pub max_reps_delta: Option<i32>,
    /// Both periods have at least three sessions. Otherwise the UI must not claim
    /// an improvement ("dentro de la variabilidad normal o sin datos suficientes").
    pub conclusive: bool,
    pub metric_version: u32,
}

pub fn period_stats(
    sessions: &[ExerciseSessionData],
    external: bool,
    increment_kg: f64,
) -> PeriodStats {
    let mut by_reps: Vec<LoadAtReps> = Vec::new();
    let mut tonnage = 0.0;
    let mut total_reps = 0;
    let mut max_reps: Option<u32> = None;
    let mut best: Option<f64> = None;
    let mut n = 0;
    for d in sessions {
        if working(&d.sets).next().is_none() {
            continue;
        }
        n += 1;
        if let Some(e) = e1rm::best(&d.sets, external) {
            let v = e1rm::floor_to(e.value_kg, increment_kg);
            best = Some(best.map_or(v, |b: f64| b.max(v)));
        }
        for s in working(&d.sets) {
            let reps = s.reps.unwrap_or(0);
            total_reps += reps;
            max_reps = max_reps.max(s.reps);
            if let Some(load) = s.load_kg.filter(|l| *l > 0.0) {
                tonnage += load * f64::from(reps);
                if reps > 0 {
                    match by_reps.iter_mut().find(|x| x.reps == reps) {
                        Some(x) => x.load_kg = x.load_kg.max(load),
                        None => by_reps.push(LoadAtReps {
                            reps,
                            load_kg: load,
                        }),
                    }
                }
            }
        }
    }
    by_reps.sort_by_key(|x| x.reps);
    PeriodStats {
        sessions: n,
        best_e1rm_kg: best,
        best_load_by_reps: by_reps,
        max_reps,
        total_reps,
        tonnage_kg: crate::units::round_grams(tonnage),
    }
}

pub fn compare_periods(
    exercise_id: &str,
    first: &[ExerciseSessionData],
    second: &[ExerciseSessionData],
    external: bool,
    increment_kg: f64,
) -> PeriodComparison {
    let a = period_stats(first, external, increment_kg);
    let b = period_stats(second, external, increment_kg);
    PeriodComparison {
        exercise_id: exercise_id.to_string(),
        external_load: external,
        e1rm_delta_kg: a.best_e1rm_kg.zip(b.best_e1rm_kg).map(|(x, y)| y - x),
        max_reps_delta: a.max_reps.zip(b.max_reps).map(|(x, y)| y as i32 - x as i32),
        conclusive: a.sessions >= MIN_SESSIONS_FOR_TREND && b.sessions >= MIN_SESSIONS_FOR_TREND,
        first: a,
        second: b,
        metric_version: METRIC_VERSION,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sess(id: u32, sets: &[(f64, u32, Option<u32>)]) -> ExerciseSessionData {
        ExerciseSessionData {
            session_id: id,
            started_at: format!("2026-11-{id:02}T10:00:00Z"),
            sets: sets
                .iter()
                .map(|(l, r, rir)| SetValues {
                    load_kg: Some(*l),
                    reps: Some(*r),
                    rir: *rir,
                    ..SetValues::default()
                })
                .collect(),
        }
    }

    #[test]
    fn few_sessions_are_not_a_trend() {
        let p = exercise_progress(
            "barbell-bench-press",
            &[
                sess(1, &[(60.0, 10, Some(0))]),
                sess(2, &[(62.5, 9, Some(1))]),
            ],
            true,
            RecordKind::Load,
            2.5,
        );
        assert_eq!(p.points.len(), 2);
        assert!(!p.enough_for_trend);
        assert_eq!(p.points[0].e1rm_kg, Some(80.0));
        assert_eq!(p.points[0].best_load_kg, Some(60.0));
    }

    #[test]
    fn warmup_only_sessions_are_skipped() {
        let mut w = sess(1, &[(20.0, 10, None)]);
        w.sets[0].is_warmup = true;
        let p = exercise_progress("x", &[w], true, RecordKind::Load, 2.5);
        assert!(p.points.is_empty());
    }

    #[test]
    fn comparison_reports_delta_and_conclusiveness() {
        // September: best 75 × 10 → 100 kg. November: 80.625 × 10 → 107.5 kg.
        let sep: Vec<_> = (1..=4).map(|i| sess(i, &[(75.0, 10, Some(0))])).collect();
        let nov: Vec<_> = (5..=9).map(|i| sess(i, &[(80.625, 10, Some(0))])).collect();
        let c = compare_periods("barbell-bench-press", &sep, &nov, true, 2.5);
        assert_eq!(c.first.best_e1rm_kg, Some(100.0));
        assert_eq!(c.second.best_e1rm_kg, Some(107.5));
        assert_eq!(c.e1rm_delta_kg, Some(7.5));
        assert!(c.conclusive);
        assert_eq!(c.first.tonnage_kg, 3000.0);
        assert_eq!(
            c.first.best_load_by_reps,
            vec![LoadAtReps {
                reps: 10,
                load_kg: 75.0
            }]
        );
        let short = compare_periods("x", &sep[..2], &nov, true, 2.5);
        assert!(!short.conclusive);
    }

    #[test]
    fn bodyweight_compares_reps() {
        let a = vec![sess(1, &[(0.0, 12, None)])];
        let b = vec![sess(2, &[(0.0, 15, None)])];
        let c = compare_periods("push-up", &a, &b, false, 2.5);
        assert_eq!(c.e1rm_delta_kg, None);
        assert_eq!(c.max_reps_delta, Some(3));
    }
}
