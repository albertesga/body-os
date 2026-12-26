//! Exercise library commands: catalog plus custom exercises, favorites and the
//! per-muscle selection with history. All rules live in `body_os_domain::exercise`;
//! this layer validates, calls storage and assembles the payload.

use std::time::{SystemTime, UNIX_EPOCH};

use body_os_domain::exercise::{
    coverage, flexibility_doses, prescriptions_for, search, ActiveSelection, CustomExerciseInput,
    CustomExerciseRecord, Exercise, ExerciseCatalog, ExerciseFilters, FlexibilityDose, Library,
    MuscleCoverage, Prescription, SelectionEntry, SelectionPeriod, CUSTOM_PREFIX,
};
use body_os_domain::profile::GoalId;
use body_os_domain::ValidationError;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::commands::{now_utc, AppState};
use crate::error::AppError;

/// Everything the library screens need in one call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ExerciseLibrary {
    pub catalog_version: u32,
    pub sources: std::collections::BTreeMap<String, String>,
    /// Catalog (including retired, flagged) and custom (including archived, flagged)
    /// exercises, so history can always show a name.
    pub exercises: Vec<Exercise>,
    pub favorites: Vec<String>,
    pub selection: Vec<ActiveSelection>,
    pub coverage: Vec<MuscleCoverage>,
    /// One per exercise type for the profile's primary goal.
    pub prescriptions: Vec<Prescription>,
    /// One per kind of flexibility exercise, the same for every goal.
    pub flexibility_doses: Vec<FlexibilityDose>,
    pub primary_goal: Option<GoalId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SelectionUpdate {
    pub selection: Vec<ActiveSelection>,
    pub coverage: Vec<MuscleCoverage>,
}

const MAX_ID_BYTES: usize = 64;
/// Cap on custom exercises: every library call loads them all.
const MAX_CUSTOM_EXERCISES: usize = 500;

fn check_id(id: &str, field: &str) -> Result<(), ValidationError> {
    if id.is_empty() || id.len() > MAX_ID_BYTES {
        return Err(ValidationError::new(field, "Identificador no válido."));
    }
    Ok(())
}

fn new_custom_id(attempt: u32) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    format!("{CUSTOM_PREFIX}{:x}", nanos + u128::from(attempt))
}

