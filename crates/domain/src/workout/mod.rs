//! Live workout logging: sessions, exercises and sets, their validation and the
//! editing rules. Estimation (`e1rm`), history series (`progress`) and next-session
//! recommendations (`progression`) are pure functions over these types.
//!
//! A session is `in-progress` until it is finished or cancelled; then it is a
//! historical record that only changes through an explicit edit or delete of the
//! record (`validate_record_edit`; storage enforces it with triggers). Each session keeps a copy of the prescription it was started with, so
//! later routine edits never change the past.

pub mod e1rm;
pub mod marks;
pub mod progress;
pub mod progression;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::exercise::{EquipmentKind, Exercise, LoadType, TrackingField, ValueRange};
use crate::plan::RoutineItem;
use crate::units::{to_kg, WeightUnit};
use crate::ValidationError;

vocabulary!(
    WorkoutStatus { InProgress => "in-progress", Completed => "completed", Cancelled => "cancelled" }
);

vocabulary!(
    /// How an exercise got into the session.
    WorkoutItemOrigin { Planned => "planned", Substituted => "substituted", Improvised => "improvised" }
);

vocabulary!(WorkoutItemStatus { Pending => "pending", Done => "done", Skipped => "skipped" });

pub const LOAD_MAX_KG: f64 = 1000.0;
pub const SET_REPS_MAX: u32 = 100;
pub const SET_RIR_MAX: u32 = 10;
pub const RPE_MIN: f64 = 1.0;
pub const RPE_MAX: f64 = 10.0;
pub const SET_DURATION_MAX_S: u32 = 3600;
pub const SET_REST_MAX_S: u32 = 3600;
pub const PAIN_MAX: u32 = 10;
pub const NOTE_MAX_CHARS: usize = 500;

/// Pain of the exercises that ended without a completed set, as (exercise, 1–10), in words
/// for the note of the session.
pub fn pain_note(exercises: &[(String, u8)]) -> String {
    let parts: Vec<String> = exercises
        .iter()
        .map(|(name, pain)| format!("Dolor {pain}/10 en {name}."))
        .collect();
    parts.join(" ")
}
pub const MAX_SETS_PER_EXERCISE: usize = 20;
pub const MAX_EXERCISES: usize = 30;
pub const REST_ADJUST_STEP_S: i32 = 15;
pub const REST_ADJUST_MAX_S: i32 = 600;
pub const INCREMENT_MIN_KG: f64 = 0.25;
pub const INCREMENT_MAX_KG: f64 = 20.0;
/// Used when an exercise's equipment has no default (heuristic).
pub const FALLBACK_INCREMENT_KG: f64 = 2.5;
pub const FREE_WORKOUT_TITLE: &str = "Entrenamiento libre";

/// Prescription copied into the session when it starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlannedPrescription {
    pub sets: u32,
    pub reps: Option<ValueRange>,
    pub duration_s: Option<ValueRange>,
    pub rir_target: Option<u32>,
    pub rest_s: u32,
    pub load_intent: Option<String>,
}

impl From<&RoutineItem> for PlannedPrescription {
    fn from(i: &RoutineItem) -> Self {
        Self {
            sets: i.sets,
            reps: i.reps,
            duration_s: i.duration_s,
            rir_target: i.rir_target,
            rest_s: i.rest_s,
            load_intent: i.load_intent.clone(),
        }
    }
}

/// Values of one set. Every field is optional: drafts may be half filled.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetValues {
    pub load_kg: Option<f64>,
    pub reps: Option<u32>,
    pub duration_s: Option<u32>,
    pub rir: Option<u32>,
    pub rpe: Option<f64>,
    pub rest_s: Option<u32>,
    pub pain: Option<u32>,
    pub note: Option<String>,
    pub is_warmup: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorkoutSet {
    pub id: u32,
    pub set_index: u32,
    pub values: SetValues,
    /// The user typed the rest; the app does not overwrite it with the measured one.
    pub rest_manual: bool,
    /// UTC instant; `None` while the set is a draft.
    pub completed_at: Option<String>,
}

