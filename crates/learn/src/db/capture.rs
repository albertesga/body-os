//! Repository for quick captures and the learning inbox. A capture is raw material (editable);
//! cards created from it keep an immutable link (`capture_card`).
use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::db::knowledge::{self as cards, json, ChangeKind, ItemDetail};
use crate::db::sources;
use crate::domain::capture::*;
use crate::domain::knowledge::{
    CitationInput, ExampleInput, ExampleKind, ItemInput, QuestionInput, QuestionKind, SourceInput,
};
use crate::domain::source::{format_timestamp, is_youtube, LearningSourceInput, MediaKind};
use crate::error::{AppError, AppResult, Issue};

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";
/// A postponed capture is due again once its date (YYYY-MM-DD) is today or earlier.
const DUE: &str = "(c.postponed_until IS NOT NULL AND c.postponed_until <= date('now'))";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Capture {
    pub id: i64,
    pub uid: String,
    pub kind: CaptureKind,
    pub content: String,
    pub title: String,
    pub domain_id: Option<String>,
    pub source_id: Option<i64>,
    pub source_title: Option<String>,
    pub source_note: String,
    pub url: String,
    pub timestamp_seconds: Option<u32>,
    pub timestamp_display: Option<String>,
    pub notes: String,
    pub examples: Vec<String>,
    pub status: CaptureStatus,
    pub postponed_until: Option<String>,
    pub merged_into_id: Option<i64>,
    pub card_count: i64,
    pub missing: Vec<Missing>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct CaptureCard {
    pub item_id: i64,
    pub title: String,
    pub domain_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct CaptureDetail {
    pub capture: Capture,
    pub cards: Vec<CaptureCard>,
    /// Other open captures that look like duplicates of this one.
    pub duplicate_ids: Vec<i64>,
    pub suggested_domain_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum InboxView {
    #[default]
    Pending,
    Postponed,
    Processed,
    Archived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct InboxCounts {
    pub pending: i64,
    pub postponed: i64,
    pub processed: i64,
    pub archived: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct CapturePage {
    pub items: Vec<Capture>,
    pub counts: InboxCounts,
}

/// Link of a card to the capture it was created from (shown on the card).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct CapturedFrom {
    pub capture_id: i64,
    pub created_at: String,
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

const COLS: &str = "c.id, c.uid, c.kind, c.content, c.title, c.domain_id, c.source_id, s.title, c.source_note,
    c.url, c.timestamp_seconds, c.notes, c.examples_json, c.status, c.postponed_until, c.merged_into_id,
    (SELECT count(*) FROM capture_card cc WHERE cc.capture_id = c.id), c.created_at, c.updated_at";
const FROM: &str = "capture_record c LEFT JOIN knowledge_source s ON s.id = c.source_id";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Capture> {
    let title: String = r.get(4)?;
    let domain_id: Option<String> = r.get(5)?;
    let source_id: Option<i64> = r.get(6)?;
    let source_note: String = r.get(8)?;
    let url: String = r.get(9)?;
    let ts: Option<u32> = r.get(10)?;
    let missing = missing_fields(&title, domain_id.as_deref(), source_id, &source_note, &url);
    Ok(Capture {
        id: r.get(0)?,
        uid: r.get(1)?,
        kind: parse(r.get(2)?)?,
        content: r.get(3)?,
        title,
        domain_id,
        source_id,
        source_title: r.get(7)?,
        source_note,
        url,
        timestamp_seconds: ts,
        timestamp_display: ts.map(format_timestamp),
        notes: r.get(11)?,
        examples: json(r.get(12)?)?,
        status: parse(r.get(13)?)?,
        postponed_until: r.get(14)?,
        merged_into_id: r.get(15)?,
        card_count: r.get(16)?,
        missing,
        created_at: r.get(17)?,
        updated_at: r.get(18)?,
    })
}

pub fn get_capture(conn: &Connection, id: i64) -> AppResult<Capture> {
    conn.query_row(
        &format!("SELECT {COLS} FROM {FROM} WHERE c.id = ?1"),
        [id],
        row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("El apunte no existe".into()))
}

/// Checks references and validates; returns the timestamp in seconds.
fn check(conn: &Connection, input: &CaptureInput) -> AppResult<Option<u32>> {
    let secs = validate_capture(input).map_err(AppError::issues)?;
    if let Some(d) = &input.domain_id {
        if !cards::domain_exists(conn, d)? {
            return Err(invalid("domainId", "El dominio no existe"));
        }
    }
    if let Some(s) = input.source_id {
        sources::get_source(conn, s)?;
    }
    Ok(secs)
}

fn examples_json(input: &CaptureInput) -> AppResult<String> {
    let list: Vec<&str> = input.examples.iter().map(|e| e.trim()).collect();
    Ok(serde_json::to_string(&list)?)
}

pub fn create_capture(conn: &mut Connection, input: &CaptureInput) -> AppResult<Capture> {
    let secs = check(conn, input)?;
    conn.execute(
        "INSERT INTO capture_record (kind, content, title, domain_id, source_id, source_note, url, timestamp_seconds, notes, examples_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            text(&input.kind)?,
            input.content.trim(),
            input.title.trim(),
            input.domain_id,
            input.source_id,
            input.source_note.trim(),
            input.url.trim(),
            secs,
            input.notes,
            examples_json(input)?
        ],
    )?;
    get_capture(conn, conn.last_insert_rowid())
}

pub fn update_capture(conn: &mut Connection, id: i64, input: &CaptureInput) -> AppResult<Capture> {
    let current = get_capture(conn, id)?;
    if current.status == CaptureStatus::Merged {
        return Err(AppError::validation(
            "Un apunte que se juntó con otro no se puede editar",
        ));
    }
    let secs = check(conn, input)?;
    conn.execute(
        &format!(
            "UPDATE capture_record SET kind = ?2, content = ?3, title = ?4, domain_id = ?5, source_id = ?6,
                source_note = ?7, url = ?8, timestamp_seconds = ?9, notes = ?10, examples_json = ?11, updated_at = {NOW}
             WHERE id = ?1"
        ),
        params![
            id,
            text(&input.kind)?,
            input.content.trim(),
            input.title.trim(),
            input.domain_id,
            input.source_id,
            input.source_note.trim(),
            input.url.trim(),
            secs,
            input.notes,
            examples_json(input)?
        ],
    )?;
    get_capture(conn, id)
}

fn view_filter(view: InboxView) -> String {
    match view {
        InboxView::Pending => {
            format!("(c.status = 'pending' OR (c.status = 'postponed' AND {DUE}))")
        }
        InboxView::Postponed => format!("(c.status = 'postponed' AND NOT {DUE})"),
        InboxView::Processed => "c.status = 'processed'".into(),
        InboxView::Archived => "c.status IN ('archived', 'merged')".into(),
    }
}

pub fn counts(conn: &Connection) -> AppResult<InboxCounts> {
    let n = |v: InboxView| -> AppResult<i64> {
        Ok(conn.query_row(
            &format!(
                "SELECT count(*) FROM capture_record c WHERE {}",
                view_filter(v)
            ),
            [],
            |r| r.get(0),
        )?)
    };
    Ok(InboxCounts {
        pending: n(InboxView::Pending)?,
        postponed: n(InboxView::Postponed)?,
        processed: n(InboxView::Processed)?,
        archived: n(InboxView::Archived)?,
    })
}

pub fn list_captures(
    conn: &Connection,
    view: InboxView,
    limit: u32,
    offset: u32,
) -> AppResult<CapturePage> {
    let items = conn
        .prepare(&format!(
            "SELECT {COLS} FROM {FROM} WHERE {} ORDER BY c.created_at DESC, c.id DESC LIMIT ?1 OFFSET ?2",
            view_filter(view)
        ))?
        .query_map(params![limit.clamp(1, 500), offset], row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CapturePage {
        items,
        counts: counts(conn)?,
    })
}

/// Duplicate groups among open (pending or postponed) captures.
pub fn duplicate_groups_open(conn: &Connection) -> AppResult<Vec<Vec<i64>>> {
    let rows: Vec<(i64, String, String, String)> = conn
        .prepare("SELECT id, title, content, url FROM capture_record WHERE status IN ('pending', 'postponed') ORDER BY id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let keys: Vec<DupKey> = rows
        .iter()
        .map(|(id, t, c, u)| DupKey {
            id: *id,
            title: t,
            content: c,
            url: u,
        })
        .collect();
    Ok(duplicate_groups(&keys))
}

pub fn get_detail(conn: &Connection, id: i64) -> AppResult<CaptureDetail> {
    let capture = get_capture(conn, id)?;
    let cards = conn
        .prepare(
            "SELECT i.id, i.title, i.domain_id, cc.created_at FROM capture_card cc
             JOIN knowledge_item i ON i.id = cc.item_id WHERE cc.capture_id = ?1 ORDER BY cc.created_at, i.id",
        )?
        .query_map([id], |r| {
            Ok(CaptureCard { item_id: r.get(0)?, title: r.get(1)?, domain_id: r.get(2)?, created_at: r.get(3)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let duplicate_ids = duplicate_groups_open(conn)?
        .into_iter()
        .find(|g| g.contains(&id))
        .map(|g| g.into_iter().filter(|x| *x != id).collect())
        .unwrap_or_default();
    let suggested_domain_id = capture
        .domain_id
        .clone()
        .or_else(|| suggested_domain(capture.kind).map(str::to_string));
    Ok(CaptureDetail {
        capture,
        cards,
        duplicate_ids,
        suggested_domain_id,
    })
}

fn ensure_open(c: &Capture) -> AppResult<()> {
    match c.status {
        CaptureStatus::Merged => Err(AppError::validation("El apunte se juntó con otro")),
        _ => Ok(()),
    }
}

pub fn postpone(conn: &mut Connection, id: i64, until: Option<&str>) -> AppResult<Capture> {
    let c = get_capture(conn, id)?;
    ensure_open(&c)?;
    if !matches!(c.status, CaptureStatus::Pending | CaptureStatus::Postponed) || c.card_count > 0 {
        return Err(AppError::validation(
            "Solo se deja para más tarde lo que está por ordenar",
        ));
    }
    if let Some(d) = until {
        let ok = d.len() == 10
            && d.as_bytes()[4] == b'-'
            && d.as_bytes()[7] == b'-'
            && crate::domain::knowledge::is_iso_date_or_datetime(d);
        if !ok {
            return Err(invalid("until", "Fecha no válida (AAAA-MM-DD)"));
        }
    }
    conn.execute(
        &format!("UPDATE capture_record SET status = 'postponed', postponed_until = ?2, updated_at = {NOW} WHERE id = ?1"),
        params![id, until],
    )?;
    get_capture(conn, id)
}

/// Back to pending (from postponed, archived or processed-with-no-cards is not needed: processed
/// captures stay processed).
pub fn reactivate(conn: &mut Connection, id: i64) -> AppResult<Capture> {
    let c = get_capture(conn, id)?;
    ensure_open(&c)?;
    let status = if c.card_count > 0 {
        "processed"
    } else {
        "pending"
    };
    conn.execute(
        &format!("UPDATE capture_record SET status = ?2, postponed_until = NULL, updated_at = {NOW} WHERE id = ?1"),
        params![id, status],
    )?;
    get_capture(conn, id)
}

pub fn set_archived(conn: &mut Connection, id: i64, archived: bool) -> AppResult<Capture> {
    let c = get_capture(conn, id)?;
    ensure_open(&c)?;
    if archived {
        conn.execute(
            &format!("UPDATE capture_record SET status = 'archived', postponed_until = NULL, updated_at = {NOW} WHERE id = ?1"),
            [id],
        )?;
        get_capture(conn, id)
    } else {
        reactivate(conn, id)
    }
}

/// Deletes a capture that produced no cards and has no captures merged into it.
pub fn delete(conn: &mut Connection, id: i64) -> AppResult<()> {
    let c = get_capture(conn, id)?;
    let merged_in: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM capture_record WHERE merged_into_id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if c.card_count > 0 {
        return Err(AppError::validation(
            "De este apunte salió una tarjeta: archívalo para conservar de dónde viene",
        ));
    }
    if c.status == CaptureStatus::Merged {
        return Err(AppError::validation(
            "Un apunte que se juntó con otro se conserva con él",
        ));
    }
    if merged_in {
        return Err(AppError::validation(
            "A este apunte se juntaron otros: archívalo en lugar de borrarlo",
        ));
    }
    conn.execute("DELETE FROM capture_record WHERE id = ?1", [id])?;
    Ok(())
}

pub fn create_source_from_capture(conn: &mut Connection, id: i64) -> AppResult<CaptureDetail> {
    let c = get_capture(conn, id)?;
    ensure_open(&c)?;
    if c.source_id.is_some() {
        return Err(AppError::validation("El apunte ya tiene una fuente"));
    }
    let kind = source_kind_for(c.kind);
    let title = if !c.title.trim().is_empty() {
        c.title.clone()
    } else if !c.source_note.trim().is_empty() {
        c.source_note.clone()
    } else if !c.url.trim().is_empty() {
        c.url.clone()
    } else {
        card_title("", &c.content)
    };
    let media_kind = if kind == crate::domain::knowledge::SourceKind::Video && is_youtube(&c.url) {
        MediaKind::Youtube
    } else {
        MediaKind::None
    };
    let input = LearningSourceInput {
        base: SourceInput {
            kind,
            title,
            author: String::new(),
            url: c.url.clone(),
            publisher: String::new(),
            published_on: String::new(),
            reliability_notes: String::new(),
        },
        media_kind,
        summary: String::new(),
        main_concepts: vec![],
        personal_notes: String::new(),
    };
    let tx = conn.transaction()?;
    let source_id = sources::insert_source_tx(&tx, &input)?;
    if let (Some(secs), crate::domain::knowledge::SourceKind::Video) = (c.timestamp_seconds, kind) {
        sources::insert_timestamp_seconds(&tx, source_id, secs, "", "")?;
    }
    tx.execute(
        &format!("UPDATE capture_record SET source_id = ?2, updated_at = {NOW} WHERE id = ?1"),
        params![id, source_id],
    )?;
    tx.commit()?;
    get_detail(conn, id)
}

fn side(c: &Capture) -> MergeSide {
    MergeSide {
        content: c.content.clone(),
        title: c.title.clone(),
        notes: c.notes.clone(),
        examples: c.examples.clone(),
        source_id: c.source_id,
        source_note: c.source_note.clone(),
        url: c.url.clone(),
        timestamp_seconds: c.timestamp_seconds,
    }
}

pub fn merge_captures(
    conn: &mut Connection,
    target_id: i64,
    other_ids: &[i64],
) -> AppResult<CaptureDetail> {
    let others: BTreeSet<i64> = other_ids.iter().copied().collect();
    if others.is_empty() || others.contains(&target_id) {
        return Err(invalid("otherIds", "Elige los apuntes que quieres juntar"));
    }
    if others.len() > 50 {
        return Err(invalid("otherIds", "Junta como mucho 50 apuntes a la vez"));
    }
    let open = |c: &Capture| matches!(c.status, CaptureStatus::Pending | CaptureStatus::Postponed);
    let target = get_capture(conn, target_id)?;
    if !open(&target) {
        return Err(invalid("targetId", "Solo se juntan apuntes por ordenar"));
    }
    let mut list = vec![];
    for id in &others {
        let c = get_capture(conn, *id)?;
        if !open(&c) {
            return Err(invalid("otherIds", "Solo se juntan apuntes por ordenar"));
        }
        list.push(c);
    }
    let mut merged = merge(&side(&target), &list.iter().map(side).collect::<Vec<_>>());
    // Only video references keep a timestamp (same rule as validate_capture).
    if target.kind != CaptureKind::VideoReference {
        merged.timestamp_seconds = target.timestamp_seconds;
    }
    let tx = conn.transaction()?;
    tx.execute(
        &format!(
            "UPDATE capture_record SET notes = ?2, examples_json = ?3, source_id = ?4, source_note = ?5, url = ?6,
                timestamp_seconds = ?7, domain_id = ifnull(domain_id, ?8), updated_at = {NOW} WHERE id = ?1"
        ),
        params![
            target_id,
            merged.notes,
            serde_json::to_string(&merged.examples)?,
            merged.source_id,
            merged.source_note,
            merged.url,
            merged.timestamp_seconds,
            list.iter().find_map(|c| c.domain_id.clone())
        ],
    )?;
    for id in &others {
        tx.execute(
            &format!(
                "UPDATE capture_record SET status = 'merged', merged_into_id = ?2, postponed_until = NULL, updated_at = {NOW} WHERE id = ?1"
            ),
            params![id, target_id],
        )?;
    }
    tx.commit()?;
    get_detail(conn, target_id)
}

fn suggested_type_id(conn: &Connection, domain_id: &str, kind: CaptureKind) -> AppResult<i64> {
    let (dom, key) = suggested_card_type(kind);
    let lookup = |d: Option<&str>, k: &str| -> AppResult<Option<i64>> {
        Ok(conn
            .query_row(
                "SELECT id FROM knowledge_card_type WHERE domain_id IS ?1 AND key = ?2 AND archived_at IS NULL",
                params![d, k],
                |r| r.get(0),
            )
            .optional()?)
    };
    if dom == Some(domain_id) {
        if let Some(id) = lookup(Some(domain_id), key)? {
            return Ok(id);
        }
    }
    if dom.is_none() {
        if let Some(id) = lookup(None, key)? {
            return Ok(id);
        }
    }
    lookup(None, "note")?.ok_or_else(|| AppError::Internal("Falta el tipo de tarjeta Nota".into()))
}

/// Card editor input prefilled from the capture. Nothing is saved and nothing is added that is
/// not in the capture.
pub fn prepare_card(
    conn: &Connection,
    id: i64,
    domain_id: Option<&str>,
    card_type_id: Option<i64>,
) -> AppResult<ItemInput> {
    let c = get_capture(conn, id)?;
    ensure_open(&c)?;
    let domain = domain_id
        .map(str::to_string)
        .or(c.domain_id.clone())
        .ok_or_else(|| invalid("domainId", "Elige un dominio para la tarjeta"))?;
    if !cards::domain_exists(conn, &domain)? {
        return Err(invalid("domainId", "El dominio no existe"));
    }
    let type_id = match card_type_id {
        Some(t) => t,
        None => suggested_type_id(conn, &domain, c.kind)?,
    };
    let mut notes = c.content.trim().to_string();
    if !c.notes.trim().is_empty() {
        notes.push_str("\n\n");
        notes.push_str(c.notes.trim());
    }
    let mut input = ItemInput {
        title: card_title(&c.title, &c.content),
        domain_id: domain,
        card_type_id: type_id,
        notes,
        examples: c
            .examples
            .iter()
            .map(|e| ExampleInput {
                id: None,
                kind: ExampleKind::Example,
                text: e.clone(),
                translation: String::new(),
            })
            .collect(),
        ..Default::default()
    };
    if c.kind == CaptureKind::Question {
        input.questions.push(QuestionInput {
            id: None,
            kind: QuestionKind::Question,
            prompt: c.content.trim().to_string(),
            answer: String::new(),
        });
    }
    if let Some(sid) = c.source_id {
        // Link to the matching stored timestamp when there is one.
        let ts_id: Option<i64> = match c.timestamp_seconds {
            Some(secs) => conn
                .query_row(
                    "SELECT id FROM video_timestamp WHERE source_id = ?1 AND seconds = ?2 AND archived_at IS NULL ORDER BY id LIMIT 1",
                    params![sid, secs],
                    |r| r.get(0),
                )
                .optional()?,
            None => None,
        };
        let mut cit = sources::citation_for(conn, sid, None, ts_id, "", "")?;
        if cit.timestamp_seconds.is_none() {
            cit.timestamp_seconds = c.timestamp_seconds.map(i64::from);
        }
        input.citations.push(cit);
    } else if !c.url.trim().is_empty() || !c.source_note.trim().is_empty() {
        let title = if c.source_note.trim().is_empty() {
            c.url.trim()
        } else {
            c.source_note.trim()
        };
        input.citations.push(CitationInput {
            id: None,
            source_id: None,
            new_source: Some(SourceInput {
                kind: source_kind_for(c.kind),
                title: title.to_string(),
                author: String::new(),
                url: c.url.trim().to_string(),
                publisher: String::new(),
                published_on: String::new(),
                reliability_notes: String::new(),
            }),
            page: String::new(),
            timestamp_seconds: c.timestamp_seconds.map(i64::from),
            excerpt: String::new(),
            captured_at: Some(c.created_at.clone()),
            notes: String::new(),
            excerpt_id: None,
            timestamp_id: None,
        });
    }
    Ok(input)
}

/// Creates the card the user reviewed, links it to the capture and marks the capture processed.
pub fn create_item_from_capture(
    conn: &mut Connection,
    capture_id: i64,
    input: &ItemInput,
) -> AppResult<ItemDetail> {
    let c = get_capture(conn, capture_id)?;
    ensure_open(&c)?;
    let tx = conn.transaction()?;
    let item_id = cards::create_item_tx(&tx, input, ChangeKind::Create, None)?;
    tx.execute(
        "INSERT INTO capture_card (capture_id, item_id) VALUES (?1, ?2)",
        params![capture_id, item_id],
    )?;
    tx.execute(
        &format!(
            "UPDATE capture_record SET status = CASE WHEN status IN ('pending', 'postponed') THEN 'processed' ELSE status END,
                postponed_until = NULL, updated_at = {NOW} WHERE id = ?1"
        ),
        [capture_id],
    )?;
    tx.commit()?;
    cards::get_item(conn, item_id)
}

pub fn captured_from(conn: &Connection, item_id: i64) -> AppResult<Option<CapturedFrom>> {
    Ok(conn
        .query_row(
            "SELECT capture_id, created_at FROM capture_card WHERE item_id = ?1 ORDER BY created_at LIMIT 1",
            [item_id],
            |r| Ok(CapturedFrom { capture_id: r.get(0)?, created_at: r.get(1)? }),
        )
        .optional()?)
}

#[cfg(test)]
#[path = "capture_tests.rs"]
mod tests;
