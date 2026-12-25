//! Repository for knowledge cards. Every create/edit is atomic and writes an immutable version
//! snapshot; history tables are append-only (enforced by triggers in migration 0004).
use std::collections::{BTreeSet, HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::knowledge::*;
use crate::domain::knowledge_status::{
    self as rules, EvidenceFacts, Retrieval, RetrievalOutcome, StatusOption, StatusRules,
};
use crate::error::{AppError, AppResult, Issue};

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Source {
    pub id: i64,
    pub kind: SourceKind,
    pub title: String,
    pub author: String,
    pub url: String,
    pub publisher: String,
    pub published_on: String,
    pub reliability_notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Citation {
    pub id: i64,
    pub source: Source,
    pub page: String,
    pub timestamp_seconds: Option<i64>,
    pub excerpt: String,
    pub captured_at: Option<String>,
    pub notes: String,
    pub created_at: String,
    pub removed_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excerpt_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct RelatedItem {
    pub id: i64,
    pub title: String,
    pub domain_id: String,
    pub status: KnowledgeStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Evidence {
    pub id: i64,
    pub kind: String,
    pub outcome: Option<RetrievalOutcome>,
    pub notes: String,
    pub occurred_at: String,
    pub origin: String,
    pub corrects_id: Option<i64>,
    pub corrected: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Application {
    pub id: i64,
    pub kind: String,
    pub description: String,
    pub occurred_on: String,
    pub corrects_id: Option<i64>,
    pub corrected: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ItemDetail {
    pub id: i64,
    pub uid: String,
    /// The editable state; send it back (modified) to `update_knowledge_item`.
    pub content: ItemInput,
    pub card_type: CardType,
    pub status: KnowledgeStatus,
    pub review_state: String,
    pub last_reviewed_at: Option<String>,
    pub is_favorite: bool,
    pub current_version: i64,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
    pub citations: Vec<Citation>,
    pub related: Vec<RelatedItem>,
    pub evidence: Vec<Evidence>,
    pub applications: Vec<Application>,
    pub status_options: Vec<StatusOption>,
    /// The capture this card was created from, if any.
    pub captured_from: Option<crate::db::capture::CapturedFrom>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ItemSummary {
    pub id: i64,
    pub uid: String,
    pub title: String,
    pub short_definition: String,
    pub domain_id: String,
    pub card_type_id: i64,
    pub card_type_label: String,
    pub status: KnowledgeStatus,
    pub is_favorite: bool,
    pub next_review_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct VersionMeta {
    pub version_no: i64,
    pub change_kind: String,
    pub created_at: String,
}

/// Payload stored in `knowledge_item_version.payload_json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotPayload {
    pub schema: u32,
    pub status: KnowledgeStatus,
    pub content: ItemInput,
    pub citations: Vec<Citation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_record_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSnapshot {
    pub version_no: i64,
    pub change_kind: String,
    pub created_at: String,
    pub payload: SnapshotPayload,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusChange {
    pub id: i64,
    pub from_status: Option<String>,
    pub to_status: String,
    pub reason: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ListFilter {
    pub domain_id: Option<String>,
    pub include_archived: bool,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Create,
    Edit,
    Restore,
    Import,
}

impl ChangeKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Edit => "edit",
            Self::Restore => "restore",
            Self::Import => "import",
        }
    }
}

pub(crate) fn json<T: serde::de::DeserializeOwned>(s: String) -> rusqlite::Result<T> {
    serde_json::from_str(&s).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn enum_text<T: Serialize>(v: &T) -> AppResult<String> {
    match serde_json::to_value(v)? {
        serde_json::Value::String(s) => Ok(s),
        _ => Err(AppError::Internal("enum is not a string".into())),
    }
}

fn parse_enum<T: serde::de::DeserializeOwned>(s: String) -> rusqlite::Result<T> {
    json(serde_json::Value::String(s).to_string())
}

fn invalid(path: &str, msg: impl Into<String>) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

// ---------- card types ----------

fn card_type_row(r: &rusqlite::Row) -> rusqlite::Result<CardType> {
    Ok(CardType {
        id: r.get(0)?,
        domain_id: r.get(1)?,
        key: r.get(2)?,
        label: r.get(3)?,
        fields: json(r.get(4)?)?,
        is_builtin: r.get(5)?,
        archived: r.get::<_, Option<String>>(6)?.is_some(),
    })
}

const CARD_TYPE_COLS: &str = "id, domain_id, key, label, fields_json, is_builtin, archived_at";

pub fn get_card_type(conn: &Connection, id: i64) -> AppResult<CardType> {
    conn.query_row(
        &format!("SELECT {CARD_TYPE_COLS} FROM knowledge_card_type WHERE id = ?1"),
        [id],
        card_type_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("El tipo de tarjeta no existe".into()))
}

/// Active types for a domain (its own plus generic ones), or all active types.
pub fn list_card_types(conn: &Connection, domain_id: Option<&str>) -> AppResult<Vec<CardType>> {
    let sql = format!(
        "SELECT {CARD_TYPE_COLS} FROM knowledge_card_type
         WHERE archived_at IS NULL AND (?1 IS NULL OR domain_id IS NULL OR domain_id = ?1)
         ORDER BY domain_id IS NOT NULL DESC, domain_id, sort_order, id"
    );
    let rows = conn
        .prepare(&sql)?
        .query_map([domain_id], card_type_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn field_key(label: &str) -> String {
    crate::domain::profile::slugify(label).replace('-', "_")
}

/// Fills missing keys of new fields from their labels, keeping keys unique.
fn assign_field_keys(fields: &mut [FieldDef]) {
    let mut used: BTreeSet<String> = fields
        .iter()
        .filter(|f| !f.key.is_empty())
        .map(|f| f.key.clone())
        .collect();
    for f in fields.iter_mut().filter(|f| f.key.is_empty()) {
        let base = field_key(&f.label);
        let mut key = base.clone();
        let mut n = 2;
        while used.contains(&key) {
            key = format!("{base}_{n}");
            n += 1;
        }
        used.insert(key.clone());
        f.key = key;
    }
}

fn check_type_label_unique(
    conn: &Connection,
    domain_id: Option<&str>,
    label: &str,
    exclude: Option<i64>,
) -> AppResult<()> {
    let rows = conn
        .prepare("SELECT id, label FROM knowledge_card_type WHERE domain_id IS ?1")?
        .query_map([domain_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    if rows
        .iter()
        .any(|(id, l)| Some(*id) != exclude && normalize(l) == normalize(label))
    {
        return Err(invalid(
            "label",
            format!("Ya existe un tipo llamado «{}»", label.trim()),
        ));
    }
    Ok(())
}

pub fn create_card_type(conn: &mut Connection, mut input: CardTypeInput) -> AppResult<CardType> {
    assign_field_keys(&mut input.fields);
    let issues = validate_card_type(&input, None);
    if !issues.is_empty() {
        return Err(AppError::issues(issues));
    }
    let tx = conn.transaction()?;
    if let Some(d) = &input.domain_id {
        if !domain_exists(&tx, d)? {
            return Err(invalid("domainId", "El dominio no existe"));
        }
    }
    check_type_label_unique(&tx, input.domain_id.as_deref(), &input.label, None)?;
    let base = field_key(&input.label);
    let mut key = base.clone();
    let mut n = 2;
    while tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM knowledge_card_type WHERE domain_id IS ?1 AND key = ?2)",
        params![input.domain_id, key],
        |r| r.get::<_, bool>(0),
    )? {
        key = format!("{base}_{n}");
        n += 1;
    }
    tx.execute(
        "INSERT INTO knowledge_card_type (domain_id, key, label, fields_json, is_builtin) VALUES (?1, ?2, ?3, ?4, 0)",
        params![input.domain_id, key, input.label.trim(), serde_json::to_string(&input.fields)?],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    get_card_type(conn, id)
}

pub fn update_card_type(
    conn: &mut Connection,
    id: i64,
    mut input: CardTypeInput,
) -> AppResult<CardType> {
    let tx = conn.transaction()?;
    let prev = get_card_type(&tx, id)?;
    assign_field_keys(&mut input.fields);
    let issues = validate_card_type(&input, Some(&prev));
    if !issues.is_empty() {
        return Err(AppError::issues(issues));
    }
    check_type_label_unique(&tx, input.domain_id.as_deref(), &input.label, Some(id))?;
    tx.execute(
        &format!("UPDATE knowledge_card_type SET label = ?2, fields_json = ?3, updated_at = {NOW} WHERE id = ?1"),
        params![id, input.label.trim(), serde_json::to_string(&input.fields)?],
    )?;
    tx.commit()?;
    get_card_type(conn, id)
}

pub(crate) fn domain_exists(conn: &Connection, id: &str) -> AppResult<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM learning_domain WHERE id = ?1)",
        [id],
        |r| r.get(0),
    )?)
}

// ---------- reading ----------

fn source_row(r: &rusqlite::Row, o: usize) -> rusqlite::Result<Source> {
    Ok(Source {
        id: r.get(o)?,
        kind: parse_enum(r.get(o + 1)?)?,
        title: r.get(o + 2)?,
        author: r.get(o + 3)?,
        url: r.get(o + 4)?,
        publisher: r.get(o + 5)?,
        published_on: r.get(o + 6)?,
        reliability_notes: r.get(o + 7)?,
        created_at: r.get(o + 8)?,
    })
}

const SOURCE_COLS: &str =
    "s.id, s.kind, s.title, s.author, s.url, s.publisher, s.published_on, s.reliability_notes, s.created_at";

pub fn list_sources(conn: &Connection, query: Option<&str>, limit: u32) -> AppResult<Vec<Source>> {
    let q = query
        .map(|q| format!("%{}%", q.trim().replace(['%', '_'], "")))
        .unwrap_or_else(|| "%".into());
    let rows = conn
        .prepare(&format!(
            "SELECT {SOURCE_COLS} FROM knowledge_source s
             WHERE s.archived_at IS NULL AND (s.title LIKE ?1 OR s.author LIKE ?1 OR s.url LIKE ?1)
             ORDER BY s.created_at DESC, s.id DESC LIMIT ?2"
        ))?
        .query_map(params![q, limit.clamp(1, 200)], |r| source_row(r, 0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn citations(conn: &Connection, item_id: i64, include_removed: bool) -> AppResult<Vec<Citation>> {
    let rows = conn
        .prepare(&format!(
            "SELECT c.id, c.page, c.timestamp_seconds, c.excerpt, c.captured_at, c.notes, c.created_at, c.removed_at, {SOURCE_COLS}, c.excerpt_id, c.timestamp_id
             FROM knowledge_item_source c JOIN knowledge_source s ON s.id = c.source_id
             WHERE c.item_id = ?1 AND (?2 OR c.removed_at IS NULL) ORDER BY c.id"
        ))?
        .query_map(params![item_id, include_removed], |r| {
            Ok(Citation {
                id: r.get(0)?,
                page: r.get(1)?,
                timestamp_seconds: r.get(2)?,
                excerpt: r.get(3)?,
                captured_at: r.get(4)?,
                notes: r.get(5)?,
                created_at: r.get(6)?,
                removed_at: r.get(7)?,
                source: source_row(r, 8)?,
                excerpt_id: r.get(17)?,
                timestamp_id: r.get(18)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

struct ItemRow {
    uid: String,
    content: ItemInput,
    status: KnowledgeStatus,
    review_state: String,
    is_favorite: bool,
    current_version: i64,
    created_at: String,
    updated_at: String,
    archived_at: Option<String>,
}

fn item_row(conn: &Connection, id: i64) -> AppResult<ItemRow> {
    let row = conn
        .query_row(
            "SELECT uid, domain_id, card_type_id, subcategory_option_id, title, short_definition, explanation,
                    own_explanation, context, notes, related_concepts_json, type_fields_json, personal_example,
                    real_world_application, writing_application, speaking_application, related_skills_json,
                    status, difficulty, confidence, review_state, next_review_at, is_favorite, current_version,
                    created_at, updated_at, archived_at
             FROM knowledge_item WHERE id = ?1",
            [id],
            |r| {
                Ok(ItemRow {
                    uid: r.get(0)?,
                    content: ItemInput {
                        domain_id: r.get(1)?,
                        card_type_id: r.get(2)?,
                        subcategory_option_id: r.get(3)?,
                        title: r.get(4)?,
                        short_definition: r.get(5)?,
                        explanation: r.get(6)?,
                        own_explanation: r.get(7)?,
                        context: r.get(8)?,
                        notes: r.get(9)?,
                        related_concepts: json(r.get(10)?)?,
                        type_fields: json(r.get(11)?)?,
                        personal_example: r.get(12)?,
                        real_world_application: r.get(13)?,
                        writing_application: r.get(14)?,
                        speaking_application: r.get(15)?,
                        related_skills: json(r.get(16)?)?,
                        difficulty: r.get(18)?,
                        confidence: r.get(19)?,
                        next_review_at: r.get(21)?,
                        ..Default::default()
                    },
                    status: parse_enum(r.get(17)?)?,
                    review_state: r.get(20)?,
                    is_favorite: r.get(22)?,
                    current_version: r.get(23)?,
                    created_at: r.get(24)?,
                    updated_at: r.get(25)?,
                    archived_at: r.get(26)?,
                })
            },
        )
        .optional()?;
    row.ok_or_else(|| AppError::NotFound("La tarjeta no existe".into()))
}

/// Current editable content of a card, including child records with their ids.
fn load_content(conn: &Connection, id: i64) -> AppResult<(ItemRow, Vec<Citation>)> {
    let mut row = item_row(conn, id)?;
    let c = &mut row.content;
    c.tags = conn
        .prepare("SELECT t.name FROM knowledge_item_tag it JOIN knowledge_tag t ON t.id = it.tag_id WHERE it.item_id = ?1 ORDER BY t.norm_name")?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    c.examples = conn
        .prepare("SELECT id, kind, text, translation FROM knowledge_example WHERE item_id = ?1 AND archived_at IS NULL ORDER BY sort_order, id")?
        .query_map([id], |r| {
            Ok(ExampleInput { id: Some(r.get(0)?), kind: parse_enum(r.get(1)?)?, text: r.get(2)?, translation: r.get(3)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    c.questions = conn
        .prepare("SELECT id, kind, prompt, answer FROM knowledge_question WHERE item_id = ?1 AND archived_at IS NULL ORDER BY sort_order, id")?
        .query_map([id], |r| {
            Ok(QuestionInput { id: Some(r.get(0)?), kind: parse_enum(r.get(1)?)?, prompt: r.get(2)?, answer: r.get(3)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let cits = citations(conn, id, false)?;
    c.citations = cits
        .iter()
        .map(|x| CitationInput {
            id: Some(x.id),
            source_id: Some(x.source.id),
            new_source: None,
            page: x.page.clone(),
            timestamp_seconds: x.timestamp_seconds,
            excerpt: x.excerpt.clone(),
            captured_at: x.captured_at.clone(),
            notes: x.notes.clone(),
            excerpt_id: x.excerpt_id,
            timestamp_id: x.timestamp_id,
        })
        .collect();
    c.related_item_ids = related(conn, id)?.into_iter().map(|r| r.id).collect();
    c.topic_ids = conn
        .prepare("SELECT topic_id FROM knowledge_item_topic WHERE item_id = ?1 ORDER BY topic_id")?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<Vec<i64>, _>>()?;
    c.collection_ids = conn
        .prepare("SELECT collection_id FROM knowledge_collection_item WHERE item_id = ?1 ORDER BY collection_id")?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<Vec<i64>, _>>()?;
    Ok((row, cits))
}

pub(crate) fn related(conn: &Connection, id: i64) -> AppResult<Vec<RelatedItem>> {
    let rows = conn
        .prepare(
            "SELECT i.id, i.title, i.domain_id, i.status FROM knowledge_relation r
             JOIN knowledge_item i ON i.id = CASE WHEN r.low_id = ?1 THEN r.high_id ELSE r.low_id END
             WHERE (r.low_id = ?1 OR r.high_id = ?1) AND r.removed_at IS NULL ORDER BY i.title",
        )?
        .query_map([id], |r| {
            Ok(RelatedItem { id: r.get(0)?, title: r.get(1)?, domain_id: r.get(2)?, status: parse_enum(r.get(3)?)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub(crate) fn evidence(conn: &Connection, id: i64) -> AppResult<Vec<Evidence>> {
    let rows = conn
        .prepare(
            "SELECT e.id, e.kind, e.outcome, e.notes, e.occurred_at, e.origin, e.corrects_id, e.created_at,
                    EXISTS (SELECT 1 FROM knowledge_evidence c WHERE c.corrects_id = e.id)
             FROM knowledge_evidence e WHERE e.item_id = ?1 ORDER BY e.occurred_at DESC, e.id DESC",
        )?
        .query_map([id], |r| {
            Ok(Evidence {
                id: r.get(0)?,
                kind: r.get(1)?,
                outcome: r.get::<_, Option<String>>(2)?.map(parse_enum).transpose()?,
                notes: r.get(3)?,
                occurred_at: r.get(4)?,
                origin: r.get(5)?,
                corrects_id: r.get(6)?,
                created_at: r.get(7)?,
                corrected: r.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub(crate) fn applications(conn: &Connection, id: i64) -> AppResult<Vec<Application>> {
    let rows = conn
        .prepare(
            "SELECT a.id, a.kind, a.description, a.occurred_on, a.corrects_id, a.created_at,
                    EXISTS (SELECT 1 FROM knowledge_application c WHERE c.corrects_id = a.id)
             FROM knowledge_application a WHERE a.item_id = ?1 ORDER BY a.occurred_on DESC, a.id DESC",
        )?
        .query_map([id], |r| {
            Ok(Application {
                id: r.get(0)?,
                kind: r.get(1)?,
                description: r.get(2)?,
                occurred_on: r.get(3)?,
                corrects_id: r.get(4)?,
                created_at: r.get(5)?,
                corrected: r.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub(crate) fn facts(
    has_own_explanation: bool,
    ev: &[Evidence],
    apps: &[Application],
) -> EvidenceFacts {
    let live = ev.iter().filter(|e| !e.corrected);
    EvidenceFacts {
        has_own_explanation,
        practices: live.clone().filter(|e| e.kind == "practice").count(),
        retrievals: live
            .filter_map(|e| {
                e.outcome.map(|o| Retrieval {
                    occurred_at: e.occurred_at.clone(),
                    outcome: o,
                })
            })
            .collect(),
        applications: apps.iter().filter(|a| !a.corrected).count(),
        state_policy: None,
    }
}

pub fn get_item(conn: &Connection, id: i64) -> AppResult<ItemDetail> {
    let (row, cits) = load_content(conn, id)?;
    let card_type = get_card_type(conn, row.content.card_type_id)?;
    let ev = evidence(conn, id)?;
    let apps = applications(conn, id)?;
    let mut f = facts(!row.content.own_explanation.trim().is_empty(), &ev, &apps);
    f.state_policy = super::review::policy_facts(conn, id)?;
    let last_reviewed_at = f.retrievals.iter().map(|r| r.occurred_at.clone()).max();
    Ok(ItemDetail {
        id,
        uid: row.uid,
        card_type,
        status: row.status,
        review_state: row.review_state,
        last_reviewed_at,
        is_favorite: row.is_favorite,
        current_version: row.current_version,
        created_at: row.created_at,
        updated_at: row.updated_at,
        archived_at: row.archived_at,
        citations: cits,
        related: related(conn, id)?,
        status_options: rules::options(&f, &StatusRules::default()),
        evidence: ev,
        applications: apps,
        content: row.content,
        captured_from: crate::db::capture::captured_from(conn, id)?,
    })
}

/// Opening a card marks it as recently opened.
pub fn open_item(conn: &Connection, id: i64) -> AppResult<ItemDetail> {
    conn.execute(
        &format!("UPDATE knowledge_item SET last_opened_at = {NOW} WHERE id = ?1"),
        [id],
    )?;
    get_item(conn, id)
}

pub(crate) const SUMMARY_COLS: &str =
    "i.id, i.uid, i.title, i.short_definition, i.domain_id, i.card_type_id, t.label, i.status,
     i.is_favorite, i.next_review_at, i.created_at, i.updated_at, i.archived_at";

pub(crate) fn summary_row(r: &rusqlite::Row) -> rusqlite::Result<ItemSummary> {
    Ok(ItemSummary {
        id: r.get(0)?,
        uid: r.get(1)?,
        title: r.get(2)?,
        short_definition: r.get(3)?,
        domain_id: r.get(4)?,
        card_type_id: r.get(5)?,
        card_type_label: r.get(6)?,
        status: parse_enum(r.get(7)?)?,
        is_favorite: r.get(8)?,
        next_review_at: r.get(9)?,
        created_at: r.get(10)?,
        updated_at: r.get(11)?,
        archived_at: r.get(12)?,
    })
}

pub fn list_items(conn: &Connection, f: &ListFilter) -> AppResult<Vec<ItemSummary>> {
    let rows = conn
        .prepare(&format!(
            "SELECT {SUMMARY_COLS} FROM knowledge_item i JOIN knowledge_card_type t ON t.id = i.card_type_id
             WHERE (?1 IS NULL OR i.domain_id = ?1) AND (?2 OR i.archived_at IS NULL)
             ORDER BY i.updated_at DESC, i.id DESC LIMIT ?3 OFFSET ?4"
        ))?
        .query_map(
            params![f.domain_id, f.include_archived, f.limit.unwrap_or(100).clamp(1, 500), f.offset.unwrap_or(0)],
            summary_row,
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

// ---------- writing ----------

pub(crate) fn validate_input(conn: &Connection, input: &ItemInput) -> AppResult<CardType> {
    let card_type = get_card_type(conn, input.card_type_id)
        .map_err(|_| invalid("cardTypeId", "El tipo de tarjeta no existe"))?;
    let subcategory_in_domain = match input.subcategory_option_id {
        None => None,
        Some(opt) => Some(conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM domain_option WHERE id = ?1 AND domain_id = ?2)",
            params![opt, input.domain_id],
            |r| r.get::<_, bool>(0),
        )?),
    };
    let ctx = ItemContext {
        card_type: &card_type,
        domain_exists: domain_exists(conn, &input.domain_id)?,
        subcategory_in_domain,
    };
    let issues = validate_item(input, &ctx);
    if !issues.is_empty() {
        return Err(AppError::issues(issues));
    }
    Ok(card_type)
}

fn write_columns(tx: &Transaction, id: Option<i64>, i: &ItemInput) -> AppResult<i64> {
    let values = params![
        i.domain_id,
        i.card_type_id,
        i.subcategory_option_id,
        i.title.trim(),
        i.short_definition,
        i.explanation,
        i.own_explanation,
        i.context,
        i.notes,
        serde_json::to_string(&i.related_concepts)?,
        serde_json::to_string(&i.type_fields)?,
        i.personal_example,
        i.real_world_application,
        i.writing_application,
        i.speaking_application,
        serde_json::to_string(&i.related_skills)?,
        i.difficulty,
        i.confidence,
        i.next_review_at,
    ];
    match id {
        None => {
            tx.execute(
                "INSERT INTO knowledge_item (domain_id, card_type_id, subcategory_option_id, title, short_definition,
                   explanation, own_explanation, context, notes, related_concepts_json, type_fields_json,
                   personal_example, real_world_application, writing_application, speaking_application,
                   related_skills_json, difficulty, confidence, next_review_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
                values,
            )?;
            Ok(tx.last_insert_rowid())
        }
        Some(id) => {
            let mut v: Vec<&dyn rusqlite::ToSql> = values.to_vec();
            v.push(&id);
            tx.execute(
                &format!(
                    "UPDATE knowledge_item SET domain_id = ?1, card_type_id = ?2, subcategory_option_id = ?3, title = ?4,
                       short_definition = ?5, explanation = ?6, own_explanation = ?7, context = ?8, notes = ?9,
                       related_concepts_json = ?10, type_fields_json = ?11, personal_example = ?12,
                       real_world_application = ?13, writing_application = ?14, speaking_application = ?15,
                       related_skills_json = ?16, difficulty = ?17, confidence = ?18, next_review_at = ?19,
                       updated_at = {NOW}
                     WHERE id = ?20"
                ),
                v.as_slice(),
            )?;
            Ok(id)
        }
    }
}

/// Finds or creates tags by normalized name and replaces the item's tag set.
pub(crate) fn write_tags(tx: &Transaction, item_id: i64, tags: &[String]) -> AppResult<()> {
    tx.execute(
        "DELETE FROM knowledge_item_tag WHERE item_id = ?1",
        [item_id],
    )?;
    let mut seen = BTreeSet::new();
    for t in tags {
        let name = t.trim();
        let norm = normalize(name);
        if norm.is_empty() || !seen.insert(norm.clone()) {
            continue;
        }
        let tag_id: i64 = match tx
            .query_row(
                "SELECT id FROM knowledge_tag WHERE norm_name = ?1",
                [&norm],
                |r| r.get(0),
            )
            .optional()?
        {
            Some(id) => id,
            None => {
                tx.execute(
                    "INSERT INTO knowledge_tag (name, norm_name) VALUES (?1, ?2)",
                    params![name, norm],
                )?;
                tx.last_insert_rowid()
            }
        };
        tx.execute(
            "INSERT INTO knowledge_item_tag (item_id, tag_id) VALUES (?1, ?2)",
            params![item_id, tag_id],
        )?;
    }
    Ok(())
}

fn owned_ids(
    tx: &Transaction,
    table: &str,
    item_id: i64,
    active_col: &str,
) -> AppResult<HashMap<i64, bool>> {
    let rows = tx
        .prepare(&format!(
            "SELECT id, {active_col} IS NULL FROM {table} WHERE item_id = ?1"
        ))?
        .query_map([item_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?))
        })?
        .collect::<Result<HashMap<_, _>, _>>()?;
    Ok(rows)
}

fn write_examples(tx: &Transaction, item_id: i64, list: &[ExampleInput]) -> AppResult<()> {
    let owned = owned_ids(tx, "knowledge_example", item_id, "archived_at")?;
    let mut kept = BTreeSet::new();
    for (pos, e) in list.iter().enumerate() {
        let kind = enum_text(&e.kind)?;
        match e.id {
            Some(id) if owned.contains_key(&id) => {
                tx.execute(
                    "UPDATE knowledge_example SET kind = ?2, text = ?3, translation = ?4, sort_order = ?5, archived_at = NULL WHERE id = ?1",
                    params![id, kind, e.text.trim(), e.translation, pos as i64],
                )?;
                kept.insert(id);
            }
            Some(_) => {
                return Err(invalid(
                    &format!("examples.{pos}"),
                    "El ejemplo no pertenece a esta tarjeta",
                ))
            }
            None => {
                tx.execute(
                    "INSERT INTO knowledge_example (item_id, kind, text, translation, sort_order) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![item_id, kind, e.text.trim(), e.translation, pos as i64],
                )?;
            }
        }
    }
    for (id, active) in owned {
        if active && !kept.contains(&id) {
            tx.execute(
                &format!("UPDATE knowledge_example SET archived_at = {NOW} WHERE id = ?1"),
                [id],
            )?;
        }
    }
    Ok(())
}

fn write_questions(tx: &Transaction, item_id: i64, list: &[QuestionInput]) -> AppResult<()> {
    let owned = owned_ids(tx, "knowledge_question", item_id, "archived_at")?;
    let mut kept = BTreeSet::new();
    for (pos, q) in list.iter().enumerate() {
        let kind = enum_text(&q.kind)?;
        match q.id {
            Some(id) if owned.contains_key(&id) => {
                tx.execute(
                    "UPDATE knowledge_question SET kind = ?2, prompt = ?3, answer = ?4, sort_order = ?5, archived_at = NULL WHERE id = ?1",
                    params![id, kind, q.prompt.trim(), q.answer, pos as i64],
                )?;
                kept.insert(id);
            }
            Some(_) => {
                return Err(invalid(
                    &format!("questions.{pos}"),
                    "La pregunta no pertenece a esta tarjeta",
                ))
            }
            None => {
                tx.execute(
                    "INSERT INTO knowledge_question (item_id, kind, prompt, answer, sort_order) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![item_id, kind, q.prompt.trim(), q.answer, pos as i64],
                )?;
            }
        }
    }
    for (id, active) in owned {
        if active && !kept.contains(&id) {
            tx.execute(
                &format!("UPDATE knowledge_question SET archived_at = {NOW} WHERE id = ?1"),
                [id],
            )?;
        }
    }
    Ok(())
}

pub(crate) fn insert_source(tx: &Transaction, s: &SourceInput) -> AppResult<i64> {
    tx.execute(
        "INSERT INTO knowledge_source (kind, title, author, url, publisher, published_on, reliability_notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            enum_text(&s.kind)?,
            s.title.trim(),
            s.author.trim(),
            s.url.trim(),
            s.publisher.trim(),
            s.published_on.trim(),
            s.reliability_notes
        ],
    )?;
    Ok(tx.last_insert_rowid())
}

/// The same page cited by several cards is one source: reuses it when kind, title and URL match.
fn source_for(tx: &Transaction, s: &SourceInput) -> AppResult<i64> {
    let url = s.url.trim();
    if !url.is_empty() {
        let found: Option<i64> = tx
            .query_row(
                "SELECT id FROM knowledge_source WHERE url = ?1 AND kind = ?2 AND title = ?3 ORDER BY id LIMIT 1",
                params![url, enum_text(&s.kind)?, s.title.trim()],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = found {
            return Ok(id);
        }
    }
    insert_source(tx, s)
}

/// Citations are immutable: kept ones are reactivated, changed ones are replaced (old marked removed),
/// missing ones are marked removed. Sources are never deleted.
fn write_citations(tx: &Transaction, item_id: i64, list: &[CitationInput]) -> AppResult<()> {
    let existing: HashMap<i64, Citation> = citations(tx, item_id, true)?
        .into_iter()
        .map(|c| (c.id, c))
        .collect();
    let mut kept = BTreeSet::new();
    for (pos, c) in list.iter().enumerate() {
        if let Some(id) = c.id {
            let Some(old) = existing.get(&id) else {
                return Err(invalid(
                    &format!("citations.{pos}"),
                    "La referencia no pertenece a esta tarjeta",
                ));
            };
            let same = c.page == old.page
                && c.timestamp_seconds == old.timestamp_seconds
                && c.excerpt == old.excerpt
                && c.captured_at == old.captured_at
                && c.notes == old.notes
                && c.excerpt_id == old.excerpt_id
                && c.timestamp_id == old.timestamp_id
                && c.new_source.is_none()
                && c.source_id.is_none_or(|s| s == old.source.id);
            if same {
                if old.removed_at.is_some() {
                    tx.execute(
                        "UPDATE knowledge_item_source SET removed_at = NULL WHERE id = ?1",
                        [id],
                    )?;
                }
                kept.insert(id);
                continue;
            }
        }
        let source_id = match (&c.new_source, c.source_id, c.id) {
            (Some(s), _, _) => source_for(tx, s)?,
            (None, Some(sid), _) => {
                let ok: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM knowledge_source WHERE id = ?1)",
                    [sid],
                    |r| r.get(0),
                )?;
                if !ok {
                    return Err(invalid(
                        &format!("citations.{pos}.sourceId"),
                        "La fuente no existe",
                    ));
                }
                sid
            }
            (None, None, Some(id)) => existing[&id].source.id,
            (None, None, None) => {
                return Err(invalid(
                    &format!("citations.{pos}.source"),
                    "Indica una fuente",
                ))
            }
        };
        check_source_part(
            tx,
            pos,
            source_id,
            "source_excerpt",
            "excerptId",
            c.excerpt_id,
        )?;
        check_source_part(
            tx,
            pos,
            source_id,
            "video_timestamp",
            "timestampId",
            c.timestamp_id,
        )?;
        tx.execute(
            "INSERT INTO knowledge_item_source (item_id, source_id, page, timestamp_seconds, excerpt, captured_at, notes, excerpt_id, timestamp_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![item_id, source_id, c.page.trim(), c.timestamp_seconds, c.excerpt, c.captured_at, c.notes, c.excerpt_id, c.timestamp_id],
        )?;
    }
    for (id, old) in existing {
        if old.removed_at.is_none() && !kept.contains(&id) {
            tx.execute(
                &format!("UPDATE knowledge_item_source SET removed_at = {NOW} WHERE id = ?1"),
                [id],
            )?;
        }
    }
    Ok(())
}

/// A link may point to an excerpt or timestamp only if it belongs to the linked source.
fn check_source_part(
    tx: &Transaction,
    pos: usize,
    source_id: i64,
    table: &str,
    field: &str,
    id: Option<i64>,
) -> AppResult<()> {
    let Some(id) = id else { return Ok(()) };
    let ok: bool = tx.query_row(
        &format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE id = ?1 AND source_id = ?2)"),
        params![id, source_id],
        |r| r.get(0),
    )?;
    if ok {
        Ok(())
    } else {
        Err(invalid(
            &format!("citations.{pos}.{field}"),
            "La cita o marca no pertenece a esta fuente",
        ))
    }
}

fn write_relations(tx: &Transaction, item_id: i64, ids: &[i64]) -> AppResult<()> {
    let wanted: BTreeSet<i64> = ids.iter().copied().collect();
    if wanted.contains(&item_id) {
        return Err(invalid(
            "relatedItemIds",
            "Una tarjeta no puede relacionarse consigo misma",
        ));
    }
    for other in &wanted {
        let ok: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM knowledge_item WHERE id = ?1)",
            [other],
            |r| r.get(0),
        )?;
        if !ok {
            return Err(invalid(
                "relatedItemIds",
                "La tarjeta relacionada no existe",
            ));
        }
        let (lo, hi) = if *other < item_id {
            (*other, item_id)
        } else {
            (item_id, *other)
        };
        tx.execute(
            "INSERT INTO knowledge_relation (low_id, high_id) VALUES (?1, ?2)
             ON CONFLICT (low_id, high_id) DO UPDATE SET removed_at = NULL",
            params![lo, hi],
        )?;
    }
    for r in related(tx, item_id)? {
        if !wanted.contains(&r.id) {
            let (lo, hi) = if r.id < item_id {
                (r.id, item_id)
            } else {
                (item_id, r.id)
            };
            tx.execute(
                &format!("UPDATE knowledge_relation SET removed_at = {NOW} WHERE low_id = ?1 AND high_id = ?2"),
                params![lo, hi],
            )?;
        }
    }
    Ok(())
}

fn insert_version(
    tx: &Transaction,
    item_id: i64,
    version: i64,
    kind: ChangeKind,
    import_record_id: Option<i64>,
) -> AppResult<()> {
    let (row, cits) = load_content(tx, item_id)?;
    let payload = SnapshotPayload {
        schema: 1,
        status: row.status,
        content: row.content,
        citations: cits,
        import_record_id,
    };
    tx.execute(
        "INSERT INTO knowledge_item_version (item_id, version_no, change_kind, payload_json) VALUES (?1, ?2, ?3, ?4)",
        params![item_id, version, kind.as_str(), serde_json::to_string(&payload)?],
    )?;
    Ok(())
}

pub(crate) fn insert_status_change(
    tx: &Transaction,
    item_id: i64,
    from: Option<KnowledgeStatus>,
    to: KnowledgeStatus,
    reason: &str,
    facts: Option<&EvidenceFacts>,
) -> AppResult<()> {
    let evidence_json = match facts {
        Some(f) => serde_json::to_string(&f.summary())?,
        None => "{}".into(),
    };
    tx.execute(
        "INSERT INTO knowledge_status_history (item_id, from_status, to_status, reason, evidence_json) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![item_id, from.map(KnowledgeStatus::as_str), to.as_str(), reason, evidence_json],
    )?;
    tx.execute(
        &format!("UPDATE knowledge_item SET status = ?2, updated_at = {NOW} WHERE id = ?1"),
        params![item_id, to.as_str()],
    )?;
    Ok(())
}

fn write_children(tx: &Transaction, id: i64, input: &ItemInput) -> AppResult<()> {
    write_tags(tx, id, &input.tags)?;
    write_examples(tx, id, &input.examples)?;
    write_questions(tx, id, &input.questions)?;
    write_citations(tx, id, &input.citations)?;
    write_relations(tx, id, &input.related_item_ids)?;
    super::knowledge_organization::write_item_topics(tx, id, &input.topic_ids)?;
    super::knowledge_organization::write_item_collections(tx, id, &input.collection_ids)?;
    Ok(())
}

/// Called after every write to a card, inside the same transaction (search index hook).
pub(crate) fn after_item_write(tx: &Transaction, id: i64) -> AppResult<()> {
    super::knowledge_search::reindex_item(tx, id)?;
    super::retrieval_prompts::sync_item_prompts(tx, id)
}

/// Creates a card inside an open transaction (used by manual creation and imports).
pub(crate) fn create_item_tx(
    tx: &Transaction,
    input: &ItemInput,
    kind: ChangeKind,
    import_record_id: Option<i64>,
) -> AppResult<i64> {
    create_item_tx_with(tx, input, kind, import_record_id, |_, _| Ok(()))
}

/// Like `create_item_tx`, running `before_version` (e.g. imported evidence) before version 1 is
/// written, so the first snapshot reflects it.
pub(crate) fn create_item_tx_with(
    tx: &Transaction,
    input: &ItemInput,
    kind: ChangeKind,
    import_record_id: Option<i64>,
    before_version: impl FnOnce(&Transaction, i64) -> AppResult<()>,
) -> AppResult<i64> {
    validate_input(tx, input)?;
    let id = write_columns(tx, None, input)?;
    write_children(tx, id, input)?;
    insert_status_change(tx, id, None, KnowledgeStatus::Captured, "Creación", None)?;
    before_version(tx, id)?;
    insert_version(tx, id, 1, kind, import_record_id)?;
    after_item_write(tx, id)?;
    Ok(id)
}

pub fn create_item(conn: &mut Connection, input: &ItemInput) -> AppResult<ItemDetail> {
    let tx = conn.transaction()?;
    let id = create_item_tx(&tx, input, ChangeKind::Create, None)?;
    tx.commit()?;
    get_item(conn, id)
}

fn update_item_tx(
    tx: &Transaction,
    id: i64,
    expected_version: i64,
    input: &ItemInput,
    kind: ChangeKind,
) -> AppResult<()> {
    let current: i64 = tx
        .query_row(
            "SELECT current_version FROM knowledge_item WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("La tarjeta no existe".into()))?;
    if current != expected_version {
        return Err(AppError::Conflict(
            "La tarjeta ha cambiado desde que la abriste. Recárgala y vuelve a aplicar tus cambios.".into(),
        ));
    }
    validate_input(tx, input)?;
    let old_next_review: Option<String> = tx.query_row(
        "SELECT next_review_at FROM knowledge_item WHERE id = ?1",
        [id],
        |r| r.get(0),
    )?;
    write_columns(tx, Some(id), input)?;
    write_children(tx, id, input)?;
    tx.execute(
        "UPDATE knowledge_item SET current_version = ?2 WHERE id = ?1",
        params![id, current + 1],
    )?;
    insert_version(tx, id, current + 1, kind, None)?;
    after_item_write(tx, id)?;
    super::review::on_card_saved(tx, id, old_next_review, input.next_review_at.clone())?;
    Ok(())
}

pub fn update_item(
    conn: &mut Connection,
    id: i64,
    expected_version: i64,
    input: &ItemInput,
) -> AppResult<ItemDetail> {
    let tx = conn.transaction()?;
    update_item_tx(&tx, id, expected_version, input, ChangeKind::Edit)?;
    tx.commit()?;
    get_item(conn, id)
}

pub fn set_archived(conn: &mut Connection, id: i64, archived: bool) -> AppResult<ItemDetail> {
    let n = conn.execute(
        &format!(
            "UPDATE knowledge_item SET archived_at = CASE WHEN ?2 THEN ifnull(archived_at, {NOW}) ELSE NULL END WHERE id = ?1"
        ),
        params![id, archived],
    )?;
    if n == 0 {
        return Err(AppError::NotFound("La tarjeta no existe".into()));
    }
    get_item(conn, id)
}

pub fn list_versions(conn: &Connection, id: i64) -> AppResult<Vec<VersionMeta>> {
    let rows = conn
        .prepare("SELECT version_no, change_kind, created_at FROM knowledge_item_version WHERE item_id = ?1 ORDER BY version_no DESC")?
        .query_map([id], |r| Ok(VersionMeta { version_no: r.get(0)?, change_kind: r.get(1)?, created_at: r.get(2)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn get_version(conn: &Connection, id: i64, version_no: i64) -> AppResult<ItemSnapshot> {
    conn.query_row(
        "SELECT version_no, change_kind, created_at, payload_json FROM knowledge_item_version WHERE item_id = ?1 AND version_no = ?2",
        params![id, version_no],
        |r| Ok(ItemSnapshot { version_no: r.get(0)?, change_kind: r.get(1)?, created_at: r.get(2)?, payload: json(r.get(3)?)? }),
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("La versión no existe".into()))
}

/// Restoring writes the old content as a new version; older versions are untouched.
pub fn restore_version(
    conn: &mut Connection,
    id: i64,
    version_no: i64,
    expected_version: i64,
) -> AppResult<ItemDetail> {
    let snap = get_version(conn, id, version_no)?;
    let tx = conn.transaction()?;
    update_item_tx(
        &tx,
        id,
        expected_version,
        &snap.payload.content,
        ChangeKind::Restore,
    )?;
    tx.commit()?;
    get_item(conn, id)
}

// ---------- evidence, applications, status ----------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceInput {
    pub item_id: i64,
    pub kind: String,
    #[serde(default)]
    pub outcome: Option<RetrievalOutcome>,
    #[serde(default)]
    pub notes: String,
    pub occurred_at: String,
    #[serde(default)]
    pub corrects_id: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ApplicationInput {
    pub item_id: i64,
    pub kind: String,
    pub description: String,
    pub occurred_on: String,
    #[serde(default)]
    pub corrects_id: Option<i64>,
}

fn item_status(tx: &Connection, id: i64) -> AppResult<KnowledgeStatus> {
    let s: String = tx
        .query_row(
            "SELECT status FROM knowledge_item WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("La tarjeta no existe".into()))?;
    KnowledgeStatus::parse(&s).ok_or_else(|| AppError::Internal(format!("estado desconocido {s}")))
}

pub(crate) fn current_facts(conn: &Connection, id: i64) -> AppResult<EvidenceFacts> {
    facts_from(conn, id, &evidence(conn, id)?)
}

fn facts_from(conn: &Connection, id: i64, ev: &[Evidence]) -> AppResult<EvidenceFacts> {
    let own: String = conn.query_row(
        "SELECT own_explanation FROM knowledge_item WHERE id = ?1",
        [id],
        |r| r.get(0),
    )?;
    let mut f = facts(!own.trim().is_empty(), ev, &applications(conn, id)?);
    f.state_policy = super::review::policy_facts(conn, id)?;
    Ok(f)
}

pub(crate) fn record_evidence_tx(
    tx: &Transaction,
    e: &EvidenceInput,
    origin: &str,
) -> AppResult<()> {
    let status = item_status(tx, e.item_id)?;
    match (e.kind.as_str(), e.outcome) {
        ("practice", None) | ("retrieval", Some(_)) => {}
        ("practice", Some(_)) => return Err(invalid("outcome", "Una práctica no lleva resultado")),
        ("retrieval", None) => {
            return Err(invalid("outcome", "Indica el resultado de la recuperación"))
        }
        _ => return Err(invalid("kind", "Tipo de evidencia no válido")),
    }
    if !is_iso_date_or_datetime(&e.occurred_at) {
        return Err(invalid("occurredAt", "Fecha no válida"));
    }
    if e.notes.chars().count() > TEXT_MAX
        || crate::domain::profile_rules::has_unsafe_chars(&e.notes)
    {
        return Err(invalid("notes", "Notas no válidas"));
    }
    if let Some(c) = e.corrects_id {
        let ok: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM knowledge_evidence WHERE id = ?1 AND item_id = ?2 AND kind = ?3)",
            params![c, e.item_id, e.kind],
            |r| r.get(0),
        )?;
        if !ok {
            return Err(invalid(
                "correctsId",
                "El registro a corregir no es de esta tarjeta",
            ));
        }
    }
    tx.execute(
        "INSERT INTO knowledge_evidence (item_id, kind, outcome, notes, occurred_at, origin, corrects_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![e.item_id, e.kind, e.outcome.map(|o| enum_text(&o)).transpose()?, e.notes, e.occurred_at, origin, e.corrects_id],
    )?;
    if let Some(o) = e.outcome {
        if let Some(to) = rules::regression_after_retrieval(status, o) {
            let f = current_facts(tx, e.item_id)?;
            insert_status_change(
                tx,
                e.item_id,
                Some(status),
                to,
                "Recuperación fallida tras consolidar",
                Some(&f),
            )?;
        }
    }
    Ok(())
}

/// The facts of a card without the retrievals that had the answer in view: recognising a meaning or
/// ordering facts that are on screen does not show that the card is remembered.
pub(crate) fn recall_facts(conn: &Connection, id: i64) -> AppResult<EvidenceFacts> {
    let in_view: HashSet<i64> = conn
        .prepare(
            "SELECT e.id FROM knowledge_evidence e
             WHERE e.item_id = ?1 AND e.kind = 'retrieval' AND (
               EXISTS (SELECT 1 FROM review_log l WHERE l.evidence_id = e.id
                         AND (l.knowledge_state = 'recognition' OR l.question_type = 'timeline_reconstruction'))
               OR EXISTS (SELECT 1 FROM practice_attempt a JOIN practice_method m ON m.key = a.method_key
                          WHERE a.occurred_at = e.occurred_at AND e.notes = 'Práctica: ' || m.label
                            AND m.interaction IN ('choice', 'ordering')
                            AND EXISTS (SELECT 1 FROM json_each(a.item_ids_json) j WHERE j.value = ?1)))",
        )?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut ev = evidence(conn, id)?;
    ev.retain(|e| !in_view.contains(&e.id));
    facts_from(conn, id, &ev)
}

/// Raises the card to the highest status its evidence supports, after a success. It never lowers a
/// status, and leaves alone a card that was last lowered: only the user raises it again.
pub(crate) fn advance_status_tx(tx: &Transaction, id: i64) -> AppResult<()> {
    let from = item_status(tx, id)?;
    let before: Option<Option<String>> = tx
        .query_row(
            "SELECT from_status FROM knowledge_status_history WHERE item_id = ?1 ORDER BY id DESC LIMIT 1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let lowered = before
        .flatten()
        .and_then(|s| KnowledgeStatus::parse(&s))
        .is_some_and(|s| s > from);
    if lowered {
        return Ok(());
    }
    let f = recall_facts(tx, id)?;
    let to = rules::highest_supported(&f, &StatusRules::default());
    if to > from {
        insert_status_change(
            tx,
            id,
            Some(from),
            to,
            "Automático: lo respalda la evidencia registrada",
            Some(&f),
        )?;
    }
    Ok(())
}

pub fn record_evidence(conn: &mut Connection, e: &EvidenceInput) -> AppResult<ItemDetail> {
    let tx = conn.transaction()?;
    record_evidence_tx(&tx, e, "manual")?;
    tx.commit()?;
    get_item(conn, e.item_id)
}

pub(crate) fn record_application_tx(tx: &Transaction, a: &ApplicationInput) -> AppResult<()> {
    item_status(tx, a.item_id)?;
    if !["personal", "real_world", "writing", "speaking", "other"].contains(&a.kind.as_str()) {
        return Err(invalid("kind", "Tipo de aplicación no válido"));
    }
    let d = a.description.trim();
    if d.is_empty()
        || d.chars().count() > TEXT_MAX
        || crate::domain::profile_rules::has_unsafe_chars(d)
    {
        return Err(invalid("description", "Describe la aplicación"));
    }
    if a.occurred_on.len() != 10 || !is_iso_date_or_datetime(&a.occurred_on) {
        return Err(invalid("occurredOn", "Fecha no válida (AAAA-MM-DD)"));
    }
    if let Some(c) = a.corrects_id {
        let ok: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM knowledge_application WHERE id = ?1 AND item_id = ?2)",
            params![c, a.item_id],
            |r| r.get(0),
        )?;
        if !ok {
            return Err(invalid(
                "correctsId",
                "El registro a corregir no es de esta tarjeta",
            ));
        }
    }
    tx.execute(
        "INSERT INTO knowledge_application (item_id, kind, description, occurred_on, corrects_id) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![a.item_id, a.kind, d, a.occurred_on, a.corrects_id],
    )?;
    Ok(())
}

pub fn record_application(conn: &mut Connection, a: &ApplicationInput) -> AppResult<ItemDetail> {
    let tx = conn.transaction()?;
    record_application_tx(&tx, a)?;
    tx.commit()?;
    get_item(conn, a.item_id)
}

pub fn change_status(
    conn: &mut Connection,
    id: i64,
    to: KnowledgeStatus,
    reason: &str,
) -> AppResult<ItemDetail> {
    let tx = conn.transaction()?;
    let from = item_status(&tx, id)?;
    let f = current_facts(&tx, id)?;
    if reason.chars().count() > SHORT_TEXT_MAX
        || crate::domain::profile_rules::has_unsafe_chars(reason)
    {
        return Err(invalid("reason", "Motivo no válido"));
    }
    match rules::check_transition(from, to, reason, &f, &StatusRules::default()) {
        Ok(()) => {}
        Err(rules::TransitionError::SameStatus) => {
            return Err(invalid("to", "La tarjeta ya tiene ese estado"))
        }
        Err(rules::TransitionError::ReasonRequired) => {
            return Err(invalid("reason", "Indica el motivo para bajar de estado"))
        }
        Err(rules::TransitionError::MissingEvidence(missing)) => {
            return Err(AppError::Validation {
                message: format!("Falta evidencia para «{}»", to.label()),
                issues: missing
                    .into_iter()
                    .map(|m| Issue::new("evidence", m))
                    .collect(),
            })
        }
    }
    insert_status_change(&tx, id, Some(from), to, reason.trim(), Some(&f))?;
    tx.commit()?;
    get_item(conn, id)
}

pub fn list_status_history(conn: &Connection, id: i64) -> AppResult<Vec<StatusChange>> {
    let rows = conn
        .prepare("SELECT id, from_status, to_status, reason, created_at FROM knowledge_status_history WHERE item_id = ?1 ORDER BY id DESC")?
        .query_map([id], |r| {
            Ok(StatusChange { id: r.get(0)?, from_status: r.get(1)?, to_status: r.get(2)?, reason: r.get(3)?, created_at: r.get(4)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

#[cfg(test)]
#[path = "knowledge_tests.rs"]
mod tests;