impl AppState {
    pub(crate) fn catalog_ex(&self) -> &'static ExerciseCatalog {
        ExerciseCatalog::bundled()
    }

    pub(crate) fn custom_exercises(&self) -> Result<Vec<Exercise>, AppError> {
        Ok(self
            .db()?
            .list_custom_exercises()?
            .iter()
            .map(CustomExerciseRecord::to_exercise)
            .collect())
    }

    fn selection_update(
        &self,
        selection: Vec<ActiveSelection>,
    ) -> Result<SelectionUpdate, AppError> {
        let custom = self.custom_exercises()?;
        let lib = Library {
            catalog: self.catalog_ex(),
            custom: &custom,
        };
        let coverage = coverage(&selection, self.catalog, &lib);
        Ok(SelectionUpdate {
            selection,
            coverage,
        })
    }

    pub fn get_exercise_library(&self) -> Result<ExerciseLibrary, AppError> {
        let db = self.db()?;
        let custom = self.custom_exercises()?;
        let catalog = self.catalog_ex();
        let lib = Library {
            catalog,
            custom: &custom,
        };
        let selection = db.get_active_exercise_selection()?;
        let coverage = coverage(&selection, self.catalog, &lib);
        let primary_goal = db.get_profile()?.map(|p| p.primary_goal);
        let mut exercises = catalog.exercises.clone();
        exercises.extend(custom);
        Ok(ExerciseLibrary {
            catalog_version: catalog.version,
            sources: catalog.sources.clone(),
            exercises,
            favorites: db.list_favorites()?,
            selection,
            coverage,
            prescriptions: prescriptions_for(primary_goal),
            flexibility_doses: flexibility_doses(),
            primary_goal,
        })
    }

    pub fn search_exercises(&self, filters: ExerciseFilters) -> Result<Vec<String>, AppError> {
        if let Some(m) = &filters.muscle_id {
            check_id(m, "muscle_id")?;
        }
        if filters.query.as_ref().is_some_and(|q| q.len() > 400) {
            return Err(ValidationError::new("query", "Búsqueda demasiado larga.").into());
        }
        let db = self.db()?;
        let custom = self.custom_exercises()?;
        let lib = Library {
            catalog: self.catalog_ex(),
            custom: &custom,
        };
        let equipment = db.get_profile()?.map(|p| p.equipment).unwrap_or_default();
        Ok(search(&lib, &filters, &db.list_favorites()?, &equipment))
    }

    pub fn save_custom_exercise(
        &self,
        id: Option<String>,
        input: CustomExerciseInput,
        now: &str,
    ) -> Result<Exercise, AppError> {
        let valid = input.validate(self.catalog_ex(), self.catalog)?;
        let db = self.db()?;
        let id = match id {
            Some(id) => {
                if !CustomExerciseRecord::is_valid_id(&id)
                    || !db.update_custom_exercise(&id, &valid, now)?
                {
                    return Err(
                        ValidationError::new("id", "Ese ejercicio propio no existe.").into(),
                    );
                }
                id
            }
            None => {
                if db.list_custom_exercises()?.len() >= MAX_CUSTOM_EXERCISES {
                    return Err(ValidationError::new(
                        "name",
                        "Has alcanzado el máximo de ejercicios propios.",
                    )
                    .into());
                }
                let mut attempt = 0;
                loop {
                    let id = new_custom_id(attempt);
                    if db.insert_custom_exercise(&id, &valid, now)? {
                        break id;
                    }
                    attempt += 1;
                    if attempt > 16 {
                        return Err(AppError::internal());
                    }
                }
            }
        };
        self.custom_exercises()?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(AppError::internal)
    }

    pub fn set_custom_exercise_archived(
        &self,
        id: String,
        archived: bool,
        now: &str,
    ) -> Result<Exercise, AppError> {
        if !CustomExerciseRecord::is_valid_id(&id)
            || !self
                .db()?
                .set_custom_exercise_archived(&id, archived, now)?
        {
            return Err(ValidationError::new("id", "Ese ejercicio propio no existe.").into());
        }
        self.custom_exercises()?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(AppError::internal)
    }

    pub fn set_exercise_favorite(
        &self,
        exercise_id: String,
        favorite: bool,
        now: &str,
    ) -> Result<Vec<String>, AppError> {
        check_id(&exercise_id, "exercise_id")?;
        let custom = self.custom_exercises()?;
        let lib = Library {
            catalog: self.catalog_ex(),
            custom: &custom,
        };
        use body_os_domain::exercise::ExerciseLookup;
        // Removing an unknown favorite is harmless (e.g. retired later); adding is not.
        if favorite && lib.exercise(&exercise_id).is_none() {
            return Err(ValidationError::new("exercise_id", "Ejercicio desconocido.").into());
        }
        Ok(self.db()?.set_favorite(&exercise_id, favorite, now)?)
    }

    pub fn set_muscle_exercises(
        &self,
        muscle_id: String,
        entries: Vec<SelectionEntry>,
        now: &str,
    ) -> Result<SelectionUpdate, AppError> {
        check_id(&muscle_id, "muscle_id")?;
        let db = self.db()?;
        let custom = self.custom_exercises()?;
        let lib = Library {
            catalog: self.catalog_ex(),
            custom: &custom,
        };
        let current: Vec<String> = db
            .get_active_exercise_selection()?
            .into_iter()
            .filter(|s| s.muscle_id == muscle_id)
            .map(|s| s.exercise_id)
            .collect();
        let entries = body_os_domain::exercise::validate_muscle_selection(
            &muscle_id,
            entries,
            &current,
            self.catalog,
            &lib,
        )?;
        let selection = db.set_muscle_exercises(&muscle_id, &entries, now)?;
        self.selection_update(selection)
    }

    pub fn get_exercise_selection_history(
        &self,
        muscle_id: String,
    ) -> Result<Vec<SelectionPeriod>, AppError> {
        check_id(&muscle_id, "muscle_id")?;
        if !self
            .catalog
            .regions
            .iter()
            .any(|r| r.muscle_id == muscle_id)
        {
            return Err(ValidationError::new("muscle_id", "Músculo desconocido.").into());
        }
        Ok(self.db()?.get_selection_history(&muscle_id)?)
    }
}

