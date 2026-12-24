//! Planned weekly volume per muscle and muscle group. Direct sets: exercises where
//! the muscle is primary. Indirect sets: where it is secondary. Stabilizers never
//! count. The weighted estimate (direct + factor × indirect, factor 0.5 by default)
//! is a product convention from the `performance-analytics` skill, not a
//! physiological equivalence; the UI always shows direct and indirect apart.
//!
//! ACSM 2026 (Currier et al., Med Sci Sports Exerc 58(4):851–872) defines volume as
//! sets per exercise and reports hypertrophy enhanced by higher volumes (≥10
//! sets/muscle group/week, dose-response); it does not address indirect or
//! fractional set counting.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::anatomy::AnatomyCatalog;
use crate::exercise::{ExerciseLookup, Participation};
use crate::ValidationError;

/// 2 (2026-12-24): mobility and plyometric sets no longer count.
pub const METRIC_VERSION: u32 = 2;
pub const DEFAULT_INDIRECT_FACTOR: f64 = 0.5;
/// Weekly sets per group shown as a dose-response reference for hypertrophy.
pub const HYPERTROPHY_REFERENCE_SETS: u32 = 10;

vocabulary!(
    /// `scheduled`: strength sessions of that calendar week. `template`: no sessions
    /// that week, so each active routine of the weekly pattern counts once.
    VolumeBasis { Scheduled => "scheduled", Template => "template" }
);

