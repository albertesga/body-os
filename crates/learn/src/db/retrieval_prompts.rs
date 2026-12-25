//! Repository for retrieval prompts (Phase 8): generation from data templates, mirroring of the
//! card's own questions, and CRUD. Prompts are never deleted: they are archived.
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::knowledge::json;
use super::practice::{card_from_row, load_examples, CARD_SELECT};
use crate::domain::exercise::CardData;
use crate::domain::profile_rules::has_unsafe_chars;
use crate::domain::retrieval_prompt::{
    generate, scheduler_problem, select_templates, KnowledgeState, QuestionType, Scheduler,
    Template,
};
use crate::error::{AppError, AppResult, Issue};

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";
pub const PROMPT_MAX: usize = 2_000;
pub const ANSWER_MAX: usize = 20_000;
pub const OPTIONS_MAX: usize = 10;

fn invalid(path: &str, msg: impl Into<String>) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct RetrievalPrompt {
    pub id: i64,
    pub uid: String,
    pub item_id: i64,
    pub template_key: Option<String>,
    pub legacy_question_id: Option<i64>,
    pub knowledge_state: KnowledgeState,
    pub question_type: QuestionType,
    pub prompt: String,
    pub answer: String,
    pub options: Vec<String>,
    pub context: Value,
    pub scheduler: Scheduler,
    pub user_edited: bool,
    pub needs_review: bool,
    /// "template", "question" (the card's own question) or "user".
    pub origin: &'static str,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
}

const PROMPT_COLUMNS: &str = "id, uid, item_id, template_key, legacy_question_id, knowledge_state, question_type,
    prompt, answer, options_json, context_json, scheduler, user_edited, needs_review, created_at, updated_at, archived_at";

fn parse_enum<T>(s: String, f: impl Fn(&str) -> Option<T>) -> rusqlite::Result<T> {
    f(&s).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Text,
            format!("valor desconocido «{s}»").into(),
        )
    })
}

fn prompt_row(r: &rusqlite::Row) -> rusqlite::Result<RetrievalPrompt> {
    let template_key: Option<String> = r.get(3)?;
    let legacy: Option<i64> = r.get(4)?;
    Ok(RetrievalPrompt {
        id: r.get(0)?,
        uid: r.get(1)?,
        item_id: r.get(2)?,
        origin: if template_key.is_some() {
            "template"
        } else if legacy.is_some() {
            "question"
        } else {
            "user"
        },
        template_key,
        legacy_question_id: legacy,
        knowledge_state: parse_enum(r.get(5)?, KnowledgeState::parse)?,
        question_type: parse_enum(r.get(6)?, QuestionType::parse)?,
        prompt: r.get(7)?,
        answer: r.get(8)?,
        options: json(r.get(9)?)?,
        context: json(r.get(10)?)?,
        scheduler: parse_enum(r.get(11)?, Scheduler::parse)?,
        user_edited: r.get(12)?,
        needs_review: r.get(13)?,
        created_at: r.get(14)?,
        updated_at: r.get(15)?,
        archived_at: r.get(16)?,
    })
}

pub fn get_prompt(conn: &Connection, id: i64) -> AppResult<RetrievalPrompt> {
    conn.query_row(
        &format!("SELECT {PROMPT_COLUMNS} FROM retrieval_prompt WHERE id = ?1"),
        [id],
        prompt_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("La pregunta no existe".into()))
}