#[tauri::command]
pub fn get_exercise_library(state: State<'_, AppState>) -> Result<ExerciseLibrary, AppError> {
    state.get_exercise_library()
}

#[tauri::command]
pub fn search_exercises(
    state: State<'_, AppState>,
    filters: ExerciseFilters,
) -> Result<Vec<String>, AppError> {
    state.search_exercises(filters)
}

#[tauri::command]
pub fn save_custom_exercise(
    state: State<'_, AppState>,
    id: Option<String>,
    input: CustomExerciseInput,
) -> Result<Exercise, AppError> {
    state.save_custom_exercise(id, input, &now_utc())
}

#[tauri::command]
pub fn set_custom_exercise_archived(
    state: State<'_, AppState>,
    id: String,
    archived: bool,
) -> Result<Exercise, AppError> {
    state.set_custom_exercise_archived(id, archived, &now_utc())
}

#[tauri::command]
pub fn set_exercise_favorite(
    state: State<'_, AppState>,
    exercise_id: String,
    favorite: bool,
) -> Result<Vec<String>, AppError> {
    state.set_exercise_favorite(exercise_id, favorite, &now_utc())
}

#[tauri::command]
pub fn set_muscle_exercises(
    state: State<'_, AppState>,
    muscle_id: String,
    entries: Vec<SelectionEntry>,
) -> Result<SelectionUpdate, AppError> {
    state.set_muscle_exercises(muscle_id, entries, &now_utc())
}

