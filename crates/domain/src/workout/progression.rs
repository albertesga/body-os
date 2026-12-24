//! What the user sees when an exercise is done: previous best mark, today's mark,
//! the difference and a recommendation for the next session.
//!
//! Double progression and the "harder than planned" hold are professional
//! heuristics (training-programming skill), labelled as such in the UI. Progressing
//! is optional: ACSM 2026 (Currier et al., Med Sci Sports Exerc 58(4):851–872)
//! finds progression and periodization not essential to obtain benefits. Load and
//! volume are never raised together, and nothing is raised with pain reported.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::e1rm;
use super::{PlannedPrescription, SetValues};
use crate::units::round_grams;

vocabulary!(MarkKind { E1rm => "e1rm", Load => "load", Reps => "reps", Duration => "duration" });

/// A personal mark of one session. `value` is kg (e1RM, load), reps or seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Mark {
    pub kind: MarkKind,
    pub value: f64,
    /// Reps done at that load (`load` marks).
    pub reps: Option<u32>,
    /// e1RM computed without RIR (may underestimate).
    pub without_rir: bool,
    /// External load with no valid e1RM: why (the mark falls back to load × reps).
    pub e1rm_excluded: Option<e1rm::E1rmExclusion>,
}

vocabulary!(
    /// `increase`: raise the load by the increment and go back to the bottom of the
    /// range. `hold`: keep the load and aim for more reps. `reps-only`: bodyweight.
    RecommendationAction { Increase => "increase", Hold => "hold", RepsOnly => "reps-only" }
);

