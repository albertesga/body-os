//! Training guides (padel, muscle, strength, longevity, flexibility) fitted to the profile, and their
//! routines saved as the user's own. Content and rules live in `body_os_domain::guides`.

use body_os_domain::guides::{GuideCatalog, GuideContext, TrainingGuides};
use body_os_domain::plan::{
    validate_version, RoutineKind, RoutineVersionInput, TARGET_DURATION_MAX_S,
    TARGET_DURATION_MIN_S,
};
use body_os_domain::ValidationError;
use tauri::State;

use crate::commands::{now_utc, AppState};
use crate::error::AppError;
use crate::plan::PlanOverview;

impl AppState {
    fn with_guides<T>(
        &self,
        f: impl FnOnce(&GuideCatalog, &GuideContext<'_>) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let profile = self.profile()?;
        let routine_names: Vec<String> = self
            .db()?
            .list_routines(false)?
            .into_iter()
            .map(|r| r.current.name)
            .collect();
        self.with_library(|library| {
            f(
                GuideCatalog::bundled(),
                &GuideContext {
                    library,
                    equipment: &profile.equipment,
                    experience: profile.training_experience,
                    age_years: profile.age_years,
                    routine_names: &routine_names,
                },
            )
        })
    }

    pub fn get_training_guides(&self) -> Result<TrainingGuides, AppError> {
        self.with_guides(|catalog, ctx| Ok(catalog.guides_for(ctx)))
    }

    /// Saves a routine of a guide as the user's own, with the exercises and doses the guide
    /// shows for this profile.
    pub fn add_guide_routine(
        &self,
        guide_id: &str,
        routine_id: &str,
        now: &str,
    ) -> Result<PlanOverview, AppError> {
        let (version, goal) = self.with_guides(|catalog, ctx| {
            let r = catalog
                .routine_for(guide_id, routine_id, ctx)
                .ok_or_else(|| {
                    ValidationError::new("routine_id", "Esa rutina no está en la guía.")
                })?;
            if r.added {
                return Err(ValidationError::new(
                    "routine_id",
                    "Ya tienes esta rutina en Mis rutinas.",
                )
                .into());
            }
            let version = validate_version(
                RoutineVersionInput {
                    routine_id: 0,
                    name: r.name,
                    target_duration_s: r
                        .duration_s
                        .clamp(TARGET_DURATION_MIN_S, TARGET_DURATION_MAX_S),
                    items: r.items.into_iter().map(|i| i.item).collect(),
                    note: None,
                },
                &[],
                ctx.library,
            )?;
            Ok((version, r.goal))
        })?;
        self.db()?
            .create_routine(RoutineKind::Extra, None, &version, goal, now)?;
        self.get_plan()
    }
}

#[tauri::command]
pub fn get_training_guides(state: State<'_, AppState>) -> Result<TrainingGuides, AppError> {
    state.get_training_guides()
}

#[tauri::command]
pub fn add_guide_routine(
    state: State<'_, AppState>,
    guide_id: String,
    routine_id: String,
) -> Result<PlanOverview, AppError> {
    state.add_guide_routine(&guide_id, &routine_id, &now_utc())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::tests::state_with_age;
    use body_os_domain::exercise::{ExerciseLookup, PrescriptionKind};
    use body_os_domain::guides::GuideRoutine;
    use body_os_domain::profile::{GoalId, Weekday};
    use body_os_storage::Db;

    fn state(age_years: u8) -> AppState {
        state_with_age(GoalId::Hypertrophy, 5400, &[Weekday::Monday], age_years)
    }

    fn routine(s: &AppState, id: &str) -> GuideRoutine {
        let all = s.get_training_guides().unwrap().guides;
        let mut routines = all.into_iter().flat_map(|g| g.routines);
        routines.find(|r| r.id == id).unwrap()
    }

    #[test]
    fn a_routine_is_added_as_the_guide_shows_it() {
        let s = state(34);
        let shown = routine(&s, "strength-a");
        assert!(!shown.added);
        let plan = s.add_guide_routine("strength", "strength-a", "t1").unwrap();
        let saved = &plan.routines.last().unwrap().routine;
        assert_eq!(saved.kind, RoutineKind::Extra);
        assert_eq!(saved.current.name, "Fuerza: sesión A");
        // It keeps the goal of the guide, not the one of the profile.
        assert_eq!(saved.current.goal, GoalId::Strength);
        assert!(plan.notes.iter().any(|n| n.contains("cargas altas")));
        let items: Vec<_> = shown.items.into_iter().map(|i| i.item).collect();
        assert_eq!(saved.current.items, items);
        assert!(routine(&s, "strength-a").added);
    }

    /// Neither the general bases nor another duration show up once it is in "Mis rutinas".
    #[test]
    fn an_added_flexibility_routine_keeps_its_bases_and_duration() {
        let s = state(34);
        let shown = routine(&s, "flexibility-stretch");
        let plan = s
            .add_guide_routine("flexibility", "flexibility-stretch", "t1")
            .unwrap();
        let saved = plan.routines.last().unwrap();
        assert_eq!(saved.estimated_duration_s, shown.duration_s);
        assert_eq!(saved.suggestions.len(), shown.items.len());
        for (p, i) in saved.suggestions.iter().zip(&shown.items) {
            assert_eq!(p.duration_s, i.item.duration_s);
            let cited = |name: &str| p.bases.iter().any(|b| b.text.contains(name));
            assert!(cited("Ingram") && !cited("ACSM"), "{}", i.item.exercise_id);
        }
    }

    #[test]
    fn it_is_not_added_twice_unless_it_was_removed() {
        let s = state(34);
        let plan = s.add_guide_routine("padel", "padel-warm-up", "t1").unwrap();
        let e = s
            .add_guide_routine("padel", "padel-warm-up", "t2")
            .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("routine_id"));
        let id = plan.routines.last().unwrap().routine.id;
        s.set_routine_archived(id, true, "2026-12-24", "t3")
            .unwrap();
        assert!(!routine(&s, "padel-warm-up").added);
        assert!(s.add_guide_routine("padel", "padel-warm-up", "t4").is_ok());
    }