impl WorkoutSet {
    pub fn is_completed(&self) -> bool {
        self.completed_at.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorkoutExercise {
    pub id: u32,
    pub position: u32,
    pub exercise_id: String,
    /// Name when the session was logged, so history reads even if it is archived.
    pub exercise_name: String,
    pub origin: WorkoutItemOrigin,
    pub replaced_exercise_id: Option<String>,
    pub status: WorkoutItemStatus,
    pub planned: PlannedPrescription,
    pub sets: Vec<WorkoutSet>,
    pub decision: Option<ProgressionDecision>,
}

impl WorkoutExercise {
    /// Completed sets, with the pain noted on a set left undone carried to the last one:
    /// closing the session drops the undone set, never the pain (spec "Me duele").
    pub fn completed_values(&self) -> Vec<SetValues> {
        let mut done: Vec<SetValues> = self
            .sets
            .iter()
            .filter(|s| s.is_completed())
            .map(|s| s.values.clone())
            .collect();
        let undone = self
            .sets
            .iter()
            .filter(|s| !s.is_completed())
            .filter_map(|s| s.values.pain)
            .max();
        if let Some(last) = done.last_mut() {
            last.pain = last.pain.max(undone);
        }
        done
    }
}

vocabulary!(DecisionKind { Accepted => "accepted", Rejected => "rejected" });

/// What the user did with a recommendation (kept with the session).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProgressionDecision {
    pub decision: DecisionKind,
    pub load_kg: Option<f64>,
    pub reps_target: Vec<u32>,
    pub decided_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorkoutSession {
    pub id: u32,
    pub calendar_entry_id: Option<u32>,
    pub routine_id: Option<u32>,
    pub routine_version_id: Option<u32>,
    /// Version number of the routine used (`None` for a free workout).
    pub routine_version: Option<u32>,
    pub title: String,
    pub planned_duration_s: Option<u32>,
    pub status: WorkoutStatus,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_s: Option<u32>,
    pub note: Option<String>,
    /// Set whose rest timer is running (`None` when skipped or none yet).
    pub rest_timer_set_id: Option<u32>,
    /// Seconds added to or removed from the planned rest of the running timer.
    pub rest_adjust_s: i32,
    /// UTC instant of the last edit of the closed record (`None` if never edited).
    pub edited_at: Option<String>,
    pub exercises: Vec<WorkoutExercise>,
}

impl WorkoutSession {
    pub fn is_open(&self) -> bool {
        self.status == WorkoutStatus::InProgress
    }

    pub fn exercise(&self, id: u32) -> Option<&WorkoutExercise> {
        self.exercises.iter().find(|e| e.id == id)
    }

    /// (completed, planned) sets, for the progress indicator. Planned counts the
    /// sets of exercises not skipped; skipped exercises count their completed sets.
    pub fn progress(&self) -> (u32, u32) {
        let mut done = 0;
        let mut total = 0;
        for e in &self.exercises {
            let completed = e.sets.iter().filter(|s| s.is_completed()).count() as u32;
            done += completed;
            total += if e.status == WorkoutItemStatus::Skipped {
                completed
            } else {
                (e.sets.len() as u32).max(completed)
            };
        }
        (done, total)
    }
}

/// Set values as typed in the UI, with loads in the user's unit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetInput {
    pub load: Option<f64>,
    pub unit: WeightUnit,
    pub reps: Option<u32>,
    pub duration_s: Option<u32>,
    pub rir: Option<u32>,
    pub rpe: Option<f64>,
    pub rest_s: Option<u32>,
    pub pain: Option<u32>,
    pub note: Option<String>,
    pub is_warmup: bool,
}

fn err(field: impl Into<String>, msg: impl Into<String>) -> ValidationError {
    ValidationError::new(field, msg)
}

fn check_max(v: Option<u32>, max: u32, field: &str, msg: &str) -> Result<(), ValidationError> {
    match v {
        Some(x) if x > max => Err(err(field, msg)),
        _ => Ok(()),
    }
}

pub fn validate_note(note: Option<String>) -> Result<Option<String>, ValidationError> {
    let note = note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    if note
        .as_ref()
        .is_some_and(|n| n.chars().count() > NOTE_MAX_CHARS)
    {
        return Err(err(
            "note",
            format!("La nota admite como máximo {NOTE_MAX_CHARS} caracteres."),
        ));
    }
    Ok(note)
}

impl SetInput {
    /// Validates ranges (spec "Registro de series") and converts the load to kg.
    /// RIR and RPE are kept apart: one is never derived from the other.
    pub fn validate(self) -> Result<SetValues, ValidationError> {
        let load_kg = match self.load {
            None => None,
            Some(v) if !v.is_finite() || v < 0.0 => {
                return Err(err("load", "La carga no puede ser negativa."))
            }
            Some(v) => {
                let kg = to_kg(v, self.unit);
                if kg > LOAD_MAX_KG {
                    return Err(err("load", "La carga máxima es 1000 kg."));
                }
                Some(kg)
            }
        };
        check_max(
            self.reps,
            SET_REPS_MAX,
            "reps",
            "Las repeticiones deben estar entre 0 y 100.",
        )?;
        check_max(
            self.rir,
            SET_RIR_MAX,
            "rir",
            "El RIR debe estar entre 0 y 10.",
        )?;
        if let Some(rpe) = self.rpe {
            if !rpe.is_finite() || !(RPE_MIN..=RPE_MAX).contains(&rpe) || (rpe * 2.0).fract() != 0.0
            {
                return Err(err(
                    "rpe",
                    "El RPE debe estar entre 1 y 10, en pasos de 0,5.",
                ));
            }
        }
        if matches!(self.duration_s, Some(0)) {
            return Err(err("duration_s", "La duración debe estar entre 1 s y 1 h."));
        }
        check_max(
            self.duration_s,
            SET_DURATION_MAX_S,
            "duration_s",
            "La duración debe estar entre 1 s y 1 h.",
        )?;
        check_max(
            self.rest_s,
            SET_REST_MAX_S,
            "rest_s",
            "El descanso debe estar entre 0 s y 1 h.",
        )?;
        check_max(self.pain, PAIN_MAX, "pain", "El dolor va de 0 a 10.")?;
        Ok(SetValues {
            load_kg,
            reps: self.reps,
            duration_s: self.duration_s,
            rir: self.rir,
            rpe: self.rpe,
            rest_s: self.rest_s,
            pain: self.pain,
            note: validate_note(self.note)?,
            is_warmup: self.is_warmup,
        })
    }
}

/// Every write needs the session to be open.
pub fn ensure_open(session: &WorkoutSession) -> Result<(), ValidationError> {
    if !session.is_open() {
        return Err(err(
            "session",
            "Este entrenamiento ya está cerrado y no se puede modificar.",
        ));
    }
    Ok(())
}

/// Only draft sets can be deleted (spec "Editar la sesión en curso").
pub fn check_deletable(set: &WorkoutSet) -> Result<(), ValidationError> {
    if set.is_completed() {
        return Err(err(
            "set",
            "Una serie completada no se elimina; puedes corregir sus valores.",
        ));
    }
    Ok(())
}

/// An exercise with completed sets is skipped and a new one added instead.
pub fn check_substitutable(e: &WorkoutExercise) -> Result<(), ValidationError> {
    if e.sets.iter().any(WorkoutSet::is_completed) {
        return Err(err(
            "exercise",
            "Este ejercicio ya tiene series completadas: sáltalo y añade el nuevo.",
        ));
    }
    Ok(())
}

pub fn check_set_capacity(e: &WorkoutExercise) -> Result<(), ValidationError> {
    if e.sets.len() >= MAX_SETS_PER_EXERCISE {
        return Err(err(
            "set",
            format!("Un ejercicio admite como máximo {MAX_SETS_PER_EXERCISE} series."),
        ));
    }
    Ok(())
}

pub fn check_exercise_capacity(s: &WorkoutSession) -> Result<(), ValidationError> {
    if s.exercises.len() >= MAX_EXERCISES {
        return Err(err(
            "exercise",
            format!("Un entrenamiento admite como máximo {MAX_EXERCISES} ejercicios."),
        ));
    }
    Ok(())
}

/// Longest duration accepted when editing a record (24 h).
pub const RECORD_DURATION_MAX_S: u32 = 86_400;

/// One set of an edited record: `id` of an existing set, or `None` for a new one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RecordSetEdit {
    pub id: Option<u32>,
    pub input: SetInput,
}

