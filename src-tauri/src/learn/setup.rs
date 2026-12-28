//! Setting Aprender up: what is studied, when and how much, and bringing the data of Learn OS.

use body_os_learn::db::calendar::{session_max, set_session_max};
use body_os_learn::db::profile as repo;
use body_os_learn::db::review::{get_settings, update_settings};
use body_os_learn::domain::lesson::default_minutes;
use body_os_learn::domain::profile::{SaveProfileInput, STEP_SUMMARY};
use body_os_learn::domain::review::Settings as ReviewSettings;
use body_os_learn::domain::study_settings::{apply, settings_of, StudySettings};
use body_os_learn::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_learn::rusqlite::Connection;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::commands::AppState;
use crate::error::{AppError, AppErrorKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LearnStatus {
    /// Its data cannot be opened; `message` says why.
    Unavailable,
    NeedsSetup,
    Ready,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LearnDomain {
    pub id: String,
    pub name: String,
    /// The user created it: it has no path nor documentaries.
    pub custom: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LearnState {
    pub status: LearnStatus,
    pub message: Option<String>,
    /// There is data of Learn OS on this computer and nothing here yet.
    pub adoptable: bool,
    /// Every domain that can be chosen.
    pub domains: Vec<LearnDomain>,
    /// The answers, or what the setup proposes.
    pub settings: Option<StudySettings>,
    /// Length of a session that fits the daily minutes; it can be changed when starting.
    pub session_minutes: u32,
}

pub(super) fn is_set_up(c: &Connection) -> EngineResult<bool> {
    Ok(repo::load(c)?.onboarding_completed_at.is_some())
}

/// Monday to Friday and a quarter of an hour, until the user says otherwise.
fn proposal(mut s: StudySettings) -> StudySettings {
    s.daily_minutes = 15;
    s.study_days = (0..5).collect();
    s
}

impl AppState {
    /// `true` when Aprender is set up.
    pub(crate) fn learn_ready(&self) -> Result<bool, AppError> {
        self.learn(|c| is_set_up(c))
    }

    pub fn learn_state(&self) -> Result<LearnState, AppError> {
        let mut out = LearnState {
            status: LearnStatus::Unavailable,
            message: None,
            adoptable: false,
            domains: vec![],
            settings: None,
            session_minutes: default_minutes(0),
        };
        let (p, session_max) = match self.learn(|c| Ok((repo::load(c)?, session_max(c)?))) {
            Ok(x) => x,
            Err(e) if e.kind == AppErrorKind::Unavailable => {
                out.message = Some(e.message);
                return Ok(out);
            }
            Err(e) => return Err(e),
        };
        let settings = settings_of(&p.data, session_max);
        out.session_minutes = default_minutes(i64::from(settings.daily_minutes));
        if p.onboarding_completed_at.is_some() {
            out.status = LearnStatus::Ready;
            out.settings = Some(settings);
        } else {
            out.status = LearnStatus::NeedsSetup;
            out.settings = Some(proposal(settings));
            out.adoptable = self.learn_store()?.can_adopt();
        }
        out.domains = p
            .catalog
            .into_iter()
            .map(|d| LearnDomain {
                id: d.id,
                name: d.name,
                custom: !d.is_builtin,
            })
            .collect();
        Ok(out)
    }

    pub fn learn_adopt(&self) -> Result<LearnState, AppError> {
        self.learn_store()?.adopt(|c| {
            if is_set_up(c)? {
                return Err(AppError::stale(
                    "Aprender ya tiene tus datos: no se han copiado los de Learn OS.",
                ));
            }
            Ok(())
        })?;
        self.learn_state()
    }

    /// Saves the answers, the first time or to change them. What is not asked stays.
    pub fn learn_save_settings(
        &self,
        input: &StudySettings,
        first: bool,
    ) -> Result<LearnState, AppError> {
        // The name the user gave to the app: Aprender does not ask for it again.
        let name = self
            .get_user_profile()?
            .map(|p| p.display_name)
            .unwrap_or_default();
        self.learn(|c| {
            let p = repo::load(c)?;
            if !first && p.onboarding_completed_at.is_none() {
                return Err(EngineError::Conflict(
                    "Configura antes Aprender para cambiar su perfil.".into(),
                ));
            }
            let mut data = apply(p.data, input, first).map_err(EngineError::issues)?;
            if first {
                data.profile.nickname = name.trim().chars().take(40).collect();
            }
            repo::save(
                c,
                &SaveProfileInput {
                    data,
                    completed_step: STEP_SUMMARY,
                    complete: true,
                },
            )?;
            set_session_max(c, input.session_max)
        })?;
        self.learn_state()
    }

    pub fn learn_new_domain(&self, name: &str) -> Result<LearnState, AppError> {
        self.learn(|c| repo::create_custom_domain(c, name))?;
        self.learn_state()
    }
}

#[tauri::command(async)]
pub fn learn_get_state(state: State<'_, AppState>) -> Result<LearnState, AppError> {
    state.learn_state()
}

#[tauri::command(async)]
pub fn learn_adopt_data(state: State<'_, AppState>) -> Result<LearnState, AppError> {
    state.learn_adopt()
}

#[tauri::command(async)]
pub fn learn_complete_setup(
    state: State<'_, AppState>,
    input: StudySettings,
) -> Result<LearnState, AppError> {
    state.learn_save_settings(&input, true)
}

#[tauri::command(async)]
pub fn learn_save_profile(
    state: State<'_, AppState>,
    input: StudySettings,
) -> Result<LearnState, AppError> {
    state.learn_save_settings(&input, false)
}

#[tauri::command(async)]
pub fn learn_create_domain(
    state: State<'_, AppState>,
    name: String,
) -> Result<LearnState, AppError> {
    state.learn_new_domain(&name)
}

#[tauri::command(async)]
pub fn learn_get_review_settings(state: State<'_, AppState>) -> Result<ReviewSettings, AppError> {
    state.learn(|c| get_settings(c))
}

#[tauri::command(async)]
pub fn learn_save_review_settings(
    state: State<'_, AppState>,
    input: ReviewSettings,
) -> Result<ReviewSettings, AppError> {
    state.learn(|c| update_settings(c, &input))
}

#[cfg(test)]
mod tests {
    use body_os_learn::db::lesson::add_module;
    use body_os_learn::db::open;

    use super::super::testing::{answers, new_state, ready};
    use super::super::LearnStore;
    use super::*;
    use crate::plan::tests::state_with_profile;
    use body_os_domain::profile::GoalId;

    fn cards(s: &AppState) -> i64 {
        s.learn(|c| Ok(c.query_row("SELECT count(*) FROM knowledge_item", [], |r| r.get(0))?))
            .unwrap()
    }

    #[test]
    fn the_first_time_it_proposes_and_nothing_is_saved_until_the_end() {
        let s = new_state();
        let st = s.learn_state().unwrap();
        assert_eq!(st.status, LearnStatus::NeedsSetup);
        assert!(!st.adoptable && !s.learn_ready().unwrap());
        let ids: Vec<_> = st.domains.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "english",
                "history",
                "rhetoric",
                "humor",
                "core-economics",
                "core-science",
                "core-philosophy",
                "core-music-production"
            ]
        );
        let proposed = st.settings.unwrap();
        assert_eq!(proposed.daily_minutes, 15);
        assert_eq!(proposed.study_days, [0, 1, 2, 3, 4]);

        let st = s.learn_save_settings(&answers(), true).unwrap();
        assert_eq!(st.status, LearnStatus::Ready);
        assert_eq!(st.settings, Some(answers()));
        assert_eq!(st.session_minutes, 12, "la más cercana a un cuarto de hora");
        let weekly: Vec<u32> = s
            .learn(|c| Ok(repo::load(c)?.data.domain_configs))
            .unwrap()
            .iter()
            .filter(|d| d.is_selected)
            .map(|d| d.weekly_minutes)
            .collect();
        assert_eq!(
            weekly.iter().sum::<u32>(),
            75,
            "un cuarto de hora, cinco días"
        );
        assert_eq!(cards(&s), 0, "configurar no añade tarjetas");
    }

    #[test]
    fn without_a_domain_it_says_what_is_missing() {
        let s = new_state();
        let e = s
            .learn_save_settings(
                &StudySettings {
                    domains: vec![],
                    ..answers()
                },
                true,
            )
            .unwrap_err();
        assert_eq!(e.kind, AppErrorKind::Validation);
        assert_eq!(s.learn_state().unwrap().status, LearnStatus::NeedsSetup);
        // The profile is not a way round the setup.
        let e = s.learn_save_settings(&answers(), false).unwrap_err();
        assert_eq!(e.kind, AppErrorKind::Stale);
    }

    #[test]
    fn the_longest_session_and_the_part_of_the_day_can_be_changed() {
        let s = ready();
        let changed = StudySettings {
            session_max: 60,
            time_slot: Some("morning".into()),
            ..answers()
        };
        let st = s.learn_save_settings(&changed, false).unwrap();
        assert_eq!(st.settings, Some(changed));
        assert_eq!(s.study_session_max().unwrap(), 60);
        for wrong in [
            StudySettings {
                session_max: 4,
                ..answers()
            },
            StudySettings {
                time_slot: Some("siesta".into()),
                ..answers()
            },
        ] {
            let e = s.learn_save_settings(&wrong, false).unwrap_err();
            assert_eq!(e.kind, AppErrorKind::Validation);
        }
        assert_eq!(s.study_session_max().unwrap(), 60);
    }

    #[test]
    fn a_domain_of_the_user_joins_the_others_and_keeps_the_cards() {
        let s = ready();
        s.learn(add_first).unwrap();
        let before = cards(&s);
        assert!(before > 0);
        let st = s.learn_new_domain("Fotografía").unwrap();
        let own = st.domains.iter().find(|d| d.custom).unwrap();
        assert_eq!(own.name, "Fotografía");
        let settings = StudySettings {
            domains: vec![own.id.clone(), "english".into()],
            ..answers()
        };
        let st = s.learn_save_settings(&settings, false).unwrap();
        assert_eq!(st.settings, Some(settings));
        assert_eq!(cards(&s), before);
        // It is in the path, which has no topics for it, and with nothing to study it says so.
        let path = s
            .learn(|c| body_os_learn::db::starter_pack::get_path(c))
            .unwrap();
        let mine = path.domains.iter().find(|d| d.domain_id == own.id).unwrap();
        assert!(mine.name == "Fotografía" && mine.modules.is_empty() && mine.next.is_none());
        assert!(s.learn_new_domain("  ").is_err());
    }

    /// The first topic of history, whatever its key is.
    fn add_first(c: &mut Connection) -> EngineResult<body_os_learn::db::lesson::ModuleAdded> {
        let key: String = body_os_learn::db::starter_pack::get_path(c)?
            .domains
            .into_iter()
            .find(|d| d.domain_id == "history")
            .map(|d| d.modules[0].key.clone())
            .unwrap();
        add_module(c, "history", &key)
    }

    #[test]
    fn learn_os_data_are_brought_once_and_the_original_does_not_change() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("learn-os.db");
        {
            let other = state_with_profile(GoalId::Strength, 5400)
                .with_learn(LearnStore::open(source.clone(), None));
            other.learn_save_settings(&answers(), true).unwrap();
            other.learn(add_first).unwrap();
        }
        let original = std::fs::read(&source).unwrap();
        let path = dir.path().join("learn.sqlite3");
        let s = state_with_profile(GoalId::Strength, 5400)
            .with_learn(LearnStore::open(path.clone(), Some(source.clone())));
        assert!(s.learn_state().unwrap().adoptable);

        let st = s.learn_adopt().unwrap();
        assert_eq!(st.status, LearnStatus::Ready);
        assert_eq!(st.settings, Some(answers()));
        assert!(cards(&s) > 0 && !st.adoptable);
        assert_eq!(std::fs::read(&source).unwrap(), original);
        // What is already here is never replaced.
        assert_eq!(s.learn_adopt().unwrap_err().kind, AppErrorKind::Stale);
        drop(s);
        assert!(open(&path).is_ok());
    }

    #[test]
    fn damaged_learn_os_data_leave_everything_ready_to_start_from_zero() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("learn-os.db");
        std::fs::write(&source, "esto no es una base de datos").unwrap();
        let s = state_with_profile(GoalId::Strength, 5400).with_learn(LearnStore::open(
            dir.path().join("learn.sqlite3"),
            Some(source),
        ));
        assert_eq!(s.learn_adopt().unwrap_err().kind, AppErrorKind::Validation);
        assert_eq!(s.learn_state().unwrap().status, LearnStatus::NeedsSetup);
        assert!(s.learn_save_settings(&answers(), true).is_ok());
    }

    #[test]
    fn without_its_data_only_aprender_says_so() {
        let s = state_with_profile(GoalId::Strength, 5400).with_learn(LearnStore::failed());
        let st = s.learn_state().unwrap();
        assert_eq!(st.status, LearnStatus::Unavailable);
        assert!(st.message.unwrap().contains("El resto de Plan OS"));
        assert_eq!(s.learn_ready().unwrap_err().kind, AppErrorKind::Unavailable);
        assert!(s.get_user_profile().is_ok());
    }
}