vocabulary!(
    /// Code the UI turns into the Spanish explanation, with the data of the sets.
    RecommendationReason {
        TopOfRangeReached => "top-of-range-reached",
        BelowTopOfRange => "below-top-of-range",
        HarderThanPlanned => "harder-than-planned",
        MissingRir => "missing-rir",
        PainReported => "pain-reported",
        BodyweightTopReached => "bodyweight-top-reached",
        BodyweightBelowTop => "bodyweight-below-top",
    }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Recommendation {
    pub action: RecommendationAction,
    pub reason: RecommendationReason,
    /// Load for the next session (`None` for bodyweight).
    pub load_kg: Option<f64>,
    /// Target repetitions per planned set.
    pub reps_target: Vec<u32>,
    pub increment_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExerciseSummary {
    pub exercise_id: String,
    pub previous_best: Option<Mark>,
    pub current: Option<Mark>,
    /// current − previous best, in the mark's unit (only for the same kind).
    pub delta: Option<f64>,
    /// `None` for timed exercises, exercises without a range or without sets.
    pub recommendation: Option<Recommendation>,
    pub pain_reported: bool,
}

fn working(sets: &[SetValues]) -> Vec<&SetValues> {
    sets.iter().filter(|s| !s.is_warmup).collect()
}

/// Mark of one session's completed sets, by priority: e1RM, load × reps, reps, duration.
/// Bodyweight exercises done with added load are marked by that load, never by an e1RM:
/// fewer repetitions with more load are not a step back.
pub fn mark(sets: &[SetValues], external: bool) -> Option<Mark> {
    let w = working(sets);
    if external {
        if let Some(e) = e1rm::best(w.iter().copied(), true) {
            return Some(Mark {
                kind: MarkKind::E1rm,
                value: e.value_kg,
                reps: None,
                without_rir: e.without_rir,
                e1rm_excluded: None,
            });
        }
    }
    if let Some(s) = w
        .iter()
        .filter(|s| s.load_kg.is_some_and(|l| l > 0.0) && (external || s.reps.is_some()))
        .max_by(|a, b| {
            a.load_kg
                .unwrap_or(0.0)
                .total_cmp(&b.load_kg.unwrap_or(0.0))
                .then(a.reps.cmp(&b.reps))
        })
    {
        return Some(Mark {
            kind: MarkKind::Load,
            value: s.load_kg.unwrap_or(0.0),
            reps: s.reps,
            without_rir: false,
            e1rm_excluded: e1rm::exclusion(w.iter().copied(), external),
        });
    }
    if let Some(r) = w.iter().filter_map(|s| s.reps).filter(|r| *r > 0).max() {
        return Some(Mark {
            kind: MarkKind::Reps,
            value: f64::from(r),
            reps: Some(r),
            without_rir: false,
            e1rm_excluded: None,
        });
    }
    w.iter().filter_map(|s| s.duration_s).max().map(|d| Mark {
        kind: MarkKind::Duration,
        value: f64::from(d),
        reps: None,
        without_rir: false,
        e1rm_excluded: None,
    })
}

/// Best mark across previous sessions, of the same kind as today's when possible.
pub fn best_mark(
    previous: &[Vec<SetValues>],
    external: bool,
    prefer: Option<MarkKind>,
) -> Option<Mark> {
    let marks: Vec<Mark> = previous.iter().filter_map(|s| mark(s, external)).collect();
    let pick = |kind: MarkKind| {
        marks
            .iter()
            .filter(|m| m.kind == kind)
            .max_by(|a, b| a.value.total_cmp(&b.value).then(a.reps.cmp(&b.reps)))
            .cloned()
    };
    prefer.and_then(pick).or_else(|| {
        [
            MarkKind::E1rm,
            MarkKind::Load,
            MarkKind::Reps,
            MarkKind::Duration,
        ]
        .into_iter()
        .find_map(pick)
    })
}

/// Double progression on the completed working sets.
pub fn recommend(
    planned: &PlannedPrescription,
    sets: &[SetValues],
    increment_kg: f64,
) -> Option<Recommendation> {
    let range = planned.reps?;
    let w: Vec<&SetValues> = working(sets)
        .into_iter()
        .filter(|s| s.reps.is_some())
        .collect();
    if w.is_empty() {
        return None;
    }
    let planned_sets = planned.sets.max(1) as usize;
    let reps: Vec<u32> = w.iter().map(|s| s.reps.unwrap_or(0)).collect();
    // Next targets when holding: one more rep on sets below the top, capped.
    let hold_targets: Vec<u32> = (0..planned_sets)
        .map(|i| {
            let r = reps.get(i).or(reps.last()).copied().unwrap_or(range.min);
            (r + 1).clamp(range.min, range.max)
        })
        .collect();
    let all_at_top = w.len() >= planned_sets && reps.iter().all(|r| *r >= range.max);
    // Any completed set counts, warm-ups and sets without reps included.
    let pain = has_pain(sets);
    // Added load on a bodyweight exercise progresses like any other load.
    let bodyweight = w.iter().all(|s| s.load_kg.is_none_or(|l| l <= 0.0));
    let load = w.iter().filter_map(|s| s.load_kg).fold(0.0_f64, f64::max);

    if pain {
        // Nothing goes up, neither load nor reps: repeat what was done.
        let repeat: Vec<u32> = (0..planned_sets)
            .map(|i| {
                let r = reps.get(i).or(reps.last()).copied().unwrap_or(range.min);
                r.clamp(range.min, range.max)
            })
            .collect();
        return Some(Recommendation {
            action: RecommendationAction::Hold,
            reason: RecommendationReason::PainReported,
            load_kg: (!bodyweight).then_some(load),
            reps_target: repeat,
            increment_kg,
        });
    }

    if bodyweight {
        let (reason, targets) = if all_at_top {
            (
                RecommendationReason::BodyweightTopReached,
                vec![range.max; planned_sets],
            )
        } else {
            (RecommendationReason::BodyweightBelowTop, hold_targets)
        };
        return Some(Recommendation {
            action: RecommendationAction::RepsOnly,
            reason,
            load_kg: None,
            reps_target: targets,
            increment_kg,
        });
    }

    let all_same_load = w.iter().all(|s| s.load_kg == Some(load));
    let hold = |reason| Recommendation {
        action: RecommendationAction::Hold,
        reason,
        load_kg: Some(load),
        reps_target: hold_targets.clone(),
        increment_kg,
    };
    if let Some(target) = planned.rir_target {
        if w.iter().any(|s| s.rir.is_some_and(|r| r + 2 <= target)) {
            return Some(hold(RecommendationReason::HarderThanPlanned));
        }
        if all_at_top && w.iter().any(|s| s.rir.is_none()) {
            return Some(hold(RecommendationReason::MissingRir));
        }
    }
    let rir_ok = planned
        .rir_target
        .is_none_or(|t| w.iter().all(|s| s.rir.is_some_and(|r| r >= t)));
    if all_at_top && all_same_load && rir_ok {
        return Some(Recommendation {
            action: RecommendationAction::Increase,
            reason: RecommendationReason::TopOfRangeReached,
            load_kg: Some(round_grams(load + increment_kg)),
            reps_target: vec![range.min; planned_sets],
            increment_kg,
        });
    }
    Some(hold(RecommendationReason::BelowTopOfRange))
}

fn has_pain(sets: &[SetValues]) -> bool {
    sets.iter().any(|s| s.pain.is_some_and(|p| p > 0))
}

pub fn summarize(
    exercise_id: &str,
    planned: &PlannedPrescription,
    today: &[SetValues],
    previous: &[Vec<SetValues>],
    external: bool,
    increment_kg: f64,
) -> ExerciseSummary {
    // e1RM marks are shown rounded down to the increment (no false precision).
    let round = |m: Mark| match m.kind {
        MarkKind::E1rm => Mark {
            value: e1rm::floor_to(m.value, increment_kg),
            ..m
        },
        _ => m,
    };
    let current = mark(today, external).map(round);
    let previous_best = best_mark(previous, external, current.as_ref().map(|m| m.kind)).map(round);
    let delta = match (&current, &previous_best) {
        (Some(c), Some(p)) if c.kind == p.kind => Some(c.value - p.value),
        _ => None,
    };
    ExerciseSummary {
        exercise_id: exercise_id.to_string(),
        pain_reported: has_pain(today),
        recommendation: recommend(planned, today, increment_kg),
        previous_best,
        current,
        delta,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::ValueRange;

    fn planned() -> PlannedPrescription {
        PlannedPrescription {
            sets: 3,
            reps: Some(ValueRange { min: 8, max: 12 }),
            duration_s: None,
            rir_target: Some(2),
            rest_s: 150,
            load_intent: None,
        }
    }

    fn sets(load: Option<f64>, reps: &[u32], rir: Option<u32>) -> Vec<SetValues> {
        reps.iter()
            .map(|r| SetValues {
                load_kg: load,
                reps: Some(*r),
                rir,
                ..SetValues::default()
            })
            .collect()
    }

    #[test]
    fn increase_when_top_of_range_at_target_rir() {
        let r = recommend(&planned(), &sets(Some(60.0), &[12, 12, 12], Some(2)), 2.5).unwrap();
        assert_eq!(r.action, RecommendationAction::Increase);
        assert_eq!(r.load_kg, Some(62.5));
        assert_eq!(r.reps_target, vec![8, 8, 8]);
        assert_eq!(r.reason, RecommendationReason::TopOfRangeReached);
    }

    #[test]
    fn hold_and_add_reps_below_top() {
        let r = recommend(&planned(), &sets(Some(60.0), &[12, 11, 10], Some(2)), 2.5).unwrap();
        assert_eq!(r.action, RecommendationAction::Hold);
        assert_eq!(r.load_kg, Some(60.0));
        assert_eq!(r.reps_target, vec![12, 12, 11]);
    }

    #[test]
    fn hold_when_harder_than_planned() {
        let mut s = sets(Some(60.0), &[12, 12, 12], Some(2));
        s[2].rir = Some(0);
        let r = recommend(&planned(), &s, 2.5).unwrap();
        assert_eq!(r.action, RecommendationAction::Hold);
        assert_eq!(r.reason, RecommendationReason::HarderThanPlanned);
    }

    #[test]
    fn pain_never_raises_the_load() {
        let mut s = sets(Some(60.0), &[12, 12, 12], Some(2));
        s[1].pain = Some(4);
        let r = recommend(&planned(), &s, 2.5).unwrap();
        assert_eq!(r.action, RecommendationAction::Hold);
        assert_eq!(r.reason, RecommendationReason::PainReported);
        assert_eq!(r.load_kg, Some(60.0));
        assert_eq!(r.reps_target, vec![12, 12, 12]);
    }

    #[test]
    fn pain_holds_reps_too_and_counts_warmups() {
        // Bodyweight: no extra reps when pain is logged.
        let mut s = sets(None, &[9, 8, 8], None);
        s[0].pain = Some(3);
        let r = recommend(&planned(), &s, 2.5).unwrap();
        assert_eq!(r.action, RecommendationAction::Hold);
        assert_eq!(r.reason, RecommendationReason::PainReported);
        assert_eq!(r.load_kg, None);
        assert_eq!(r.reps_target, vec![9, 8, 8]);

        // Pain logged only on a warm-up still blocks the increase.
        let mut s = sets(Some(60.0), &[12, 12, 12], Some(2));
        s.insert(
            0,
            SetValues {
                load_kg: Some(30.0),
                reps: Some(10),
                pain: Some(2),
                is_warmup: true,
                ..SetValues::default()
            },
        );
        let r = recommend(&planned(), &s, 2.5).unwrap();
        assert_eq!(r.reason, RecommendationReason::PainReported);
        assert_eq!(r.load_kg, Some(60.0));
        let sum = summarize("x", &planned(), &s, &[], true, 2.5);
        assert!(sum.pain_reported);
    }

    #[test]
    fn missing_rir_holds_instead_of_raising() {
        let r = recommend(&planned(), &sets(Some(60.0), &[12, 12, 12], None), 2.5).unwrap();
        assert_eq!(r.reason, RecommendationReason::MissingRir);
    }

    #[test]
    fn bodyweight_progresses_by_reps_only() {
        let r = recommend(&planned(), &sets(None, &[12, 12, 12], Some(2)), 2.5).unwrap();
        assert_eq!(r.action, RecommendationAction::RepsOnly);
        assert_eq!(r.load_kg, None);
        assert_eq!(r.reason, RecommendationReason::BodyweightTopReached);
    }

    #[test]
    fn increase_never_adds_sets() {
        let r = recommend(
            &planned(),
            &sets(Some(60.0), &[12, 12, 12, 12], Some(2)),
            2.5,
        )
        .unwrap();
        assert_eq!(r.reps_target.len(), 3);
    }

    #[test]
    fn timed_or_rangeless_exercises_get_none() {
        let mut p = planned();
        p.reps = None;
        p.duration_s = Some(ValueRange { min: 20, max: 40 });
        assert!(recommend(&p, &sets(None, &[1], None), 2.5).is_none());
    }

    #[test]
    fn summary_new_best() {
        // Previous best ≈ 80 kg (60 × 10 at RIR 0); today 70 × 6 at RIR 2 ≈ 88.7 kg.
        let prev = vec![sets(Some(60.0), &[10], Some(0))];
        let today = sets(Some(70.0), &[6], Some(2));
        let s = summarize("barbell-bench-press", &planned(), &today, &prev, true, 2.5);
        assert_eq!(s.previous_best.as_ref().unwrap().kind, MarkKind::E1rm);
        assert_eq!(s.previous_best.unwrap().value, 80.0);
        assert_eq!(s.current.unwrap().value, 87.5);
        assert_eq!(s.delta, Some(7.5));
    }

    #[test]
    fn summary_first_time() {
        let s = summarize(
            "x",
            &planned(),
            &sets(Some(60.0), &[10], Some(2)),
            &[],
            true,
            2.5,
        );
        assert!(s.previous_best.is_none());
        assert!(s.delta.is_none());
    }

    #[test]
    fn bodyweight_with_added_load_keeps_and_raises_that_load() {
        let r = recommend(&planned(), &sets(Some(20.0), &[8, 8, 8], Some(2)), 2.5).unwrap();
        assert_eq!(
            (r.action, r.load_kg),
            (RecommendationAction::Hold, Some(20.0))
        );
        let r = recommend(&planned(), &sets(Some(20.0), &[12, 12, 12], Some(2)), 2.5).unwrap();
        assert_eq!(
            (r.action, r.load_kg),
            (RecommendationAction::Increase, Some(22.5))
        );
    }

    #[test]
    fn bodyweight_with_added_load_is_not_compared_with_free_repetitions() {
        let previous = [sets(None, &[12], None), sets(Some(15.0), &[5], None)];
        let s = summarize(
            "pull-up",
            &planned(),
            &sets(Some(20.0), &[5], None),
            &previous,
            false,
            2.5,
        );
        assert_eq!(s.current.as_ref().unwrap().kind, MarkKind::Load);
        assert_eq!(s.delta, Some(5.0));
        let free = summarize(
            "pull-up",
            &planned(),
            &sets(None, &[13], None),
            &previous,
            false,
            2.5,
        );
        assert_eq!(
            (free.current.unwrap().kind, free.delta),
            (MarkKind::Reps, Some(1.0))
        );
    }
}