/// An exercise kept in the edited record with its full list of sets, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RecordExerciseEdit {
    pub workout_exercise_id: u32,
    pub sets: Vec<RecordSetEdit>,
}

/// Whole edit of a closed record (spec "Editar un entrenamiento registrado").
/// Exercises left out are removed with their sets; sets left out are deleted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorkoutRecordEdit {
    /// UTC instant `YYYY-MM-DDTHH:MM:SSZ`.
    pub started_at: String,
    pub duration_s: u32,
    pub note: Option<String>,
    pub exercises: Vec<RecordExerciseEdit>,
}

/// Sets of one exercise after validation: (existing set id, values in kg).
pub type ValidRecordSets = Vec<(Option<u32>, SetValues)>;

/// Validated edit, loads in kg.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidRecordEdit {
    pub started_at: String,
    pub duration_s: u32,
    pub note: Option<String>,
    /// (workout_exercise_id, sets as (existing id, values)) in session order.
    pub exercises: Vec<(u32, ValidRecordSets)>,
}

/// Exactly `YYYY-MM-DDTHH:MM:SSZ` with a real date and time.
fn is_utc_second(s: &str) -> bool {
    let b = s.as_bytes();
    let num = |r: std::ops::Range<usize>| s.get(r).and_then(|x| x.parse::<u32>().ok());
    s.len() == 20
        && s.is_ascii()
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[19] == b'Z'
        && crate::civil_date::CivilDate::parse(&s[..10]).is_some()
        && s[11..19]
            .bytes()
            .filter(|c| *c != b':')
            .all(|c| c.is_ascii_digit())
        && num(11..13).is_some_and(|h| h < 24)
        && num(14..16).is_some_and(|m| m < 60)
        && num(17..19).is_some_and(|x| x < 60)
}

