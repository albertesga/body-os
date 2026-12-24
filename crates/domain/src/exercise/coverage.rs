//! Muscle coverage derived from the current selection. There is no program yet, so
//! coverage is qualitative (covered, secondary only, not covered) and never a
//! volume or a percentage. Stabilizers do not count, nor do mobility and plyometrics:
//! coverage is about strength work.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{ActiveSelection, ExerciseLookup, Participation};
use crate::anatomy::AnatomyCatalog;

vocabulary!(
    Coverage { Covered => "covered", SecondaryOnly => "secondary-only", None => "none" }
);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MuscleCoverage {
    pub muscle_id: String,
    pub coverage: Coverage,
}

/// Coverage of every muscle of the anatomy catalog, sorted by muscle id.
pub fn coverage(
    selection: &[ActiveSelection],
    anatomy: &AnatomyCatalog,
    lookup: &dyn ExerciseLookup,
) -> Vec<MuscleCoverage> {
    let mut levels: BTreeMap<&str, Coverage> = anatomy
        .regions
        .iter()
        .map(|r| (r.muscle_id.as_str(), Coverage::None))
        .collect();
    let exercises: BTreeSet<&str> = selection.iter().map(|s| s.exercise_id.as_str()).collect();
    for id in exercises {
        let Some(ex) = lookup.exercise(id).filter(|e| e.is_strength()) else {
            continue;
        };
        for m in &ex.muscles {
            let Some(level) = levels.get_mut(m.muscle_id.as_str()) else {
                continue;
            };
            match m.participation {
                Participation::Primary => *level = Coverage::Covered,
                Participation::Secondary if *level == Coverage::None => {
                    *level = Coverage::SecondaryOnly
                }
                _ => {}
            }
        }
    }
    levels
        .into_iter()
        .map(|(m, c)| MuscleCoverage {
            muscle_id: m.to_string(),
            coverage: c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::{ExerciseCatalog, Library, SelectionRole};

    fn sel(muscle: &str, ex: &str) -> ActiveSelection {
        ActiveSelection {
            muscle_id: muscle.into(),
            exercise_id: ex.into(),
            role: SelectionRole::Reference,
            alternative_for: None,
            started_at: "t".into(),
        }
    }

    fn of(c: &[MuscleCoverage], m: &str) -> Coverage {
        c.iter().find(|x| x.muscle_id == m).unwrap().coverage
    }

    #[test]
    fn a_stretch_does_not_cover_the_muscle() {
        let lib = Library {
            catalog: ExerciseCatalog::bundled(),
            custom: &[],
        };
        let c = coverage(
            &[sel("hamstrings", "elevated-hamstring-stretch")],
            AnatomyCatalog::bundled(),
            &lib,
        );
        assert_eq!(of(&c, "hamstrings"), Coverage::None);
    }

    #[test]
    fn bench_press_covers_chest_and_partly_triceps_and_front_delt() {
        let lib = Library {
            catalog: ExerciseCatalog::bundled(),
            custom: &[],
        };
        let c = coverage(
            &[sel("pectoralis-major", "barbell-bench-press")],
            AnatomyCatalog::bundled(),
            &lib,
        );
        assert_eq!(of(&c, "pectoralis-major"), Coverage::Covered);
        assert_eq!(of(&c, "triceps-brachii"), Coverage::SecondaryOnly);
        assert_eq!(of(&c, "deltoid-anterior"), Coverage::SecondaryOnly);
        // Stabilizer only: not counted.
        assert_eq!(of(&c, "rhomboids"), Coverage::None);
        assert_eq!(of(&c, "gastrocnemius"), Coverage::None);
        assert_eq!(c.len(), 24);
    }

    #[test]
    fn primary_wins_over_secondary_and_unknown_ids_are_ignored() {
        let lib = Library {
            catalog: ExerciseCatalog::bundled(),
            custom: &[],
        };
        let c = coverage(
            &[
                sel("pectoralis-major", "barbell-bench-press"),
                sel("triceps-brachii", "triceps-pushdown"),
                sel("x", "gone"),
            ],
            AnatomyCatalog::bundled(),
            &lib,
        );
        assert_eq!(of(&c, "triceps-brachii"), Coverage::Covered);
    }

    #[test]
    fn pull_up_covers_lats_and_biceps_as_secondary() {
        let lib = Library {
            catalog: ExerciseCatalog::bundled(),
            custom: &[],
        };
        let c = coverage(
            &[sel("latissimus-dorsi", "pull-up")],
            AnatomyCatalog::bundled(),
            &lib,
        );
        assert_eq!(of(&c, "latissimus-dorsi"), Coverage::Covered);
        assert_eq!(of(&c, "biceps-brachii"), Coverage::SecondaryOnly);
    }
}
