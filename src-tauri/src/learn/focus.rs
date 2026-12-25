//! Sessions the user sets up: a domain, a topic or a card, minutes and the parts they want.

use body_os_learn::db::focus::{
    self as repo, CompleteInput, EventInput, FocusSessionDetail, FocusSessionSummary, FocusSetup,
    FocusStartInput, MarkItemInput, NotesInput, PlanPreviewStage, ScopeItems, SessionFilter,
};
use body_os_learn::db::lesson::close_abandoned;
use tauri::State;

use crate::commands::AppState;
use crate::error::AppError;

#[tauri::command(async)]
pub fn learn_get_focus_setup(
    state: State<'_, AppState>,
    domain_id: String,
) -> Result<FocusSetup, AppError> {
    state.learn(|c| repo::get_setup(c, &domain_id))
}

/// How the minutes are shared among the chosen parts, before starting.
#[tauri::command(async)]
pub fn learn_preview_focus(
    state: State<'_, AppState>,
    input: FocusStartInput,
) -> Result<Vec<PlanPreviewStage>, AppError> {
    state.learn(|c| repo::preview_plan(c, &input))
}

#[tauri::command(async)]
pub fn learn_start_focus(
    state: State<'_, AppState>,
    input: FocusStartInput,
) -> Result<FocusSessionDetail, AppError> {
    state.learn_start_focus(&input)
}

/// The session the user set up and did not finish, if any. One of the daily ones does not count:
/// it ends by itself.
#[tauri::command(async)]
pub fn learn_get_open_focus(
    state: State<'_, AppState>,
) -> Result<Option<FocusSessionDetail>, AppError> {
    state.learn_open_focus()
}

#[tauri::command(async)]
pub fn learn_get_focus(
    state: State<'_, AppState>,
    id: i64,
) -> Result<FocusSessionDetail, AppError> {
    state.learn(|c| repo::get_session(c, id))
}

#[tauri::command(async)]
pub fn learn_record_focus_event(
    state: State<'_, AppState>,
    input: EventInput,
) -> Result<FocusSessionDetail, AppError> {
    state.learn(|c| repo::record_event(c, &input))
}

#[tauri::command(async)]
pub fn learn_save_focus_notes(
    state: State<'_, AppState>,
    input: NotesInput,
) -> Result<(), AppError> {
    state.learn(|c| repo::save_notes(c, &input))
}

/// Marks a card as looked at or made in the session.
#[tauri::command(async)]
pub fn learn_mark_focus_card(
    state: State<'_, AppState>,
    input: MarkItemInput,
) -> Result<(), AppError> {
    state.learn(|c| repo::mark_item(c, &input))
}

/// Cards of the session to look at, the new ones apart.
#[tauri::command(async)]
pub fn learn_get_focus_cards(state: State<'_, AppState>, id: i64) -> Result<ScopeItems, AppError> {
    state.learn(|c| repo::scope_items(c, id))
}

#[tauri::command(async)]
pub fn learn_finish_focus(
    state: State<'_, AppState>,
    input: CompleteInput,
) -> Result<FocusSessionDetail, AppError> {
    state.learn(|c| repo::complete_session(c, &input))
}

/// Newest first, of both kinds of session.
#[tauri::command(async)]
pub fn learn_list_sessions(
    state: State<'_, AppState>,
    filter: SessionFilter,
) -> Result<Vec<FocusSessionSummary>, AppError> {
    state.learn(|c| repo::list_sessions(c, &filter))
}

impl AppState {
    pub fn learn_start_focus(
        &self,
        input: &FocusStartInput,
    ) -> Result<FocusSessionDetail, AppError> {
        self.learn(|c| {
            // A daily session the user walked away from does not stop this one.
            close_abandoned(c)?;
            repo::start_session(c, input)
        })
    }

    pub fn learn_open_focus(&self) -> Result<Option<FocusSessionDetail>, AppError> {
        self.learn(|c| {
            if repo::open_is_guided(c)? {
                return Ok(None);
            }
            repo::get_open_session(c)
        })
    }
}

#[cfg(test)]
mod tests {
    use body_os_learn::db::lesson::add_module;
    use body_os_learn::db::starter_pack::get_path;
    use serde_json::json;

    use super::super::testing::ready;
    use super::*;
    use crate::error::AppErrorKind;