/// Validates an edit of a closed record with the live-logging rules: every set
/// needs reps or a duration, at most 20 sets per exercise, ids must belong to the
/// record and appear once. `now` is the current UTC instant (no future start).
pub fn validate_record_edit(
    s: &WorkoutSession,
    edit: WorkoutRecordEdit,
    now: &str,
) -> Result<ValidRecordEdit, ValidationError> {
    if s.is_open() {
        return Err(err(
            "session",
            "Este entrenamiento sigue en curso: edítalo desde la pantalla de entrenamiento.",
        ));
    }
    let start = edit.started_at.as_str();
    if !is_utc_second(start) {
        return Err(err("started_at", "Fecha de inicio no válida."));
    }
    if now.len() < 19 || start[..19] > now[..19] {
        return Err(err(
            "started_at",
            "La fecha de inicio no puede estar en el futuro.",
        ));
    }
    if edit.duration_s > RECORD_DURATION_MAX_S {
        return Err(err("duration_s", "La duración debe estar entre 0 y 24 h."));
    }
    let note = validate_note(edit.note)?;
    let mut seen_ex: Vec<u32> = Vec::new();
    let mut seen_sets: Vec<u32> = Vec::new();
    let mut exercises = Vec::with_capacity(edit.exercises.len());
    for (ei, e) in edit.exercises.into_iter().enumerate() {
        let Some(current) = s.exercise(e.workout_exercise_id) else {
            return Err(err(
                "exercises",
                "El ejercicio no pertenece a este entrenamiento.",
            ));
        };
        if seen_ex.contains(&e.workout_exercise_id) {
            return Err(err("exercises", "Ejercicio repetido."));
        }
        seen_ex.push(e.workout_exercise_id);
        if e.sets.len() > MAX_SETS_PER_EXERCISE {
            return Err(err(
                format!("exercises.{ei}"),
                format!("Un ejercicio admite como máximo {MAX_SETS_PER_EXERCISE} series."),
            ));
        }
        let mut sets = Vec::with_capacity(e.sets.len());
        for (si, set) in e.sets.into_iter().enumerate() {
            if let Some(id) = set.id {
                if !current.sets.iter().any(|x| x.id == id) || seen_sets.contains(&id) {
                    return Err(err(
                        format!("exercises.{ei}.sets.{si}"),
                        "La serie no pertenece a este ejercicio.",
                    ));
                }
                seen_sets.push(id);
            }
            let values = set
                .input
                .validate()
                .map_err(|e| err(format!("exercises.{ei}.sets.{si}.{}", e.field), e.message))?;
            if values.reps.is_none() && values.duration_s.is_none() {
                return Err(err(
                    format!("exercises.{ei}.sets.{si}.reps"),
                    "Indica las repeticiones o la duración de la serie.",
                ));
            }
            sets.push((set.id, values));
        }
        exercises.push((e.workout_exercise_id, sets));
    }
    Ok(ValidRecordEdit {
        started_at: edit.started_at,
        duration_s: edit.duration_s,
        note,
        exercises,
    })
}

/// `order` must be a permutation of the session's exercise ids.
pub fn validate_order(s: &WorkoutSession, order: &[u32]) -> Result<(), ValidationError> {
    let mut a: Vec<u32> = s.exercises.iter().map(|e| e.id).collect();
    let mut b = order.to_vec();
    a.sort_unstable();
    b.sort_unstable();
    if a != b {
        return Err(err(
            "order",
            "El nuevo orden debe incluir cada ejercicio una vez.",
        ));
    }
    Ok(())
}

pub fn validate_increment(kg: f64) -> Result<f64, ValidationError> {
    if !kg.is_finite() || !(INCREMENT_MIN_KG..=INCREMENT_MAX_KG).contains(&kg) {
        return Err(err(
            "increment",
            "El incremento debe estar entre 0,25 y 20 kg.",
        ));
    }
    Ok(crate::units::round_grams(kg))
}

