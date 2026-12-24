//! Per-region status of the body map's performance layer and done volume per week.
//!
//! The map shows the state of the user's data, never size or activation: nothing here
//! depends on how many sets a muscle got. Activity: assessed > trained > selected but
//! not trained > not selected. Strength trend: the training e1RM of the muscle's
//! reference exercise only (never mixed with other exercises, `strength-estimation`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::card::{training_trend, ChangeClass, SeriesPoint};
use crate::anatomy::AnatomyCatalog;
use crate::assessment::Direction;
use crate::exercise::{ExerciseLookup, Participation};

vocabulary!(
    Activity {
        Unselected => "unselected",
        SelectedUntrained => "selected-untrained",
        Trained => "trained",
        Assessed => "assessed",
    }
);

vocabulary!(
    StrengthTrend {
        Improving => "improving",
        Stalled => "stalled",
        Insufficient => "insufficient",
    }
);

vocabulary!(
    TrendReason {
        NoReference => "no-reference",
        NotExternalLoad => "not-external-load",
        FewSessions => "few-sessions",
    }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RegionStatus {
    pub region_id: String,
    pub muscle_id: String,
    pub activity: Activity,
    /// Only for trained or assessed regions.
    pub trend: Option<StrengthTrend>,
    pub trend_reason: Option<TrendReason>,
    pub reference_exercise_id: Option<String>,
    /// e1RM sessions of the reference exercise in the period.
    pub sessions: u32,
}

/// Reference exercise of a muscle with its e1RM sessions in the period.
pub struct ReferenceSeries<'a> {
    pub exercise_id: &'a str,
    pub external: bool,
    pub points: &'a [SeriesPoint],
}

/// Muscles that are primary in any of `exercise_ids`.
pub fn primary_muscles<'a>(
    exercise_ids: impl IntoIterator<Item = &'a str>,
    lookup: &dyn ExerciseLookup,
) -> BTreeSet<String> {
    exercise_ids
        .into_iter()
        .filter_map(|id| lookup.exercise(id))
        .filter(|e| e.is_strength())
        .flat_map(|e| {
            e.muscles
                .iter()
                .filter(|m| m.participation == Participation::Primary)
                .map(|m| m.muscle_id.clone())
        })
        .collect()
}

pub fn trend_of(r: Option<&ReferenceSeries>) -> (StrengthTrend, Option<TrendReason>, u32) {
    let Some(r) = r else {
        return (
            StrengthTrend::Insufficient,
            Some(TrendReason::NoReference),
            0,
        );
    };
    if !r.external {
        return (
            StrengthTrend::Insufficient,
            Some(TrendReason::NotExternalLoad),
            0,
        );
    }
    let (class, basis) = training_trend(r.points, Direction::HigherBetter);
    match class {
        ChangeClass::Improved => (StrengthTrend::Improving, None, basis.sessions),
        ChangeClass::Maintained | ChangeClass::Worsened => {
            (StrengthTrend::Stalled, None, basis.sessions)
        }
        _ => (
            StrengthTrend::Insufficient,
            Some(TrendReason::FewSessions),
            basis.sessions,
        ),
    }
}