/// Prompts of a card ordered by knowledge state, then creation.
pub fn list_prompts(
    conn: &Connection,
    item_id: i64,
    include_archived: bool,
) -> AppResult<Vec<RetrievalPrompt>> {
    let mut rows = conn
        .prepare(&format!(
            "SELECT {PROMPT_COLUMNS} FROM retrieval_prompt WHERE item_id = ?1 {} ORDER BY id",
            if include_archived {
                ""
            } else {
                "AND archived_at IS NULL"
            }
        ))?
        .query_map([item_id], prompt_row)?
        .collect::<Result<Vec<_>, _>>()?;
    let order = |s: KnowledgeState| {
        KnowledgeState::ALL
            .iter()
            .position(|x| *x == s)
            .unwrap_or(99)
    };
    rows.sort_by_key(|p| (order(p.knowledge_state), p.id));
    Ok(rows)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptTemplate {
    pub key: String,
    pub domain_id: Option<String>,
    pub card_type_keys: Option<Vec<String>>,
    pub knowledge_state: KnowledgeState,
    pub question_type: QuestionType,
    pub prompt_pattern: String,
    pub scheduler: Scheduler,
}

pub fn load_templates(conn: &Connection) -> AppResult<Vec<Template>> {
    let rows = conn
        .prepare(
            "SELECT key, domain_id, card_type_keys_json, knowledge_state, question_type, prompt_pattern,
                    answer_refs_json, requires_json, scheduler
             FROM retrieval_prompt_template WHERE archived_at IS NULL ORDER BY sort_order, key",
        )?
        .query_map([], |r| {
            Ok(Template {
                key: r.get(0)?,
                domain_id: r.get(1)?,
                card_type_keys: r.get::<_, Option<String>>(2)?.map(json).transpose()?,
                state: parse_enum(r.get(3)?, KnowledgeState::parse)?,
                question_type: parse_enum(r.get(4)?, QuestionType::parse)?,
                pattern: r.get(5)?,
                answer_refs: json(r.get(6)?)?,
                requires: json(r.get(7)?)?,
                scheduler: parse_enum(r.get(8)?, Scheduler::parse)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Templates visible for a domain (its own and the generic ones).
pub fn list_templates(
    conn: &Connection,
    domain_id: Option<&str>,
) -> AppResult<Vec<PromptTemplate>> {
    Ok(load_templates(conn)?
        .into_iter()
        .filter(|t| match (domain_id, &t.domain_id) {
            (Some(d), Some(td)) => d == td,
            (Some(_), None) => true,
            (None, _) => true,
        })
        .map(|t| PromptTemplate {
            key: t.key,
            domain_id: t.domain_id,
            card_type_keys: t.card_type_keys,
            knowledge_state: t.state,
            question_type: t.question_type,
            prompt_pattern: t.pattern,
            scheduler: t.scheduler,
        })
        .collect())
}

fn needs_peers(templates: &[&Template]) -> bool {
    templates
        .iter()
        .flat_map(|t| t.requires.iter())
        .any(|r| r.starts_with("@distractors") || r.starts_with("@timeline_peers"))
}

/// Generates the template prompts and mirrors the card's own questions. Idempotent: one prompt per
/// template and card; user-edited and archived prompts are never overwritten or revived.
pub fn sync_item_prompts(conn: &Connection, item_id: i64) -> AppResult<()> {
    let head: Option<(String, i64, bool)> = conn
        .query_row(
            "SELECT domain_id, card_type_id, archived_at IS NOT NULL FROM knowledge_item WHERE id = ?1",
            [item_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((domain_id, type_id, archived)) = head else {
        return Ok(());
    };
    if archived {
        return Ok(());
    }
    mirror_questions(conn, item_id)?;
    let mut card = conn.query_row(
        &format!("{CARD_SELECT} WHERE i.id = ?1"),
        [item_id],
        card_from_row,
    )?;
    load_examples(conn, std::slice::from_mut(&mut card))?;
    let templates = load_templates(conn)?;
    let selected = select_templates(&templates, &domain_id, &card.type_key);
    let mut all: Vec<CardData> = vec![card.clone()];
    if needs_peers(&selected) {
        let peers = conn
            .prepare(&format!(
                "{CARD_SELECT} WHERE i.domain_id = ?1 AND i.archived_at IS NULL AND i.id <> ?2
                   AND (i.card_type_id = ?3 OR i.type_fields_json LIKE '%\"date\"%') ORDER BY i.id"
            ))?
            .query_map(params![domain_id, item_id, type_id], card_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        all.extend(peers);
    }
    let related_ids: Vec<i64> = conn
        .prepare(
            "SELECT CASE WHEN low_id = ?1 THEN high_id ELSE low_id END FROM knowledge_relation
             WHERE (low_id = ?1 OR high_id = ?1) AND removed_at IS NULL",
        )?
        .query_map([item_id], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    if related_ids
        .iter()
        .any(|id| !all.iter().any(|c| c.id == *id))
    {
        // Related cards of other types (comparison, timeline) need their data too.
        for id in &related_ids {
            if !all.iter().any(|c| c.id == *id) {
                if let Some(c) = conn
                    .query_row(
                        &format!(
                            "{CARD_SELECT} WHERE i.id = ?1 AND i.domain_id = ?2 AND i.archived_at IS NULL"
                        ),
                        params![id, domain_id],
                        card_from_row,
                    )
                    .optional()?
                {
                    all.push(c);
                }
            }
        }
    }
    for g in generate(&card, &domain_id, &all, &related_ids, &templates) {
        let existing: Option<(i64, bool, bool)> = conn
            .query_row(
                "SELECT id, user_edited, archived_at IS NOT NULL FROM retrieval_prompt WHERE item_id = ?1 AND template_key = ?2",
                params![item_id, g.template_key],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        match (g.draft, existing) {
            (Some(d), None) => {
                conn.execute(
                    "INSERT INTO retrieval_prompt (item_id, template_key, knowledge_state, question_type, prompt, answer,
                       options_json, context_json, scheduler)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        item_id,
                        g.template_key,
                        d.state.as_str(),
                        d.question_type.as_str(),
                        d.prompt,
                        d.answer,
                        serde_json::to_string(&d.options)?,
                        serde_json::to_string(&d.context)?,
                        d.scheduler.as_str(),
                    ],
                )?;
            }
            (Some(d), Some((id, false, false))) => {
                conn.execute(
                    &format!(
                        "UPDATE retrieval_prompt SET prompt = ?2, answer = ?3, options_json = ?4, context_json = ?5,
                           needs_review = 0, updated_at = {NOW}
                         WHERE id = ?1 AND (prompt <> ?2 OR answer <> ?3 OR options_json <> ?4 OR context_json <> ?5 OR needs_review <> 0)"
                    ),
                    params![
                        id,
                        d.prompt,
                        d.answer,
                        serde_json::to_string(&d.options)?,
                        serde_json::to_string(&d.context)?,
                    ],
                )?;
            }
            (Some(_), Some((id, true, false))) => {
                conn.execute(
                    "UPDATE retrieval_prompt SET needs_review = 0 WHERE id = ?1 AND needs_review <> 0",
                    [id],
                )?;
            }
            (None, Some((id, _, false))) => {
                conn.execute(
                    "UPDATE retrieval_prompt SET needs_review = 1 WHERE id = ?1 AND needs_review = 0",
                    [id],
                )?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// Each active question of the card is mirrored as a free-recall prompt of "meaning recall".
fn mirror_questions(conn: &Connection, item_id: i64) -> AppResult<()> {
    let questions = conn
        .prepare(
            "SELECT id, prompt, answer, archived_at IS NOT NULL FROM knowledge_question
             WHERE item_id = ?1 AND kind = 'question'",
        )?
        .query_map([item_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (qid, prompt, answer, q_archived) in questions {
        let existing: Option<(i64, bool, bool)> = conn
            .query_row(
                "SELECT id, user_edited, archived_at IS NOT NULL FROM retrieval_prompt WHERE legacy_question_id = ?1",
                [qid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        match existing {
            None if !q_archived => {
                conn.execute(
                    "INSERT INTO retrieval_prompt (item_id, legacy_question_id, knowledge_state, question_type, prompt, answer, scheduler)
                     VALUES (?1, ?2, 'meaning_recall', 'free_recall', ?3, ?4, 'fsrs')",
                    params![item_id, qid, prompt, answer],
                )?;
            }
            Some((id, _, false)) if q_archived => {
                conn.execute(
                    &format!("UPDATE retrieval_prompt SET archived_at = {NOW}, updated_at = {NOW} WHERE id = ?1"),
                    [id],
                )?;
            }
            Some((id, edited, archived)) if !q_archived => {
                if archived {
                    conn.execute(
                        "UPDATE retrieval_prompt SET archived_at = NULL WHERE id = ?1",
                        [id],
                    )?;
                }
                if !edited {
                    conn.execute(
                        &format!(
                            "UPDATE retrieval_prompt SET prompt = ?2, answer = ?3, updated_at = {NOW}
                             WHERE id = ?1 AND (prompt <> ?2 OR answer <> ?3)"
                        ),
                        params![id, prompt, answer],
                    )?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Generates prompts for every active card that never had them (run once after the migration).
pub fn backfill(conn: &mut Connection) -> AppResult<()> {
    let done: Option<String> = conn
        .query_row(
            "SELECT value FROM app_meta WHERE key = 'retrieval_prompts_backfill'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if done.is_some() {
        return Ok(());
    }
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM knowledge_item WHERE archived_at IS NULL ORDER BY id")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let tx = conn.transaction()?;
    for id in ids {
        sync_item_prompts(&tx, id)?;
    }
    tx.execute(
        "INSERT INTO app_meta (key, value) VALUES ('retrieval_prompts_backfill', '1')",
        [],
    )?;
    tx.commit()?;
    Ok(())
}

// ---------- user prompts ----------

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PromptInput {
    pub knowledge_state: KnowledgeState,
    pub question_type: QuestionType,
    pub prompt: String,
    #[serde(default)]
    pub answer: String,
    #[serde(default)]
    pub options: Vec<String>,
    /// Default: the scheduler of the knowledge state.
    #[serde(default)]
    pub scheduler: Option<Scheduler>,
}

fn validate(input: &PromptInput) -> AppResult<Scheduler> {
    let mut issues = vec![];
    let prompt = input.prompt.trim();
    if prompt.is_empty() {
        issues.push(Issue::new("prompt", "El enunciado es obligatorio"));
    } else if prompt.chars().count() > PROMPT_MAX {
        issues.push(Issue::new(
            "prompt",
            format!("El enunciado admite como máximo {PROMPT_MAX} caracteres"),
        ));
    }
    if input.answer.chars().count() > ANSWER_MAX {
        issues.push(Issue::new("answer", "La respuesta es demasiado larga"));
    }
    if has_unsafe_chars(prompt)
        || has_unsafe_chars(&input.answer)
        || input.options.iter().any(|o| has_unsafe_chars(o))
    {
        issues.push(Issue::new(
            "prompt",
            "El texto contiene caracteres de control no permitidos",
        ));
    }
    if input.question_type == QuestionType::MultipleChoice {
        let opts: Vec<&str> = input.options.iter().map(|o| o.trim()).collect();
        if opts.len() < 2 || opts.len() > OPTIONS_MAX || opts.iter().any(|o| o.is_empty()) {
            issues.push(Issue::new(
                "options",
                format!("La opción múltiple necesita entre 2 y {OPTIONS_MAX} opciones no vacías"),
            ));
        } else if !opts.contains(&input.answer.trim()) {
            issues.push(Issue::new(
                "answer",
                "La respuesta debe ser una de las opciones",
            ));
        }
    }
    let scheduler = input
        .scheduler
        .unwrap_or_else(|| input.knowledge_state.default_scheduler());
    if let Some(msg) = scheduler_problem(input.knowledge_state, scheduler) {
        issues.push(Issue::new("scheduler", msg));
    }
    if issues.is_empty() {
        Ok(scheduler)
    } else {
        Err(AppError::issues(issues))
    }
}

fn clean_options(input: &PromptInput) -> Vec<String> {
    if input.question_type == QuestionType::MultipleChoice {
        input.options.iter().map(|o| o.trim().to_string()).collect()
    } else {
        vec![]
    }
}

pub fn create_prompt(
    conn: &mut Connection,
    item_id: i64,
    input: &PromptInput,
) -> AppResult<RetrievalPrompt> {
    let scheduler = validate(input)?;
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM knowledge_item WHERE id = ?1)",
        [item_id],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(AppError::NotFound("La tarjeta no existe".into()));
    }
    conn.execute(
        "INSERT INTO retrieval_prompt (item_id, knowledge_state, question_type, prompt, answer, options_json, scheduler, user_edited)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1)",
        params![
            item_id,
            input.knowledge_state.as_str(),
            input.question_type.as_str(),
            input.prompt.trim(),
            input.answer.trim(),
            serde_json::to_string(&clean_options(input))?,
            scheduler.as_str(),
        ],
    )?;
    get_prompt(conn, conn.last_insert_rowid())
}

pub fn update_prompt(
    conn: &mut Connection,
    id: i64,
    input: &PromptInput,
) -> AppResult<RetrievalPrompt> {
    let scheduler = validate(input)?;
    let current = get_prompt(conn, id)?;
    if current.archived_at.is_some() {
        return Err(invalid("id", "La pregunta está archivada"));
    }
    conn.execute(
        &format!(
            "UPDATE retrieval_prompt SET knowledge_state = ?2, question_type = ?3, prompt = ?4, answer = ?5,
               options_json = ?6, scheduler = ?7, user_edited = 1, needs_review = 0, updated_at = {NOW}
             WHERE id = ?1"
        ),
        params![
            id,
            input.knowledge_state.as_str(),
            input.question_type.as_str(),
            input.prompt.trim(),
            input.answer.trim(),
            serde_json::to_string(&clean_options(input))?,
            scheduler.as_str(),
        ],
    )?;
    get_prompt(conn, id)
}

/// Archiving keeps the prompt and its review history. A card's own question is archived from the
/// card editor (it is the same record there).
pub fn archive_prompt(conn: &mut Connection, id: i64) -> AppResult<()> {
    let p = get_prompt(conn, id)?;
    if p.legacy_question_id.is_some() {
        return Err(invalid(
            "id",
            "Esta pregunta es de la tarjeta: quítala desde el editor de la tarjeta",
        ));
    }
    conn.execute(
        &format!("UPDATE retrieval_prompt SET archived_at = ifnull(archived_at, {NOW}), updated_at = {NOW} WHERE id = ?1"),
        [id],
    )?;
    Ok(())
}

pub fn regenerate(conn: &mut Connection, item_id: i64) -> AppResult<Vec<RetrievalPrompt>> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM knowledge_item WHERE id = ?1)",
        [item_id],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(AppError::NotFound("La tarjeta no existe".into()));
    }
    let tx = conn.transaction()?;
    sync_item_prompts(&tx, item_id)?;
    tx.commit()?;
    list_prompts(conn, item_id, false)
}

#[cfg(test)]
#[path = "retrieval_prompts_tests.rs"]
mod tests;