vocabulary!(
    /// Presence of a muscle in the week's program.
    Inclusion { Direct => "direct", IndirectOnly => "indirect-only", NotIncluded => "not-included" }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VolumeCount {
    pub direct: u32,
    pub indirect: u32,
    /// direct + factor × indirect, rounded to one decimal. An estimate.
    pub weighted: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MuscleVolume {
    pub muscle_id: String,
    pub group_id: String,
    pub count: VolumeCount,
    pub inclusion: Inclusion,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GroupVolume {
    pub group_id: String,
    /// An exercise counts once per group even if several of its muscles are in it.
    pub count: VolumeCount,
    /// Hypertrophy goal only: ≥10 sets/week reference (ACSM 2026). Never an error.
    pub reference_sets: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WeeklyVolume {
    pub week_start: String,
    pub basis: VolumeBasis,
    pub indirect_factor: f64,
    pub metric_version: u32,
    pub muscles: Vec<MuscleVolume>,
    pub groups: Vec<GroupVolume>,
}

pub fn validate_factor(f: f64) -> Result<f64, ValidationError> {
    if f.is_finite() && (0.0..=1.0).contains(&f) {
        Ok((f * 100.0).round() / 100.0)
    } else {
        Err(ValidationError::new(
            "indirect_factor",
            "El factor de series indirectas debe estar entre 0 y 1.",
        ))
    }
}

fn weighted(direct: u32, indirect: u32, factor: f64) -> f64 {
    ((f64::from(direct) + factor * f64::from(indirect)) * 10.0).round() / 10.0
}

/// `sets`: (exercise id, sets) of every routine item of the week. Unknown exercises
/// (retired from the catalog) are skipped, and so are mobility and plyometrics.
pub fn weekly_volume(
    week_start: &str,
    basis: VolumeBasis,
    sets: &[(String, u32)],
    lookup: &dyn ExerciseLookup,
    anatomy: &AnatomyCatalog,
    factor: f64,
    hypertrophy_goal: bool,
) -> WeeklyVolume {
    let mut muscle_group: BTreeMap<&str, &str> = BTreeMap::new();
    for r in anatomy.regions.iter().filter(|r| !r.is_deprecated()) {
        muscle_group
            .entry(r.muscle_id.as_str())
            .or_insert(r.group_id.as_str());
    }
    let mut muscles: BTreeMap<&str, (u32, u32)> =
        muscle_group.keys().map(|m| (*m, (0, 0))).collect();
    let mut groups: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    for g in &anatomy.groups {
        groups.insert(g.id.as_str(), (0, 0));
    }
    for (id, n) in sets {
        let Some(e) = lookup.exercise(id).filter(|e| e.is_strength()) else {
            continue;
        };
        let mut group_level: BTreeMap<&str, Participation> = BTreeMap::new();
        for m in &e.muscles {
            let Some(group) = muscle_group.get(m.muscle_id.as_str()) else {
                continue;
            };
            let Some(c) = muscles.get_mut(m.muscle_id.as_str()) else {
                continue;
            };
            match m.participation {
                Participation::Primary => c.0 += n,
                Participation::Secondary => c.1 += n,
                Participation::Stabilizer => continue,
            }
            let level = group_level.entry(group).or_insert(m.participation);
            if m.participation == Participation::Primary {
                *level = Participation::Primary;
            }
        }
        for (g, p) in group_level {
            let c = groups.entry(g).or_insert((0, 0));
            if p == Participation::Primary {
                c.0 += n;
            } else {
                c.1 += n;
            }
        }
    }
    let count = |(d, i): (u32, u32)| VolumeCount {
        direct: d,
        indirect: i,
        weighted: weighted(d, i, factor),
    };
    WeeklyVolume {
        week_start: week_start.to_string(),
        basis,
        indirect_factor: factor,
        metric_version: METRIC_VERSION,
        muscles: muscles
            .into_iter()
            .map(|(m, c)| MuscleVolume {
                muscle_id: m.to_string(),
                group_id: muscle_group[m].to_string(),
                inclusion: if c.0 > 0 {
                    Inclusion::Direct
                } else if c.1 > 0 {
                    Inclusion::IndirectOnly
                } else {
                    Inclusion::NotIncluded
                },
                count: count(c),
            })
            .collect(),
        groups: groups
            .into_iter()
            .map(|(g, c)| GroupVolume {
                group_id: g.to_string(),
                count: count(c),
                reference_sets: hypertrophy_goal.then_some(HYPERTROPHY_REFERENCE_SETS),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::{ExerciseCatalog, Library};

    #[test]
    fn mobility_and_plyometrics_do_not_count() {
        let v = run(
            &[
                ("barbell-back-squat", 3),
                ("standing-quadriceps-stretch", 2),
                ("box-jump", 3),
            ],
            0.5,
            false,
        );
        let quads = v
            .muscles
            .iter()
            .find(|m| m.muscle_id == "quadriceps")
            .unwrap();
        assert_eq!(quads.count.direct, 3);
        assert_eq!(v.metric_version, 2);
    }

    fn run(sets: &[(&str, u32)], factor: f64, hyp: bool) -> WeeklyVolume {
        let lib = Library {
            catalog: ExerciseCatalog::bundled(),
            custom: &[],
        };
        let sets: Vec<(String, u32)> = sets.iter().map(|(i, n)| (i.to_string(), *n)).collect();
        weekly_volume(
            "2026-12-07",
            VolumeBasis::Scheduled,
            &sets,
            &lib,
            AnatomyCatalog::bundled(),
            factor,
            hyp,
        )
    }

    fn m<'a>(v: &'a WeeklyVolume, id: &str) -> &'a MuscleVolume {
        v.muscles.iter().find(|x| x.muscle_id == id).unwrap()
    }

    #[test]
    fn direct_and_indirect() {
        let v = run(&[("barbell-bench-press", 3)], 0.5, false);
        assert_eq!(
            (
                m(&v, "pectoralis-major").count.direct,
                m(&v, "pectoralis-major").count.indirect
            ),
            (3, 0)
        );
        for id in ["triceps-brachii", "deltoid-anterior"] {
            assert_eq!((m(&v, id).count.direct, m(&v, id).count.indirect), (0, 3));
            assert_eq!(m(&v, id).inclusion, Inclusion::IndirectOnly);
        }
        // Stabilizer.
        assert_eq!(
            (
                m(&v, "rhomboids").count.direct,
                m(&v, "rhomboids").count.indirect
            ),
            (0, 0)
        );
        assert_eq!(m(&v, "tibialis-anterior").inclusion, Inclusion::NotIncluded);
        assert_eq!(v.metric_version, METRIC_VERSION);
    }

    #[test]
    fn configurable_factor() {
        // Triceps: 6 direct (pushdown) and 4 indirect (bench press).
        let v = run(
            &[("triceps-pushdown", 6), ("barbell-bench-press", 4)],
            0.25,
            false,
        );
        let t = m(&v, "triceps-brachii");
        assert_eq!((t.count.direct, t.count.indirect), (6, 4));
        assert_eq!(t.count.weighted, 7.0);
        assert!(validate_factor(1.5).is_err());
        assert!(validate_factor(f64::NAN).is_err());
        assert_eq!(validate_factor(0.333).unwrap(), 0.33);
    }

    #[test]
    fn groups_count_each_exercise_once_and_reference_is_only_informative() {
        // Back squat: quadriceps and gluteus maximus primary, different groups.
        let v = run(&[("standing-calf-raise", 4)], 0.5, true);
        let calves = v.groups.iter().find(|g| g.group_id == "calves").unwrap();
        // Gastrocnemius and soleus are both primary: 4 sets, not 8.
        assert_eq!(calves.count.direct, 4);
        assert_eq!(calves.reference_sets, Some(10));
        let none = run(&[("standing-calf-raise", 4)], 0.5, false);
        assert!(none.groups.iter().all(|g| g.reference_sets.is_none()));
    }

    #[test]
    fn unknown_exercises_are_skipped() {
        let v = run(&[("retired-exercise", 3)], 0.5, false);
        assert!(v
            .muscles
            .iter()
            .all(|m| m.count.direct == 0 && m.count.indirect == 0));
    }
}
