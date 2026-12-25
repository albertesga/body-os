//! Tauri commands: one per use case. Thin wrappers over `AppState` methods so the
//! logic is testable without a WebView. Every input is validated here in Rust.

use std::path::PathBuf;

use body_os_domain::anatomy::AnatomyCatalog;
use body_os_domain::profile::{UserProfile, UserProfileInput};
use body_os_mac_calendar::CalendarStore;
use body_os_storage::{Db, StorageError};
use tauri::State;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

use crate::calendar_sync::CalendarSync;
use crate::error::AppError;
use crate::food::FoodStore;
use crate::full_copy::{Closed, FullCopy};
use crate::learn::LearnStore;
use crate::media::random_token;
use crate::tutorials::Bridge;

/// Managed state. `db` is an error message when the database could not be opened,
/// so the UI can explain it instead of the app crashing at startup.
pub struct AppState {
    pub(crate) db: Result<Db, String>,
    pub(crate) catalog: &'static AnatomyCatalog,
    /// Folder of goal photos and videos inside the app data folder. Never sent to the
    /// WebView.
    pub(crate) media_dir: Option<PathBuf>,
    /// First part of the address of the user's photos and videos (see `random_token`).
    pub(crate) media_token: Option<String>,
    /// The file being imported, staged in memory until the user confirms.
    pub(crate) imports: body_os_import_service::Workspace,
    /// Local page that plays the YouTube tutorials.
    pub(crate) tutorials: Bridge,
    /// The food module, with its own database.
    pub(crate) food: Option<FoodStore>,
    /// The learn module, with its own database.
    pub(crate) learn: Option<LearnStore>,
    /// The calendar of the Mac and what is known of its last sync.
    pub(crate) calendar: CalendarSync,
    /// The copies of everything.
    pub(crate) full: Option<FullCopy>,
}

const CANNOT_OPEN: &str = "No se ha podido abrir la base de datos local.";
const NOT_COPIED: &str = "Esta versión tiene que actualizar tus datos y no ha podido guardar antes una copia. Comprueba que hay sitio en el disco y vuelve a abrir Plan OS. No se ha cambiado nada.";

pub(crate) fn now_utc() -> String {
    OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .ok()
        .and_then(|t| t.format(&Rfc3339).ok())
        .unwrap_or_else(|| "1970-01-01T00:00:00Z".into())
}

impl AppState {
    pub fn new(db: Result<Db, StorageError>) -> Self {
        Self::with_db(db.map_err(|e| match e {
            StorageError::FutureSchema { .. } => {
                format!("{e}. Actualiza Plan OS para abrirla; no se ha modificado nada.")
            }
            other => {
                eprintln!("[body-os] cannot open database: {other}");
                CANNOT_OPEN.to_string()
            }
        }))
    }

    /// Without opening the database of Cuerpo, which stays as it is.
    pub(crate) fn closed_body(why: Closed) -> Self {
        Self::with_db(Err(match why {
            Closed::NotCopied => NOT_COPIED,
            _ => CANNOT_OPEN,
        }
        .to_string()))
    }

    fn with_db(db: Result<Db, String>) -> Self {
        Self {
            db,
            catalog: AnatomyCatalog::bundled(),
            media_dir: None,
            media_token: random_token(),
            imports: body_os_import_service::Workspace::new(),
            tutorials: Bridge::default(),
            food: None,
            learn: None,
            calendar: CalendarSync::default(),
            full: None,
        }
    }

    pub fn with_media_dir(mut self, dir: PathBuf) -> Self {
        self.media_dir = Some(dir);
        self
    }

    pub(crate) fn with_food(mut self, food: FoodStore) -> Self {
        self.food = Some(food);
        self
    }

    pub(crate) fn with_learn(mut self, learn: LearnStore) -> Self {
        self.learn = Some(learn);
        self
    }

    pub(crate) fn with_calendar(mut self, store: Box<dyn CalendarStore>) -> Self {
        self.calendar = CalendarSync::new(store);
        self
    }

    pub(crate) fn db(&self) -> Result<&Db, AppError> {
        self.db
            .as_ref()
            .map_err(|m| AppError::unavailable(m.clone()))
    }

    pub fn get_user_profile(&self) -> Result<Option<UserProfile>, AppError> {
        Ok(self.db()?.get_profile()?)
    }

    pub fn save_user_profile(
        &self,
        input: UserProfileInput,
        now: &str,
    ) -> Result<UserProfile, AppError> {
        let input = input.validate()?;
        Ok(self.db()?.save_profile(&input, now)?)
    }

    pub fn list_muscle_regions(&self) -> AnatomyCatalog {
        self.catalog.clone()
    }