/// Default minimum increments per equipment (professional heuristics, editable).
pub const DEFAULT_INCREMENTS: &[(EquipmentKind, f64)] = &[
    (EquipmentKind::Barbell, 2.5),
    (EquipmentKind::Smith, 2.5),
    (EquipmentKind::Dumbbell, 2.0),
    (EquipmentKind::Machine, 5.0),
    (EquipmentKind::Cable, 5.0),
    (EquipmentKind::Kettlebell, 4.0),
];

/// Increment used for an exercise: user override, else the first loaded equipment
/// of its first equipment option with an increment, else 2.5 kg.
pub fn effective_increment(
    exercise: Option<&Exercise>,
    exercise_override: Option<f64>,
    equipment: &[(EquipmentKind, f64)],
) -> f64 {
    if let Some(v) = exercise_override {
        return v;
    }
    exercise
        .and_then(|e| {
            e.equipment.iter().flatten().find_map(|k| {
                equipment
                    .iter()
                    .find(|(kind, _)| kind == k)
                    .map(|(_, v)| *v)
            })
        })
        .unwrap_or(FALLBACK_INCREMENT_KG)
}

/// Whether the load written down is the whole load, in kilos: e1RM and load marks only make
/// sense then. The tension of a band is not a load in kilos, and a thrown ball is not
/// recorded by its weight.
pub fn is_external(e: Option<&Exercise>) -> bool {
    use EquipmentKind::{Band, Bench, Bodyweight, Rack};
    let only_band = |e: &Exercise| {
        e.equipment.iter().all(|option| {
            option.contains(&Band)
                && option
                    .iter()
                    .all(|k| matches!(k, Band | Bench | Rack | Bodyweight))
        })
    };
    e.is_some_and(|e| {
        e.load_type == LoadType::External
            && e.tracking.contains(&TrackingField::LoadKg)
            && !only_band(e)
    })
}

/// Values to pre-fill the draft sets of a new session: the accepted target if any,
/// else the last working result of the same exercise, else empty.
pub fn prefill(
    planned: &PlannedPrescription,
    target: Option<&ProgressionTarget>,
    last_sets: &[SetValues],
) -> Vec<SetValues> {
    let working: Vec<&SetValues> = last_sets.iter().filter(|s| !s.is_warmup).collect();
    (0..planned.sets as usize)
        .map(|i| match target {
            Some(t) => SetValues {
                load_kg: t.load_kg,
                reps: t.reps_target.get(i).or(t.reps_target.last()).copied(),
                ..SetValues::default()
            },
            None => match working.get(i).or(working.last()) {
                Some(s) => SetValues {
                    load_kg: s.load_kg,
                    reps: s.reps,
                    duration_s: s.duration_s,
                    ..SetValues::default()
                },
                None => SetValues::default(),
            },
        })
        .collect()
}

/// Drafts to rewrite when a working set is completed or corrected: its load and reps (or
/// seconds) become the proposal for the rest of the exercise. Sets the user already changed
/// are kept: a draft counts as untouched while it holds what was `proposed` at the start or
/// the values of a completed set. Nothing is carried over a later completed set.
pub fn carry_over(
    e: &WorkoutExercise,
    set_id: u32,
    values: &SetValues,
    proposed: &[SetValues],
) -> Vec<(u32, SetValues)> {
    let same = |a: &SetValues, b: &SetValues| {
        a.load_kg == b.load_kg && a.reps == b.reps && a.duration_s == b.duration_s
    };
    let Some(at) = e.sets.iter().position(|s| s.id == set_id) else {
        return Vec::new();
    };
    let later = &e.sets[at + 1..];
    if values.is_warmup || later.iter().any(WorkoutSet::is_completed) {
        return Vec::new();
    }
    later
        .iter()
        .filter(|s| !s.values.is_warmup)
        .filter(|s| {
            same(&s.values, &SetValues::default())
                || proposed.iter().any(|p| same(p, &s.values))
                || e.sets
                    .iter()
                    .any(|d| d.is_completed() && same(&d.values, &s.values))
        })
        .map(|s| {
            let next = SetValues {
                load_kg: values.load_kg,
                reps: values.reps,
                duration_s: values.duration_s,
                ..s.values.clone()
            };
            (s.id, next)
        })
        .collect()
}

/// One line of the history list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorkoutSummary {
    pub id: u32,
    pub title: String,
    pub routine_version: Option<u32>,
    pub status: WorkoutStatus,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_s: Option<u32>,
    pub completed_sets: u32,
    /// Names of the exercises with completed sets, in session order.
    pub exercises: Vec<String>,
    pub edited_at: Option<String>,
}

