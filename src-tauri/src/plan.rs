//! Training plan commands: generate Workout A/B from the selection, edit routines
//! (every save is a new version), variants and extra routines, weekly volume and
//! plan settings. Rules live in `body_os_domain::{plan, volume}`.

use std::collections::HashSet;

use body_os_domain::calendar::{propose_strength_days, EntryKind, EntryStatus, PatternSlot};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::exercise::{ExerciseLookup, Library};
use body_os_domain::plan::{
    effective_goal, flexibility_prescription, generate_plan, item_prescription, role_without_slot,
    session_duration_s, slot_alternatives, slot_spec, validate_name, validate_version, EmptySlot,
    GeneratedPlan, ItemPrescription, PlanContext, RoutineItem, RoutineKind, RoutineSummary,
    RoutineVersion, RoutineVersionInput, MAX_ITEMS, TARGET_DURATION_MAX_S, TARGET_DURATION_MIN_S,
};
use body_os_domain::profile::{GoalId, UserProfile};
use body_os_domain::volume::{validate_factor, weekly_volume, VolumeBasis, WeeklyVolume};
use body_os_domain::ValidationError;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::commands::{now_utc, AppState};
use crate::error::AppError;

/// One routine as the plan screen shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RoutineView {
    pub routine: RoutineSummary,
    pub estimated_duration_s: u32,
    /// Estimate above the profile's maximum session length: warn, never trim.
    pub exceeds_max_duration: bool,
    /// Default prescription with its bases, parallel to `routine.current.items`.
    pub suggestions: Vec<ItemPrescription>,
    /// Up to three compatible alternatives per item (slot items only).
    pub alternatives: Vec<Vec<String>>,
    /// Slots of A or B the plan could not fill, with the reason.
    pub empty_slots: Vec<EmptySlot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PlanOverview {
    pub goal: GoalId,
    pub max_session_duration_s: u32,
    pub preferred_session_duration_s: u32,
    pub routines: Vec<RoutineView>,
    /// Selected exercises that are in no routine.
    pub unused_exercises: Vec<String>,
    /// Health notes (referral, minors) to show before training.
    pub notes: Vec<String>,
    /// Routines taken out of the list, which can be recovered.
    pub archived: Vec<ArchivedRoutine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ArchivedRoutine {
    pub id: u32,
    pub name: String,
}

/// New routine: a variant or copy of another one, or from scratch with its exercises.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct NewRoutineInput {
    pub name: String,
    pub copy_of: Option<u32>,
    /// With `copy_of`: link it as a variant (A2) instead of an independent copy.
    pub as_variant: bool,
    /// Without `copy_of`: the exercises of the routine, in order.
    pub items: Vec<RoutineItem>,
    /// Without `copy_of`: `None` takes the preferred session length of the profile.
    pub target_duration_s: Option<u32>,
}

fn no_profile() -> AppError {
    ValidationError::new("profile", "Completa tu perfil antes de generar el plan.").into()
}

impl AppState {
    pub(crate) fn profile(&self) -> Result<UserProfile, AppError> {
        self.db()?.get_profile()?.ok_or_else(no_profile)
    }

