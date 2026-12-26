//! Strength routines built from the user's exercise selection: slots (`slots`),
//! the A/B generator (`generate`), per-item prescription (`prescribe`) and the
//! validation of user edits. Routines are versioned: every save is a new immutable
//! version (storage), so this module only deals with one version's contents.
//!
//! Evidence (ACSM Position Stand 2026, Currier et al., Med Sci Sports Exerc
//! 58(4):851–872, read 2026-12-10): ≥2 sessions/week engaging all major muscle
//! groups; exercises for strength at the beginning of the session. Full-body
//! sessions are a product choice, not an ACSM requirement.

mod flexibility;
mod generate;
mod prescribe;
mod slots;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::exercise::{ExerciseLookup, ValueRange};
use crate::profile::GoalId;
use crate::ValidationError;

pub use flexibility::{flexibility_item, flexibility_prescription, session_duration_s};
pub(crate) use generate::max_level;
pub use generate::{
    generate_plan, slot_alternatives, EmptySlot, GeneratedPlan, PlanContext, RoutineDraft,
};
pub use prescribe::{
    effective_goal, item_prescription, role_without_slot, ItemPrescription, ADULT_AGE,
};
pub use slots::{slot_spec, SlotRole, SlotSpec, ROUTINE_A, ROUTINE_B};

vocabulary!(
    /// A and B are the two generated full-body routines; `extra` are the user's own.
    RoutineKind { A => "a", B => "b", Extra => "extra" }
);

vocabulary!(
    /// Movement slot of a generated routine.
    SlotId {
        HorizontalPush => "horizontal-push",
        VerticalPull => "vertical-pull",
        KneeDominant => "knee-dominant",
        KneeFlexion => "knee-flexion",
        Calf => "calf",
        Accessory => "accessory",
        HipExtension => "hip-extension",
        UpperPush => "upper-push",
        HorizontalPull => "horizontal-pull",
        KneeExtension => "knee-extension",
        ShouldersArms => "shoulders-arms",
        Core => "core",
    }
);

/// One exercise of a routine version, as stored and edited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineItem {
    pub exercise_id: String,
    /// Slot it was generated for; `None` for exercises added by hand.
    pub slot: Option<SlotId>,
    /// Chosen by the app because the user had no compatible selection.
    pub proposed: bool,
    pub sets: u32,
    /// Repetition range; `None` for timed exercises.
    pub reps: Option<ValueRange>,
    /// Seconds per set for timed (isometric) exercises.
    pub duration_s: Option<ValueRange>,
    /// Target repetitions in reserve. Training to failure is never required.
    pub rir_target: Option<u32>,
    pub rest_s: u32,
    /// Load guidance in Spanish (e.g. "≥80 % 1RM").
    pub load_intent: Option<String>,
}

/// One immutable saved version of a routine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineVersion {
    pub id: u32,
    pub routine_id: u32,
    pub version: u32,
    pub name: String,
    /// Primary goal the defaults were computed for.
    pub goal: GoalId,
    pub target_duration_s: u32,
    pub note: Option<String>,
    pub created_at: String,
    pub items: Vec<RoutineItem>,
}

/// A routine with its current (latest) version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineSummary {
    pub id: u32,
    pub kind: RoutineKind,
    pub variant_of: Option<u32>,
    pub archived: bool,
    pub created_at: String,
    pub version_count: u32,
    pub current: RoutineVersion,
}

/// What the UI sends to save a new version of a routine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineVersionInput {
    pub routine_id: u32,
    pub name: String,
    pub target_duration_s: u32,
    pub items: Vec<RoutineItem>,
    pub note: Option<String>,
}

pub const SETS_MIN: u32 = 1;
pub const SETS_MAX: u32 = 10;
pub const REPS_MIN: u32 = 1;
pub const REPS_MAX: u32 = 50;
pub const RIR_MAX: u32 = 10;
pub const REST_MAX_S: u32 = 600;
pub const ITEM_DURATION_MAX_S: u32 = 600;
pub const TARGET_DURATION_MIN_S: u32 = 10 * 60;
pub const TARGET_DURATION_MAX_S: u32 = 180 * 60;
pub const MAX_ITEMS: usize = 20;
pub const NAME_MAX_CHARS: usize = 60;
pub const LOAD_INTENT_MAX_CHARS: usize = 120;
pub const NOTE_MAX_CHARS: usize = 500;