pub const HISTORY_PAGE_MAX: u32 = 100;

/// History query: closed sessions, newest first. `from`/`to` are UTC instants
/// (the UI turns local days into them); `to` is exclusive.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HistoryFilter {
    pub from: Option<String>,
    pub to: Option<String>,
    pub exercise_id: Option<String>,
    pub limit: u32,
    pub offset: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HistoryPage {
    pub items: Vec<WorkoutSummary>,
    pub total: u32,
}

/// Accepted recommendation for the next session of one exercise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProgressionTarget {
    pub exercise_id: String,
    pub load_kg: Option<f64>,
    pub reps_target: Vec<u32>,
    pub updated_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> SetInput {
        SetInput {
            load: Some(60.0),
            unit: WeightUnit::Kg,
            reps: Some(10),
            rir: Some(2),
            ..SetInput::default()
        }
    }

    #[test]
    fn valid_set_is_converted_to_kg() {
        let v = SetInput {
            load: Some(135.0),
            unit: WeightUnit::Lb,
            ..input()
        }
        .validate()
        .unwrap();
        assert_eq!(v.load_kg, Some(61.235));
        assert_eq!(v.reps, Some(10));
    }

    #[test]
    fn out_of_range_values_are_rejected() {
        let cases: Vec<(SetInput, &str)> = vec![
            (
                SetInput {
                    rir: Some(12),
                    ..input()
                },
                "rir",
            ),
            (
                SetInput {
                    reps: Some(101),
                    ..input()
                },
                "reps",
            ),
            (
                SetInput {
                    load: Some(-1.0),
                    ..input()
                },
                "load",
            ),
            (
                SetInput {
                    load: Some(1000.5),
                    ..input()
                },
                "load",
            ),
            (
                SetInput {
                    rpe: Some(8.3),
                    ..input()
                },
                "rpe",
            ),
            (
                SetInput {
                    rpe: Some(0.5),
                    ..input()
                },
                "rpe",
            ),
            (
                SetInput {
                    duration_s: Some(0),
                    ..input()
                },
                "duration_s",
            ),
            (
                SetInput {
                    rest_s: Some(3601),
                    ..input()
                },
                "rest_s",
            ),
            (
                SetInput {
                    pain: Some(11),
                    ..input()
                },
                "pain",
            ),
            (
                SetInput {
                    note: Some("x".repeat(501)),
                    ..input()
                },
                "note",
            ),
        ];
        for (i, field) in cases {
            assert_eq!(i.validate().unwrap_err().field, field);
        }
    }

    #[test]
    fn rir_and_rpe_are_kept_apart() {
        let v = SetInput {
            rir: None,
            rpe: Some(8.5),
            ..input()
        }
        .validate()
        .unwrap();
        assert_eq!(v.rir, None);
        assert_eq!(v.rpe, Some(8.5));
    }

    fn set(id: u32, done: bool) -> WorkoutSet {
        WorkoutSet {
            id,
            set_index: id,
            values: SetValues::default(),
            rest_manual: false,
            completed_at: done.then(|| "2026-12-10T10:00:00Z".into()),
        }
    }

    fn exercise(sets: Vec<WorkoutSet>) -> WorkoutExercise {
        WorkoutExercise {
            id: 1,
            position: 0,
            exercise_id: "barbell-back-squat".into(),
            exercise_name: "Sentadilla".into(),
            origin: WorkoutItemOrigin::Planned,
            replaced_exercise_id: None,
            status: WorkoutItemStatus::Pending,
            planned: PlannedPrescription {
                sets: 3,
                reps: Some(ValueRange { min: 8, max: 12 }),
                duration_s: None,
                rir_target: Some(2),
                rest_s: 150,
                load_intent: None,
            },
            sets,
            decision: None,
        }
    }

    #[test]
    fn carry_over_skips_warmups_and_later_completed_sets() {
        let v = |load: f64| SetValues {
            load_kg: Some(load),
            reps: Some(8),
            ..SetValues::default()
        };
        let ids = |x: Vec<(u32, SetValues)>| x.into_iter().map(|(id, _)| id).collect::<Vec<_>>();
        let mut e = exercise(vec![set(1, false), set(2, false), set(3, false)]);
        assert_eq!(ids(carry_over(&e, 1, &v(60.0), &[])), vec![2, 3]);
        // Typed by the user: kept.
        e.sets[1].values = v(80.0);
        assert_eq!(ids(carry_over(&e, 1, &v(60.0), &[v(70.0)])), vec![3]);
        // A warm-up says nothing about the working sets, nor the other way round.
        let warmup = SetValues {
            is_warmup: true,
            ..v(20.0)
        };
        assert!(carry_over(&e, 1, &warmup, &[]).is_empty());
        e.sets[2].values.is_warmup = true;
        assert!(carry_over(&e, 1, &v(60.0), &[]).is_empty());
        // Correcting an old set never rewrites what comes after a completed one.
        let e = exercise(vec![set(1, true), set(2, true), set(3, false)]);
        assert!(carry_over(&e, 1, &v(60.0), &[]).is_empty());
    }

    #[test]
    fn only_drafts_are_deletable() {
        assert!(check_deletable(&set(1, false)).is_ok());
        assert!(check_deletable(&set(1, true)).is_err());
    }

    #[test]
    fn substitution_needs_no_completed_sets() {
        assert!(check_substitutable(&exercise(vec![set(1, false)])).is_ok());
        assert!(check_substitutable(&exercise(vec![set(1, true), set(2, false)])).is_err());
    }

    #[test]
    fn progress_counts_completed_over_planned() {
        let mut skipped = exercise(vec![set(4, true), set(5, false)]);
        skipped.id = 2;
        skipped.status = WorkoutItemStatus::Skipped;
        let s = WorkoutSession {
            id: 1,
            calendar_entry_id: None,
            routine_id: None,
            routine_version_id: None,
            routine_version: None,
            title: "A".into(),
            planned_duration_s: None,
            status: WorkoutStatus::InProgress,
            started_at: "t".into(),
            ended_at: None,
            duration_s: None,
            note: None,
            rest_timer_set_id: None,
            rest_adjust_s: 0,
            edited_at: None,
            exercises: vec![
                exercise(vec![set(1, true), set(2, true), set(3, false)]),
                skipped,
            ],
        };
        assert_eq!(s.progress(), (3, 4));
        assert!(validate_order(&s, &[2, 1]).is_ok());
        assert!(validate_order(&s, &[1, 1]).is_err());
    }

    #[test]
    fn prefill_prefers_target_then_last_result() {
        let planned = exercise(vec![]).planned;
        let last = vec![
            SetValues {
                load_kg: Some(20.0),
                reps: Some(10),
                is_warmup: true,
                ..SetValues::default()
            },
            SetValues {
                load_kg: Some(60.0),
                reps: Some(10),
                ..SetValues::default()
            },
            SetValues {
                load_kg: Some(60.0),
                reps: Some(9),
                ..SetValues::default()
            },
        ];
        let p = prefill(&planned, None, &last);
        assert_eq!(p.len(), 3);
        assert_eq!((p[0].load_kg, p[0].reps), (Some(60.0), Some(10)));
        assert_eq!((p[2].load_kg, p[2].reps), (Some(60.0), Some(9)));
        let target = ProgressionTarget {
            exercise_id: "x".into(),
            load_kg: Some(62.5),
            reps_target: vec![8, 8, 8],
            updated_at: "t".into(),
        };
        let p = prefill(&planned, Some(&target), &last);
        assert!(p
            .iter()
            .all(|s| s.load_kg == Some(62.5) && s.reps == Some(8)));
        assert!(prefill(&planned, None, &[])
            .iter()
            .all(|s| s.load_kg.is_none()));
    }

    #[test]
    fn increments_resolve_override_then_equipment_then_fallback() {
        let mut ex: Exercise = crate::exercise::ExerciseCatalog::bundled().exercises[0].clone();
        ex.equipment = vec![vec![EquipmentKind::Bench, EquipmentKind::Dumbbell]];
        assert_eq!(
            effective_increment(Some(&ex), None, DEFAULT_INCREMENTS),
            2.0
        );
        assert_eq!(
            effective_increment(Some(&ex), Some(1.0), DEFAULT_INCREMENTS),
            1.0
        );
        ex.equipment = vec![vec![EquipmentKind::Bodyweight]];
        assert_eq!(
            effective_increment(Some(&ex), None, DEFAULT_INCREMENTS),
            2.5
        );
        assert!(validate_increment(0.1).is_err());
        assert_eq!(validate_increment(1.0).unwrap(), 1.0);
    }

    fn closed_session() -> WorkoutSession {
        let mut b = exercise(vec![set(3, true)]);
        b.id = 2;
        WorkoutSession {
            id: 1,
            calendar_entry_id: None,
            routine_id: None,
            routine_version_id: None,
            routine_version: None,
            title: "A".into(),
            planned_duration_s: None,
            status: WorkoutStatus::Completed,
            started_at: "2026-12-09T10:00:00Z".into(),
            ended_at: Some("2026-12-09T11:00:00Z".into()),
            duration_s: Some(3600),
            note: None,
            rest_timer_set_id: None,
            rest_adjust_s: 0,
            edited_at: None,
            exercises: vec![exercise(vec![set(1, true), set(2, true)]), b],
        }
    }

    fn edit(sets: Vec<RecordSetEdit>) -> WorkoutRecordEdit {
        WorkoutRecordEdit {
            started_at: "2026-12-08T17:00:00Z".into(),
            duration_s: 3600,
            note: Some("  ok  ".into()),
            exercises: vec![RecordExerciseEdit {
                workout_exercise_id: 1,
                sets,
            }],
        }
    }

    const NOW: &str = "2026-12-11T12:00:00Z";

    #[test]
    fn record_edit_valid_converts_units_and_drops_left_out_exercises() {
        let mut lb = input();
        lb.unit = WeightUnit::Lb;
        lb.load = Some(100.0);
        let e = validate_record_edit(
            &closed_session(),
            edit(vec![
                RecordSetEdit {
                    id: Some(1),
                    input: input(),
                },
                RecordSetEdit {
                    id: None,
                    input: lb,
                },
            ]),
            NOW,
        )
        .unwrap();
        assert_eq!(e.note.as_deref(), Some("ok"));
        assert_eq!(e.exercises.len(), 1);
        let sets = &e.exercises[0].1;
        assert_eq!(sets[0], (Some(1), input().validate().unwrap()));
        assert_eq!(sets[1].0, None);
        assert_eq!(sets[1].1.load_kg, Some(to_kg(100.0, WeightUnit::Lb)));
    }

    #[test]
    fn record_edit_rejects_invalid_values_with_set_path() {
        let mut bad = input();
        bad.rir = Some(12);
        let e = validate_record_edit(
            &closed_session(),
            edit(vec![RecordSetEdit {
                id: Some(1),
                input: bad,
            }]),
            NOW,
        )
        .unwrap_err();
        assert_eq!(e.field, "exercises.0.sets.0.rir");
        let mut empty = input();
        empty.reps = None;
        let e = validate_record_edit(
            &closed_session(),
            edit(vec![RecordSetEdit {
                id: None,
                input: empty,
            }]),
            NOW,
        )
        .unwrap_err();
        assert_eq!(e.field, "exercises.0.sets.0.reps");
    }

    #[test]
    fn record_edit_rejects_foreign_or_repeated_ids() {
        let s = closed_session();
        // Set 3 belongs to exercise 2.
        let e = validate_record_edit(
            &s,
            edit(vec![RecordSetEdit {
                id: Some(3),
                input: input(),
            }]),
            NOW,
        );
        assert!(e.is_err());
        let e = validate_record_edit(
            &s,
            edit(vec![
                RecordSetEdit {
                    id: Some(1),
                    input: input(),
                },
                RecordSetEdit {
                    id: Some(1),
                    input: input(),
                },
            ]),
            NOW,
        );
        assert!(e.is_err());
        let mut twice = edit(vec![]);
        twice.exercises.push(twice.exercises[0].clone());
        assert!(validate_record_edit(&s, twice, NOW).is_err());
        let mut unknown = edit(vec![]);
        unknown.exercises[0].workout_exercise_id = 9;
        assert!(validate_record_edit(&s, unknown, NOW).is_err());
        let many = (0..21)
            .map(|_| RecordSetEdit {
                id: None,
                input: input(),
            })
            .collect();
        assert!(validate_record_edit(&s, edit(many), NOW).is_err());
    }

    #[test]
    fn record_edit_rejects_open_session_future_start_and_long_duration() {
        let mut open = closed_session();
        open.status = WorkoutStatus::InProgress;
        assert!(validate_record_edit(&open, edit(vec![]), NOW).is_err());
        let mut future = edit(vec![]);
        future.started_at = "2026-12-12T08:00:00Z".into();
        assert_eq!(
            validate_record_edit(&closed_session(), future, NOW)
                .unwrap_err()
                .field,
            "started_at"
        );
        for bad in [
            "2026-12-08T99:00:00Z",
            "2026-12-08T10:00:00.5Z",
            "2026-02-30T10:00:00Z",
            "ayer",
        ] {
            let mut e = edit(vec![]);
            e.started_at = bad.into();
            assert!(
                validate_record_edit(&closed_session(), e, NOW).is_err(),
                "{bad}"
            );
        }
        let mut long = edit(vec![]);
        long.duration_s = RECORD_DURATION_MAX_S + 1;
        assert!(validate_record_edit(&closed_session(), long, NOW).is_err());
    }
}
