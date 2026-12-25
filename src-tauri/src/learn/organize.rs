//! Order of the user: topics, collections, tags and their own types of card. And, in each card,
//! its questions and the times it was used.

use body_os_learn::db::knowledge::{self as cards, ApplicationInput};
use body_os_learn::db::knowledge_organization::{
    self as repo, NodeInput, NodeUpdate, Tag, TreeNode,
};
use body_os_learn::db::retrieval_prompts::{self as questions, PromptInput, RetrievalPrompt};
use body_os_learn::domain::knowledge::{normalize, CardType, CardTypeInput};
use body_os_learn::error::AppResult as EngineResult;
use body_os_learn::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::library::{detail, CardDetail};
use crate::commands::AppState;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Organization {
    /// The archived ones too: the interface leaves them out of the filters.
    pub topics: Vec<TreeNode>,
    pub collections: Vec<TreeNode>,
    pub tags: Vec<Tag>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum GroupKind {
    Topic,
    Collection,
}

/// A topic or a collection, whole: what is not sent is left empty.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct GroupInput {
    pub kind: GroupKind,
    /// `null` creates it.
    pub id: Option<i64>,
    pub name: String,
    pub parent_id: Option<i64>,
    /// Only for a new topic.
    pub domain_id: Option<String>,
    /// Only for collections.
    pub description: String,
    pub archived: bool,
}

fn organization(c: &Connection) -> EngineResult<Organization> {
    Ok(Organization {
        topics: repo::list_topics(c, true)?,
        collections: repo::list_collections(c, true)?,
        tags: repo::list_tags(c)?,
    })
}

#[tauri::command(async)]
pub fn learn_get_organization(state: State<'_, AppState>) -> Result<Organization, AppError> {
    state.learn(|c| organization(c))
}

#[tauri::command(async)]
pub fn learn_save_group(
    state: State<'_, AppState>,
    input: GroupInput,
) -> Result<Organization, AppError> {
    state.learn_save_group(&input)
}

/// Changes the name of a tag in every card. If another one already has it, both become one.
#[tauri::command(async)]
pub fn learn_rename_tag(
    state: State<'_, AppState>,
    id: i64,
    name: String,
) -> Result<Organization, AppError> {
    state.learn_rename_tag(id, &name)
}

#[tauri::command(async)]
pub fn learn_save_card_type(
    state: State<'_, AppState>,
    id: Option<i64>,
    input: CardTypeInput,
) -> Result<CardType, AppError> {
    state.learn(|c| match id {
        Some(id) => cards::update_card_type(c, id, input),
        None => cards::create_card_type(c, input),
    })
}

#[tauri::command(async)]
pub fn learn_list_card_questions(
    state: State<'_, AppState>,
    card_id: i64,
) -> Result<Vec<RetrievalPrompt>, AppError> {
    state.learn(|c| questions::list_prompts(c, card_id, false))
}

#[tauri::command(async)]
pub fn learn_save_card_question(
    state: State<'_, AppState>,
    card_id: i64,
    id: Option<i64>,
    input: PromptInput,
) -> Result<Vec<RetrievalPrompt>, AppError> {
    state.learn(|c| {
        match id {
            Some(id) => questions::update_prompt(c, id, &input)?,
            None => questions::create_prompt(c, card_id, &input)?,
        };
        questions::list_prompts(c, card_id, false)
    })
}

/// Stops asking a question. What was answered to it stays.
#[tauri::command(async)]
pub fn learn_archive_card_question(
    state: State<'_, AppState>,
    card_id: i64,
    id: i64,
) -> Result<Vec<RetrievalPrompt>, AppError> {
    state.learn(|c| {
        questions::archive_prompt(c, id)?;
        questions::list_prompts(c, card_id, false)
    })
}

/// Makes again the questions that come from the fields of the card. The user's own stay.
#[tauri::command(async)]
pub fn learn_regenerate_card_questions(
    state: State<'_, AppState>,
    card_id: i64,
) -> Result<Vec<RetrievalPrompt>, AppError> {
    state.learn(|c| questions::regenerate(c, card_id))
}

/// The user used the card outside the app.
#[tauri::command(async)]
pub fn learn_record_card_use(
    state: State<'_, AppState>,
    input: ApplicationInput,
) -> Result<CardDetail, AppError> {
    state.learn(|c| {
        let card = cards::record_application(c, &input)?;
        detail(c, card)
    })
}