    /// Adding jumps is the user's choice; the plan the app builds still has none.
    #[test]
    fn the_plan_of_the_app_has_no_jumps_after_adding_them() {
        let s = state(34);
        let plan = s.add_guide_routine("padel", "padel-jumps", "t1").unwrap();
        let added = &plan.routines.last().unwrap().routine.current.items;
        let kind = |id: &str| {
            s.with_library(|l| Ok(l.exercise(id).unwrap().prescription_kind))
                .unwrap()
        };
        assert!(added
            .iter()
            .any(|i| kind(&i.exercise_id) == PrescriptionKind::Plyometric));
        for i in s
            .preview_training_plan()
            .unwrap()
            .routines
            .iter()
            .flat_map(|r| &r.items)
        {
            assert_ne!(kind(&i.exercise_id), PrescriptionKind::Plyometric);
        }
    }

    #[test]
    fn unknown_routines_and_a_missing_profile_are_errors() {
        let s = state(34);
        assert!(s.add_guide_routine("padel", "strength-a", "t1").is_err());
        assert!(s.add_guide_routine("nope", "strength-a", "t1").is_err());
        let empty = AppState::new(Db::open_in_memory());
        let e = empty.get_training_guides().unwrap_err();
        assert_eq!(e.field.as_deref(), Some("profile"));
    }

    #[test]
    fn a_minor_gets_general_doses_and_the_warning() {
        let s = state(16);
        let plan = s.add_guide_routine("strength", "strength-a", "t1").unwrap();
        let saved = &plan.routines.last().unwrap().routine.current;
        assert_eq!(saved.goal, GoalId::HealthLongevity);
        assert!(saved
            .items
            .iter()
            .all(|i| i.load_intent.as_deref() != Some("≥80 % 1RM")));
        let guides = s.get_training_guides().unwrap().guides;
        let strength = guides.iter().find(|g| g.id == "strength").unwrap();
        assert!(strength.warnings.iter().any(|w| w.contains("menor de 18")));
    }
}