#[tauri::command]
pub fn get_exercise_selection_history(
    state: State<'_, AppState>,
    muscle_id: String,
) -> Result<Vec<SelectionPeriod>, AppError> {
    state.get_exercise_selection_history(muscle_id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::error::AppErrorKind;
    use body_os_domain::exercise::{
        Coverage, CustomExerciseMuscleInput, EquipmentKind, ExerciseLevel, ExerciseOrigin,
        MovementPattern, Participation, PrescriptionKind, SelectionRole,
    };
    use body_os_storage::Db;

    fn state() -> AppState {
        AppState::new(Db::open_in_memory())
    }

    pub(crate) fn custom() -> CustomExerciseInput {
        CustomExerciseInput {
            name: "Press en máquina del gimnasio X".into(),
            pattern: MovementPattern::HorizontalPush,
            equipment: vec![EquipmentKind::Machine],
            level: ExerciseLevel::Beginner,
            prescription_kind: PrescriptionKind::Compound,
            muscles: vec![CustomExerciseMuscleInput {
                muscle_id: "pectoralis-major".into(),
                participation: Participation::Primary,
            }],
            notes: None,
            based_on: None,
        }
    }

    fn entry(id: &str, role: SelectionRole) -> SelectionEntry {
        SelectionEntry {
            exercise_id: id.into(),
            role,
            alternative_for: None,
        }
    }

    #[test]
    fn library_payload_without_profile() {
        let lib = state().get_exercise_library().unwrap();
        assert!(lib.exercises.len() >= 90);
        assert_eq!(lib.primary_goal, None);
        assert_eq!(lib.prescriptions.len(), PrescriptionKind::ALL.len());
        assert!(lib.coverage.iter().all(|c| c.coverage == Coverage::None));
    }

    #[test]
    fn custom_exercise_is_listed_and_selectable() {
        let s = state();
        let e = s.save_custom_exercise(None, custom(), "t0").unwrap();
        assert!(e.id.starts_with("custom-"));
        assert_eq!(e.origin, ExerciseOrigin::Custom);
        let found = s
            .search_exercises(ExerciseFilters {
                muscle_id: Some("pectoralis-major".into()),
                custom_only: true,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(found, vec![e.id.clone()]);
        let up = s
            .set_muscle_exercises(
                "pectoralis-major".into(),
                vec![entry(&e.id, SelectionRole::Reference)],
                "t1",
            )
            .unwrap();
        assert_eq!(up.selection.len(), 1);
        // Archived: hidden from search, still in the payload and the selection.
        s.set_custom_exercise_archived(e.id.clone(), true, "t2")
            .unwrap();
        assert!(s
            .search_exercises(ExerciseFilters {
                custom_only: true,
                ..Default::default()
            })
            .unwrap()
            .is_empty());
        let lib = s.get_exercise_library().unwrap();
        assert!(lib
            .exercises
            .iter()
            .any(|x| x.id == e.id && x.is_archived()));
        assert_eq!(lib.selection.len(), 1);
        // Editing the rest of the muscle keeps the archived one allowed.
        assert!(s
            .set_muscle_exercises(
                "pectoralis-major".into(),
                vec![
                    entry(&e.id, SelectionRole::Reference),
                    entry("push-up", SelectionRole::Secondary)
                ],
                "t3"
            )
            .is_ok());
    }

    #[test]
    fn invalid_custom_and_unknown_ids_are_validation_errors() {
        let s = state();
        let mut bad = custom();
        bad.name.clear();
        assert_eq!(
            s.save_custom_exercise(None, bad, "t")
                .unwrap_err()
                .field
                .as_deref(),
            Some("name")
        );
        let err = s
            .save_custom_exercise(Some("custom-nope".into()), custom(), "t")
            .unwrap_err();
        assert_eq!(err.kind, AppErrorKind::Validation);
        assert!(s
            .save_custom_exercise(Some("barbell-bench-press".into()), custom(), "t")
            .is_err());
        assert!(s
            .set_exercise_favorite("made-up".into(), true, "t")
            .is_err());
        assert!(s.get_exercise_selection_history("serratus".into()).is_err());
    }

    #[test]
    fn selection_updates_coverage_and_keeps_history() {
        let s = state();
        let up = s
            .set_muscle_exercises(
                "latissimus-dorsi".into(),
                vec![entry("pull-up", SelectionRole::Reference)],
                "t0",
            )
            .unwrap();
        let of = |m: &str| {
            up.coverage
                .iter()
                .find(|c| c.muscle_id == m)
                .unwrap()
                .coverage
        };
        assert_eq!(of("latissimus-dorsi"), Coverage::Covered);
        assert_eq!(of("biceps-brachii"), Coverage::SecondaryOnly);
        s.set_muscle_exercises(
            "latissimus-dorsi".into(),
            vec![entry("lat-pulldown", SelectionRole::Reference)],
            "t1",
        )
        .unwrap();
        let h = s
            .get_exercise_selection_history("latissimus-dorsi".into())
            .unwrap();
        assert_eq!(h.len(), 2);
        let err = s
            .set_muscle_exercises(
                "quadriceps".into(),
                vec![entry("barbell-curl", SelectionRole::Secondary)],
                "t2",
            )
            .unwrap_err();
        assert_eq!(err.kind, AppErrorKind::Validation);
    }

    #[test]
    fn favorites_round_trip() {
        let s = state();
        assert_eq!(
            s.set_exercise_favorite("pull-up".into(), true, "t")
                .unwrap(),
            vec!["pull-up".to_string()]
        );
        assert!(s
            .get_exercise_library()
            .unwrap()
            .favorites
            .contains(&"pull-up".to_string()));
        assert!(s
            .set_exercise_favorite("pull-up".into(), false, "t")
            .unwrap()
            .is_empty());
    }

    #[test]
    fn catalog_update_does_not_touch_custom_data() {
        // Custom data lives only in SQLite: a different catalog version is a
        // different binary with the same database. Simulate by reopening the file.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("u.sqlite3");
        let id = {
            let s = AppState::new(Db::open(&path));
            let e = s.save_custom_exercise(None, custom(), "t0").unwrap();
            s.set_exercise_favorite(e.id.clone(), true, "t0").unwrap();
            s.set_muscle_exercises(
                "pectoralis-major".into(),
                vec![entry(&e.id, SelectionRole::Reference)],
                "t0",
            )
            .unwrap();
            e.id
        };
        let s = AppState::new(Db::open(&path));
        let lib = s.get_exercise_library().unwrap();
        assert!(lib.exercises.iter().any(|e| e.id == id));
        assert_eq!(lib.favorites, vec![id.clone()]);
        assert_eq!(lib.selection[0].exercise_id, id);
    }
}
