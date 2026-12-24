//! Generates Workout A and Workout B from the current exercise selection. For each
//! slot: first a selected exercise that fits (reference > secondary > alternative),
//! otherwise a compatible exercise proposed from the library (profile equipment,
//! level not above the user's experience). Proposals never touch the selection.

use std::collections::{BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::slots::{slot_spec, SlotRole, ROUTINE_A, ROUTINE_B};
use super::{estimated_duration_s, item_prescription, RoutineItem, RoutineKind, SlotId};
use crate::exercise::available_with;
use crate::exercise::{
    ActiveSelection, Exercise, ExerciseLevel, ExerciseLookup, ExerciseOrigin, Library,
    SelectionRole,
};
use crate::profile::{EquipmentId, GoalId, TrainingExperience};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EmptySlot {
    pub slot: SlotId,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineDraft {
    pub kind: RoutineKind,
    pub name: String,
    pub target_duration_s: u32,
    pub items: Vec<RoutineItem>,
    pub empty_slots: Vec<EmptySlot>,
    pub estimated_duration_s: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GeneratedPlan {
    pub goal: GoalId,
    pub routines: Vec<RoutineDraft>,
    /// Selected exercises that fit no slot of A or B.
    pub unused_exercises: Vec<String>,
    /// Health notes (referral, minors) to show with the plan.
    pub notes: Vec<String>,
}

pub struct PlanContext<'a> {
    pub library: &'a Library<'a>,
    pub selection: &'a [ActiveSelection],
    pub equipment: &'a [EquipmentId],
    pub experience: TrainingExperience,
    /// Goal after `effective_goal` (minors never get the strength/power tables).
    pub goal: GoalId,
    pub target_duration_s: u32,
    pub notes: Vec<String>,
}

/// Highest level the app offers by itself for an experience.
pub(crate) fn max_level(exp: TrainingExperience) -> ExerciseLevel {
    match exp {
        TrainingExperience::None | TrainingExperience::Beginner => ExerciseLevel::Beginner,
        TrainingExperience::Intermediate => ExerciseLevel::Intermediate,
        TrainingExperience::Advanced => ExerciseLevel::Advanced,
    }
}

fn role_rank(r: SelectionRole) -> u8 {
    match r {
        SelectionRole::Reference => 0,
        SelectionRole::Secondary => 1,
        SelectionRole::Alternative => 2,
    }
}

impl PlanContext<'_> {
    /// Best role of each selected exercise.
    fn selected(&self) -> HashMap<&str, u8> {
        let mut out: HashMap<&str, u8> = HashMap::new();
        for s in self.selection {
            let r = role_rank(s.role);
            out.entry(s.exercise_id.as_str())
                .and_modify(|x| *x = (*x).min(r))
                .or_insert(r);
        }
        out
    }

    /// Library exercises the user can do that fit the slot, best first: catalog order
    /// (custom ones after), pattern preference. Power and very demanding exercises are
    /// left out: they only come from the user's own selection.
    fn compatible(&self, slot: SlotId) -> Vec<&Exercise> {
        let spec = slot_spec(slot);
        let max = max_level(self.experience);
        let mut out: Vec<(usize, usize, &Exercise)> = self
            .library
            .all()
            .enumerate()
            .filter(|(_, e)| !e.is_hidden() && !e.is_only_on_request() && e.level <= max)
            .filter(|(_, e)| e.is_strength())
            .filter(|(_, e)| available_with(e, self.equipment))
            .filter_map(|(i, e)| spec.fit(e).map(|rank| (rank, i, e)))
            .collect();
        out.sort_by_key(|(rank, i, e)| (*rank, e.origin == ExerciseOrigin::Custom, *i));
        out.into_iter().map(|(_, _, e)| e).collect()
    }
}

/// Up to three compatible alternatives for a slot, the user's selection first.
pub fn slot_alternatives(ctx: &PlanContext<'_>, slot: SlotId, exclude: &[String]) -> Vec<String> {
    let spec = slot_spec(slot);
    let selected = ctx.selected();
    let mut from_selection: Vec<(u8, &str)> = selected
        .iter()
        .filter(|(id, _)| {
            ctx.library
                .exercise(id)
                .is_some_and(|e| !e.is_hidden() && spec.fit(e).is_some())
        })
        .map(|(id, r)| (*r, *id))
        .collect();
    from_selection.sort();
    let mut out: Vec<String> = Vec::new();
    let mut push = |id: &str| {
        if !exclude.iter().any(|x| x == id) && !out.iter().any(|x| x == id) && out.len() < 3 {
            out.push(id.to_string());
        }
    };
    for (_, id) in from_selection {
        push(id);
    }
    for e in ctx.compatible(slot) {
        push(&e.id);
    }
    out
}

fn pick(
    ctx: &PlanContext<'_>,
    slot: SlotId,
    selected: &HashMap<&str, u8>,
    in_routine: &HashSet<String>,
    used_elsewhere: &HashSet<String>,
) -> Option<(String, bool)> {
    let spec = slot_spec(slot);
    let mut from_selection: Vec<(bool, u8, usize, &str)> = selected
        .iter()
        .filter(|(id, _)| !in_routine.contains(**id))
        .filter_map(|(id, role)| {
            let e = ctx.library.exercise(id)?;
            if e.is_hidden() {
                return None;
            }
            let rank = spec.fit(e)?;
            Some((used_elsewhere.contains(*id), *role, rank, *id))
        })
        .collect();
    from_selection.sort();
    if let Some((_, _, _, id)) = from_selection.first() {
        return Some((id.to_string(), false));
    }
    if spec.optional {
        return None;
    }
    let candidates: Vec<&Exercise> = ctx
        .compatible(slot)
        .into_iter()
        .filter(|e| !in_routine.contains(&e.id))
        .collect();
    candidates
        .iter()
        .find(|e| !used_elsewhere.contains(&e.id))
        .or(candidates.first())
        .map(|e| (e.id.clone(), true))
}

fn build(
    ctx: &PlanContext<'_>,
    kind: RoutineKind,
    slots: &[SlotId],
    selected: &HashMap<&str, u8>,
    used: &mut HashSet<String>,
) -> RoutineDraft {
    let mut in_routine = HashSet::new();
    let mut items = Vec::new();
    let mut empty_slots = Vec::new();
    for slot in slots {
        let spec = slot_spec(*slot);
        match pick(ctx, *slot, selected, &in_routine, used) {
            Some((id, proposed)) => {
                let e = ctx.library.exercise(&id).expect("picked from the library");
                in_routine.insert(id.clone());
                items.push(item_prescription(ctx.goal, e, spec.role).into_item(
                    &id,
                    Some(*slot),
                    proposed,
                ));
            }
            None => empty_slots.push(EmptySlot {
                slot: *slot,
                reason: if spec.optional {
                    "Opcional: añade un ejercicio de aislamiento si quieres.".into()
                } else {
                    "Sin ejercicio compatible con tu equipamiento y nivel.".into()
                },
            }),
        }
    }
    // Slots are already in session order with main slots first; keep it stable.
    items.sort_by_key(|i| i.slot.map(|s| slot_spec(s).role == SlotRole::Accessory));
    used.extend(in_routine);
    let name = match kind {
        RoutineKind::A => "Workout A",
        RoutineKind::B => "Workout B",
        RoutineKind::Extra => "Rutina",
    };
    RoutineDraft {
        kind,
        name: name.into(),
        target_duration_s: ctx.target_duration_s,
        estimated_duration_s: estimated_duration_s(&items),
        items,
        empty_slots,
    }
}

pub fn generate_plan(ctx: &PlanContext<'_>) -> GeneratedPlan {
    let selected = ctx.selected();
    let mut used = HashSet::new();
    let a = build(ctx, RoutineKind::A, ROUTINE_A, &selected, &mut used);
    let b = build(ctx, RoutineKind::B, ROUTINE_B, &selected, &mut used);
    let unused_exercises: BTreeSet<String> = selected
        .keys()
        .filter(|id| !used.contains(**id))
        .map(|id| id.to_string())
        .collect();
    GeneratedPlan {
        goal: ctx.goal,
        routines: vec![a, b],
        unused_exercises: unused_exercises.into_iter().collect(),
        notes: ctx.notes.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::ExerciseCatalog;

    fn sel(muscle: &str, ex: &str, role: SelectionRole) -> ActiveSelection {
        ActiveSelection {
            muscle_id: muscle.into(),
            exercise_id: ex.into(),
            role,
            alternative_for: None,
            started_at: "t".into(),
        }
    }

    fn run(
        selection: &[ActiveSelection],
        equipment: &[EquipmentId],
        exp: TrainingExperience,
    ) -> GeneratedPlan {
        let lib = Library {
            catalog: ExerciseCatalog::bundled(),
            custom: &[],
        };
        generate_plan(&PlanContext {
            library: &lib,
            selection,
            equipment,
            experience: exp,
            goal: GoalId::Strength,
            target_duration_s: 3600,
            notes: vec![],
        })
    }

    fn ids(d: &RoutineDraft) -> Vec<&str> {
        d.items.iter().map(|i| i.exercise_id.as_str()).collect()
    }

    #[test]
    fn routines_from_the_selection() {
        let s = vec![
            sel(
                "gastrocnemius",
                "standing-calf-raise",
                SelectionRole::Reference,
            ),
            sel("hamstrings", "lying-leg-curl", SelectionRole::Reference),
            sel(
                "pectoralis-major",
                "barbell-bench-press",
                SelectionRole::Reference,
            ),
            sel("latissimus-dorsi", "pull-up", SelectionRole::Reference),
            sel("quadriceps", "barbell-back-squat", SelectionRole::Reference),
        ];
        let plan = run(
            &s,
            &[EquipmentId::FullGym],
            TrainingExperience::Intermediate,
        );
        let a = &plan.routines[0];
        assert_eq!(a.kind, RoutineKind::A);
        let got = ids(a);
        for id in [
            "barbell-bench-press",
            "pull-up",
            "barbell-back-squat",
            "lying-leg-curl",
            "standing-calf-raise",
        ] {
            assert!(got.contains(&id), "{id} in {got:?}");
        }
        let pos = |id| got.iter().position(|x| *x == id).unwrap();
        assert!(pos("barbell-back-squat") < pos("lying-leg-curl"));
        assert!(pos("barbell-bench-press") < pos("standing-calf-raise"));
        assert!(a
            .items
            .iter()
            .filter(|i| ["barbell-bench-press", "pull-up"].contains(&i.exercise_id.as_str()))
            .all(|i| !i.proposed));
        // Optional accessory with no selection stays empty.
        assert!(a.empty_slots.iter().any(|e| e.slot == SlotId::Accessory));
    }

    #[test]
    fn reference_beats_secondary() {
        let s = vec![
            sel("quadriceps", "leg-press", SelectionRole::Secondary),
            sel("quadriceps", "goblet-squat", SelectionRole::Reference),
        ];
        let plan = run(&s, &[EquipmentId::FullGym], TrainingExperience::Advanced);
        assert!(ids(&plan.routines[0]).contains(&"goblet-squat"));
    }

    #[test]
    fn missing_slot_is_proposed_without_touching_selection() {
        let s = vec![sel(
            "pectoralis-major",
            "dumbbell-bench-press",
            SelectionRole::Reference,
        )];
        let plan = run(&s, &[EquipmentId::Dumbbell], TrainingExperience::Beginner);
        let b = &plan.routines[1];
        let row = b
            .items
            .iter()
            .find(|i| i.slot == Some(SlotId::HorizontalPull))
            .unwrap();
        assert!(row.proposed);
        assert_eq!(row.exercise_id, "one-arm-dumbbell-row");
        let lib = Library {
            catalog: ExerciseCatalog::bundled(),
            custom: &[],
        };
        let ctx = PlanContext {
            library: &lib,
            selection: &s,
            equipment: &[EquipmentId::Dumbbell],
            experience: TrainingExperience::Beginner,
            goal: GoalId::Strength,
            target_duration_s: 3600,
            notes: vec![],
        };
        let alts = slot_alternatives(
            &ctx,
            SlotId::HorizontalPull,
            std::slice::from_ref(&row.exercise_id),
        );
        assert!(alts.len() <= 3 && !alts.contains(&row.exercise_id));
    }

    #[test]
    fn level_and_equipment_limit_proposals() {
        let plan = run(
            &[],
            &[EquipmentId::Bodyweight],
            TrainingExperience::Beginner,
        );
        for r in &plan.routines {
            for i in &r.items {
                let e = ExerciseCatalog::bundled().exercise(&i.exercise_id).unwrap();
                assert_eq!(e.level, ExerciseLevel::Beginner, "{}", e.id);
            }
        }
        // No bodyweight beginner exercise for vertical pull: slot empty with reason.
        let a = &plan.routines[0];
        assert!(a
            .empty_slots
            .iter()
            .any(|e| e.slot == SlotId::VerticalPull && e.reason.contains("equipamiento")));
        // Knee flexion: the Nordic curl is advanced and the ball curl needs other
        // equipment, so the slot stays empty with a reason instead of a bad pick.
        assert!(a.empty_slots.iter().any(|e| e.slot == SlotId::KneeFlexion));
        assert!(a.items.iter().all(|i| i.slot != Some(SlotId::KneeFlexion)));
        assert!(!a.items.is_empty());
    }

    #[test]
    fn very_demanding_exercises_are_never_proposed_but_can_be_chosen() {
        let catalog = ExerciseCatalog::bundled();
        let on_request: Vec<&str> = catalog
            .exercises
            .iter()
            .filter(|e| e.is_only_on_request())
            .map(|e| e.id.as_str())
            .collect();
        for id in [
            "push-press",
            "jump-squat",
            "dragon-flag",
            "archer-push-up",
            "wall-handstand-push-up",
        ] {
            assert!(on_request.contains(&id), "{id}");
        }
        // A jump or stretch of the user with a strength pattern is not proposed either.
        let mut own = catalog.exercise("push-up").unwrap().clone();
        own.id = "custom-jump".into();
        own.origin = ExerciseOrigin::Custom;
        own.prescription_kind = crate::exercise::PrescriptionKind::Plyometric;
        let custom = [own];
        let library = Library {
            catalog,
            custom: &custom,
        };
        for equipment in [EquipmentId::FullGym, EquipmentId::Bodyweight] {
            let ctx = PlanContext {
                library: &library,
                selection: &[],
                equipment: &[equipment],
                experience: TrainingExperience::Advanced,
                goal: GoalId::Power,
                target_duration_s: 3600,
                notes: vec![],
            };
            for spec in crate::plan::slots::SLOTS {
                for e in ctx.compatible(spec.id) {
                    assert!(!e.is_only_on_request() && e.is_strength(), "{}", e.id);
                }
            }
        }
        let s = vec![sel(
            "deltoid-anterior",
            "push-press",
            SelectionRole::Reference,
        )];
        let plan = run(&s, &[EquipmentId::FullGym], TrainingExperience::Advanced);
        assert!(plan.routines.iter().any(|r| ids(r).contains(&"push-press")));
    }

    #[test]
    fn unused_selection_is_reported_and_no_repeats_within_routine() {
        let s = vec![
            sel("forearm-flexors", "wrist-curl", SelectionRole::Reference),
            sel(
                "gastrocnemius",
                "standing-calf-raise",
                SelectionRole::Reference,
            ),
        ];
        let plan = run(&s, &[EquipmentId::FullGym], TrainingExperience::Advanced);
        assert_eq!(plan.unused_exercises, vec!["wrist-curl".to_string()]);
        for r in &plan.routines {
            let mut seen = HashSet::new();
            assert!(r.items.iter().all(|i| seen.insert(i.exercise_id.clone())));
        }
    }

    #[test]
    fn b_prefers_exercises_not_used_in_a() {
        let s = vec![
            sel(
                "pectoralis-major",
                "barbell-bench-press",
                SelectionRole::Reference,
            ),
            sel(
                "deltoid-anterior",
                "barbell-overhead-press",
                SelectionRole::Reference,
            ),
        ];
        let plan = run(&s, &[EquipmentId::FullGym], TrainingExperience::Advanced);
        assert!(ids(&plan.routines[1]).contains(&"barbell-overhead-press"));
    }
}
