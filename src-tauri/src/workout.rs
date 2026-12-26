//! Workout logging commands: live session, sets, rest timer, finishing and
//! cancelling, history (with edit and delete of closed records), progress,
//! recommendations and training settings. Rules live in `body_os_domain::workout`;
//! storage keeps closed sessions read-only outside an explicit edit or delete. Every mutation returns the whole view so the UI never drifts.

use body_os_domain::calendar::{EntryKind, EntryStatus};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::exercise::{EquipmentKind, Exercise, ExerciseLookup, Library};
use body_os_domain::plan::{effective_goal, item_prescription, session_duration_s, SlotRole};
use body_os_domain::profile::GoalId;
use body_os_domain::units::{to_kg, WeightUnit};
use body_os_domain::workout::marks::{with_marks, ExerciseMark};
use body_os_domain::workout::progress::{compare_periods, exercise_progress, ExerciseSessionData};
use body_os_domain::workout::progression::{summarize, ExerciseSummary};
use body_os_domain::workout::{
    carry_over, check_deletable, check_exercise_capacity, check_set_capacity, check_substitutable,
    effective_increment, ensure_open, is_external, prefill, validate_increment, validate_note,
    validate_order, validate_record_edit, DecisionKind, HistoryFilter, HistoryPage,
    PlannedPrescription, ProgressionTarget, SetInput, SetValues, WorkoutExercise,
    WorkoutItemOrigin, WorkoutRecordEdit, WorkoutSession, FREE_WORKOUT_TITLE, HISTORY_PAGE_MAX,
    REST_ADJUST_MAX_S, REST_ADJUST_STEP_S, SET_REPS_MAX,
};
use body_os_domain::workout::{
    progress::{ExerciseProgress, PeriodComparison},
    MAX_EXERCISES, MAX_SETS_PER_EXERCISE,
};
use body_os_domain::ValidationError;
use body_os_storage::{CloseAs, NewWorkout, NewWorkoutExercise};
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::commands::{now_utc, AppState};
use crate::error::AppError;

const MAX_ID_BYTES: usize = 64;

/// Increments per equipment kind and per exercise (overrides).
type Increments = (Vec<(EquipmentKind, f64)>, Vec<(String, f64)>);

