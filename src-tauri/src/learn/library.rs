//! Cards: searching, reading, editing and their history. And what the last month was like.

use body_os_learn::db::capture;
use body_os_learn::db::extraction;
use body_os_learn::db::knowledge::{self as repo, ItemDetail, ItemSummary, VersionMeta};
use body_os_learn::db::knowledge_organization::set_favorite;
use body_os_learn::db::knowledge_search::{search, SearchQuery, SearchResult};
use body_os_learn::db::progress::{progress, Progress};
use body_os_learn::db::review::{card_memory, Milestone};
use body_os_learn::domain::knowledge::{CardType, ItemInput};
use body_os_learn::error::AppResult as EngineResult;
use body_os_learn::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::commands::AppState;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct CardDetail {
    pub card: ItemDetail,
    /// What is known of it, from recognising it to using it, with the answers that support it.
    pub milestones: Vec<Milestone>,
    pub reviews: u32,
    /// When it comes back, if it was ever studied.
    pub next_review_at: Option<String>,
    /// Newest first.
    pub versions: Vec<VersionMeta>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SaveCardInput {
    /// `null` creates a card.
    pub id: Option<i64>,
    /// Version that was open: if the card changed since, nothing is saved.
    pub expected_version: Option<i64>,
    pub content: ItemInput,
    /// What a new card comes from: it is linked to it in the same step.
    #[serde(default)]
    #[ts(optional)]
    pub origin: Option<CardOrigin>,
}

/// Something that turns into a card once the user has looked at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "from", rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum CardOrigin {
    /// A quick note.
    Capture { id: i64 },
    /// A proposal of a source.
    Proposal { id: i64 },
}

pub(super) fn detail(c: &Connection, card: ItemDetail) -> EngineResult<CardDetail> {
    let memory = card_memory(c, card.id)?;
    Ok(CardDetail {
        reviews: memory.prompts.iter().map(|p| p.reps).sum(),
        next_review_at: memory.prompts.iter().filter_map(|p| p.due_at.clone()).min(),
        milestones: memory.milestones,
        versions: repo::list_versions(c, card.id)?,
        card,
    })
}

#[tauri::command(async)]
pub fn learn_search_cards(
    state: State<'_, AppState>,
    query: SearchQuery,
) -> Result<SearchResult, AppError> {
    state.learn(|c| search(c, &query))
}

#[tauri::command(async)]
pub fn learn_get_card(state: State<'_, AppState>, id: i64) -> Result<CardDetail, AppError> {
    state.learn(|c| {
        let card = repo::open_item(c, id)?;
        detail(c, card)
    })
}

#[tauri::command(async)]
pub fn learn_list_card_types(state: State<'_, AppState>) -> Result<Vec<CardType>, AppError> {
    state.learn(|c| repo::list_card_types(c, None))
}

#[tauri::command(async)]
pub fn learn_save_card(
    state: State<'_, AppState>,
    input: SaveCardInput,
) -> Result<CardDetail, AppError> {
    state.learn_save_card(&input)
}

/// A card filled in with what a note or a proposal has. Nothing is saved.
#[tauri::command(async)]
pub fn learn_prepare_card(
    state: State<'_, AppState>,
    origin: CardOrigin,
    domain_id: Option<String>,
    card_type_id: Option<i64>,
) -> Result<ItemInput, AppError> {
    state.learn_prepare_card(origin, domain_id.as_deref(), card_type_id)
}

#[tauri::command(async)]
pub fn learn_restore_card_version(
    state: State<'_, AppState>,
    id: i64,
    version_no: i64,
    expected_version: i64,
) -> Result<CardDetail, AppError> {
    state.learn(|c| {
        let card = repo::restore_version(c, id, version_no, expected_version)?;
        detail(c, card)
    })
}

#[tauri::command(async)]
pub fn learn_set_card_archived(
    state: State<'_, AppState>,
    id: i64,
    archived: bool,
) -> Result<CardDetail, AppError> {
    state.learn(|c| {
        let card = repo::set_archived(c, id, archived)?;
        detail(c, card)
    })
}

#[tauri::command(async)]
pub fn learn_set_card_favorite(
    state: State<'_, AppState>,
    id: i64,
    favorite: bool,
) -> Result<ItemSummary, AppError> {
    state.learn(|c| set_favorite(c, id, favorite))
}

#[tauri::command(async)]
pub fn learn_get_progress(state: State<'_, AppState>) -> Result<Progress, AppError> {
    state.learn(|c| progress(c))
}