    fn with_cards() -> AppState {
        let s = ready();
        s.learn(|c| {
            let path = get_path(c)?;
            let english = path
                .domains
                .iter()
                .find(|d| d.domain_id == "english")
                .unwrap();
            add_module(c, "english", &english.modules[0].key)
        })
        .unwrap();
        s
    }

    fn input(stages: &[&str]) -> FocusStartInput {
        let stages: Vec<_> = stages
            .iter()
            .map(|s| json!({"stage": s, "methodKey": null, "minutes": null}))
            .collect();
        serde_json::from_value(json!({
            "domainId": "english", "origin": "domain", "topicId": null, "itemId": null,
            "objective": "", "plannedMinutes": 25, "stages": stages
        }))
        .unwrap()
    }

    fn event(id: i64, kind: &str, position: Option<u32>) -> EventInput {
        serde_json::from_value(json!({"sessionId": id, "kind": kind, "position": position}))
            .unwrap()
    }

    #[test]
    fn it_has_only_the_parts_that_were_chosen() {
        let s = with_cards();
        let all = s.learn(|c| repo::get_setup(c, "english")).unwrap();
        let keys: Vec<&str> = all.stages.iter().map(|x| x.def.key.as_str()).collect();
        assert!(keys.contains(&"retrieval"), "{keys:?}");
        assert_eq!(
            s.learn_start_focus(&input(&[])).unwrap_err().kind,
            AppErrorKind::Validation
        );
        let one = s.learn_start_focus(&input(&["retrieval"])).unwrap();
        assert_eq!(one.stages.len(), 1);
        assert_eq!(one.stages[0].planned_minutes, 25);
        assert!(one.scope_count > 0);
    }

    #[test]
    fn it_waits_for_the_user_and_blocks_no_other_forever() {
        let s = with_cards();
        let id = s.learn_start_focus(&input(&["retrieval"])).unwrap().id;
        assert!(s.learn_start_focus(&input(&["retrieval"])).is_err());
        let paused = s
            .learn(|c| repo::record_event(c, &event(id, "pause", None)))
            .unwrap();
        assert!(!paused.running);
        assert_eq!(s.learn_open_focus().unwrap().unwrap().id, id);
        let done = s
            .learn(|c| {
                repo::record_event(c, &event(id, "resume", None))?;
                let end = json!({"sessionId": id, "difficulties": "Las preposiciones",
                    "reflection": "", "confidence": null});
                repo::complete_session(c, &serde_json::from_value(end).unwrap())
            })
            .unwrap();
        assert_eq!(done.status, "completed");
        assert_eq!(done.difficulties, "Las preposiciones");
        assert!(s.learn_open_focus().unwrap().is_none());
        let filter = SessionFilter {
            domain_id: None,
            limit: None,
        };
        let past = s.learn(|c| repo::list_sessions(c, &filter)).unwrap();
        assert_eq!(past.iter().map(|x| x.id).collect::<Vec<_>>(), [id]);
    }

    #[test]
    fn ending_early_leaves_the_rest_as_not_done() {
        let s = with_cards();
        let id = s
            .learn_start_focus(&input(&["input", "retrieval", "reflection"]))
            .unwrap()
            .id;
        let done = s
            .learn(|c| {
                repo::record_event(c, &event(id, "stage_complete", Some(0)))?;
                let end = json!({"sessionId": id, "difficulties": "", "reflection": "",
                    "confidence": null});
                repo::complete_session(c, &serde_json::from_value(end).unwrap())
            })
            .unwrap();
        let states: Vec<_> = done
            .stages
            .iter()
            .map(|x| serde_json::to_value(x.state).unwrap())
            .collect();
        assert_eq!(states[0], "done");
        assert_ne!(states[2], "done");
    }

    #[test]
    fn a_daily_session_is_not_offered_as_one_of_these() {
        let s = with_cards();
        let lesson = serde_json::from_value(json!({
            "domainId": "english", "minutes": 10, "seed": 1, "utcOffsetMinutes": 0
        }))
        .unwrap();
        s.learn(|c| body_os_learn::db::lesson::start(c, &lesson))
            .unwrap();
        assert!(s.learn_open_focus().unwrap().is_none());
        // Nor does it stop a new one.
        assert!(s.learn_start_focus(&input(&["retrieval"])).is_ok());
    }
}