impl AppState {
    pub fn learn_save_group(&self, input: &GroupInput) -> Result<Organization, AppError> {
        self.learn(|c| {
            match input.id {
                None => {
                    let new = NodeInput {
                        name: input.name.clone(),
                        parent_id: input.parent_id,
                        domain_id: input.domain_id.clone(),
                        description: input.description.clone(),
                    };
                    match input.kind {
                        GroupKind::Topic => repo::create_topic(c, &new)?,
                        GroupKind::Collection => repo::create_collection(c, &new)?,
                    }
                }
                Some(id) => {
                    let change = NodeUpdate {
                        name: Some(input.name.clone()),
                        parent_id: Some(input.parent_id),
                        domain_id: Some(input.domain_id.clone()),
                        description: (input.kind == GroupKind::Collection)
                            .then(|| input.description.clone()),
                        archived: Some(input.archived),
                    };
                    match input.kind {
                        GroupKind::Topic => repo::update_topic(c, id, &change)?,
                        GroupKind::Collection => repo::update_collection(c, id, &change)?,
                    }
                }
            };
            organization(c)
        })
    }

    pub fn learn_rename_tag(&self, id: i64, name: &str) -> Result<Organization, AppError> {
        self.learn(|c| {
            let wanted = normalize(name.trim());
            let other = repo::list_tags(c)?
                .into_iter()
                .find(|t| t.id != id && normalize(&t.name) == wanted);
            match other {
                Some(t) => repo::merge_tags(c, id, t.id)?,
                None => repo::rename_tag(c, id, name)?,
            };
            organization(c)
        })
    }
}

#[cfg(test)]
pub(super) mod tests {
    use body_os_learn::db::knowledge_search::{search, SearchQuery};
    use body_os_learn::db::review;
    use serde_json::{json, Value};

    use super::super::library::SaveCardInput;
    use super::super::testing::ready;
    use super::*;
    use crate::error::AppErrorKind;

    /// A plain note with whatever else the test needs.
    pub(crate) fn card(s: &AppState, title: &str, domain: &str, extra: Value) -> CardDetail {
        let types = s.learn(|c| cards::list_card_types(c, None)).unwrap();
        let note = types
            .iter()
            .find(|t| t.key == "note" && t.domain_id.is_none())
            .unwrap();
        let mut content = json!({"title": title, "domainId": domain, "cardTypeId": note.id});
        for (k, v) in extra.as_object().unwrap() {
            content[k] = v.clone();
        }
        s.learn_save_card(&SaveCardInput {
            id: None,
            expected_version: None,
            content: serde_json::from_value(content).unwrap(),
            origin: None,
        })
        .unwrap()
    }

    fn topic(s: &AppState, name: &str, parent: Option<i64>) -> Result<i64, AppError> {
        let o = s.learn_save_group(&GroupInput {
            kind: GroupKind::Topic,
            id: None,
            name: name.into(),
            parent_id: parent,
            domain_id: Some("english".into()),
            description: String::new(),
            archived: false,
        })?;
        Ok(o.topics.iter().find(|t| t.name == name).unwrap().id)
    }

    fn found(s: &AppState, query: Value) -> Vec<String> {
        let q: SearchQuery = serde_json::from_value(query).unwrap();
        let hits = s.learn(|c| search(c, &q)).unwrap().items;
        hits.into_iter().map(|h| h.item.title).collect()
    }

    fn move_topic(
        s: &AppState,
        id: i64,
        parent: Option<i64>,
        archived: bool,
    ) -> Result<(), AppError> {
        s.learn_save_group(&GroupInput {
            kind: GroupKind::Topic,
            id: Some(id),
            name: "Vocabulario".into(),
            parent_id: parent,
            domain_id: None,
            description: String::new(),
            archived,
        })
        .map(|_| ())
    }

    #[test]
    fn a_topic_finds_the_cards_of_its_subtopics() {
        let s = ready();
        let words = topic(&s, "Vocabulario", None).unwrap();
        let verbs = topic(&s, "Phrasal verbs", Some(words)).unwrap();
        card(&s, "give up", "english", json!({"topicIds": [verbs]}));
        assert_eq!(found(&s, json!({"topicId": words})), ["give up"]);
        assert_eq!(
            move_topic(&s, words, Some(verbs), false).unwrap_err().kind,
            AppErrorKind::Validation,
            "un tema no cabe en su propio subtema"
        );
        move_topic(&s, words, None, true).unwrap();
        assert_eq!(found(&s, json!({"text": "give up"})), ["give up"]);
    }