impl AppState {
    pub fn learn_save_card(&self, input: &SaveCardInput) -> Result<CardDetail, AppError> {
        self.learn(|c| {
            let card = match input.id {
                // Without the version that was open nothing would match: it is a conflict.
                Some(id) => repo::update_item(
                    c,
                    id,
                    input.expected_version.unwrap_or_default(),
                    &input.content,
                )?,
                None => match input.origin {
                    Some(CardOrigin::Capture { id }) => {
                        capture::create_item_from_capture(c, id, &input.content)?
                    }
                    Some(CardOrigin::Proposal { id }) => {
                        extraction::approve(c, id, &input.content)?
                    }
                    None => repo::create_item(c, &input.content)?,
                },
            };
            detail(c, card)
        })
    }

    pub fn learn_prepare_card(
        &self,
        origin: CardOrigin,
        domain_id: Option<&str>,
        card_type_id: Option<i64>,
    ) -> Result<ItemInput, AppError> {
        self.learn(|c| match origin {
            CardOrigin::Capture { id } => capture::prepare_card(c, id, domain_id, card_type_id),
            CardOrigin::Proposal { id } => {
                extraction::prepare_suggested(c, id, domain_id, card_type_id)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use body_os_learn::db::lesson::add_all_modules;
    use serde_json::json;

    use super::super::testing::ready;
    use super::*;
    use crate::error::AppErrorKind;

    fn expression(s: &AppState, title: &str) -> ItemInput {
        let types = s.learn(|c| repo::list_card_types(c, None)).unwrap();
        let kind = types
            .iter()
            .find(|t| t.domain_id.as_deref() == Some("english"))
            .unwrap();
        serde_json::from_value(json!({
            "title": title, "domainId": "english", "cardTypeId": kind.id,
            "shortDefinition": "no haberse decidido",
            "examples": [{"kind": "example", "text": "I'm still on the fence about it."}]
        }))
        .unwrap()
    }

    fn find(s: &AppState, query: serde_json::Value) -> Vec<String> {
        let q: SearchQuery = serde_json::from_value(query).unwrap();
        s.learn(|c| search(c, &q))
            .unwrap()
            .items
            .into_iter()
            .map(|h| h.item.title)
            .collect()
    }

    #[test]
    fn a_card_is_created_edited_and_brought_back() {
        let s = ready();
        let new = SaveCardInput {
            id: None,
            expected_version: None,
            content: expression(&s, "to be on the fence"),
            origin: None,
        };
        let made = s.learn_save_card(&new).unwrap();
        assert_eq!(made.card.content.domain_id, "english");
        assert_eq!((made.reviews, made.next_review_at), (0, None));
        let reached: Vec<_> = made.milestones.iter().filter(|m| m.reached).collect();
        assert_eq!(reached.len(), 1, "solo está guardada: {reached:?}");

        let edit = |title: &str, version: i64| {
            let mut content = made.card.content.clone();
            content.title = title.into();
            s.learn_save_card(&SaveCardInput {
                id: Some(made.card.id),
                expected_version: Some(version),
                content,
                origin: None,
            })
        };
        let v = made.card.current_version;
        let changed = edit("to sit on the fence", v).unwrap();
        assert_eq!(changed.card.content.title, "to sit on the fence");
        assert_eq!(changed.versions.len(), 2);
        // It was changed in another place since it was opened.
        let e = edit("otra cosa", v).unwrap_err();
        assert_eq!(e.kind, AppErrorKind::Stale);

        let back = s
            .learn(|c| {
                let card = repo::restore_version(c, made.card.id, v, changed.card.current_version)?;
                detail(c, card)
            })
            .unwrap();
        assert_eq!(back.card.content.title, "to be on the fence");
        assert_eq!(back.versions.len(), 3);
    }

    #[test]
    fn cards_are_found_without_accents_and_by_who_made_them() {
        let s = ready();
        s.learn(add_all_modules).unwrap();
        let hits = find(&s, json!({"text": "socrates"}));
        assert!(hits.iter().any(|t| t.contains("Sócrates")), "{hits:?}");
        assert!(find(&s, json!({"own": true})).is_empty());

        let made = s
            .learn_save_card(&SaveCardInput {
                id: None,
                expected_version: None,
                content: expression(&s, "to be on the fence"),
                origin: None,
            })
            .unwrap();
        assert_eq!(find(&s, json!({"own": true})), ["to be on the fence"]);
        s.learn(|c| set_favorite(c, made.card.id, true)).unwrap();
        assert_eq!(find(&s, json!({"favoritesOnly": true})).len(), 1);
        s.learn(|c| repo::set_archived(c, made.card.id, true))
            .unwrap();
        assert!(find(&s, json!({"own": true})).is_empty());
        assert_eq!(
            find(&s, json!({"own": true, "includeArchived": true})).len(),
            1
        );
    }

    #[test]
    fn a_card_without_its_basics_says_the_field() {
        let s = ready();
        let e = s
            .learn_save_card(&SaveCardInput {
                id: None,
                expected_version: None,
                content: expression(&s, "  "),
                origin: None,
            })
            .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("title"));
    }
}
