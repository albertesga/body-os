//! App state with Aprender ready, for the tests of this module and of the week.

use body_os_domain::profile::GoalId;
use body_os_learn::db::open_in_memory;
use body_os_learn::domain::study_settings::StudySettings;

use super::LearnStore;
use crate::commands::AppState;
use crate::plan::tests::state_with_profile;

/// The profile of the app and a learning database without setting anything up.
pub(crate) fn new_state() -> AppState {
    state_with_profile(GoalId::Strength, 5400)
        .with_learn(LearnStore::from_connection(open_in_memory().unwrap()))
}

pub(crate) fn answers() -> StudySettings {
    StudySettings {
        domains: vec!["english".into(), "history".into()],
        english_level: Some("B1".into()),
        daily_minutes: 15,
        study_days: (0..5).collect(),
        session_max: 45,
        time_slot: None,
    }
}

/// English and history, a quarter of an hour from Monday to Friday.
pub(crate) fn ready() -> AppState {
    let s = new_state();
    s.learn_save_settings(&answers(), true).unwrap();
    s
}