    /// Regions retired from the catalog after being saved are left out, so the UI
    /// never sends them back (they would make every later save fail validation).
    pub fn get_muscle_selection(&self) -> Result<Vec<String>, AppError> {
        Ok(self
            .catalog
            .retain_active(self.db()?.get_muscle_selection()?))
    }

    pub fn set_muscle_selection(
        &self,
        region_ids: Vec<String>,
        now: &str,
    ) -> Result<Vec<String>, AppError> {
        let ids = self.catalog.validate_selection(region_ids)?;
        Ok(self.db()?.set_muscle_selection(&ids, now)?)
    }
}

#[tauri::command]
pub fn get_user_profile(state: State<'_, AppState>) -> Result<Option<UserProfile>, AppError> {
    state.get_user_profile()
}

#[tauri::command]
pub fn save_user_profile(
    state: State<'_, AppState>,
    input: UserProfileInput,
) -> Result<UserProfile, AppError> {
    state.save_user_profile(input, &now_utc())
}

#[tauri::command]
pub fn list_muscle_regions(state: State<'_, AppState>) -> AnatomyCatalog {
    state.list_muscle_regions()
}

#[tauri::command]
pub fn get_muscle_selection(state: State<'_, AppState>) -> Result<Vec<String>, AppError> {
    state.get_muscle_selection()
}

#[tauri::command]
pub fn set_muscle_selection(
    state: State<'_, AppState>,
    region_ids: Vec<String>,
) -> Result<Vec<String>, AppError> {
    state.set_muscle_selection(region_ids, &now_utc())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppErrorKind;
    use body_os_domain::profile::*;

    fn input() -> UserProfileInput {
        UserProfileInput {
            display_name: "Alex".into(),
            age_years: 34,
            sex: Some(Sex::Female),
            height_m: 1.70,
            body_mass_kg: 60.0,
            waist_circumference_m: None,
            training_experience: TrainingExperience::Beginner,
            equipment: vec![EquipmentId::Bodyweight],
            goals: vec![GoalId::HealthLongevity],
            primary_goal: GoalId::HealthLongevity,
            available_days: vec![Weekday::Tuesday],
            preferred_session_duration_s: 1800,
            max_session_duration_s: 2700,
        }
    }

    fn state() -> AppState {
        AppState::new(Db::open_in_memory())
    }

    #[test]
    fn invalid_input_returns_validation_error_and_saves_nothing() {
        let s = state();
        let mut bad = input();
        bad.body_mass_kg = 10.0;
        let err = s.save_user_profile(bad, "t").unwrap_err();
        assert_eq!(err.kind, AppErrorKind::Validation);
        assert_eq!(err.field.as_deref(), Some("body_mass_kg"));
        assert_eq!(s.get_user_profile().unwrap(), None);
    }

    #[test]
    fn save_then_get() {
        let s = state();
        let saved = s
            .save_user_profile(input(), "2026-12-10T08:00:00Z")
            .unwrap();
        assert_eq!(s.get_user_profile().unwrap(), Some(saved));
    }

    #[test]
    fn unknown_region_is_rejected_and_selection_unchanged() {
        let s = state();
        s.set_muscle_selection(vec!["soleus".into()], "t").unwrap();
        let err = s
            .set_muscle_selection(vec!["soleus".into(), "made-up".into()], "t")
            .unwrap_err();
        assert_eq!(err.kind, AppErrorKind::Validation);
        assert_eq!(
            s.get_muscle_selection().unwrap(),
            vec!["soleus".to_string()]
        );
    }

    #[test]
    fn internal_errors_hide_details() {
        let e: AppError =
            StorageError::Corrupt("no such table: user_goal in SELECT at /home/x/db".into()).into();
        assert_eq!(e.kind, AppErrorKind::Internal);
        let json = serde_json::to_string(&e).unwrap();
        assert!(
            !json.contains("SELECT") && !json.contains("/") && !json.contains("no such table"),
            "{json}"
        );
    }

    #[test]
    fn future_database_makes_storage_unavailable_with_clear_message() {
        let s = AppState::new(Err(StorageError::FutureSchema {
            found: 9,
            supported: 1,
        }));
        let err = s.get_user_profile().unwrap_err();
        assert_eq!(err.kind, AppErrorKind::Unavailable);
        assert!(err.message.contains("Actualiza Plan OS"));
        // The anatomy catalog does not need the database.
        assert_eq!(s.list_muscle_regions().regions.len(), 27);
    }

    #[test]
    fn timestamps_are_iso_utc() {
        let t = now_utc();
        assert!(t.ends_with('Z') && t.contains('T'), "{t}");
    }
}
