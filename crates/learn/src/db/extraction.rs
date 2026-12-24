//! Repository for card candidates extracted from a learning source. A card is created only when
//! the user approves a candidate (after reviewing it in the card editor).
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::db::knowledge::{self as cards, ChangeKind, ItemDetail};
use crate::db::sources;
use crate::domain::extraction::*;
use crate::domain::knowledge::{ExampleInput, ExampleKind, ItemInput, SourceKind, TITLE_MAX};
use crate::error::{AppError, AppResult, Issue};

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum CandidateStatus {
    Pending,
    Approved,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Candidate {
    pub id: i64,
    pub source_id: i64,
    pub origin_kind: OriginKind,
    pub excerpt_id: Option<i64>,
    pub timestamp_id: Option<i64>,
    /// Human-readable origin ("Concepto", "Cita (p. 12)", "Marca 12:30").
    pub origin_label: String,
    pub title: String,
    pub body: String,
    pub status: CandidateStatus,
    pub item_id: Option<i64>,
    pub item_title: Option<String>,
    pub created_at: String,
    pub decided_at: Option<String>,
    /// Suggestions that prefill the card editor (video consolidation); the user still decides.
    pub suggested_domain_id: Option<String>,
    pub suggested_type_key: Option<String>,
    pub video_session_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "CandidatesResult")]
