//! Quick notes: saved in a moment and put in order later, as a card or as a source.

use body_os_learn::db::capture::{
    self as repo, Capture, CaptureDetail, CapturePage, InboxCounts, InboxView,
};
use body_os_learn::domain::capture::CaptureInput;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::commands::AppState;
use crate::error::AppError;

/// More than anyone keeps waiting; the oldest of a longer list appear as the first ones go.
const SHOWN: u32 = 500;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Inbox {
    pub items: Vec<Capture>,
    pub counts: InboxCounts,
    /// Notes that look like the same one, among the ones that are waiting.
    pub repeated: Vec<Vec<i64>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "to", rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum CaptureMove {
    /// Hidden until a day; without it, until the user brings it back.
    Later {
        until: Option<String>,
    },
    Waiting,
    Archived,
}

#[tauri::command(async)]
pub fn learn_save_capture(
    state: State<'_, AppState>,
    id: Option<i64>,
    input: CaptureInput,
) -> Result<Capture, AppError> {
    state.learn(|c| match id {
        Some(id) => repo::update_capture(c, id, &input),
        None => repo::create_capture(c, &input),
    })
}

#[tauri::command(async)]
pub fn learn_list_captures(state: State<'_, AppState>, view: InboxView) -> Result<Inbox, AppError> {
    state.learn_inbox(view)
}

#[tauri::command(async)]
pub fn learn_count_captures(state: State<'_, AppState>) -> Result<InboxCounts, AppError> {
    state.learn(|c| repo::counts(c))
}

#[tauri::command(async)]
pub fn learn_get_capture(state: State<'_, AppState>, id: i64) -> Result<CaptureDetail, AppError> {
    state.learn(|c| repo::get_detail(c, id))
}

#[tauri::command(async)]
pub fn learn_move_capture(
    state: State<'_, AppState>,
    id: i64,
    change: CaptureMove,
) -> Result<Capture, AppError> {
    state.learn_move_capture(id, &change)
}

#[tauri::command(async)]
pub fn learn_delete_capture(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    state.learn(|c| repo::delete(c, id))
}

#[tauri::command(async)]
pub fn learn_merge_captures(
    state: State<'_, AppState>,
    id: i64,
    other_ids: Vec<i64>,
) -> Result<CaptureDetail, AppError> {
    state.learn(|c| repo::merge_captures(c, id, &other_ids))
}

/// Makes a source with what the note has. The note keeps waiting: a card can still come from it.
#[tauri::command(async)]
pub fn learn_make_source_from_capture(
    state: State<'_, AppState>,
    id: i64,
) -> Result<CaptureDetail, AppError> {
    state.learn(|c| repo::create_source_from_capture(c, id))
}

impl AppState {
    pub fn learn_inbox(&self, view: InboxView) -> Result<Inbox, AppError> {
        self.learn(|c| {
            let CapturePage { items, counts } = repo::list_captures(c, view, SHOWN, 0)?;
            Ok(Inbox {
                items,
                counts,
                repeated: repo::duplicate_groups_open(c)?,
            })
        })
    }

    pub fn learn_move_capture(&self, id: i64, change: &CaptureMove) -> Result<Capture, AppError> {
        self.learn(|c| match change {
            CaptureMove::Later { until } => repo::postpone(c, id, until.as_deref()),
            CaptureMove::Waiting => repo::reactivate(c, id),
            CaptureMove::Archived => repo::set_archived(c, id, true),
        })
    }
}

#[cfg(test)]
mod tests {
    use body_os_learn::db::capture::prepare_card;
    use body_os_learn::db::review;
    use body_os_learn::domain::capture::CaptureStatus;
    use serde_json::json;

    use super::super::library::{CardOrigin, SaveCardInput};
    use super::super::testing::ready;
    use super::*;

    fn note(s: &AppState, content: &str, url: &str) -> i64 {
        let input: CaptureInput = serde_json::from_value(json!({
            "kind": "text", "content": content, "title": "", "domainId": "english",
            "sourceId": null, "sourceNote": "", "url": url, "timestamp": null, "notes": "",
            "examples": []
        }))
        .unwrap();
        s.learn(|c| repo::create_capture(c, &input)).unwrap().id
    }

    fn waiting(s: &AppState) -> Vec<i64> {
        let inbox = s.learn_inbox(InboxView::Pending).unwrap();
        inbox.items.iter().map(|c| c.id).collect()
    }

    #[test]
    fn a_note_becomes_a_card_only_when_the_card_is_saved() {
        let s = ready();
        let id = note(&s, "to cut corners", "");
        let content = s.learn(|c| prepare_card(c, id, None, None)).unwrap();
        assert_eq!(content.title, "to cut corners");
        assert_eq!(waiting(&s), [id], "prepararla no la ordena");

        let mut save = SaveCardInput {
            id: None,
            expected_version: None,
            content,
            origin: Some(CardOrigin::Capture { id }),
        };
        save.content.title.clear();
        assert!(s.learn_save_card(&save).is_err());
        assert_eq!(waiting(&s), [id], "sin título no se guarda ni se ordena");

        save.content.title = "to cut corners".into();
        let made = s.learn_save_card(&save).unwrap();
        assert!(waiting(&s).is_empty());
        let detail = s.learn(|c| repo::get_detail(c, id)).unwrap();
        assert_eq!(detail.capture.status, CaptureStatus::Processed);
        assert_eq!(detail.cards[0].item_id, made.card.id);
        // Its note stays as the proof of where the card comes from.
        assert!(s.learn(|c| repo::delete(c, id)).is_err());
    }

    #[test]
    fn a_note_is_never_asked() {
        let s = ready();
        let asked = || -> Vec<i64> {
            let q = s.learn(|c| review::get_queue(c, None, Some(0))).unwrap();
            let later = q.deferred.iter().map(|i| i.prompt_id);
            q.items.iter().map(|i| i.prompt.id).chain(later).collect()
        };
        let before = asked();
        note(&s, "to cut corners", "");
        assert_eq!(asked(), before);
        let made: i64 = s
            .learn(|c| {
                Ok(c.query_row(
                    "SELECT count(*) FROM knowledge_item WHERE title LIKE '%cut corners%'",
                    [],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(made, 0, "las sesiones se hacen con tarjetas");
    }

    #[test]
    fn a_note_left_for_later_comes_back_on_its_day() {
        let s = ready();
        let id = note(&s, "una idea", "");
        let later = |until: &str| {
            s.learn_move_capture(
                id,
                &CaptureMove::Later {
                    until: Some(until.into()),
                },
            )
        };
        later("2999-01-01").unwrap();
        assert!(waiting(&s).is_empty());
        assert_eq!(s.learn_inbox(InboxView::Postponed).unwrap().items.len(), 1);
        later("2020-01-01").unwrap();
        assert_eq!(waiting(&s), [id]);
        assert!(later("mañana").is_err());
        s.learn_move_capture(id, &CaptureMove::Archived).unwrap();
        assert!(waiting(&s).is_empty());
        s.learn_move_capture(id, &CaptureMove::Waiting).unwrap();
        assert_eq!(waiting(&s), [id]);
    }

    #[test]
    fn the_same_link_twice_is_told_and_joined() {
        let s = ready();
        let a = note(&s, "un artículo", "https://example.com/a");
        let b = note(&s, "leer esto", "https://example.com/a");
        assert_eq!(
            s.learn_inbox(InboxView::Pending).unwrap().repeated,
            [[a, b]]
        );
        let joined = s.learn(|c| repo::merge_captures(c, a, &[b])).unwrap();
        assert_eq!(waiting(&s), [a]);
        let all = format!("{} {}", joined.capture.content, joined.capture.notes);
        assert!(all.contains("un artículo") && all.contains("leer esto"));
    }
}