/// Rough session length used only to warn (heuristic, no verified reference):
/// 5 min warm-up plus, per set, 40 s of work (or the timed duration) and the rest.
pub const WARMUP_S: u32 = 300;
pub const WORK_PER_SET_S: u32 = 40;

pub fn estimated_duration_s(items: &[RoutineItem]) -> u32 {
    WARMUP_S
        + items
            .iter()
            .map(|i| {
                let work = i.duration_s.map_or(WORK_PER_SET_S, |d| d.max);
                i.sets * (work + i.rest_s)
            })
            .sum::<u32>()
}

pub fn validate_name(name: &str) -> Result<String, ValidationError> {
    let name = name.trim();
    let len = name.chars().count();
    if len == 0 || len > NAME_MAX_CHARS {
        return Err(ValidationError::new(
            "name",
            format!("El nombre debe tener entre 1 y {NAME_MAX_CHARS} caracteres."),
        ));
    }
    Ok(name.to_string())
}

pub fn validate_note(note: Option<String>) -> Result<Option<String>, ValidationError> {
    let note = note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    if note
        .as_ref()
        .is_some_and(|n| n.chars().count() > NOTE_MAX_CHARS)
    {
        return Err(ValidationError::new(
            "note",
            format!("La nota admite como máximo {NOTE_MAX_CHARS} caracteres."),
        ));
    }
    Ok(note)
}

fn range_ok(r: ValueRange, min: u32, max: u32) -> bool {
    r.min >= min && r.max <= max && r.min <= r.max
}

/// Validates the exercises of a routine, or of one day of it. `previous` are the ids
/// it had: those may stay even if they were archived or retired since.
pub fn validate_items(
    raw: Vec<RoutineItem>,
    previous: &[String],
    lookup: &dyn ExerciseLookup,
) -> Result<Vec<RoutineItem>, ValidationError> {
    if raw.is_empty() || raw.len() > MAX_ITEMS {
        return Err(ValidationError::new(
            "items",
            format!("Una rutina necesita entre 1 y {MAX_ITEMS} ejercicios."),
        ));
    }
    let mut seen = HashSet::new();
    let mut items = Vec::with_capacity(raw.len());
    for (i, mut item) in raw.into_iter().enumerate() {
        let field = |f: &str| format!("items.{i}.{f}");
        match lookup.exercise(&item.exercise_id) {
            Some(e) if !e.is_hidden() || previous.contains(&item.exercise_id) => {}
            _ => {
                return Err(ValidationError::new(
                    field("exercise_id"),
                    "Ese ejercicio no existe en la biblioteca.",
                ))
            }
        }
        if !seen.insert(item.exercise_id.clone()) {
            return Err(ValidationError::new(
                field("exercise_id"),
                "El ejercicio ya está en la rutina.",
            ));
        }
        if !(SETS_MIN..=SETS_MAX).contains(&item.sets) {
            return Err(ValidationError::new(
                field("sets"),
                format!("Las series deben estar entre {SETS_MIN} y {SETS_MAX}."),
            ));
        }
        match (item.reps, item.duration_s) {
            (Some(r), None) if range_ok(r, REPS_MIN, REPS_MAX) => {}
            (None, Some(d)) if range_ok(d, 1, ITEM_DURATION_MAX_S) => {}
            (Some(_), None) => {
                return Err(ValidationError::new(
                    field("reps"),
                    format!("Las repeticiones deben estar entre {REPS_MIN} y {REPS_MAX}, con mínimo ≤ máximo."),
                ))
            }
            (None, Some(_)) => {
                return Err(ValidationError::new(
                    field("duration_s"),
                    "La duración por serie debe estar entre 1 y 600 s, con mínimo ≤ máximo.",
                ))
            }
            _ => {
                return Err(ValidationError::new(
                    field("reps"),
                    "Indica repeticiones o duración, pero no ambas.",
                ))
            }
        }
        if item.rir_target.is_some_and(|r| r > RIR_MAX) {
            return Err(ValidationError::new(
                field("rir_target"),
                "El RIR debe estar entre 0 y 10.",
            ));
        }
        if item.rest_s > REST_MAX_S {
            return Err(ValidationError::new(
                field("rest_s"),
                "El descanso debe estar entre 0 y 600 s.",
            ));
        }
        item.load_intent = item
            .load_intent
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if item
            .load_intent
            .as_ref()
            .is_some_and(|s| s.chars().count() > LOAD_INTENT_MAX_CHARS)
        {
            return Err(ValidationError::new(
                field("load_intent"),
                format!("La indicación de carga admite {LOAD_INTENT_MAX_CHARS} caracteres."),
            ));
        }
        items.push(item);
    }
    Ok(items)
}