pub fn region_statuses(
    anatomy: &AnatomyCatalog,
    selected_regions: &BTreeSet<String>,
    trained_muscles: &BTreeSet<String>,
    assessed_muscles: &BTreeSet<String>,
    references: &BTreeMap<String, ReferenceSeries>,
) -> Vec<RegionStatus> {
    anatomy
        .regions
        .iter()
        .filter(|r| !r.is_deprecated())
        .map(|r| {
            let activity = if assessed_muscles.contains(&r.muscle_id) {
                Activity::Assessed
            } else if trained_muscles.contains(&r.muscle_id) {
                Activity::Trained
            } else if selected_regions.contains(&r.id) {
                Activity::SelectedUntrained
            } else {
                Activity::Unselected
            };
            let reference = references.get(&r.muscle_id);
            let with_data = matches!(activity, Activity::Trained | Activity::Assessed);
            let (trend, reason, sessions) = if with_data {
                let (t, why, n) = trend_of(reference);
                (Some(t), why, n)
            } else {
                (None, None, 0)
            };
            RegionStatus {
                region_id: r.id.clone(),
                muscle_id: r.muscle_id.clone(),
                activity,
                trend,
                trend_reason: reason,
                reference_exercise_id: reference.map(|x| x.exercise_id.to_string()),
                sessions,
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WeekSets {
    pub week_start: String,
    /// Done: completed working sets of closed workouts.
    pub done_direct: u32,
    pub done_indirect: u32,
    /// Planned (training-volume); None when the plan could not be computed.
    pub planned_direct: Option<u32>,
    pub planned_indirect: Option<u32>,
}

/// Done direct/indirect sets of `muscle_id` per week, same rule as `training-volume`
/// (stabilizers, mobility and plyometrics never count). `sets`: (week start, exercise id, completed working sets).
pub fn done_volume(
    muscle_id: &str,
    sets: &[(String, String, u32)],
    lookup: &dyn ExerciseLookup,
) -> BTreeMap<String, (u32, u32)> {
    let mut out: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for (week, ex, n) in sets {
        let Some(e) = lookup.exercise(ex).filter(|e| e.is_strength()) else {
            continue;
        };
        let Some(m) = e.muscles.iter().find(|m| m.muscle_id == muscle_id) else {
            continue;
        };
        let c = out.entry(week.clone()).or_default();
        match m.participation {
            Participation::Primary => c.0 += n,
            Participation::Secondary => c.1 += n,
            Participation::Stabilizer => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dashboard::card::tests::pt;
    use crate::exercise::{ExerciseCatalog, Library};

    fn lib() -> Library<'static> {
        Library {
            catalog: ExerciseCatalog::bundled(),
            custom: &[],
        }
    }

    fn status_of<'a>(v: &'a [RegionStatus], region: &str) -> &'a RegionStatus {
        v.iter().find(|r| r.region_id == region).unwrap()
    }

    #[test]
    fn jumps_and_stretches_are_neither_volume_nor_strength_training() {
        let done = |ex: &str| done_volume("quadriceps", &[("w".into(), ex.into(), 3)], &lib());
        assert!(done("box-jump").is_empty());
        assert!(done("standing-quadriceps-stretch").is_empty());
        assert_eq!(done("barbell-back-squat")["w"], (3, 0));
        assert!(primary_muscles(["box-jump", "wall-calf-stretch"], &lib()).is_empty());
    }

    #[test]
    fn trained_counts_only_primary_muscles() {
        let trained = primary_muscles(["barbell-bench-press"], &lib());
        assert!(trained.contains("pectoralis-major"));
        assert!(!trained.contains("triceps-brachii"));
        let v = region_statuses(
            AnatomyCatalog::bundled(),
            &BTreeSet::from(["soleus".to_string()]),
            &trained,
            &BTreeSet::new(),
            &BTreeMap::new(),
        );
        assert_eq!(
            status_of(&v, "pectoralis-major-sternocostal").activity,
            Activity::Trained
        );
        assert_eq!(
            status_of(&v, "triceps-brachii").activity,
            Activity::Unselected
        );
        assert_eq!(
            status_of(&v, "soleus").activity,
            Activity::SelectedUntrained
        );
        assert!(status_of(&v, "soleus").trend.is_none());
    }

    #[test]
    fn assessed_wins_over_trained() {
        let assessed = primary_muscles(["pull-up"], &lib());
        let v = region_statuses(
            AnatomyCatalog::bundled(),
            &BTreeSet::new(),
            &BTreeSet::new(),
            &assessed,
            &BTreeMap::new(),
        );
        assert_eq!(
            status_of(&v, "latissimus-dorsi").activity,
            Activity::Assessed
        );
        assert_eq!(
            status_of(&v, "latissimus-dorsi").trend_reason,
            Some(TrendReason::NoReference)
        );
    }

    #[test]
    fn stalled_reference_exercise() {
        let pts: Vec<SeriesPoint> = [100.0, 105.0, 105.0, 102.5, 105.0]
            .iter()
            .enumerate()
            .map(|(i, v)| pt(&format!("2026-11-{:02}", i + 1), *v))
            .collect();
        let refs = BTreeMap::from([(
            "quadriceps".to_string(),
            ReferenceSeries {
                exercise_id: "barbell-back-squat",
                external: true,
                points: &pts,
            },
        )]);
        let v = region_statuses(
            AnatomyCatalog::bundled(),
            &BTreeSet::new(),
            &BTreeSet::from(["quadriceps".to_string()]),
            &BTreeSet::new(),
            &refs,
        );
        let q = status_of(&v, "quadriceps");
        assert_eq!(q.trend, Some(StrengthTrend::Stalled));
        assert_eq!(q.sessions, 5);
    }

    #[test]
    fn trend_needs_external_load_and_sessions() {
        let pts = vec![pt("2026-11-01", 100.0)];
        let r = ReferenceSeries {
            exercise_id: "push-up",
            external: false,
            points: &pts,
        };
        assert_eq!(trend_of(Some(&r)).1, Some(TrendReason::NotExternalLoad));
        let r = ReferenceSeries {
            exercise_id: "barbell-bench-press",
            external: true,
            points: &pts,
        };
        assert_eq!(trend_of(Some(&r)).0, StrengthTrend::Insufficient);
        assert_eq!(trend_of(Some(&r)).1, Some(TrendReason::FewSessions));
    }

    #[test]
    fn set_count_never_changes_the_status() {
        // 20 sets or 4: same input to the status, which only sees muscle ids.
        let many = primary_muscles(["barbell-back-squat"; 20], &lib());
        let few = primary_muscles(["barbell-back-squat"; 4], &lib());
        assert_eq!(many, few);
    }

    #[test]
    fn done_volume_direct_and_indirect() {
        let sets = vec![
            (
                "2026-12-07".to_string(),
                "barbell-bench-press".to_string(),
                3,
            ),
            (
                "2026-12-07".to_string(),
                "barbell-bench-press".to_string(),
                3,
            ),
        ];
        let chest = done_volume("pectoralis-major", &sets, &lib());
        assert_eq!(chest["2026-12-07"], (6, 0));
        let tri = done_volume("triceps-brachii", &sets, &lib());
        assert_eq!(tri["2026-12-07"], (0, 6));
    }
}