#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum StartWorkout {
    /// A pending strength session of the calendar.
    CalendarEntry { entry_id: u32 },
    /// A routine now: takes today's pending session of that routine, or adds one.
    Routine { routine_id: u32 },
    /// No routine; exercises are added on the go.
    Free,
    /// Free session with the support exercises of a goal's phase.
    GoalPhase {
        goal_id: u32,
        phase: body_os_domain::goals::plan::PhaseRef,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum RestTimerAction {
    /// ±15 s per step (positive or negative number of steps).
    Adjust {
        steps: i32,
    },
    Skip,
}

/// Running rest timer, derived from the completion instant (survives restarts).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RestTimer {
    pub set_id: u32,
    pub workout_exercise_id: u32,
    /// UTC instant the set was completed.
    pub started_at: String,
    /// Planned rest plus adjustments, in seconds.
    pub duration_s: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ExerciseDetail {
    pub workout_exercise_id: u32,
    /// The exercise still exists in the catalog or the user's exercises.
    pub available: bool,
    pub external_load: bool,
    pub increment_kg: f64,
    /// Completed working sets of the last closed session with this exercise.
    pub last_sets: Vec<SetValues>,
    pub last_started_at: Option<String>,
    pub target: Option<ProgressionTarget>,
    /// Present once the exercise has completed sets (only the same exercise_id).
    pub summary: Option<ExerciseSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct WorkoutView {
    pub session: WorkoutSession,
    pub unit: WeightUnit,
    pub completed_sets: u32,
    pub planned_sets: u32,
    pub rest_timer: Option<RestTimer>,
    pub details: Vec<ExerciseDetail>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct FinishResult {
    pub finished: bool,
    /// Draft sets left: repeat with `confirmed: true` to discard them.
    pub needs_confirmation: bool,
    pub pending_sets: u32,
    pub session_id: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EquipmentIncrement {
    pub equipment: EquipmentKind,
    pub increment_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExerciseIncrement {
    pub exercise_id: String,
    pub increment_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrainingSettings {
    pub weight_unit: WeightUnit,
    pub equipment_increments: Vec<EquipmentIncrement>,
    pub exercise_increments: Vec<ExerciseIncrement>,
}

/// A period `[from, to)` of UTC instants.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct Period {
    pub from: String,
    pub to: String,
}

fn invalid(field: &str, msg: &str) -> AppError {
    ValidationError::new(field, msg).into()
}

pub(crate) fn check_id(id: &str, field: &str) -> Result<(), AppError> {
    let kebab = id
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if id.is_empty() || id.len() > MAX_ID_BYTES || !kebab {
        return Err(invalid(field, "Identificador no válido."));
    }
    Ok(())
}

/// Accepts RFC 3339-like UTC instants (`YYYY-MM-DDTHH:MM:SSZ`, optional fraction).
fn check_instant(s: &str, field: &str) -> Result<(), AppError> {
    // ASCII first: the byte slices below must fall on char boundaries.
    let ok = s.is_ascii()
        && s.len() >= 20
        && s.len() <= 30
        && s.ends_with('Z')
        && CivilDate::parse(&s[..10]).is_some()
        && s.as_bytes()[10] == b'T'
        && s[11..s.len() - 1]
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b':' || b == b'.');
    if !ok {
        return Err(invalid(field, "Instante no válido."));
    }
    Ok(())
}

fn check_reps_target(reps: &[u32]) -> Result<(), AppError> {
    if reps.is_empty()
        || reps.len() > MAX_SETS_PER_EXERCISE
        || reps.iter().any(|r| *r == 0 || *r > SET_REPS_MAX)
    {
        return Err(invalid(
            "reps_target",
            "Las repeticiones objetivo deben estar entre 1 y 100.",
        ));
    }
    Ok(())
}

impl AppState {
    pub(crate) fn with_library<T>(
        &self,
        f: impl FnOnce(&Library<'_>) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let custom = self.custom_exercises()?;
        let lib = Library {
            catalog: self.catalog_ex(),
            custom: &custom,
        };
        f(&lib)
    }

    fn increments(&self) -> Result<Increments, AppError> {
        let db = self.db()?;
        let equipment = db
            .equipment_increments()?
            .into_iter()
            .filter_map(|(id, v)| EquipmentKind::from_id(&id).map(|k| (k, v)))
            .collect();
        Ok((equipment, db.exercise_increments()?))
    }

    fn increment_for(
        &self,
        exercise: Option<&Exercise>,
        exercise_id: &str,
        inc: &Increments,
    ) -> f64 {
        let over = inc.1.iter().find(|(id, _)| id == exercise_id).map(|x| x.1);
        effective_increment(exercise, over, &inc.0)
    }

    /// Draft sets for a new exercise of the session.
    pub(crate) fn prefilled(
        &self,
        exercise_id: &str,
        planned: &PlannedPrescription,
    ) -> Result<Vec<SetValues>, AppError> {
        let db = self.db()?;
        let target = db.exercise_target(exercise_id)?;
        let last = db.last_exercise_sets(exercise_id)?;
        Ok(prefill(planned, target.as_ref(), &last))
    }

    fn view(&self, session: WorkoutSession) -> Result<WorkoutView, AppError> {
        let db = self.db()?;
        let inc = self.increments()?;
        let unit = db.weight_unit()?;
        let details = self.with_library(|lib| {
            session
                .exercises
                .iter()
                .map(|e| self.detail(lib, &session, e, &inc))
                .collect()
        })?;
        let (completed_sets, planned_sets) = session.progress();
        let rest_timer = session.rest_timer_set_id.and_then(|set_id| {
            session.exercises.iter().find_map(|e| {
                let s = e.sets.iter().find(|s| s.id == set_id)?;
                Some(RestTimer {
                    set_id,
                    workout_exercise_id: e.id,
                    started_at: s.completed_at.clone()?,
                    duration_s: (e.planned.rest_s as i32 + session.rest_adjust_s).max(0) as u32,
                })
            })
        });
        Ok(WorkoutView {
            session,
            unit,
            completed_sets,
            planned_sets,
            rest_timer,
            details,
        })
    }

    fn detail(
        &self,
        lib: &Library<'_>,
        session: &WorkoutSession,
        e: &WorkoutExercise,
        inc: &Increments,
    ) -> Result<ExerciseDetail, AppError> {
        let db = self.db()?;
        let ex = lib.exercise(&e.exercise_id);
        let external = is_external(ex);
        let increment = self.increment_for(ex, &e.exercise_id, inc);
        // Only sessions that started before this one count as "previous".
        let previous = db.exercise_sessions(&e.exercise_id, None, Some(&session.started_at))?;
        let last = previous.last();
        let today = e.completed_values();
        let summary = (!today.is_empty()).then(|| {
            let prev: Vec<Vec<SetValues>> = previous.iter().map(|d| d.sets.clone()).collect();
            summarize(
                &e.exercise_id,
                &e.planned,
                &today,
                &prev,
                external,
                increment,
            )
        });
        Ok(ExerciseDetail {
            workout_exercise_id: e.id,
            available: ex.is_some_and(|x| !x.is_hidden()),
            external_load: external,
            increment_kg: increment,
            last_sets: last
                .map(|d| d.sets.iter().filter(|s| !s.is_warmup).cloned().collect())
                .unwrap_or_default(),
            last_started_at: last.map(|d| d.started_at.clone()),
            target: db.exercise_target(&e.exercise_id)?,
            summary,
        })
    }

    /// Drafts that take the values of a set just written. None when the exercise has an
    /// accepted target, which already says what each set should be.
    fn proposals_after(
        &self,
        s: &WorkoutSession,
        set_id: u32,
        values: &SetValues,
    ) -> Result<Vec<(u32, SetValues)>, AppError> {
        let Some(e) = s
            .exercises
            .iter()
            .find(|e| e.sets.iter().any(|x| x.id == set_id))
        else {
            return Ok(Vec::new());
        };
        if self.db()?.exercise_target(&e.exercise_id)?.is_some() {
            return Ok(Vec::new());
        }
        let proposed = self.prefilled(&e.exercise_id, &e.planned)?;
        Ok(carry_over(e, set_id, values, &proposed))
    }

    fn open_session(&self) -> Result<WorkoutSession, AppError> {
        self.db()?
            .active_workout()?
            .ok_or_else(|| invalid("session", "No hay ningún entrenamiento en curso."))
    }

    fn active_view(&self) -> Result<WorkoutView, AppError> {
        self.view(self.open_session()?)
    }

    /// The open session holding a set, or an error if it is closed or unknown.
    fn session_of_set(&self, set_id: u32) -> Result<WorkoutSession, AppError> {
        let s = self.open_session()?;
        if !s
            .exercises
            .iter()
            .any(|e| e.sets.iter().any(|x| x.id == set_id))
        {
            return Err(invalid(
                "set",
                "La serie no pertenece al entrenamiento en curso.",
            ));
        }
        Ok(s)
    }

    fn exercise_of(&self, s: &WorkoutSession, id: u32) -> Result<WorkoutExercise, AppError> {
        s.exercise(id).cloned().ok_or_else(|| {
            invalid(
                "exercise",
                "El ejercicio no pertenece al entrenamiento en curso.",
            )
        })
    }

    pub(crate) fn goal(&self) -> Result<GoalId, AppError> {
        Ok(match self.db()?.get_profile()? {
            Some(p) => effective_goal(p.primary_goal, p.age_years).0,
            None => GoalId::HealthLongevity,
        })
    }

    pub fn get_active_workout(&self) -> Result<Option<WorkoutView>, AppError> {
        self.db()?
            .active_workout()?
            .map(|s| self.view(s))
            .transpose()
    }

    pub fn get_workout(&self, id: u32) -> Result<WorkoutView, AppError> {
        let s = self
            .db()?
            .workout(id)?
            .ok_or_else(|| invalid("id", "El entrenamiento no existe."))?;
        self.view(s)
    }

    pub fn start_workout(
        &self,
        input: StartWorkout,
        today: &str,
        now: &str,
    ) -> Result<WorkoutView, AppError> {
        let db = self.db()?;
        if db.active_workout()?.is_some() {
            return Err(invalid(
                "session",
                "Ya tienes un entrenamiento en curso. Continúalo o termínalo antes de empezar otro.",
            ));
        }
        let today = CivilDate::parse_field(today, "today")?;
        let (entry_id, routine_id) = match input {
            StartWorkout::Free => (None, None),
            StartWorkout::GoalPhase { goal_id, phase } => {
                let w = self.phase_workout(goal_id, phase, now)?;
                db.start_workout(&w)?;
                return self.active_view();
            }
            StartWorkout::CalendarEntry { entry_id } => {
                let e = db
                    .calendar_entry(entry_id)?
                    .ok_or_else(|| invalid("entry_id", "La sesión no existe."))?;
                if e.kind != EntryKind::Strength || e.status != EntryStatus::Pending {
                    return Err(invalid(
                        "entry_id",
                        "Solo se empieza una sesión de fuerza pendiente.",
                    ));
                }
                (Some(entry_id), e.routine_id)
            }
            StartWorkout::Routine { routine_id } => (None, Some(routine_id)),
        };
        let routine = match routine_id {
            Some(id) => Some(
                db.routine(id)?
                    .ok_or_else(|| invalid("routine_id", "La rutina no existe."))?,
            ),
            None => None,
        };
        if entry_id.is_none() && routine.as_ref().is_some_and(|r| r.archived) {
            return Err(invalid("routine_id", "La rutina está archivada."));
        }
        // Today's session of the routine, if there is one: with its own exercises, if
        // they were changed for the day.
        let planned = match (entry_id, &routine) {
            (None, Some(r)) => db
                .calendar_entries(today, today.add_days(1))?
                .into_iter()
                .find(|e| {
                    e.kind == EntryKind::Strength
                        && e.status == EntryStatus::Pending
                        && e.routine_id == Some(r.id)
                })
                .map(|e| e.id),
            (e, _) => e,
        };
        let own = match planned {
            Some(id) => db.entry_routines()?.remove(&id),
            None => None,
        };
        let exercises = match &routine {
            None => Vec::new(),
            Some(r) => self.with_library(|lib| {
                own.as_ref()
                    .unwrap_or(&r.current.items)
                    .iter()
                    .map(|i| {
                        let planned = PlannedPrescription::from(i);
                        Ok(NewWorkoutExercise {
                            exercise_id: i.exercise_id.clone(),
                            exercise_name: lib
                                .exercise(&i.exercise_id)
                                .map_or_else(|| i.exercise_id.clone(), |e| e.name.es.clone()),
                            origin: WorkoutItemOrigin::Planned,
                            replaced_exercise_id: None,
                            sets: self.prefilled(&i.exercise_id, &planned)?,
                            planned,
                        })
                    })
                    .collect()
            })?,
        };
        let entry_id = match (planned, &routine) {
            (None, Some(r)) => Some(db.insert_calendar_entry(
                today,
                EntryKind::Strength,
                Some(r.id),
                &r.current.name,
                Some(r.current.target_duration_s),
                None,
                now,
            )?),
            (e, _) => e,
        };
        db.start_workout(&NewWorkout {
            calendar_entry_id: entry_id,
            routine_id: routine.as_ref().map(|r| r.id),
            routine_version_id: routine.as_ref().map(|r| r.current.id),
            title: routine.as_ref().map_or_else(
                || FREE_WORKOUT_TITLE.to_string(),
                |r| r.current.name.clone(),
            ),
            planned_duration_s: match &own {
                Some(items) => Some(self.with_library(|lib| Ok(session_duration_s(items, lib)))?),
                None => routine.as_ref().map(|r| r.current.target_duration_s),
            },
            started_at: now.to_string(),
            exercises,
        })?;
        self.active_view()
    }

    pub fn save_workout_set(&self, set_id: u32, input: SetInput) -> Result<WorkoutView, AppError> {
        let values = input.validate()?;
        let s = self.session_of_set(set_id)?;
        ensure_open(&s)?;
        let corrects = s
            .exercises
            .iter()
            .flat_map(|e| &e.sets)
            .any(|x| x.id == set_id && x.is_completed());
        let next = if corrects {
            self.proposals_after(&s, set_id, &values)?
        } else {
            Vec::new()
        };
        let db = self.db()?;
        db.save_workout_set(set_id, &values)?;
        for (id, v) in next {
            db.save_workout_set(id, &v)?;
        }
        self.active_view()
    }

    pub fn complete_workout_set(
        &self,
        set_id: u32,
        input: SetInput,
        now: &str,
    ) -> Result<WorkoutView, AppError> {
        let values = input.validate()?;
        if values.reps.is_none() && values.duration_s.is_none() {
            return Err(invalid(
                "reps",
                "Indica las repeticiones o la duración antes de completar la serie.",
            ));
        }
        let s = self.session_of_set(set_id)?;
        let next = self.proposals_after(&s, set_id, &values)?;
        let db = self.db()?;
        db.complete_workout_set(set_id, &values, now)?;
        for (id, v) in next {
            db.save_workout_set(id, &v)?;
        }
        self.active_view()
    }

    pub fn delete_workout_set(&self, set_id: u32) -> Result<WorkoutView, AppError> {
        let s = self.session_of_set(set_id)?;
        let set = s
            .exercises
            .iter()
            .flat_map(|e| &e.sets)
            .find(|x| x.id == set_id)
            .cloned()
            .ok_or_else(|| invalid("set", "La serie no existe."))?;
        check_deletable(&set)?;
        self.db()?.delete_workout_set(set_id)?;
        self.active_view()
    }

    pub fn add_workout_set(&self, workout_exercise_id: u32) -> Result<WorkoutView, AppError> {
        let s = self.open_session()?;
        let e = self.exercise_of(&s, workout_exercise_id)?;
        check_set_capacity(&e)?;
        // New sets copy load and reps of the last one (not its effort or notes).
        let values = e
            .sets
            .last()
            .map(|l| SetValues {
                load_kg: l.values.load_kg,
                reps: l.values.reps,
                duration_s: l.values.duration_s,
                ..SetValues::default()
            })
            .unwrap_or_default();
        self.db()?.add_workout_set(workout_exercise_id, &values)?;
        self.active_view()
    }

    pub fn substitute_workout_exercise(
        &self,
        workout_exercise_id: u32,
        exercise_id: &str,
    ) -> Result<WorkoutView, AppError> {
        check_id(exercise_id, "exercise_id")?;
        let s = self.open_session()?;
        let e = self.exercise_of(&s, workout_exercise_id)?;
        check_substitutable(&e)?;
        let name = self.with_library(|lib| {
            lib.exercise(exercise_id)
                .filter(|x| !x.is_hidden())
                .map(|x| x.name.es.clone())
                .ok_or_else(|| invalid("exercise_id", "El ejercicio no existe."))
        })?;
        let sets = self.prefilled(exercise_id, &e.planned)?;
        self.db()?
            .substitute_workout_exercise(workout_exercise_id, exercise_id, &name, &sets)?;
        self.active_view()
    }

    pub fn skip_workout_exercise(
        &self,
        workout_exercise_id: u32,
        skipped: bool,
    ) -> Result<WorkoutView, AppError> {
        let s = self.open_session()?;
        self.exercise_of(&s, workout_exercise_id)?;
        self.db()?
            .set_workout_exercise_skipped(workout_exercise_id, skipped)?;
        self.active_view()
    }

    pub fn add_workout_exercise(&self, exercise_id: &str) -> Result<WorkoutView, AppError> {
        check_id(exercise_id, "exercise_id")?;
        let s = self.open_session()?;
        check_exercise_capacity(&s)?;
        let goal = self.goal()?;
        let (name, planned) = self.with_library(|lib| {
            let ex = lib
                .exercise(exercise_id)
                .filter(|x| !x.is_hidden())
                .ok_or_else(|| invalid("exercise_id", "El ejercicio no existe."))?;
            let item = item_prescription(goal, ex, SlotRole::Accessory).into_item(
                exercise_id,
                None,
                false,
            );
            Ok((ex.name.es.clone(), PlannedPrescription::from(&item)))
        })?;
        let sets = self.prefilled(exercise_id, &planned)?;
        self.db()?.add_workout_exercise(
            s.id,
            &NewWorkoutExercise {
                exercise_id: exercise_id.to_string(),
                exercise_name: name,
                origin: WorkoutItemOrigin::Improvised,
                replaced_exercise_id: None,
                planned,
                sets,
            },
        )?;
        self.active_view()
    }

    pub fn reorder_workout_exercises(&self, order: Vec<u32>) -> Result<WorkoutView, AppError> {
        if order.len() > MAX_EXERCISES {
            return Err(invalid(
                "order",
                "El nuevo orden debe incluir cada ejercicio una vez.",
            ));
        }
        let s = self.open_session()?;
        validate_order(&s, &order)?;
        self.db()?.reorder_workout_exercises(s.id, &order)?;
        self.active_view()
    }

    pub fn control_rest_timer(
        &self,
        action: RestTimerAction,
        now: &str,
    ) -> Result<WorkoutView, AppError> {
        let s = self.open_session()?;
        let db = self.db()?;
        match action {
            RestTimerAction::Adjust { steps } => {
                if !(-4..=4).contains(&steps) {
                    return Err(invalid("steps", "Ajuste de descanso no válido."));
                }
                db.adjust_rest_timer(s.id, steps * REST_ADJUST_STEP_S, REST_ADJUST_MAX_S)?
            }
            RestTimerAction::Skip => db.skip_rest_timer(s.id, now)?,
        }
        self.active_view()
    }

    pub fn set_workout_note(&self, note: Option<String>) -> Result<WorkoutView, AppError> {
        let s = self.open_session()?;
        let note = validate_note(note)?;
        self.db()?.set_workout_note(s.id, note.as_deref())?;
        self.active_view()
    }

    pub fn finish_workout(&self, confirmed: bool, now: &str) -> Result<FinishResult, AppError> {
        let s = self.open_session()?;
        let pending = s
            .exercises
            .iter()
            .filter(|e| e.status != body_os_domain::workout::WorkoutItemStatus::Skipped)
            .flat_map(|e| &e.sets)
            .filter(|x| !x.is_completed())
            .count() as u32;
        if pending > 0 && !confirmed {
            return Ok(FinishResult {
                finished: false,
                needs_confirmation: true,
                pending_sets: pending,
                session_id: s.id,
            });
        }
        self.db()?.close_workout(s.id, CloseAs::Completed, now)?;
        Ok(FinishResult {
            finished: true,
            needs_confirmation: false,
            pending_sets: pending,
            session_id: s.id,
        })
    }

    pub fn cancel_workout(&self, now: &str) -> Result<u32, AppError> {
        let s = self.open_session()?;
        self.db()?.close_workout(s.id, CloseAs::Cancelled, now)?;
        Ok(s.id)
    }

    pub fn decide_progression(
        &self,
        workout_exercise_id: u32,
        decision: DecisionKind,
        load: Option<f64>,
        unit: WeightUnit,
        reps_target: Vec<u32>,
        now: &str,
    ) -> Result<WorkoutView, AppError> {
        let s = self.open_session()?;
        let e = self.exercise_of(&s, workout_exercise_id)?;
        let (load_kg, reps) = match decision {
            DecisionKind::Rejected => (None, Vec::new()),
            DecisionKind::Accepted => {
                check_reps_target(&reps_target)?;
                let load_kg = match load {
                    None => None,
                    Some(v) if !v.is_finite() || v < 0.0 => {
                        return Err(invalid("load", "La carga no puede ser negativa."))
                    }
                    Some(v) => {
                        let kg = to_kg(v, unit);
                        if kg > body_os_domain::workout::LOAD_MAX_KG {
                            return Err(invalid("load", "La carga máxima es 1000 kg."));
                        }
                        Some(kg)
                    }
                };
                (load_kg, reps_target)
            }
        };
        self.db()?.decide_progression(
            workout_exercise_id,
            &e.exercise_id,
            s.id,
            decision,
            load_kg,
            &reps,
            now,
        )?;
        self.active_view()
    }

    pub fn list_workout_history(&self, mut filter: HistoryFilter) -> Result<HistoryPage, AppError> {
        if let Some(f) = &filter.from {
            check_instant(f, "from")?;
        }
        if let Some(t) = &filter.to {
            check_instant(t, "to")?;
        }
        if let Some(id) = &filter.exercise_id {
            check_id(id, "exercise_id")?;
        }
        if filter.limit == 0 || filter.limit > HISTORY_PAGE_MAX {
            filter.limit = HISTORY_PAGE_MAX.min(filter.limit.max(20));
        }
        Ok(self.db()?.workout_history(&filter)?)
    }

    /// Edits a closed record as a whole (spec "Editar un entrenamiento registrado").
    pub fn update_workout_record(
        &self,
        id: u32,
        edit: WorkoutRecordEdit,
        now: &str,
    ) -> Result<WorkoutView, AppError> {
        check_instant(&edit.started_at, "started_at")?;
        let db = self.db()?;
        let s = db
            .workout(id)?
            .ok_or_else(|| invalid("id", "El entrenamiento no existe."))?;
        let valid = validate_record_edit(&s, edit, now)?;
        if !db.update_workout_record(id, &valid, now)? {
            return Err(invalid(
                "session",
                "Este entrenamiento sigue en curso: edítalo desde la pantalla de entrenamiento.",
            ));
        }
        self.get_workout(id)
    }

    /// Deletes a closed record for good (spec "Eliminar un entrenamiento registrado").
    pub fn delete_workout_record(&self, id: u32, now: &str) -> Result<(), AppError> {
        let db = self.db()?;
        let s = db
            .workout(id)?
            .ok_or_else(|| invalid("id", "El entrenamiento no existe."))?;
        if s.is_open() {
            return Err(invalid(
                "session",
                "Este entrenamiento sigue en curso: cancélalo o termínalo antes de eliminarlo.",
            ));
        }
        if !db.delete_workout_record(id, now)? {
            return Err(invalid("id", "El entrenamiento no existe."));
        }
        Ok(())
    }

    pub(crate) fn external_and_increment(
        &self,
        exercise_id: &str,
    ) -> Result<(bool, f64), AppError> {
        let inc = self.increments()?;
        self.with_library(|lib| {
            let ex = lib.exercise(exercise_id);
            Ok((is_external(ex), self.increment_for(ex, exercise_id, &inc)))
        })
    }

    pub fn get_exercise_progress(
        &self,
        exercise_id: &str,
        period: Option<Period>,
    ) -> Result<ExerciseProgress, AppError> {
        check_id(exercise_id, "exercise_id")?;
        if let Some(p) = &period {
            check_instant(&p.from, "from")?;
            check_instant(&p.to, "to")?;
        }
        let from = period.as_ref().map(|p| p.from.as_str());
        let to = period.as_ref().map(|p| p.to.as_str());
        let db = self.db()?;
        let sessions = db.exercise_sessions(exercise_id, from, to)?;
        let marks = db.exercise_marks(exercise_id, from, to)?;
        self.progress_of(exercise_id, &sessions, &marks)
    }

    /// Evolution of an exercise with its closed workouts and the marks written by hand.
    pub(crate) fn progress_of(
        &self,
        exercise_id: &str,
        sessions: &[ExerciseSessionData],
        marks: &[ExerciseMark],
    ) -> Result<ExerciseProgress, AppError> {
        let (external, inc) = self.external_and_increment(exercise_id)?;
        let kind = self.record_kind(exercise_id)?;
        let done = exercise_progress(exercise_id, sessions, external, kind, inc);
        Ok(with_marks(done, marks))
    }

    pub fn compare_exercise_periods(
        &self,
        exercise_id: &str,
        first: Period,
        second: Period,
    ) -> Result<PeriodComparison, AppError> {
        check_id(exercise_id, "exercise_id")?;
        for (p, f) in [(&first, "first"), (&second, "second")] {
            check_instant(&p.from, f)?;
            check_instant(&p.to, f)?;
            if p.to <= p.from {
                return Err(invalid(f, "El periodo debe terminar después de empezar."));
            }
        }
        let (external, inc) = self.external_and_increment(exercise_id)?;
        let db = self.db()?;
        let a = db.exercise_sessions(exercise_id, Some(&first.from), Some(&first.to))?;
        let b = db.exercise_sessions(exercise_id, Some(&second.from), Some(&second.to))?;
        Ok(compare_periods(exercise_id, &a, &b, external, inc))
    }

    pub fn get_training_settings(&self) -> Result<TrainingSettings, AppError> {
        let db = self.db()?;
        let (equipment, exercises) = self.increments()?;
        Ok(TrainingSettings {
            weight_unit: db.weight_unit()?,
            equipment_increments: equipment
                .into_iter()
                .map(|(equipment, increment_kg)| EquipmentIncrement {
                    equipment,
                    increment_kg,
                })
                .collect(),
            exercise_increments: exercises
                .into_iter()
                .map(|(exercise_id, increment_kg)| ExerciseIncrement {
                    exercise_id,
                    increment_kg,
                })
                .collect(),
        })
    }

    pub fn save_training_settings(
        &self,
        input: TrainingSettings,
    ) -> Result<TrainingSettings, AppError> {
        if input.equipment_increments.len() > EquipmentKind::ALL.len()
            || input.exercise_increments.len() > 500
        {
            return Err(invalid("increments", "Demasiados incrementos."));
        }
        let mut equipment: Vec<(String, f64)> = Vec::new();
        for e in &input.equipment_increments {
            if equipment.iter().any(|(id, _)| id == e.equipment.as_id()) {
                return Err(invalid("equipment_increments", "Equipamiento repetido."));
            }
            equipment.push((
                e.equipment.as_id().to_string(),
                validate_increment(e.increment_kg)?,
            ));
        }
        let mut exercises: Vec<(String, f64)> = Vec::new();
        self.with_library(|lib| {
            for e in &input.exercise_increments {
                check_id(&e.exercise_id, "exercise_id")?;
                if lib.exercise(&e.exercise_id).is_none() {
                    return Err(invalid("exercise_id", "El ejercicio no existe."));
                }
                if exercises.iter().any(|(id, _)| *id == e.exercise_id) {
                    return Err(invalid("exercise_increments", "Ejercicio repetido."));
                }
                exercises.push((e.exercise_id.clone(), validate_increment(e.increment_kg)?));
            }
            Ok(())
        })?;
        self.db()?
            .save_training_settings(input.weight_unit, &equipment, &exercises)?;
        self.get_training_settings()
    }
}

#[tauri::command]
pub fn get_active_workout(state: State<'_, AppState>) -> Result<Option<WorkoutView>, AppError> {
    state.get_active_workout()
}

#[tauri::command]
pub fn get_workout(state: State<'_, AppState>, id: u32) -> Result<WorkoutView, AppError> {
    state.get_workout(id)
}

#[tauri::command]
pub fn start_workout(
    state: State<'_, AppState>,
    input: StartWorkout,
    today: String,
) -> Result<WorkoutView, AppError> {
    let now = now_utc();
    CivilDate::parse_local_today(&today, &now)?;
    state.start_workout(input, &today, &now)
}

#[tauri::command]
pub fn save_workout_set(
    state: State<'_, AppState>,
    set_id: u32,
    input: SetInput,
) -> Result<WorkoutView, AppError> {
    state.save_workout_set(set_id, input)
}

#[tauri::command]
pub fn complete_workout_set(
    state: State<'_, AppState>,
    set_id: u32,
    input: SetInput,
) -> Result<WorkoutView, AppError> {
    state.complete_workout_set(set_id, input, &now_utc())
}

#[tauri::command]
pub fn delete_workout_set(
    state: State<'_, AppState>,
    set_id: u32,
) -> Result<WorkoutView, AppError> {
    state.delete_workout_set(set_id)
}

#[tauri::command]
pub fn add_workout_set(
    state: State<'_, AppState>,
    workout_exercise_id: u32,
) -> Result<WorkoutView, AppError> {
    state.add_workout_set(workout_exercise_id)
}

#[tauri::command]
pub fn substitute_workout_exercise(
    state: State<'_, AppState>,
    workout_exercise_id: u32,
    exercise_id: String,
) -> Result<WorkoutView, AppError> {
    state.substitute_workout_exercise(workout_exercise_id, &exercise_id)
}

#[tauri::command]
pub fn skip_workout_exercise(
    state: State<'_, AppState>,
    workout_exercise_id: u32,
    skipped: bool,
) -> Result<WorkoutView, AppError> {
    state.skip_workout_exercise(workout_exercise_id, skipped)
}

#[tauri::command]
pub fn add_workout_exercise(
    state: State<'_, AppState>,
    exercise_id: String,
) -> Result<WorkoutView, AppError> {
    state.add_workout_exercise(&exercise_id)
}

#[tauri::command]
pub fn reorder_workout_exercises(
    state: State<'_, AppState>,
    order: Vec<u32>,
) -> Result<WorkoutView, AppError> {
    state.reorder_workout_exercises(order)
}

#[tauri::command]
pub fn control_rest_timer(
    state: State<'_, AppState>,
    action: RestTimerAction,
) -> Result<WorkoutView, AppError> {
    state.control_rest_timer(action, &now_utc())
}

#[tauri::command]
pub fn set_workout_note(
    state: State<'_, AppState>,
    note: Option<String>,
) -> Result<WorkoutView, AppError> {
    state.set_workout_note(note)
}

#[tauri::command]
pub fn finish_workout(
    state: State<'_, AppState>,
    confirmed: bool,
) -> Result<FinishResult, AppError> {
    state.finish_workout(confirmed, &now_utc())
}

#[tauri::command]
pub fn cancel_workout(state: State<'_, AppState>) -> Result<u32, AppError> {
    state.cancel_workout(&now_utc())
}

#[tauri::command]
pub fn decide_progression(
    state: State<'_, AppState>,
    workout_exercise_id: u32,
    decision: DecisionKind,
    load: Option<f64>,
    unit: WeightUnit,
    reps_target: Vec<u32>,
) -> Result<WorkoutView, AppError> {
    state.decide_progression(
        workout_exercise_id,
        decision,
        load,
        unit,
        reps_target,
        &now_utc(),
    )
}

#[tauri::command]
pub fn list_workout_history(
    state: State<'_, AppState>,
    filter: HistoryFilter,
) -> Result<HistoryPage, AppError> {
    state.list_workout_history(filter)
}

#[tauri::command]
pub fn update_workout_record(
    state: State<'_, AppState>,
    id: u32,
    edit: WorkoutRecordEdit,
) -> Result<WorkoutView, AppError> {
    state.update_workout_record(id, edit, &now_utc())
}

#[tauri::command]
pub fn delete_workout_record(state: State<'_, AppState>, id: u32) -> Result<(), AppError> {
    state.delete_workout_record(id, &now_utc())
}

#[tauri::command]
pub fn get_exercise_progress(
    state: State<'_, AppState>,
    exercise_id: String,
    period: Option<Period>,
) -> Result<ExerciseProgress, AppError> {
    state.get_exercise_progress(&exercise_id, period)
}

#[tauri::command]
pub fn compare_exercise_periods(
    state: State<'_, AppState>,
    exercise_id: String,
    first: Period,
    second: Period,
) -> Result<PeriodComparison, AppError> {
    state.compare_exercise_periods(&exercise_id, first, second)
}

#[tauri::command]
pub fn get_training_settings(state: State<'_, AppState>) -> Result<TrainingSettings, AppError> {
    state.get_training_settings()
}

#[tauri::command]
pub fn save_training_settings(
    state: State<'_, AppState>,
    settings: TrainingSettings,
) -> Result<TrainingSettings, AppError> {
    state.save_training_settings(settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::EntryAction;
    use crate::plan::tests::state_with_profile;
    use body_os_domain::calendar::NewCalendarEntry;
    use body_os_domain::workout::progression::RecommendationAction;
    use body_os_domain::workout::{WorkoutItemStatus, WorkoutStatus};

    const TODAY: &str = "2026-12-07";

    fn set(load: f64, reps: u32, rir: u32) -> SetInput {
        SetInput {
            load: Some(load),
            unit: WeightUnit::Kg,
            reps: Some(reps),
            rir: Some(rir),
            ..SetInput::default()
        }
    }

    /// Profile, generated plan (A and B) and a pending A session today.
    fn setup() -> (AppState, u32) {
        let s = state_with_profile(GoalId::Hypertrophy, 5400);
        s.apply_training_plan(TODAY, "2026-12-07T08:00:00Z")
            .unwrap();
        let a = s.get_plan().unwrap().routines[0].routine.id;
        let entry = s
            .add_calendar_entry(
                NewCalendarEntry {
                    date: TODAY.into(),
                    kind: EntryKind::Strength,
                    routine_id: Some(a),
                    title: None,
                    planned_duration_s: None,
                    note: None,
                },
                "2026-12-07T08:00:00Z",
            )
            .unwrap()
            .id;
        (s, entry)
    }

    fn start(s: &AppState, entry: u32, now: &str) -> WorkoutView {
        s.start_workout(StartWorkout::CalendarEntry { entry_id: entry }, TODAY, now)
            .unwrap()
    }

    fn sets_of(v: &WorkoutView, ex: usize) -> Vec<(Option<f64>, Option<u32>)> {
        let sets = &v.session.exercises[ex].sets;
        sets.iter()
            .map(|x| (x.values.load_kg, x.values.reps))
            .collect()
    }

    #[test]
    fn completed_set_becomes_the_proposal_for_the_untouched_ones() {
        let (s, entry) = setup();
        let v = start(&s, entry, "2026-12-07T10:00:00Z");
        let ids: Vec<u32> = v.session.exercises[0].sets.iter().map(|x| x.id).collect();
        assert!(ids.len() >= 3);
        // The third set was changed by hand before the first one was done.
        s.save_workout_set(ids[2], set(50.0, 12, 2)).unwrap();
        s.save_workout_set(ids[0], set(62.5, 8, 2)).unwrap();
        let v = s
            .complete_workout_set(ids[0], set(62.5, 8, 2), "2026-12-07T10:05:00Z")
            .unwrap();
        assert_eq!(sets_of(&v, 0)[1], (Some(62.5), Some(8)));
        assert_eq!(sets_of(&v, 0)[2], (Some(50.0), Some(12)));
        // Effort is of each set: it is not carried.
        assert_eq!(v.session.exercises[0].sets[1].values.rir, None);
        // Correcting the completed set moves the proposal with it.
        let v = s.save_workout_set(ids[0], set(65.0, 7, 2)).unwrap();
        assert_eq!(sets_of(&v, 0)[1], (Some(65.0), Some(7)));
        // A draft typed on the next set stays as typed.
        let v = s.save_workout_set(ids[1], set(67.5, 6, 2)).unwrap();
        assert_eq!(sets_of(&v, 0)[1], (Some(67.5), Some(6)));
        let v = s.save_workout_set(ids[0], set(60.0, 9, 2)).unwrap();
        assert_eq!(sets_of(&v, 0)[1], (Some(67.5), Some(6)));
    }

    #[test]
    fn pain_on_an_undone_set_stops_progression_and_survives_the_close() {
        let (s, entry) = setup();
        let v = start(&s, entry, "2026-12-07T10:00:00Z");
        let ex = v.session.exercises[0].clone();
        s.complete_workout_set(ex.sets[0].id, set(60.0, 12, 2), "2026-12-07T10:05:00Z")
            .unwrap();
        let hurts = SetInput {
            pain: Some(7),
            ..set(60.0, 12, 2)
        };
        s.save_workout_set(ex.sets[1].id, hurts).unwrap();
        let v = s.skip_workout_exercise(ex.id, true).unwrap();
        let summary = v.details[0].summary.as_ref().unwrap();
        assert!(summary.pain_reported);
        assert!(summary
            .recommendation
            .as_ref()
            .is_none_or(|r| r.action != RecommendationAction::Increase));
        let id = s
            .finish_workout(true, "2026-12-07T10:30:00Z")
            .unwrap()
            .session_id;
        let closed = s.get_workout(id).unwrap();
        assert_eq!(closed.session.exercises[0].sets.len(), 1);
        assert_eq!(closed.session.exercises[0].sets[0].values.pain, Some(7));
        assert!(closed.details[0].summary.as_ref().unwrap().pain_reported);
    }

    #[test]
    fn starting_a_routine_takes_the_session_planned_for_today() {
        let (s, entry) = setup();
        let routine_id = s.get_plan().unwrap().routines[0].routine.id;
        let planned = |s: &AppState| {
            let day = CivilDate::parse(TODAY).unwrap();
            let all = s
                .db()
                .unwrap()
                .calendar_entries(day, day.add_days(1))
                .unwrap();
            all.into_iter()
                .filter(|e| e.routine_id == Some(routine_id))
                .count()
        };
        let before = planned(&s);
        let v = s
            .start_workout(
                StartWorkout::Routine { routine_id },
                TODAY,
                "2026-12-07T10:00:00Z",
            )
            .unwrap();
        assert_eq!(planned(&s), before);
        assert!(v.session.calendar_entry_id.is_some_and(|id| id <= entry));
    }

    #[test]
    fn a_day_with_its_own_exercises_starts_with_them() {
        let (s, entry) = setup();
        let routine = s.get_plan().unwrap().routines[0].routine.clone();
        let entry_of_a = s
            .db()
            .unwrap()
            .calendar_entry(entry)
            .unwrap()
            .unwrap()
            .routine_id
            == Some(routine.id);
        assert!(entry_of_a);
        let two = routine.current.items[..2].to_vec();
        s.save_entry_routine(entry, Some(two), "t").unwrap();
        let v = start(&s, entry, "2026-12-07T10:00:00Z");
        assert_eq!(v.session.exercises.len(), 2);
        assert_eq!(v.session.routine_version, Some(1));
        // In progress it is no longer a plan to change.
        assert!(s.save_entry_routine(entry, None, "t").is_err());
        assert_eq!(
            s.get_plan().unwrap().routines[0].routine.current,
            routine.current
        );
    }

    fn complete_all(s: &AppState, ex: usize, load: f64, reps: u32, rir: u32, minute: u32) {
        let v = s.get_active_workout().unwrap().unwrap();
        let ids: Vec<u32> = v.session.exercises[ex].sets.iter().map(|x| x.id).collect();
        for (i, id) in ids.into_iter().enumerate() {
            s.complete_workout_set(
                id,
                set(load, reps, rir),
                &format!("2026-12-07T10:{:02}:00Z", minute + i as u32),
            )
            .unwrap();
        }
    }

    #[test]
    fn start_from_calendar_and_only_one_open() {
        let (s, entry) = setup();
        let v = start(&s, entry, "2026-12-07T10:00:00Z");
        assert_eq!(v.session.calendar_entry_id, Some(entry));
        assert_eq!(v.session.routine_version, Some(1));
        assert!(!v.session.exercises.is_empty());
        assert_eq!(v.completed_sets, 0);
        assert!(v.planned_sets > 0);
        assert!(v.details.iter().all(|d| d.available));
        let err = s
            .start_workout(StartWorkout::Free, TODAY, "2026-12-07T10:01:00Z")
            .unwrap_err();
        assert!(err.message.contains("Ya tienes un entrenamiento en curso"));
    }

    #[test]
    fn invalid_set_is_rejected_and_kept() {
        let (s, entry) = setup();
        let v = start(&s, entry, "2026-12-07T10:00:00Z");
        let id = v.session.exercises[0].sets[0].id;
        s.save_workout_set(id, set(60.0, 10, 2)).unwrap();
        let err = s.save_workout_set(id, set(60.0, 10, 12)).unwrap_err();
        assert_eq!(err.field.as_deref(), Some("rir"));
        let v = s.get_active_workout().unwrap().unwrap();
        assert_eq!(v.session.exercises[0].sets[0].values.rir, Some(2));
    }

    #[test]
    fn complete_starts_rest_timer_and_completed_sets_are_kept() {
        let (s, entry) = setup();
        let v = start(&s, entry, "2026-12-07T10:00:00Z");
        let e = &v.session.exercises[0];
        let v = s
            .complete_workout_set(e.sets[0].id, set(60.0, 10, 2), "2026-12-07T10:05:00Z")
            .unwrap();
        let t = v.rest_timer.clone().unwrap();
        assert_eq!(t.started_at, "2026-12-07T10:05:00Z");
        assert_eq!(t.duration_s, e.planned.rest_s);
        let v = s
            .control_rest_timer(RestTimerAction::Adjust { steps: 1 }, "2026-12-07T10:05:10Z")
            .unwrap();
        assert_eq!(v.rest_timer.unwrap().duration_s, e.planned.rest_s + 15);
        assert!(s.delete_workout_set(e.sets[0].id).is_err());
        let last = e.sets.last().unwrap().id;
        let v = s.delete_workout_set(last).unwrap();
        assert_eq!(v.session.exercises[0].sets.len(), e.sets.len() - 1);
        let v = s
            .control_rest_timer(RestTimerAction::Skip, "2026-12-07T10:06:00Z")
            .unwrap();
        assert!(v.rest_timer.is_none());
        assert_eq!(v.session.exercises[0].sets[0].values.rest_s, Some(60));
    }

    #[test]
    fn substitute_skip_improvise_reorder() {
        let (s, entry) = setup();
        let v = start(&s, entry, "2026-12-07T10:00:00Z");
        let first = v.session.exercises[0].clone();
        let v = s
            .substitute_workout_exercise(first.id, "leg-press")
            .unwrap();
        let sub = v.session.exercise(first.id).unwrap();
        assert_eq!(sub.exercise_id, "leg-press");
        assert_eq!(sub.origin, WorkoutItemOrigin::Substituted);
        assert_eq!(sub.planned, first.planned);
        assert!(s
            .substitute_workout_exercise(first.id, "no-such-exercise")
            .is_err());
        // Routine A is untouched.
        let a = s.get_plan().unwrap().routines[0].routine.clone();
        assert_eq!(a.version_count, 1);
        assert_eq!(a.current.items[0].exercise_id, first.exercise_id);

        let v = s.add_workout_exercise("hammer-curl").unwrap();
        let curl = v.session.exercises.last().unwrap().clone();
        assert_eq!(curl.origin, WorkoutItemOrigin::Improvised);
        let mut order: Vec<u32> = v.session.exercises.iter().map(|e| e.id).collect();
        order.retain(|id| *id != curl.id);
        order.insert(1, curl.id);
        let v = s.reorder_workout_exercises(order).unwrap();
        assert_eq!(v.session.exercises[1].id, curl.id);
        let v = s.skip_workout_exercise(curl.id, true).unwrap();
        assert_eq!(v.session.exercises[1].status, WorkoutItemStatus::Skipped);
        // Completed sets block substitution.
        s.complete_workout_set(
            v.session.exercises[0].sets[0].id,
            set(100.0, 10, 2),
            "2026-12-07T10:10:00Z",
        )
        .unwrap();
        assert!(s
            .substitute_workout_exercise(first.id, "barbell-back-squat")
            .is_err());
    }

    #[test]
    fn finish_needs_confirmation_and_locks_calendar_entry() {
        let (s, entry) = setup();
        start(&s, entry, "2026-12-07T10:00:00Z");
        complete_all(&s, 0, 60.0, 10, 2, 1);
        let r = s.finish_workout(false, "2026-12-07T11:00:00Z").unwrap();
        assert!(r.needs_confirmation && !r.finished && r.pending_sets > 0);
        let r = s.finish_workout(true, "2026-12-07T11:00:00Z").unwrap();
        assert!(r.finished);
        // Training is not testing: finishing a session creates no assessment result.
        assert!(s
            .compare_assessment_months("2026-12".into(), "2026-12".into())
            .unwrap()
            .rows
            .is_empty());
        let w = s.get_workout(r.session_id).unwrap();
        assert_eq!(w.session.status, WorkoutStatus::Completed);
        assert_eq!(w.session.duration_s, Some(3600));
        let cal = s
            .get_calendar(TODAY, "2026-12-08", TODAY, "2026-12-07T11:00:00Z")
            .unwrap();
        let e = cal.entries.iter().find(|e| e.id == entry).unwrap();
        assert_eq!(e.status, EntryStatus::Completed);
        assert_eq!(e.routine_version_id, w.session.routine_version_id);
        assert_eq!(cal.workouts[0].workout_id, Some(r.session_id));
        // Logged entries are protected.
        assert!(s
            .update_calendar_entry(entry, EntryAction::Reopen, true, "t")
            .is_err());
        assert!(s.delete_calendar_entry(entry, true).is_err());
        assert!(s
            .update_calendar_entry(
                entry,
                EntryAction::Note {
                    note: Some("bien".into())
                },
                true,
                "t"
            )
            .is_ok());
        assert!(s.get_active_workout().unwrap().is_none());
    }

    #[test]
    fn cancel_keeps_sets_and_entry_pending() {
        let (s, entry) = setup();
        start(&s, entry, "2026-12-07T10:00:00Z");
        complete_all(&s, 0, 60.0, 10, 2, 1);
        let id = s.cancel_workout("2026-12-07T10:30:00Z").unwrap();
        let w = s.get_workout(id).unwrap();
        assert_eq!(w.session.status, WorkoutStatus::Cancelled);
        assert!(w.completed_sets > 0);
        let cal = s
            .get_calendar(TODAY, "2026-12-08", TODAY, "2026-12-07T11:00:00Z")
            .unwrap();
        assert_eq!(
            cal.entries.iter().find(|e| e.id == entry).unwrap().status,
            EntryStatus::Pending
        );
        assert!(cal.workouts[0].partial);
        let page = s.list_workout_history(HistoryFilter::default()).unwrap();
        assert_eq!(page.total, 1);
        // It can be started again.
        start(&s, entry, "2026-12-07T12:00:00Z");
    }

    #[test]
    fn progression_accept_prefills_next_session_and_summary_compares() {
        let (s, entry) = setup();
        let v = start(&s, entry, "2026-12-07T10:00:00Z");
        let e = v.session.exercises[0].clone();
        let top = e.planned.reps.unwrap().max;
        complete_all(&s, 0, 60.0, top, e.planned.rir_target.unwrap_or(2), 1);
        let v = s.get_active_workout().unwrap().unwrap();
        let d = &v.details[0];
        let summary = d.summary.as_ref().unwrap();
        assert!(summary.previous_best.is_none());
        let rec = summary.recommendation.as_ref().unwrap();
        assert_eq!(rec.action, RecommendationAction::Increase);
        let load = rec.load_kg.unwrap();
        s.decide_progression(
            e.id,
            DecisionKind::Accepted,
            Some(load),
            WeightUnit::Kg,
            rec.reps_target.clone(),
            "2026-12-07T10:20:00Z",
        )
        .unwrap();
        s.finish_workout(true, "2026-12-07T11:00:00Z").unwrap();

        // Next session of A: the accepted target pre-fills the sets; A has no new version.
        let v = s
            .start_workout(
                StartWorkout::Routine {
                    routine_id: v.session.routine_id.unwrap(),
                },
                "2026-12-10",
                "2026-12-10T10:00:00Z",
            )
            .unwrap();
        let next = v
            .session
            .exercises
            .iter()
            .find(|x| x.exercise_id == e.exercise_id)
            .unwrap();
        assert!(next.sets.iter().all(|x| x.values.load_kg == Some(load)));
        assert_eq!(s.get_plan().unwrap().routines[0].routine.version_count, 1);
        let d = v
            .details
            .iter()
            .find(|d| d.workout_exercise_id == next.id)
            .unwrap();
        assert_eq!(d.last_sets.len(), e.sets.len());
        assert!(d.target.is_some());
        // A new calendar entry for today was added for the routine.
        assert!(v.session.calendar_entry_id.is_some());

        let p = s.get_exercise_progress(&e.exercise_id, None).unwrap();
        assert_eq!(p.points.len(), 1);
        assert!(!p.enough_for_trend);
        let c = s
            .compare_exercise_periods(
                &e.exercise_id,
                Period {
                    from: "2026-12-01T00:00:00Z".into(),
                    to: "2026-12-08T00:00:00Z".into(),
                },
                Period {
                    from: "2026-12-08T00:00:00Z".into(),
                    to: "2026-12-15T00:00:00Z".into(),
                },
            )
            .unwrap();
        assert_eq!(c.first.sessions, 1);
        assert_eq!(c.second.sessions, 0);
        assert!(!c.conclusive);
        assert!(s
            .compare_exercise_periods(
                &e.exercise_id,
                Period {
                    from: "2026-12-08T00:00:00Z".into(),
                    to: "2026-12-01T00:00:00Z".into()
                },
                Period {
                    from: "2026-12-08T00:00:00Z".into(),
                    to: "2026-12-15T00:00:00Z".into()
                },
            )
            .is_err());
    }

    #[test]
    fn pounds_and_settings() {
        let (s, entry) = setup();
        let mut st = s.get_training_settings().unwrap();
        assert_eq!(st.weight_unit, WeightUnit::Kg);
        st.weight_unit = WeightUnit::Lb;
        st.equipment_increments
            .retain(|e| e.equipment != EquipmentKind::Dumbbell);
        st.equipment_increments.push(EquipmentIncrement {
            equipment: EquipmentKind::Dumbbell,
            increment_kg: 1.0,
        });
        let st = s.save_training_settings(st).unwrap();
        assert_eq!(st.weight_unit, WeightUnit::Lb);
        let bad = TrainingSettings {
            weight_unit: WeightUnit::Kg,
            equipment_increments: vec![EquipmentIncrement {
                equipment: EquipmentKind::Barbell,
                increment_kg: 0.1,
            }],
            exercise_increments: vec![],
        };
        assert!(s.save_training_settings(bad).is_err());
        let v = start(&s, entry, "2026-12-07T10:00:00Z");
        assert_eq!(v.unit, WeightUnit::Lb);
        let id = v.session.exercises[0].sets[0].id;
        let v = s
            .save_workout_set(
                id,
                SetInput {
                    load: Some(135.0),
                    unit: WeightUnit::Lb,
                    ..set(0.0, 5, 2)
                },
            )
            .unwrap();
        assert_eq!(v.session.exercises[0].sets[0].values.load_kg, Some(61.235));
    }

    #[test]
    fn closed_or_foreign_ids_are_rejected() {
        let (s, entry) = setup();
        assert!(s.save_workout_set(1, set(60.0, 10, 2)).is_err());
        let v = start(&s, entry, "2026-12-07T10:00:00Z");
        let id = v.session.exercises[0].sets[0].id;
        s.cancel_workout("2026-12-07T10:30:00Z").unwrap();
        assert!(s.save_workout_set(id, set(60.0, 10, 2)).is_err());
        assert!(s
            .list_workout_history(HistoryFilter {
                from: Some("ayer".into()),
                ..Default::default()
            })
            .is_err());
        assert!(s.get_exercise_progress("", None).is_err());
    }

    #[test]
    fn archived_custom_exercise_reads_as_unavailable_in_history() {
        let s = state_with_profile(GoalId::Hypertrophy, 5400);
        let custom = s
            .save_custom_exercise(
                None,
                crate::exercises::tests::custom(),
                "2026-12-07T08:00:00Z",
            )
            .unwrap();
        s.start_workout(StartWorkout::Free, TODAY, "2026-12-07T10:00:00Z")
            .unwrap();
        let v = s.add_workout_exercise(&custom.id).unwrap();
        assert!(v.details[0].available);
        let id = v.session.exercises[0].sets[0].id;
        s.complete_workout_set(id, set(40.0, 10, 2), "2026-12-07T10:05:00Z")
            .unwrap();
        let done = s.finish_workout(true, "2026-12-07T10:30:00Z").unwrap();
        s.set_custom_exercise_archived(custom.id.clone(), true, "2026-12-08T08:00:00Z")
            .unwrap();
        let v = s.get_workout(done.session_id).unwrap();
        assert_eq!(v.session.exercises[0].exercise_name, custom.name.es);
        assert!(!v.details[0].available);
    }

    #[test]
    fn non_ascii_instants_and_ids_are_validation_errors() {
        let (s, _) = setup();
        let err = s
            .list_workout_history(HistoryFilter {
                from: Some("2026-12-0ñT10:00:00Z".into()),
                ..Default::default()
            })
            .unwrap_err();
        assert_eq!(err.field.as_deref(), Some("from"));
        assert!(s.get_exercise_progress("Bench Press", None).is_err());
    }

    fn record_ids(s: &AppState) -> Vec<u32> {
        s.list_workout_history(HistoryFilter {
            limit: 50,
            ..Default::default()
        })
        .unwrap()
        .items
        .iter()
        .map(|w| w.id)
        .collect()
    }

    fn as_edit(v: &WorkoutView, load: f64) -> WorkoutRecordEdit {
        WorkoutRecordEdit {
            started_at: v.session.started_at.clone(),
            duration_s: v.session.duration_s.unwrap_or(60),
            note: v.session.note.clone(),
            exercises: v
                .session
                .exercises
                .iter()
                .map(|e| body_os_domain::workout::RecordExerciseEdit {
                    workout_exercise_id: e.id,
                    sets: e
                        .sets
                        .iter()
                        .map(|x| body_os_domain::workout::RecordSetEdit {
                            id: Some(x.id),
                            input: SetInput {
                                load: Some(load),
                                unit: WeightUnit::Kg,
                                reps: x.values.reps,
                                rir: x.values.rir,
                                ..SetInput::default()
                            },
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    #[test]
    fn edit_record_validates_and_marks_edited() {
        let (s, entry) = setup();
        start(&s, entry, "2026-12-07T10:00:00Z");
        complete_all(&s, 0, 100.0, 8, 2, 5);
        s.finish_workout(true, "2026-12-07T11:00:00Z").unwrap();
        let id = record_ids(&s)[0];
        let v = s.get_workout(id).unwrap();
        // Scenario "Valor inválido": RIR 12 rejects the whole edit.
        let mut bad = as_edit(&v, 10.0);
        bad.exercises[0].sets[0].input.rir = Some(12);
        let err = s
            .update_workout_record(id, bad, "2026-12-11T09:00:00Z")
            .unwrap_err();
        assert_eq!(err.field.as_deref(), Some("exercises.0.sets.0.rir"));
        assert_eq!(
            s.get_workout(id).unwrap().session.exercises[0].sets[0]
                .values
                .load_kg,
            Some(100.0)
        );
        let mut bad_instant = as_edit(&v, 10.0);
        bad_instant.started_at = "ayer".into();
        assert!(s
            .update_workout_record(id, bad_instant, "2026-12-11T09:00:00Z")
            .is_err());
        // Scenario "Corregir una carga".
        let after = s
            .update_workout_record(id, as_edit(&v, 10.0), "2026-12-11T09:00:00Z")
            .unwrap();
        assert!(after.session.exercises[0]
            .sets
            .iter()
            .all(|x| x.values.load_kg == Some(10.0)));
        assert_eq!(
            after.session.edited_at.as_deref(),
            Some("2026-12-11T09:00:00Z")
        );
        let page = s
            .list_workout_history(HistoryFilter {
                limit: 10,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            page.items[0].edited_at.as_deref(),
            Some("2026-12-11T09:00:00Z")
        );
        // The open session is edited from the workout screen, not here.
        start(
            &s,
            s.add_calendar_entry(
                NewCalendarEntry {
                    date: TODAY.into(),
                    kind: EntryKind::Strength,
                    routine_id: s.get_plan().unwrap().routines[0].routine.id.into(),
                    title: None,
                    planned_duration_s: None,
                    note: None,
                },
                "2026-12-07T12:00:00Z",
            )
            .unwrap()
            .id,
            "2026-12-07T12:00:00Z",
        );
        let open = s.get_active_workout().unwrap().unwrap();
        assert!(s
            .update_workout_record(open.session.id, as_edit(&open, 1.0), "2026-12-11T09:00:00Z")
            .is_err());
        assert!(s
            .delete_workout_record(open.session.id, "2026-12-11T09:00:00Z")
            .is_err());
        assert!(s
            .delete_workout_record(999, "2026-12-11T09:00:00Z")
            .is_err());
    }

    #[test]
    fn delete_record_reopens_entry_and_drops_target() {
        let (s, entry) = setup();
        let v = start(&s, entry, "2026-12-07T10:00:00Z");
        complete_all(&s, 0, 60.0, 12, 3, 5);
        let ex = v.session.exercises[0].id;
        s.decide_progression(
            ex,
            DecisionKind::Accepted,
            Some(62.5),
            WeightUnit::Kg,
            vec![10, 10, 10],
            "2026-12-07T10:30:00Z",
        )
        .unwrap();
        s.finish_workout(true, "2026-12-07T11:00:00Z").unwrap();
        let squat = v.session.exercises[0].exercise_id.clone();
        assert!(s.db().unwrap().exercise_target(&squat).unwrap().is_some());
        let id = record_ids(&s)[0];
        s.delete_workout_record(id, "2026-12-11T09:00:00Z").unwrap();
        assert!(record_ids(&s).is_empty());
        assert!(s.get_workout(id).is_err());
        assert!(s.db().unwrap().exercise_target(&squat).unwrap().is_none());
        let e = s.db().unwrap().calendar_entry(entry).unwrap().unwrap();
        assert_eq!(e.status, EntryStatus::Pending);
        // The entry can be started again.
        start(&s, entry, "2026-12-11T10:00:00Z");
    }

    #[test]
    fn derived_data_follow_edit_and_delete_but_saved_reports_do_not() {
        use crate::dashboard::tests::train;
        use body_os_domain::dashboard::PeriodKind;
        use body_os_domain::exercise::{SelectionEntry, SelectionRole};
        const NOW: &str = "2026-12-10T12:00:00Z";
        let s = state_with_profile(GoalId::Strength, 5400);
        s.set_muscle_exercises(
            "pectoralis-major".into(),
            vec![SelectionEntry {
                exercise_id: "barbell-bench-press".into(),
                role: SelectionRole::Reference,
                alternative_for: None,
            }],
            NOW,
        )
        .unwrap();
        for (i, load) in [80.0, 82.5, 85.0, 87.5].iter().enumerate() {
            train(
                &s,
                &format!("2026-11-{:02}", 9 + i * 7),
                "barbell-bench-press",
                *load,
                3,
            );
        }
        let saved = s
            .generate_monthly_report("2026-11", "2026-12-10", 60, NOW)
            .unwrap();
        let before = s.get_report(saved.id).unwrap();
        assert_eq!(before.summary.training.sessions, 4);
        let progress = |s: &AppState| {
            s.get_exercise_progress("barbell-bench-press", None)
                .unwrap()
        };
        let best = |s: &AppState| {
            progress(s)
                .points
                .iter()
                .filter_map(|p| p.e1rm_kg)
                .fold(0.0, f64::max)
        };
        let top = best(&s);
        assert!(top > 90.0);

        // Scenario "e1RM tras corregir": the heaviest session becomes 10 kg.
        let last = record_ids(&s)[0];
        let v = s.get_workout(last).unwrap();
        s.update_workout_record(last, as_edit(&v, 10.0), NOW)
            .unwrap();
        assert!(best(&s) < top);
        let card = |s: &AppState| {
            s.get_dashboard(PeriodKind::ThreeMonths, false, "2026-12-10", 60, NOW)
                .unwrap()
                .dimensions
                .iter()
                .flat_map(|d| &d.subdimensions)
                .flat_map(|x| &x.cards)
                .find(|c| c.key == "training:barbell-bench-press")
                .cloned()
                .unwrap()
        };
        let c = card(&s);
        assert_eq!(c.points.len(), 4);
        assert!(c.points.iter().all(|p| p.value < top));

        // Delete the first session: one point less everywhere.
        let first = *record_ids(&s).last().unwrap();
        s.delete_workout_record(first, NOW).unwrap();
        assert_eq!(progress(&s).points.len(), 3);
        assert_eq!(card(&s).points.len(), 3);
        let recs = s.get_recommendations("2026-12-10", 60, NOW).unwrap();
        // Recommendations are rebuilt from the remaining records: none cites the deleted one.
        assert!(!serde_json::to_string(&recs)
            .unwrap()
            .contains(&format!("\"session_id\":{first}")));

        // Scenario "Informe estable": the saved report keeps its numbers; a new one does not.
        assert_eq!(s.get_report(saved.id).unwrap(), before);
        let again = s
            .generate_monthly_report("2026-11", "2026-12-10", 60, NOW)
            .unwrap();
        assert_eq!(s.get_report(again.id).unwrap().summary.training.sessions, 3);
    }
}