    fn with_ctx<T>(
        &self,
        f: impl FnOnce(&PlanContext<'_>, &UserProfile) -> T,
    ) -> Result<T, AppError> {
        let profile = self.profile()?;
        let custom = self.custom_exercises()?;
        let lib = Library {
            catalog: self.catalog_ex(),
            custom: &custom,
        };
        let selection = self.db()?.get_active_exercise_selection()?;
        let (goal, notes) = effective_goal(profile.primary_goal, profile.age_years);
        let ctx = PlanContext {
            library: &lib,
            selection: &selection,
            equipment: &profile.equipment,
            experience: profile.training_experience,
            goal,
            target_duration_s: profile
                .preferred_session_duration_s
                .clamp(TARGET_DURATION_MIN_S, TARGET_DURATION_MAX_S),
            notes,
        };
        Ok(f(&ctx, &profile))
    }

    pub fn preview_training_plan(&self) -> Result<GeneratedPlan, AppError> {
        self.with_ctx(|ctx, _| generate_plan(ctx))
    }

    /// Saves the generated A and B (new versions if they exist, archived or not) and, when there is no
    /// weekly pattern yet, proposes one alternating A and B on spaced available days.
    pub fn apply_training_plan(&self, today: &str, now: &str) -> Result<PlanOverview, AppError> {
        let today = CivilDate::parse_field(today, "today")?;
        let (plan, days) =
            self.with_ctx(|ctx, p| (generate_plan(ctx), propose_strength_days(&p.available_days)))?;
        let db = self.db()?;
        let mut ids = Vec::new();
        for draft in &plan.routines {
            if draft.items.is_empty() {
                continue;
            }
            let existing = db.routine_by_kind(draft.kind)?;
            let input = RoutineVersionInput {
                routine_id: existing.unwrap_or(0),
                name: draft.name.clone(),
                target_duration_s: draft.target_duration_s,
                items: draft.items.clone(),
                note: Some("Generada desde tu selección de ejercicios.".into()),
            };
            match existing {
                Some(id) => {
                    db.save_routine_version(&input, plan.goal, now)?;
                    db.set_routine_archived(id, false, now)?;
                    ids.push((draft.kind, id));
                }
                None => ids.push((
                    draft.kind,
                    db.create_routine(draft.kind, None, &input, plan.goal, now)?,
                )),
            }
        }
        if db.weekly_pattern()?.is_empty() {
            // A, B and, with a third day, A again. A missing routine leaves its day free.
            let pattern: Vec<PatternSlot> = days
                .iter()
                .zip([RoutineKind::A, RoutineKind::B, RoutineKind::A])
                .filter_map(|(day, kind)| {
                    let (_, id) = ids.iter().find(|(k, _)| *k == kind)?;
                    Some(PatternSlot {
                        weekday: *day,
                        kind: EntryKind::Strength,
                        routine_id: Some(*id),
                        title: None,
                        duration_s: None,
                    })
                })
                .collect();
            db.save_weekly_pattern(&pattern, today, now)?;
        }
        self.get_plan()
    }

    pub fn get_plan(&self) -> Result<PlanOverview, AppError> {
        let (gone, routines): (Vec<_>, Vec<_>) = self
            .db()?
            .list_routines(true)?
            .into_iter()
            .partition(|r| r.archived);
        let archived = gone
            .into_iter()
            .map(|r| ArchivedRoutine {
                id: r.id,
                name: r.current.name,
            })
            .collect();
        self.with_ctx(|ctx, profile| {
            let fresh = generate_plan(ctx);
            let in_plan: HashSet<String> = routines
                .iter()
                .flat_map(|r| r.current.items.iter().map(|i| i.exercise_id.clone()))
                .collect();
            let views: Vec<RoutineView> = routines
                .into_iter()
                .map(|r| {
                    let items = &r.current.items;
                    let estimate = session_duration_s(items, ctx.library);
                    let ids: Vec<String> = items.iter().map(|i| i.exercise_id.clone()).collect();
                    let suggestions = items
                        .iter()
                        .filter_map(|i| {
                            let e = ctx.library.exercise(&i.exercise_id)?;
                            let role = i.slot.map_or(role_without_slot(e), |s| slot_spec(s).role);
                            Some(
                                flexibility_prescription(i, e)
                                    .unwrap_or_else(|| item_prescription(r.current.goal, e, role)),
                            )
                        })
                        .collect::<Vec<_>>();
                    let alternatives = items
                        .iter()
                        .map(|i| {
                            i.slot
                                .map(|s| slot_alternatives(ctx, s, &ids))
                                .unwrap_or_default()
                        })
                        .collect();
                    RoutineView {
                        exceeds_max_duration: estimate > profile.max_session_duration_s,
                        estimated_duration_s: estimate,
                        // Retired exercises have no suggestion: keep vectors parallel.
                        suggestions: if suggestions.len() == items.len() {
                            suggestions
                        } else {
                            Vec::new()
                        },
                        alternatives,
                        empty_slots: fresh
                            .routines
                            .iter()
                            .filter(|d| d.kind == r.kind)
                            .flat_map(|d| &d.empty_slots)
                            .filter(|s| !items.iter().any(|i| i.slot == Some(s.slot)))
                            .cloned()
                            .collect(),
                        routine: r,
                    }
                })
                .collect();
            // A strength routine brings its warning whatever the goal of the profile is.
            let mut notes = ctx.notes.clone();
            for v in &views {
                for note in effective_goal(v.routine.current.goal, profile.age_years).1 {
                    if !notes.contains(&note) {
                        notes.push(note);
                    }
                }
            }
            PlanOverview {
                goal: profile.primary_goal,
                max_session_duration_s: profile.max_session_duration_s,
                preferred_session_duration_s: profile.preferred_session_duration_s,
                routines: views,
                unused_exercises: fresh
                    .unused_exercises
                    .into_iter()
                    .filter(|id| !in_plan.contains(id))
                    .collect(),
                notes,
                archived,
            }
        })
    }

    fn routine_or_err(&self, id: u32) -> Result<RoutineSummary, AppError> {
        self.db()?
            .routine(id)?
            .ok_or_else(|| ValidationError::new("routine_id", "La rutina no existe.").into())
    }

    /// Archived routines are read-only: restore them before editing or copying.
    fn active_routine_or_err(&self, id: u32) -> Result<RoutineSummary, AppError> {
        let r = self.routine_or_err(id)?;
        if r.archived {
            return Err(ValidationError::new(
                "routine_id",
                "La rutina está archivada; recupérala antes de editarla o copiarla.",
            )
            .into());
        }
        Ok(r)
    }

    pub fn save_routine_version(
        &self,
        input: RoutineVersionInput,
        now: &str,
    ) -> Result<PlanOverview, AppError> {
        let current = self.active_routine_or_err(input.routine_id)?;
        let previous: Vec<String> = current
            .current
            .items
            .iter()
            .map(|i| i.exercise_id.clone())
            .collect();
        let custom = self.custom_exercises()?;
        let lib = Library {
            catalog: self.catalog_ex(),
            custom: &custom,
        };
        let input = validate_version(input, &previous, &lib)?;
        self.db()?
            .save_routine_version(&input, current.current.goal, now)?;
        self.get_plan()
    }

    /// Default dose of the exercises for a routine of the user, in the same order.
    pub fn suggest_routine_items(
        &self,
        exercise_ids: Vec<String>,
    ) -> Result<Vec<RoutineItem>, AppError> {
        if exercise_ids.len() > MAX_ITEMS {
            return Err(ValidationError::new(
                "exercise_ids",
                format!("Una rutina admite como máximo {MAX_ITEMS} ejercicios."),
            )
            .into());
        }
        self.with_ctx(|ctx, _| {
            exercise_ids
                .iter()
                .map(|id| {
                    let e = ctx
                        .library
                        .exercise(id)
                        .filter(|e| !e.is_hidden())
                        .ok_or_else(|| {
                            ValidationError::new(
                                "exercise_ids",
                                "Ese ejercicio no existe en la biblioteca.",
                            )
                        })?;
                    Ok(item_prescription(ctx.goal, e, role_without_slot(e))
                        .into_item(id, None, false))
                })
                .collect()
        })?
    }

    pub fn get_routine_versions(&self, routine_id: u32) -> Result<Vec<RoutineVersion>, AppError> {
        self.routine_or_err(routine_id)?;
        Ok(self.db()?.routine_versions(routine_id)?)
    }

    pub fn create_routine(
        &self,
        input: NewRoutineInput,
        now: &str,
    ) -> Result<PlanOverview, AppError> {
        let name = validate_name(&input.name)?;
        let profile = self.profile()?;
        let custom = self.custom_exercises()?;
        let lib = Library {
            catalog: self.catalog_ex(),
            custom: &custom,
        };
        let (items, target, goal, variant_of) = match input.copy_of {
            Some(id) => {
                let src = self.active_routine_or_err(id)?;
                let variant_of = input.as_variant.then_some(src.variant_of.unwrap_or(id));
                (
                    src.current.items,
                    src.current.target_duration_s,
                    src.current.goal,
                    variant_of,
                )
            }
            None => (
                input.items,
                input.target_duration_s.unwrap_or(
                    profile
                        .preferred_session_duration_s
                        .clamp(TARGET_DURATION_MIN_S, TARGET_DURATION_MAX_S),
                ),
                // The one the doses were calculated with: minors have their own.
                effective_goal(profile.primary_goal, profile.age_years).0,
                None,
            ),
        };
        let version = validate_version(
            RoutineVersionInput {
                routine_id: 0,
                name,
                target_duration_s: target,
                items,
                note: None,
            },
            &[],
            &lib,
        )?;
        self.db()?
            .create_routine(RoutineKind::Extra, variant_of, &version, goal, now)?;
        self.get_plan()
    }

    /// Archiving keeps history and completed sessions, and takes the routine out of
    /// the weekly pattern and its future pattern sessions.
    pub fn set_routine_archived(
        &self,
        id: u32,
        archived: bool,
        today: &str,
        now: &str,
    ) -> Result<PlanOverview, AppError> {
        let today = CivilDate::parse_field(today, "today")?;
        self.routine_or_err(id)?;
        let db = self.db()?;
        db.set_routine_archived(id, archived, now)?;
        if archived {
            db.remove_routine_from_pattern(id, today)?;
        }
        self.get_plan()
    }

    /// Planned volume of the week starting on `week_start`'s Monday.
    pub fn get_weekly_volume(&self, week_start: &str) -> Result<WeeklyVolume, AppError> {
        let start = CivilDate::parse_field(week_start, "week_start")?.week_start();
        let db = self.db()?;
        let entries = db.calendar_entries(start, start.add_days(7))?;
        let mut sets: Vec<(String, u32)> = Vec::new();
        let mut push = |items: &[RoutineItem]| {
            sets.extend(items.iter().map(|i| (i.exercise_id.clone(), i.sets)))
        };
        let strength: Vec<_> = entries
            .iter()
            .filter(|e| e.kind == EntryKind::Strength && e.status != EntryStatus::Skipped)
            .collect();
        let basis = if strength.is_empty() {
            VolumeBasis::Template
        } else {
            VolumeBasis::Scheduled
        };
        if strength.is_empty() {
            let pattern = db.weekly_pattern()?;
            let mut routine_ids: Vec<u32> = pattern.iter().filter_map(|p| p.routine_id).collect();
            if routine_ids.is_empty() {
                routine_ids = db
                    .list_routines(false)?
                    .iter()
                    .filter(|r| r.kind != RoutineKind::Extra)
                    .map(|r| r.id)
                    .collect();
            }
            routine_ids.sort_unstable();
            routine_ids.dedup();
            for id in routine_ids {
                if let Some(r) = db.routine(id)?.filter(|r| !r.archived) {
                    push(&r.current.items);
                }
            }
        } else {
            let mut own = db.entry_routines()?;
            for e in strength {
                let items = match (e.routine_version_id, e.routine_id) {
                    _ if own.contains_key(&e.id) => own.remove(&e.id),
                    (Some(v), _) => db.routine_version(v)?.map(|v| v.items),
                    (None, Some(r)) => db.routine(r)?.map(|r| r.current.items),
                    _ => None,
                };
                push(&items.unwrap_or_default());
            }
        }
        let custom = self.custom_exercises()?;
        let lib = Library {
            catalog: self.catalog_ex(),
            custom: &custom,
        };
        let hypertrophy = db
            .get_profile()?
            .is_some_and(|p| p.primary_goal == GoalId::Hypertrophy);
        Ok(weekly_volume(
            &start.to_string(),
            basis,
            &sets,
            &lib,
            self.catalog,
            db.indirect_factor()?,
            hypertrophy,
        ))
    }

    pub fn save_plan_settings(&self, indirect_factor: f64) -> Result<f64, AppError> {
        let f = validate_factor(indirect_factor)?;
        self.db()?.set_indirect_factor(f)?;
        Ok(f)
    }
}

#[tauri::command]
pub fn preview_training_plan(state: State<'_, AppState>) -> Result<GeneratedPlan, AppError> {
    state.preview_training_plan()
}

#[tauri::command]
pub fn apply_training_plan(
    state: State<'_, AppState>,
    today: String,
) -> Result<PlanOverview, AppError> {
    let now = now_utc();
    CivilDate::parse_local_today(&today, &now)?;
    state.apply_training_plan(&today, &now)
}

#[tauri::command]
pub fn get_plan(state: State<'_, AppState>) -> Result<PlanOverview, AppError> {
    state.get_plan()
}

#[tauri::command]
pub fn save_routine_version(
    state: State<'_, AppState>,
    input: RoutineVersionInput,
) -> Result<PlanOverview, AppError> {
    state.save_routine_version(input, &now_utc())
}

#[tauri::command]
pub fn suggest_routine_items(
    state: State<'_, AppState>,
    exercise_ids: Vec<String>,
) -> Result<Vec<RoutineItem>, AppError> {
    state.suggest_routine_items(exercise_ids)
}

#[tauri::command]
pub fn get_routine_versions(
    state: State<'_, AppState>,
    routine_id: u32,
) -> Result<Vec<RoutineVersion>, AppError> {
    state.get_routine_versions(routine_id)
}

#[tauri::command]
pub fn create_routine(
    state: State<'_, AppState>,
    input: NewRoutineInput,
) -> Result<PlanOverview, AppError> {
    state.create_routine(input, &now_utc())
}

#[tauri::command]
pub fn set_routine_archived(
    state: State<'_, AppState>,
    routine_id: u32,
    archived: bool,
    today: String,
) -> Result<PlanOverview, AppError> {
    let now = now_utc();
    CivilDate::parse_local_today(&today, &now)?;
    state.set_routine_archived(routine_id, archived, &today, &now)
}

#[tauri::command]
pub fn get_weekly_volume(
    state: State<'_, AppState>,
    week_start: String,
) -> Result<WeeklyVolume, AppError> {
    state.get_weekly_volume(&week_start)
}

#[tauri::command]
pub fn save_plan_settings(
    state: State<'_, AppState>,
    indirect_factor: f64,
) -> Result<f64, AppError> {
    state.save_plan_settings(indirect_factor)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use body_os_domain::exercise::{SelectionEntry, SelectionRole};
    use body_os_domain::profile::{EquipmentId, TrainingExperience, UserProfileInput, Weekday};
    use body_os_storage::Db;

    pub(crate) fn state_with_profile(goal: GoalId, max_s: u32) -> AppState {
        let days = [Weekday::Monday, Weekday::Wednesday, Weekday::Thursday];
        state_with_days(goal, max_s, &days)
    }

    /// The plan can be created without its preview: the health notes and what was left
    /// out travel with the plan itself.
    #[test]
    fn plan_carries_health_notes_gaps_and_unused_exercises() {
        let minor = state_with_age(GoalId::Strength, 5400, &[Weekday::Monday], 16);
        let plan = minor.apply_training_plan("2026-12-07", "t1").unwrap();
        assert!(plan.notes[0].contains("menor de 18"));
        assert_eq!(minor.get_plan().unwrap().notes, plan.notes);

        let s = state_with_profile(GoalId::Hypertrophy, 5400);
        s.set_muscle_exercises(
            "forearm-flexors".into(),
            vec![SelectionEntry {
                exercise_id: "wrist-curl".into(),
                role: SelectionRole::Reference,
                alternative_for: None,
            }],
            "t0",
        )
        .unwrap();
        let plan = s.apply_training_plan("2026-12-07", "t1").unwrap();
        assert!(plan.notes.is_empty());
        assert_eq!(plan.unused_exercises, vec!["wrist-curl"]);
        let preview = s.preview_training_plan().unwrap();
        for (view, draft) in plan.routines.iter().zip(&preview.routines) {
            assert_eq!(view.empty_slots, draft.empty_slots);
        }
    }

    fn state_with_days(goal: GoalId, max_s: u32, days: &[Weekday]) -> AppState {
        state_with_age(goal, max_s, days, 34)
    }

    pub(crate) fn state_with_age(
        goal: GoalId,
        max_s: u32,
        days: &[Weekday],
        age_years: u8,
    ) -> AppState {
        let s = AppState::new(Db::open_in_memory());
        s.save_user_profile(
            UserProfileInput {
                display_name: "Alex".into(),
                age_years,
                sex: None,
                height_m: 1.78,
                body_mass_kg: 74.5,
                waist_circumference_m: None,
                training_experience: TrainingExperience::Intermediate,
                equipment: vec![EquipmentId::FullGym],
                goals: vec![goal],
                primary_goal: goal,
                available_days: days.to_vec(),
                preferred_session_duration_s: max_s.min(3600),
                max_session_duration_s: max_s,
            },
            "t0",
        )
        .unwrap();
        for (m, e) in [
            ("pectoralis-major", "barbell-bench-press"),
            ("latissimus-dorsi", "pull-up"),
            ("quadriceps", "barbell-back-squat"),
            ("hamstrings", "lying-leg-curl"),
            ("gastrocnemius", "standing-calf-raise"),
        ] {
            s.set_muscle_exercises(
                m.into(),
                vec![SelectionEntry {
                    exercise_id: e.into(),
                    role: SelectionRole::Reference,
                    alternative_for: None,
                }],
                "t0",
            )
            .unwrap();
        }
        s
    }

    #[test]
    fn plan_needs_a_profile() {
        let s = AppState::new(Db::open_in_memory());
        assert_eq!(
            s.preview_training_plan().unwrap_err().field.as_deref(),
            Some("profile")
        );
    }

    #[test]
    fn apply_creates_a_b_and_pattern_and_regenerating_adds_versions() {
        let s = state_with_profile(GoalId::Strength, 5400);
        let preview = s.preview_training_plan().unwrap();
        assert_eq!(preview.routines.len(), 2);
        let plan = s.apply_training_plan("2026-12-07", "t1").unwrap();
        assert_eq!(plan.routines.len(), 2);
        let a = &plan.routines[0];
        assert_eq!(a.routine.kind, RoutineKind::A);
        assert_eq!(a.suggestions.len(), a.routine.current.items.len());
        let squat = a
            .routine
            .current
            .items
            .iter()
            .find(|i| i.exercise_id == "barbell-back-squat")
            .unwrap();
        assert_eq!(squat.load_intent.as_deref(), Some("≥80 % 1RM"));
        // Pattern proposed on Monday and Thursday.
        let cal = s
            .get_calendar("2026-12-07", "2026-12-14", "2026-12-07", "t")
            .unwrap();
        let days: Vec<&str> = cal.entries.iter().map(|e| e.date.as_str()).collect();
        assert_eq!(days, vec!["2026-12-07", "2026-12-10"]);
        assert_eq!(cal.weeks[0].strength_planned, 2);
        // Regenerate: new version, old one kept.
        let plan = s.apply_training_plan("2026-12-07", "t2").unwrap();
        assert_eq!(plan.routines[0].routine.version_count, 2);
        assert_eq!(
            s.get_routine_versions(plan.routines[0].routine.id)
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn editing_saves_a_validated_new_version() {
        let s = state_with_profile(GoalId::Hypertrophy, 5400);
        let plan = s.apply_training_plan("2026-12-07", "t1").unwrap();
        let a = &plan.routines[0].routine;
        let mut items = a.current.items.clone();
        let bench = items
            .iter()
            .position(|i| i.exercise_id == "barbell-bench-press")
            .unwrap();
        items[bench].sets = 4;
        items[bench].rir_target = Some(2);
        let moved = items.remove(bench);
        items.insert(0, moved);
        let input = RoutineVersionInput {
            routine_id: a.id,
            name: a.current.name.clone(),
            target_duration_s: 3600,
            items: items.clone(),
            note: None,
        };
        let plan = s.save_routine_version(input.clone(), "t2").unwrap();
        let cur = &plan.routines[0].routine.current;
        assert_eq!(
            (cur.items[0].exercise_id.as_str(), cur.items[0].sets),
            ("barbell-bench-press", 4)
        );
        let mut bad = input;
        bad.items[0].sets = 0;
        assert!(s.save_routine_version(bad, "t3").is_err());
        assert_eq!(s.get_routine_versions(a.id).unwrap().len(), 2);
    }

    #[test]
    fn suggested_items_take_the_dose_of_each_kind() {
        let s = state_with_profile(GoalId::Strength, 5400);
        let one = |id: &str| s.suggest_routine_items(vec![id.into()]);
        let jump = one("box-jump").unwrap().remove(0);
        assert!(jump.sets * jump.reps.unwrap().max <= 24);
        assert_eq!((jump.rir_target, jump.load_intent), (None, None));
        let stretch = one("standing-quadriceps-stretch").unwrap().remove(0);
        assert!(stretch.sets * stretch.duration_s.unwrap().max <= 60);
        assert_eq!(stretch.reps, None);
        let lift = one("barbell-back-squat").unwrap().remove(0);
        assert_eq!(lift.load_intent.as_deref(), Some("≥80 % 1RM"));
        assert_eq!((lift.slot, lift.proposed), (None, false));
        assert_eq!(one("x").unwrap_err().field.as_deref(), Some("exercise_ids"));
        let many = vec!["box-jump".to_string(); MAX_ITEMS + 1];
        assert!(s.suggest_routine_items(many).is_err());
    }

    #[test]
    fn long_session_warns_without_trimming() {
        let s = state_with_profile(GoalId::Strength, 1800);
        let plan = s.apply_training_plan("2026-12-07", "t1").unwrap();
        let a = &plan.routines[0];
        assert!(a.exceeds_max_duration);
        assert!(a.estimated_duration_s > 1800);
        assert_eq!(a.routine.current.items.len(), 5);
    }

    /// A minor with a strength goal sees the bases of the general-health dose it got.
    #[test]
    fn an_own_routine_of_a_minor_keeps_the_effective_goal() {
        let s = state_with_age(GoalId::Strength, 5400, &[Weekday::Monday], 16);
        let items = s
            .suggest_routine_items(vec!["barbell-back-squat".into()])
            .unwrap();
        let input = NewRoutineInput {
            name: "Pierna".into(),
            copy_of: None,
            as_variant: false,
            items,
            target_duration_s: Some(1800),
        };
        let plan = s.create_routine(input, "t").unwrap();
        let own = &plan.routines[0];
        assert_ne!(own.routine.current.goal, GoalId::Strength);
        assert!(!own.suggestions[0]
            .bases
            .iter()
            .any(|b| b.text.contains("80 %")));
        assert_eq!(own.routine.current.target_duration_s, 1800);
    }

    /// Removed routines are listed and can be recovered; proposing A and B again
    /// brings back the removed one with a new version instead of a second B.
    #[test]
    fn removed_routines_are_listed_and_reused() {
        let s = state_with_profile(GoalId::Strength, 5400);
        let plan = s.apply_training_plan("2026-12-07", "t1").unwrap();
        let b = plan.routines[1].routine.id;
        let plan = s.set_routine_archived(b, true, "2026-12-07", "t2").unwrap();
        assert_eq!(plan.routines.len(), 1);
        assert_eq!(plan.archived.len(), 1);
        assert_eq!(plan.archived[0].id, b);
        let plan = s.apply_training_plan("2026-12-07", "t3").unwrap();
        assert!(plan.archived.is_empty());
        assert_eq!(plan.routines.len(), 2);
        assert_eq!(plan.routines[1].routine.id, b);
        assert_eq!(plan.routines[1].routine.version_count, 2);
    }

    #[test]
    fn variants_and_extra_routines() {
        let s = state_with_profile(GoalId::Strength, 5400);
        let plan = s.apply_training_plan("2026-12-07", "t1").unwrap();
        let a = plan.routines[0].routine.id;
        let plan = s
            .create_routine(
                NewRoutineInput {
                    name: "Workout A2".into(),
                    copy_of: Some(a),
                    as_variant: true,
                    items: vec![],
                    target_duration_s: None,
                },
                "t2",
            )
            .unwrap();
        let a2 = plan
            .routines
            .iter()
            .find(|r| r.routine.current.name == "Workout A2")
            .unwrap();
        assert_eq!(a2.routine.variant_of, Some(a));
        let plan = s
            .create_routine(
                NewRoutineInput {
                    name: "Brazos".into(),
                    copy_of: None,
                    as_variant: false,
                    items: s
                        .suggest_routine_items(vec!["barbell-curl".into(), "box-jump".into()])
                        .unwrap(),
                    target_duration_s: None,
                },
                "t3",
            )
            .unwrap();
        assert_eq!(plan.routines.len(), 4);
        let own = &plan.routines[3].routine.current;
        let ids: Vec<_> = own.items.iter().map(|i| i.exercise_id.as_str()).collect();
        assert_eq!(ids, ["barbell-curl", "box-jump"]);
        assert!(s
            .create_routine(
                NewRoutineInput {
                    name: "X".into(),
                    copy_of: None,
                    as_variant: false,
                    items: vec![],
                    target_duration_s: None,
                },
                "t"
            )
            .is_err());
        // A variant can change an exercise without touching the original.
        let mut items = a2.routine.current.items.clone();
        items[0].exercise_id = "dumbbell-bench-press".into();
        let plan = s
            .save_routine_version(
                RoutineVersionInput {
                    routine_id: a2.routine.id,
                    name: "Workout A2".into(),
                    target_duration_s: a2.routine.current.target_duration_s,
                    items,
                    note: None,
                },
                "t3",
            )
            .unwrap();
        let by_id = |id: u32| {
            plan.routines
                .iter()
                .find(|r| r.routine.id == id)
                .unwrap()
                .routine
                .current
                .items[0]
                .exercise_id
                .clone()
        };
        assert_eq!(by_id(a2.routine.id), "dumbbell-bench-press");
        assert_ne!(by_id(a), "dumbbell-bench-press");

        let plan = s
            .set_routine_archived(a2.routine.id, true, "2026-12-07", "t4")
            .unwrap();
        assert_eq!(plan.routines.len(), 3);
        // Archived routines are read-only and cannot be copied.
        let input = RoutineVersionInput {
            routine_id: a2.routine.id,
            name: "Workout A2".into(),
            target_duration_s: 3600,
            items: a2.routine.current.items.clone(),
            note: None,
        };
        assert!(s.save_routine_version(input, "t5").is_err());
        assert!(s
            .create_routine(
                NewRoutineInput {
                    name: "Copia".into(),
                    copy_of: Some(a2.routine.id),
                    as_variant: false,
                    items: vec![],
                    target_duration_s: None,
                },
                "t5"
            )
            .is_err());
    }

    #[test]
    fn archiving_leaves_the_pattern_and_keeps_completed_sessions() {
        let s = state_with_profile(GoalId::Strength, 5400);
        let plan = s.apply_training_plan("2026-12-07", "t1").unwrap();
        let a = plan
            .routines
            .iter()
            .find(|r| r.routine.kind == RoutineKind::A)
            .unwrap()
            .routine
            .id;
        let db = s.db().unwrap();
        let d = |x: &str| CivilDate::parse(x).unwrap();
        let first = db
            .calendar_entries(d("2026-12-07"), d("2026-12-14"))
            .unwrap()
            .into_iter()
            .find(|e| e.routine_id == Some(a))
            .unwrap();
        db.set_calendar_status(first.id, EntryStatus::Completed, "t2")
            .unwrap();
        s.set_routine_archived(a, true, "2026-12-14", "t3").unwrap();
        assert!(db
            .weekly_pattern()
            .unwrap()
            .iter()
            .all(|p| p.routine_id != Some(a)));
        let of_a: Vec<_> = db
            .calendar_entries(d("2026-12-07"), d("2027-04-01"))
            .unwrap()
            .into_iter()
            .filter(|e| e.routine_id == Some(a))
            .collect();
        assert_eq!(of_a.len(), 1);
        assert_eq!(of_a[0].status, EntryStatus::Completed);
    }

    #[test]
    fn pattern_days_follow_routine_kind_and_screening_note() {
        let s = state_with_profile(GoalId::Strength, 5400);
        let plan = s.apply_training_plan("2026-12-07", "t1").unwrap();
        let pattern = s.db().unwrap().weekly_pattern().unwrap();
        let id_of = |k: RoutineKind| {
            plan.routines
                .iter()
                .find(|r| r.routine.kind == k)
                .unwrap()
                .routine
                .id
        };
        let profile = s.db().unwrap().get_profile().unwrap().unwrap();
        let days = propose_strength_days(&profile.available_days);
        let slots: Vec<_> = pattern.iter().map(|p| (p.weekday, p.routine_id)).collect();
        let (a, b) = (id_of(RoutineKind::A), id_of(RoutineKind::B));
        let expected: Vec<_> = days
            .iter()
            .copied()
            .zip([Some(a), Some(b), Some(a)])
            .collect();
        assert_eq!(slots, expected);
        // Adults with a strength goal get the screening note in the preview.
        let preview = s.preview_training_plan().unwrap();
        assert_eq!(preview.goal, GoalId::Strength);
        assert!(!preview.notes.is_empty());
    }

    #[test]
    fn three_spaced_days_alternate_a_and_b() {
        let days = [Weekday::Monday, Weekday::Wednesday, Weekday::Friday];
        let s = state_with_days(GoalId::Hypertrophy, 5400, &days);
        s.apply_training_plan("2026-12-07", "t1").unwrap();
        let d = |x: &str| CivilDate::parse(x).unwrap();
        let week: Vec<_> = s
            .db()
            .unwrap()
            .calendar_entries(d("2026-12-07"), d("2026-12-14"))
            .unwrap()
            .into_iter()
            .map(|e| (e.date, e.title))
            .collect();
        let expected = [
            ("2026-12-07", "Workout A"),
            ("2026-12-09", "Workout B"),
            ("2026-12-11", "Workout A"),
        ];
        assert_eq!(week, expected.map(|(a, b)| (a.into(), b.into())));
    }

    #[test]
    fn weekly_volume_direct_indirect_and_factor() {
        let s = state_with_profile(GoalId::Hypertrophy, 5400);
        s.apply_training_plan("2026-12-07", "t1").unwrap();
        let v = s.get_weekly_volume("2026-12-09").unwrap();
        assert_eq!(v.week_start, "2026-12-07");
        assert_eq!(v.basis, VolumeBasis::Scheduled);
        let pec = v
            .muscles
            .iter()
            .find(|m| m.muscle_id == "pectoralis-major")
            .unwrap();
        assert!(pec.count.direct >= 3);
        assert!(v.groups.iter().all(|g| g.reference_sets == Some(10)));
        assert_eq!(s.save_plan_settings(0.25).unwrap(), 0.25);
        assert_eq!(
            s.get_weekly_volume("2026-12-07").unwrap().indirect_factor,
            0.25
        );
        assert!(s.save_plan_settings(2.0).is_err());
        // A week without sessions uses the pattern as template.
        let far = s.get_weekly_volume("2028-01-03").unwrap();
        assert_eq!(far.basis, VolumeBasis::Template);
        assert!(far.muscles.iter().any(|m| m.count.direct > 0));
    }
}