/// Validates a version's contents. `previous` are the exercise ids of the version
/// being replaced: those may stay even if they were archived or retired since.
pub fn validate_version(
    input: RoutineVersionInput,
    previous: &[String],
    lookup: &dyn ExerciseLookup,
) -> Result<RoutineVersionInput, ValidationError> {
    let name = validate_name(&input.name)?;
    let note = validate_note(input.note)?;
    if !(TARGET_DURATION_MIN_S..=TARGET_DURATION_MAX_S).contains(&input.target_duration_s) {
        return Err(ValidationError::new(
            "target_duration_s",
            "La duración objetivo debe estar entre 10 y 180 minutos.",
        ));
    }
    let items = validate_items(input.items, previous, lookup)?;
    Ok(RoutineVersionInput {
        routine_id: input.routine_id,
        name,
        target_duration_s: input.target_duration_s,
        items,
        note,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::{ExerciseCatalog, Library};

    fn lib() -> Library<'static> {
        Library {
            catalog: ExerciseCatalog::bundled(),
            custom: &[],
        }
    }

    fn item(id: &str) -> RoutineItem {
        RoutineItem {
            exercise_id: id.into(),
            slot: None,
            proposed: false,
            sets: 3,
            reps: Some(ValueRange { min: 8, max: 12 }),
            duration_s: None,
            rir_target: Some(2),
            rest_s: 120,
            load_intent: None,
        }
    }

    fn input(items: Vec<RoutineItem>) -> RoutineVersionInput {
        RoutineVersionInput {
            routine_id: 1,
            name: " Workout A ".into(),
            target_duration_s: 3600,
            items,
            note: None,
        }
    }

    #[test]
    fn valid_edit_is_kept_in_order() {
        let mut bench = item("barbell-bench-press");
        bench.sets = 4;
        let v =
            validate_version(input(vec![bench, item("barbell-back-squat")]), &[], &lib()).unwrap();
        assert_eq!(v.name, "Workout A");
        assert_eq!(v.items[0].exercise_id, "barbell-bench-press");
        assert_eq!(v.items[0].sets, 4);
    }

    #[test]
    fn out_of_range_values_are_rejected() {
        let mut zero = item("barbell-bench-press");
        zero.sets = 0;
        assert_eq!(
            validate_version(input(vec![zero]), &[], &lib())
                .unwrap_err()
                .field,
            "items.0.sets"
        );
        let mut rir = item("barbell-bench-press");
        rir.rir_target = Some(11);
        assert!(validate_version(input(vec![rir]), &[], &lib()).is_err());
        let mut reps = item("barbell-bench-press");
        reps.reps = Some(ValueRange { min: 12, max: 8 });
        assert!(validate_version(input(vec![reps]), &[], &lib()).is_err());
        let mut both = item("front-plank");
        both.duration_s = Some(ValueRange { min: 20, max: 40 });
        assert!(validate_version(input(vec![both]), &[], &lib()).is_err());
        let mut rest = item("barbell-bench-press");
        rest.rest_s = 601;
        assert!(validate_version(input(vec![rest]), &[], &lib()).is_err());
        let mut short = input(vec![item("barbell-bench-press")]);
        short.target_duration_s = 300;
        assert_eq!(
            validate_version(short, &[], &lib()).unwrap_err().field,
            "target_duration_s"
        );
        assert!(validate_version(input(vec![]), &[], &lib()).is_err());
    }

    #[test]
    fn unknown_and_duplicate_exercises_are_rejected() {
        assert!(validate_version(input(vec![item("nope")]), &[], &lib()).is_err());
        let dup = vec![item("barbell-bench-press"), item("barbell-bench-press")];
        assert!(validate_version(input(dup), &[], &lib()).is_err());
    }

    #[test]
    fn duration_estimate() {
        let items = vec![item("barbell-bench-press")];
        assert_eq!(estimated_duration_s(&items), 300 + 3 * (40 + 120));
    }
}