    #[test]
    fn a_topic_can_change_what_it_is_about() {
        let s = ready();
        let id = topic(&s, "Vocabulario", None).unwrap();
        card(&s, "give up", "english", json!({"topicIds": [id]}));
        let about = |domain: Option<&str>| {
            s.learn_save_group(&GroupInput {
                kind: GroupKind::Topic,
                id: Some(id),
                name: "Vocabulario".into(),
                parent_id: None,
                domain_id: domain.map(Into::into),
                description: String::new(),
                archived: false,
            })
            .map(|o| o.topics.into_iter().find(|t| t.id == id).unwrap().domain_id)
        };
        assert_eq!(
            about(Some("rhetoric")).unwrap().as_deref(),
            Some("rhetoric")
        );
        assert_eq!(found(&s, json!({"topicId": id})), ["give up"]);
        assert_eq!(about(None).unwrap(), None);
        let e = about(Some("nada")).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("domainId"));
    }

    #[test]
    fn renaming_a_tag_to_another_one_joins_them() {
        let s = ready();
        card(&s, "give up", "english", json!({"tags": ["phrasal"]}));
        card(
            &s,
            "look into",
            "english",
            json!({"tags": ["Phrasal verbs"]}),
        );
        let tags = |o: Organization| -> Vec<(String, i64)> {
            o.tags.into_iter().map(|t| (t.name, t.item_count)).collect()
        };
        let all = s.learn(|c| organization(c)).unwrap();
        let id = all.tags.iter().find(|t| t.name == "phrasal").unwrap().id;
        let joined = s.learn_rename_tag(id, " phrasal verbs ").unwrap();
        assert_eq!(tags(joined), [("Phrasal verbs".into(), 2)]);
        assert!(s.learn_rename_tag(id, "otra").is_err(), "ya no existe");
    }

    #[test]
    fn a_retired_field_keeps_what_it_had() {
        let s = ready();
        let kind = |archived: bool| -> CardTypeInput {
            serde_json::from_value(json!({
                "domainId": "rhetoric", "label": "Receta de discurso",
                "fields": [
                    {"key": "hook", "label": "Gancho", "kind": "text"},
                    {"key": "close", "label": "Cierre", "kind": "text", "archived": archived}
                ]
            }))
            .unwrap()
        };
        let t = s
            .learn(|c| cards::create_card_type(c, kind(false)))
            .unwrap();
        let made = card(
            &s,
            "Boda",
            "rhetoric",
            json!({"cardTypeId": t.id, "typeFields": {"hook": "Una foto", "close": "Un brindis"}}),
        );
        s.learn(|c| cards::update_card_type(c, t.id, kind(true)))
            .unwrap();
        let after = s.learn(|c| cards::get_item(c, made.card.id)).unwrap();
        assert_eq!(after.content.type_fields["close"], "Un brindis");
        assert!(after.card_type.fields[1].archived);
    }

    #[test]
    fn a_question_of_the_user_joins_the_reviews_and_can_leave() {
        let s = ready();
        let id = card(&s, "Pericles", "history", json!({})).card.id;
        let q: PromptInput = serde_json::from_value(json!({
            "knowledgeState": "meaning_recall", "questionType": "short_answer",
            "prompt": "¿Quién dirigió Atenas?", "answer": "Pericles"
        }))
        .unwrap();
        let asked = |s: &AppState| -> bool {
            let queue = s.learn(|c| review::get_queue(c, None, Some(0))).unwrap();
            let mine = "¿Quién dirigió Atenas?";
            queue.items.iter().any(|i| i.prompt.prompt == mine)
        };
        assert!(!asked(&s));
        let made = s.learn(|c| questions::create_prompt(c, id, &q)).unwrap();
        assert!(asked(&s));
        s.learn(|c| questions::archive_prompt(c, made.id)).unwrap();
        assert!(!asked(&s));
    }

    #[test]
    fn using_a_card_is_not_remembering_it() {
        let s = ready();
        let id = card(&s, "give up", "english", json!({})).card.id;
        let used = s
            .learn(|c| {
                let input: ApplicationInput = serde_json::from_value(json!({
                    "itemId": id, "kind": "real_world", "description": "En una reunión",
                    "occurredOn": "2026-12-20"
                }))
                .unwrap();
                let card = cards::record_application(c, &input)?;
                detail(c, card)
            })
            .unwrap();
        let reached: Vec<&str> = used
            .milestones
            .iter()
            .filter(|m| m.reached)
            .map(|m| m.key)
            .collect();
        assert!(reached.contains(&"applied"), "{reached:?}");
        assert!(!reached.contains(&"recalled"), "{reached:?}");
        assert_eq!(used.card.applications[0].occurred_on, "2026-12-20");
        assert_eq!(used.reviews, 0);
    }
}