pub struct GenerateResult {
    pub created: usize,
    pub missing: Vec<String>,
    pub candidates: Vec<Candidate>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ManualCandidateInput {
    pub source_id: i64,
    pub title: String,
    #[serde(default)]
    pub excerpt_id: Option<i64>,
    #[serde(default)]
    pub timestamp_id: Option<i64>,
}

fn parse<T: serde::de::DeserializeOwned>(s: String) -> rusqlite::Result<T> {
    serde_json::from_value(serde_json::Value::String(s)).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn text<T: Serialize>(v: &T) -> AppResult<String> {
    match serde_json::to_value(v)? {
        serde_json::Value::String(s) => Ok(s),
        _ => Err(AppError::Internal("enum is not a string".into())),
    }
}

fn invalid(path: &str, msg: &str) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

const COLS: &str =
    "x.id, x.source_id, x.origin_kind, x.excerpt_id, x.timestamp_id, x.title, x.body, x.status,
    x.item_id, i.title, x.created_at, x.decided_at, e.page, t.seconds,
    x.suggested_domain_id, x.suggested_type_key, x.video_session_id";
const FROM: &str = "extraction_candidate x LEFT JOIN knowledge_item i ON i.id = x.item_id
    LEFT JOIN source_excerpt e ON e.id = x.excerpt_id LEFT JOIN video_timestamp t ON t.id = x.timestamp_id";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Candidate> {
    let kind: OriginKind = parse(r.get(2)?)?;
    let page: Option<String> = r.get(12)?;
    let secs: Option<u32> = r.get(13)?;
    let origin_label = match (kind, page, secs) {
        (OriginKind::Concept, ..) => "Concepto principal".to_string(),
        (_, Some(p), _) if !p.is_empty() => format!("Cita (p. {p})"),
        (_, Some(_), _) => "Cita".to_string(),
        (_, _, Some(s)) => format!("Marca {}", crate::domain::source::format_timestamp(s)),
        (OriginKind::Manual, ..) => "Manual".to_string(),
        _ => String::new(),
    };
    Ok(Candidate {
        id: r.get(0)?,
        source_id: r.get(1)?,
        origin_kind: kind,
        excerpt_id: r.get(3)?,
        timestamp_id: r.get(4)?,
        origin_label,
        title: r.get(5)?,
        body: r.get(6)?,
        status: parse(r.get(7)?)?,
        item_id: r.get(8)?,
        item_title: r.get(9)?,
        created_at: r.get(10)?,
        decided_at: r.get(11)?,
        suggested_domain_id: r.get(14)?,
        suggested_type_key: r.get(15)?,
        video_session_id: r.get(16)?,
    })
}

pub fn get_candidate(conn: &Connection, id: i64) -> AppResult<Candidate> {
    conn.query_row(
        &format!("SELECT {COLS} FROM {FROM} WHERE x.id = ?1"),
        [id],
        row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("La propuesta no existe".into()))
}

pub fn list_candidates(conn: &Connection, source_id: i64) -> AppResult<Vec<Candidate>> {
    Ok(conn
        .prepare(&format!(
            "SELECT {COLS} FROM {FROM} WHERE x.source_id = ?1 ORDER BY x.id"
        ))?
        .query_map([source_id], row)?
        .collect::<Result<Vec<_>, _>>()?)
}

pub(crate) fn insert(conn: &Connection, source_id: i64, d: &CandidateDraft) -> AppResult<bool> {
    let n = conn.execute(
        "INSERT OR IGNORE INTO extraction_candidate (source_id, origin_kind, origin_key, excerpt_id, timestamp_id, title, body)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![source_id, text(&d.origin_kind)?, d.origin_key, d.excerpt_id, d.timestamp_id, d.title, d.body],
    )?;
    Ok(n > 0)
}

/// Generates candidates from the source; existing ones (any status) are never duplicated.
pub fn generate(conn: &mut Connection, source_id: i64) -> AppResult<GenerateResult> {
    let d = sources::get_detail(conn, source_id)?;
    let excerpts: Vec<ExcerptRef> = d
        .excerpts
        .iter()
        .filter(|e| e.archived_at.is_none())
        .map(|e| ExcerptRef {
            id: e.id,
            text: &e.text,
        })
        .collect();
    let timestamps: Vec<TimestampRef> = d
        .timestamps
        .iter()
        .filter(|t| t.archived_at.is_none())
        .map(|t| TimestampRef {
            id: t.id,
            label: &t.label,
            notes: &t.notes,
        })
        .collect();
    let drafts = candidates_from_source(&d.source.input.main_concepts, &excerpts, &timestamps);
    let missing = if drafts.is_empty() {
        missing_inputs(d.source.input.base.kind == SourceKind::Video)
    } else {
        vec![]
    };
    let tx = conn.transaction()?;
    let mut created = 0;
    for draft in &drafts {
        if insert(&tx, source_id, draft)? {
            created += 1;
        }
    }
    tx.commit()?;
    Ok(GenerateResult {
        created,
        missing,
        candidates: list_candidates(conn, source_id)?,
    })
}

pub fn add_manual(conn: &mut Connection, m: &ManualCandidateInput) -> AppResult<Candidate> {
    let title = m.title.trim();
    if title.is_empty() {
        return Err(invalid("title", "Escribe un título"));
    }
    if title.chars().count() > TITLE_MAX {
        return Err(invalid("title", "Título demasiado largo"));
    }
    if m.excerpt_id.is_some() && m.timestamp_id.is_some() {
        return Err(invalid("origin", "Elige una cita o una marca, no ambas"));
    }
    // Validates that the excerpt/timestamp belongs to the source.
    let cit = sources::citation_for(conn, m.source_id, m.excerpt_id, m.timestamp_id, "", "")?;
    let uid: String = conn.query_row("SELECT lower(hex(randomblob(8)))", [], |r| r.get(0))?;
    let draft = CandidateDraft {
        origin_kind: OriginKind::Manual,
        origin_key: format!("manual:{uid}"),
        excerpt_id: m.excerpt_id,
        timestamp_id: m.timestamp_id,
        title: title.to_string(),
        body: if m.excerpt_id.is_some() {
            cit.excerpt
        } else {
            String::new()
        },
    };
    insert(conn, m.source_id, &draft)?;
    get_candidate(conn, conn.last_insert_rowid())
}

/// Card editor input from a candidate; nothing is saved. Domain and card type are the user's choice.
pub fn prepare_card(
    conn: &Connection,
    candidate_id: i64,
    domain_id: &str,
    card_type_id: i64,
) -> AppResult<ItemInput> {
    let c = get_candidate(conn, candidate_id)?;
    if c.status == CandidateStatus::Approved {
        return Err(AppError::Conflict("La propuesta ya está aprobada".into()));
    }
    if !cards::domain_exists(conn, domain_id)? {
        return Err(invalid("domainId", "Elige un dominio"));
    }
    let cit = sources::citation_for(conn, c.source_id, c.excerpt_id, c.timestamp_id, "", "")?;
    let mut input = ItemInput {
        title: c.title.clone(),
        domain_id: domain_id.to_string(),
        card_type_id,
        citations: vec![cit],
        ..Default::default()
    };
    if c.excerpt_id.is_some() {
        input.examples.push(ExampleInput {
            id: None,
            kind: ExampleKind::Sentence,
            text: c.body.clone(),
            translation: String::new(),
        });
    } else {
        input.notes = c.body.clone();
    }
    Ok(input)
}

/// Like [`prepare_card`], with the domain and the type the proposal suggests when the user has not
/// chosen others. Without a suggestion, the type is the plain note every domain has.
pub fn prepare_suggested(
    conn: &Connection,
    candidate_id: i64,
    domain_id: Option<&str>,
    card_type_id: Option<i64>,
) -> AppResult<ItemInput> {
    let c = get_candidate(conn, candidate_id)?;
    let domain = domain_id
        .map(str::to_string)
        .or(c.suggested_domain_id)
        .ok_or_else(|| invalid("domainId", "Elige un dominio"))?;
    let key = c.suggested_type_key.unwrap_or_else(|| "note".into());
    let kind = match card_type_id {
        Some(id) => id,
        None => conn.query_row(
            "SELECT id FROM knowledge_card_type
             WHERE archived_at IS NULL AND (key = ?1 OR key = 'note')
               AND (domain_id IS NULL OR domain_id = ?2)
             ORDER BY key = ?1 DESC, domain_id IS NULL LIMIT 1",
            params![key, domain],
            |r| r.get(0),
        )?,
    };
    prepare_card(conn, candidate_id, &domain, kind)
}

/// Creates the reviewed card (with its source link) and marks the candidate approved.
pub fn approve(
    conn: &mut Connection,
    candidate_id: i64,
    input: &ItemInput,
) -> AppResult<ItemDetail> {
    let c = get_candidate(conn, candidate_id)?;
    if c.status == CandidateStatus::Approved {
        return Err(AppError::Conflict("La propuesta ya está aprobada".into()));
    }
    // The card must keep its link to this source.
    let keeps_origin = input.citations.iter().any(|x| {
        x.source_id == Some(c.source_id)
            && (c.excerpt_id.is_none() || x.excerpt_id == c.excerpt_id)
            && (c.timestamp_id.is_none() || x.timestamp_id == c.timestamp_id)
    });
    if !keeps_origin {
        return Err(invalid(
            "citations",
            "La tarjeta debe conservar la referencia a la fuente (y a su cita o marca de origen)",
        ));
    }
    let tx = conn.transaction()?;
    let item_id = cards::create_item_tx(&tx, input, ChangeKind::Create, None)?;
    tx.execute(
        &format!("UPDATE extraction_candidate SET status = 'approved', item_id = ?2, decided_at = {NOW} WHERE id = ?1"),
        params![candidate_id, item_id],
    )?;
    tx.commit()?;
    cards::get_item(conn, item_id)
}

pub fn set_rejected(
    conn: &mut Connection,
    candidate_id: i64,
    rejected: bool,
) -> AppResult<Candidate> {
    let c = get_candidate(conn, candidate_id)?;
    if c.status == CandidateStatus::Approved {
        return Err(AppError::validation(
            "Una propuesta aprobada no se puede cambiar",
        ));
    }
    conn.execute(
        &format!(
            "UPDATE extraction_candidate SET status = ?2, decided_at = CASE WHEN ?3 THEN {NOW} ELSE NULL END WHERE id = ?1"
        ),
        params![candidate_id, if rejected { "rejected" } else { "pending" }, rejected],
    )?;
    get_candidate(conn, candidate_id)
}

#[cfg(test)]
#[path = "extraction_tests.rs"]
mod tests;
