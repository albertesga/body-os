//! `volume-deficit`: direct sets done for a muscle group below its reference in each
//! of the last complete weeks. Reference (Tito, 2026-12-10): the group's own weekly
//! target when set; otherwise the direct sets planned that week (only weeks with
//! scheduled sessions have a plan). Done and planned sets follow `training-volume`
//! (an exercise counts once per group; stabilizers never count).
//!
//! Nothing is imposed: the options are to add sets to an exercise already done, add
//! an exercise, or keep the volume (ACSM 2026, Currier et al., does not set a volume
//! per group, so keeping it is a product option; "1–2 sets" is a product criterion). The number of weeks is a product criterion.

use std::collections::{BTreeMap, BTreeSet};

use super::confidence::{confidence, ConfidenceReason};
use super::{
    ActionCode, ActionOption, Alternative, Destination, Evidence, RuleId, RuleRecommendation,
    RuleRef, Subject, SubjectKind, VolumeEvidence, VolumeReference, VolumeWeek, RULE_VERSION,
};
use crate::anatomy::AnatomyCatalog;
use crate::assessment::Side;
use crate::exercise::available_with;
use crate::exercise::{Exercise, Participation};
use crate::profile::EquipmentId;
use crate::recommend::settings::RecommendationSettings;

/// Alternatives shown at most.
pub const MAX_ALTERNATIVES: usize = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct WeekInput {
    /// Monday of a complete week, local.
    pub week_start: String,
    pub done_direct: u32,
    pub done_indirect: u32,
    /// Direct sets planned that week; None without scheduled sessions.
    pub planned_direct: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupWeeks {
    pub group_id: String,
    pub name: String,
    pub target: Option<u32>,
    /// Complete weeks, oldest first, most recent last.
    pub weeks: Vec<WeekInput>,
}

fn reference(g: &GroupWeeks, w: &WeekInput) -> Option<(u32, VolumeReference)> {
    match g.target {
        Some(t) => Some((t, VolumeReference::Target)),
        None => w
            .planned_direct
            .filter(|p| *p > 0)
            .map(|p| (p, VolumeReference::Planned)),
    }
}

/// Weeks needed to look back: the rule's weeks and as many again for confidence.
pub fn weeks_to_read(s: &RecommendationSettings) -> u32 {
    s.volume_weeks * 2
}

pub fn evaluate(
    g: &GroupWeeks,
    s: &RecommendationSettings,
    alternatives: impl FnOnce() -> Vec<Alternative>,
) -> Option<RuleRecommendation> {
    let mut run: Vec<VolumeWeek> = Vec::new();
    let mut kind = None;
    for w in g.weeks.iter().rev() {
        let Some((r, k)) = reference(g, w) else {
            break;
        };
        if w.done_direct >= r {
            break;
        }
        kind.get_or_insert(k);
        run.push(VolumeWeek {
            week_start: w.week_start.clone(),
            done_direct: w.done_direct,
            done_indirect: w.done_indirect,
            reference_sets: r,
            deficit: r - w.done_direct,
        });
    }
    if (run.len() as u32) < s.volume_weeks {
        return None;
    }
    run.reverse();
    let reference = kind?;
    let quality: Vec<ConfidenceReason> = if reference == VolumeReference::Planned {
        vec![ConfidenceReason::PlannedReference]
    } else {
        vec![]
    };
    let conf = confidence(run.len() as u32, s.volume_weeks, &quality);
    let key_weeks: Vec<String> = run
        .iter()
        .map(|w| format!("{}={}/{}", w.week_start, w.done_direct, w.reference_sets))
        .collect();
    let gid = Some(g.group_id.clone());
    Some(RuleRecommendation {
        key: format!("{}:{}", RuleId::VolumeDeficit.as_id(), g.group_id),
        rule: RuleRef {
            id: RuleId::VolumeDeficit,
            version: RULE_VERSION,
            params: s.params_of(RuleId::VolumeDeficit),
        },
        subject: Subject {
            kind: SubjectKind::MuscleGroup,
            ref_id: g.group_id.clone(),
            side: Side::None,
            name: g.name.clone(),
        },
        evidence: Evidence::VolumeDeficit(VolumeEvidence {
            group_id: g.group_id.clone(),
            reference,
            weeks: run,
            alternatives: alternatives(),
        }),
        options: vec![
            ActionOption::to(ActionCode::AddSetsToExisting, Destination::Plan, None),
            ActionOption::to(ActionCode::AddExercise, Destination::Library, gid),
            ActionOption::text(ActionCode::KeepVolume),
        ],
        confidence: conf,
        question: None,
        evidence_key: key_weeks.join(","),
    })
}

/// Up to 3 visible exercises with a primary muscle in the group that are not in the
/// active plan and fit the user's equipment; the user's selected exercises and
/// favourites first, then by Spanish name. Very demanding exercises only appear when
/// the user already chose them.
pub fn pick_alternatives<'a>(
    group_id: &str,
    anatomy: &AnatomyCatalog,
    exercises: impl IntoIterator<Item = &'a Exercise>,
    in_plan: &BTreeSet<String>,
    preferred: &BTreeSet<String>,
    equipment: &[EquipmentId],
) -> Vec<Alternative> {
    let mut group_of: BTreeMap<&str, &str> = BTreeMap::new();
    for r in anatomy.regions.iter().filter(|r| !r.is_deprecated()) {
        group_of
            .entry(r.muscle_id.as_str())
            .or_insert(r.group_id.as_str());
    }
    let mut found: Vec<Alternative> = exercises
        .into_iter()
        .filter(|e| !e.is_hidden() && e.is_strength() && !in_plan.contains(&e.id))
        .filter(|e| !e.is_only_on_request() || preferred.contains(&e.id))
        .filter(|e| {
            e.muscles.iter().any(|m| {
                m.participation == Participation::Primary
                    && group_of.get(m.muscle_id.as_str()) == Some(&group_id)
            })
        })
        .filter(|e| available_with(e, equipment))
        .map(|e| Alternative {
            exercise_id: e.id.clone(),
            name: e.name.es.clone(),
            preferred: preferred.contains(&e.id),
        })
        .collect();
    found.sort_by(|a, b| {
        b.preferred
            .cmp(&a.preferred)
            .then(a.name.cmp(&b.name))
            .then(a.exercise_id.cmp(&b.exercise_id))
    });
    found.dedup_by(|a, b| a.exercise_id == b.exercise_id);
    found.truncate(MAX_ALTERNATIVES);
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::ExerciseCatalog;
    use crate::recommend::ConfidenceLevel;

    fn week(start: &str, done: u32, indirect: u32, planned: Option<u32>) -> WeekInput {
        WeekInput {
            week_start: start.into(),
            done_direct: done,
            done_indirect: indirect,
            planned_direct: planned,
        }
    }

    fn back(target: Option<u32>, weeks: Vec<WeekInput>) -> GroupWeeks {
        GroupWeeks {
            group_id: "back".into(),
            name: "Espalda".into(),
            target,
            weeks,
        }
    }

    #[test]
    fn back_below_its_target_shows_the_weekly_deficit() {
        let g = back(
            Some(10),
            vec![
                week("2026-11-16", 10, 2, None),
                week("2026-11-23", 6, 3, None),
                week("2026-11-30", 7, 1, None),
            ],
        );
        let r = evaluate(&g, &RecommendationSettings::default(), Vec::new).unwrap();
        let Evidence::VolumeDeficit(e) = &r.evidence else {
            panic!()
        };
        assert_eq!(e.reference, VolumeReference::Target);
        let deficits: Vec<u32> = e.weeks.iter().map(|w| w.deficit).collect();
        assert_eq!(deficits, vec![4, 3]);
        assert_eq!(e.weeks[0].done_indirect, 3);
        assert_eq!(r.options.len(), 3);
        // 2 weeks for a minimum of 2: moderate.
        assert_eq!(r.confidence.level, ConfidenceLevel::Moderate);
    }

    #[test]
    fn plan_is_the_reference_without_a_target() {
        let g = back(
            None,
            vec![
                week("2026-11-23", 4, 0, Some(8)),
                week("2026-11-30", 5, 0, Some(8)),
            ],
        );
        let r = evaluate(&g, &RecommendationSettings::default(), Vec::new).unwrap();
        let Evidence::VolumeDeficit(e) = &r.evidence else {
            panic!()
        };
        assert_eq!(e.reference, VolumeReference::Planned);
        assert!(r
            .confidence
            .reasons
            .contains(&ConfidenceReason::PlannedReference));
    }

    #[test]
    fn no_target_and_no_plan_is_not_evaluated() {
        let g = back(
            None,
            vec![
                week("2026-11-23", 0, 0, None),
                week("2026-11-30", 0, 0, Some(0)),
            ],
        );
        assert!(evaluate(&g, &RecommendationSettings::default(), Vec::new).is_none());
    }

    #[test]
    fn one_week_below_is_not_enough_by_default() {
        let g = back(
            Some(10),
            vec![
                week("2026-11-23", 10, 0, None),
                week("2026-11-30", 7, 0, None),
            ],
        );
        assert!(evaluate(&g, &RecommendationSettings::default(), Vec::new).is_none());
    }

    #[test]
    fn alternatives_are_primary_in_group_outside_the_plan_and_preferred_first() {
        let anatomy = AnatomyCatalog::bundled();
        let catalog = ExerciseCatalog::bundled();
        let in_plan = BTreeSet::from(["barbell-bent-over-row".to_string()]);
        let all = pick_alternatives(
            "back",
            anatomy,
            catalog.exercises.iter(),
            &in_plan,
            &BTreeSet::new(),
            &[EquipmentId::FullGym],
        );
        assert_eq!(all.len(), MAX_ALTERNATIVES);
        assert!(all.iter().all(|a| a.exercise_id != "barbell-bent-over-row"));
        let first = all[1].exercise_id.clone();
        let pref = BTreeSet::from([first.clone()]);
        let again = pick_alternatives(
            "back",
            anatomy,
            catalog.exercises.iter(),
            &in_plan,
            &pref,
            &[EquipmentId::FullGym],
        );
        assert_eq!(again[0].exercise_id, first);
        assert!(again[0].preferred);
    }

    #[test]
    fn very_demanding_exercises_are_suggested_only_if_already_chosen() {
        let suggest = |preferred: &BTreeSet<String>| {
            pick_alternatives(
                "glutes",
                AnatomyCatalog::bundled(),
                ExerciseCatalog::bundled()
                    .exercises
                    .iter()
                    .filter(|e| ["burpee", "glute-bridge"].contains(&e.id.as_str())),
                &BTreeSet::new(),
                preferred,
                &[EquipmentId::FullGym],
            )
        };
        let ids = |v: Vec<Alternative>| v.into_iter().map(|a| a.exercise_id).collect::<Vec<_>>();
        assert_eq!(ids(suggest(&BTreeSet::new())), ["glute-bridge"]);
        let chosen = BTreeSet::from(["burpee".to_string()]);
        assert_eq!(ids(suggest(&chosen)), ["burpee", "glute-bridge"]);
    }

    #[test]
    fn stretches_and_jumps_never_raise_volume() {
        let ids = ["standing-quadriceps-stretch", "box-jump", "leg-extension"];
        let found = pick_alternatives(
            AnatomyCatalog::bundled()
                .regions
                .iter()
                .find(|r| r.muscle_id == "quadriceps")
                .map(|r| r.group_id.as_str())
                .unwrap(),
            AnatomyCatalog::bundled(),
            ExerciseCatalog::bundled()
                .exercises
                .iter()
                .filter(|e| ids.contains(&e.id.as_str())),
            &BTreeSet::new(),
            &ids.iter().map(|x| x.to_string()).collect(),
            &[EquipmentId::FullGym],
        );
        let found: Vec<_> = found.iter().map(|a| a.exercise_id.as_str()).collect();
        assert_eq!(found, ["leg-extension"]);
    }
}
