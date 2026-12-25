//! Repository for learning sources (LearningSource = `knowledge_source`), their excerpts, video
//! timestamps and text attachments, and their links to cards (`knowledge_item_source`).
//! Excerpts, timestamps and attachments are immutable; only their archive mark changes.
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::db::knowledge::{self as cards, json};
use crate::domain::knowledge::{CitationInput, SourceInput, SourceKind};
use crate::domain::source::*;
use crate::error::{AppError, AppResult, Issue};

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct LearningSource {
    pub id: i64,
    #[serde(flatten)]
    pub input: LearningSourceInput,
    pub created_at: String,
    pub updated_at: Option<String>,
    pub archived_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SourceSummary {
    #[serde(flatten)]
    pub source: LearningSource,
    pub card_count: i64,
    pub excerpt_count: i64,
    pub timestamp_count: i64,
    pub attachment_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Excerpt {
    pub id: i64,
    pub text: String,
    pub chapter: String,
    pub page: String,
    pub notes: String,
    pub created_at: String,
    pub archived_at: Option<String>,
    /// Video excerpts selected from a transcript carry their time range and the transcript.
    pub start_seconds: Option<u32>,
    pub end_seconds: Option<u32>,
    pub attachment_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct VideoTimestamp {
    pub id: i64,
    pub seconds: u32,
    pub display: String,
    pub label: String,
    pub notes: String,
    pub created_at: String,
    pub archived_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Attachment {
    pub id: i64,
    pub kind: AttachmentKind,
    pub title: String,
    pub body: String,
    pub origin: AttachmentOrigin,
    pub origin_url: String,
    pub created_at: String,
    pub archived_at: Option<String>,
}

/// A card linked to the source (one row per citation, removed ones included as history).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct LinkedItem {
    pub citation_id: i64,
    pub item_id: i64,
    pub title: String,
    pub domain_id: String,
    pub card_type_label: String,
    pub excerpt_id: Option<i64>,
    pub timestamp_id: Option<i64>,
    pub page: String,
    pub timestamp_seconds: Option<i64>,
    pub created_at: String,
    pub removed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SourceDetail {
    pub source: LearningSource,
    pub excerpts: Vec<Excerpt>,
    pub timestamps: Vec<VideoTimestamp>,
    pub attachments: Vec<Attachment>,
    pub linked_items: Vec<LinkedItem>,
    /// True when the source is a video with no active transcript attached.
    pub missing_transcript: bool,
    /// True when the URL supports opening at a timestamp (YouTube only).
    pub supports_seek: bool,
}

/// `Bundled`: it came with the cards of the learning path and the user has added nothing to it.
/// `Own`: every other source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum SourceScope {
    Own,
    Bundled,
}

/// Only cards added by the path cite it (not cards the user already had), and it has no work of the user.
const IS_BUNDLED: &str = "(EXISTS (SELECT 1 FROM knowledge_item_source c JOIN starter_pack_item p ON p.item_id = c.item_id AND p.linked_existing = 0
                 WHERE c.source_id = s.id)
        AND NOT EXISTS (SELECT 1 FROM knowledge_item_source c WHERE c.source_id = s.id AND c.removed_at IS NULL
                 AND NOT EXISTS (SELECT 1 FROM starter_pack_item p WHERE p.item_id = c.item_id AND p.linked_existing = 0))
        AND s.summary = '' AND s.personal_notes = '' AND s.main_concepts_json = '[]'
        AND NOT EXISTS (SELECT 1 FROM source_excerpt x WHERE x.source_id = s.id AND x.archived_at IS NULL)
        AND NOT EXISTS (SELECT 1 FROM video_timestamp t WHERE t.source_id = s.id AND t.archived_at IS NULL)
        AND NOT EXISTS (SELECT 1 FROM source_attachment a WHERE a.source_id = s.id AND a.archived_at IS NULL))";

#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "learn/")]
pub struct SourceFilter {
    pub query: Option<String>,
    pub kind: Option<SourceKind>,
    pub scope: Option<SourceScope>,
    pub include_archived: bool,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum SourcePart {
    Excerpt,
    Timestamp,
    Attachment,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "SourceLinkInput")]
pub struct LinkInput {
    pub source_id: i64,
    pub item_id: i64,
    #[serde(default)]
    pub excerpt_id: Option<i64>,
    #[serde(default)]
    pub timestamp_id: Option<i64>,
    #[serde(default)]
    pub page: String,
    #[serde(default)]
    pub notes: String,
}

/// What `open_source_url` should open, and the hint to show when the platform cannot seek.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct OpenTarget {
    #[serde(skip)]
    pub url: String,
    pub seek_hint: Option<String>,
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

fn invalid(issues: Vec<Issue>) -> AppError {
    AppError::issues(issues)
}

const COLS: &str = "s.id, s.kind, s.title, s.author, s.url, s.publisher, s.published_on, s.reliability_notes,
    s.media_kind, s.summary, s.main_concepts_json, s.personal_notes, s.created_at, s.updated_at, s.archived_at";

fn source_row(r: &rusqlite::Row) -> rusqlite::Result<LearningSource> {
    Ok(LearningSource {
        id: r.get(0)?,
        input: LearningSourceInput {
            base: SourceInput {
                kind: parse(r.get(1)?)?,
                title: r.get(2)?,
                author: r.get(3)?,
                url: r.get(4)?,
                publisher: r.get(5)?,
                published_on: r.get(6)?,
                reliability_notes: r.get(7)?,
            },
            media_kind: parse(r.get(8)?)?,
            summary: r.get(9)?,
            main_concepts: json(r.get(10)?)?,
            personal_notes: r.get(11)?,
        },
        created_at: r.get(12)?,
        updated_at: r.get(13)?,
        archived_at: r.get(14)?,
    })
}

pub fn get_source(conn: &Connection, id: i64) -> AppResult<LearningSource> {
    conn.query_row(
        &format!("SELECT {COLS} FROM knowledge_source s WHERE s.id = ?1"),
        [id],
        source_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("La fuente no existe".into()))
}

pub fn list_sources(conn: &Connection, f: &SourceFilter) -> AppResult<Vec<SourceSummary>> {
    let q = f
        .query
        .as_deref()
        .map(|q| format!("%{}%", q.trim().replace(['%', '_'], "")))
        .unwrap_or_else(|| "%".into());
    let kind = f.kind.as_ref().map(text).transpose()?;
    let rows = conn
        .prepare(&format!(
            "SELECT {COLS},
               (SELECT count(DISTINCT c.item_id) FROM knowledge_item_source c WHERE c.source_id = s.id AND c.removed_at IS NULL),
               (SELECT count(*) FROM source_excerpt x WHERE x.source_id = s.id AND x.archived_at IS NULL),
               (SELECT count(*) FROM video_timestamp t WHERE t.source_id = s.id AND t.archived_at IS NULL),
               (SELECT count(*) FROM source_attachment a WHERE a.source_id = s.id AND a.archived_at IS NULL)
             FROM knowledge_source s
             WHERE (?2 OR s.archived_at IS NULL) AND (?3 IS NULL OR s.kind = ?3)
               AND (s.title LIKE ?1 OR s.author LIKE ?1 OR s.url LIKE ?1 OR s.publisher LIKE ?1)
               AND (?6 IS NULL OR {IS_BUNDLED} = ?6)
             ORDER BY ifnull(s.updated_at, s.created_at) DESC, s.id DESC LIMIT ?4 OFFSET ?5"
        ))?
        .query_map(
            params![
                q,
                f.include_archived,
                kind,
                f.limit.unwrap_or(100).clamp(1, 500),
                f.offset.unwrap_or(0),
                f.scope.map(|s| s == SourceScope::Bundled)
            ],
            |r| {
                Ok(SourceSummary {
                    source: source_row(r)?,
                    card_count: r.get(15)?,
                    excerpt_count: r.get(16)?,
                    timestamp_count: r.get(17)?,
                    attachment_count: r.get(18)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn get_detail(conn: &Connection, id: i64) -> AppResult<SourceDetail> {
    let source = get_source(conn, id)?;
    let excerpts = conn
        .prepare("SELECT id, text, chapter, page, notes, created_at, archived_at, start_seconds, end_seconds, attachment_id FROM source_excerpt WHERE source_id = ?1 ORDER BY id")?
        .query_map([id], |r| {
            Ok(Excerpt { id: r.get(0)?, text: r.get(1)?, chapter: r.get(2)?, page: r.get(3)?, notes: r.get(4)?, created_at: r.get(5)?, archived_at: r.get(6)?, start_seconds: r.get(7)?, end_seconds: r.get(8)?, attachment_id: r.get(9)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let timestamps = conn
        .prepare("SELECT id, seconds, label, notes, created_at, archived_at FROM video_timestamp WHERE source_id = ?1 AND kind = 'mark' ORDER BY seconds, id")?
        .query_map([id], |r| {
            let seconds: u32 = r.get(1)?;
            Ok(VideoTimestamp { id: r.get(0)?, seconds, display: format_timestamp(seconds), label: r.get(2)?, notes: r.get(3)?, created_at: r.get(4)?, archived_at: r.get(5)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let attachments = conn
        .prepare("SELECT id, kind, title, body, origin, origin_url, created_at, archived_at FROM source_attachment WHERE source_id = ?1 ORDER BY id")?
        .query_map([id], |r| {
            Ok(Attachment { id: r.get(0)?, kind: parse(r.get(1)?)?, title: r.get(2)?, body: r.get(3)?, origin: parse(r.get(4)?)?, origin_url: r.get(5)?, created_at: r.get(6)?, archived_at: r.get(7)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let linked_items = conn
        .prepare(
            "SELECT c.id, i.id, i.title, i.domain_id, t.label, c.excerpt_id, c.timestamp_id, c.page, c.timestamp_seconds, c.created_at, c.removed_at
             FROM knowledge_item_source c JOIN knowledge_item i ON i.id = c.item_id
             JOIN knowledge_card_type t ON t.id = i.card_type_id
             WHERE c.source_id = ?1 ORDER BY c.removed_at IS NOT NULL, c.id",
        )?
        .query_map([id], |r| {
            Ok(LinkedItem {
                citation_id: r.get(0)?,
                item_id: r.get(1)?,
                title: r.get(2)?,
                domain_id: r.get(3)?,
                card_type_label: r.get(4)?,
                excerpt_id: r.get(5)?,
                timestamp_id: r.get(6)?,
                page: r.get(7)?,
                timestamp_seconds: r.get(8)?,
                created_at: r.get(9)?,
                removed_at: r.get(10)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let is_video = source.input.base.kind == SourceKind::Video;
    let missing_transcript = is_video
        && !attachments
            .iter()
            .any(|a| a.kind == AttachmentKind::Transcript && a.archived_at.is_none());
    let supports_seek = is_video && is_youtube(source.input.base.url.trim());
    Ok(SourceDetail {
        source,
        excerpts,
        timestamps,
        attachments,
        linked_items,
        missing_transcript,
        supports_seek,
    })
}

fn check(input: &LearningSourceInput) -> AppResult<()> {
    let issues = validate_learning_source(input);
    if issues.is_empty() {
        Ok(())
    } else {
        Err(invalid(issues))
    }
}

fn concepts_json(input: &LearningSourceInput) -> AppResult<String> {
    let list: Vec<&str> = input.main_concepts.iter().map(|c| c.trim()).collect();
    Ok(serde_json::to_string(&list)?)
}

pub(crate) fn insert_source_tx(conn: &Connection, input: &LearningSourceInput) -> AppResult<i64> {
    check(input)?;
    let b = &input.base;
    conn.execute(
        "INSERT INTO knowledge_source (kind, title, author, url, publisher, published_on, reliability_notes,
            media_kind, summary, main_concepts_json, personal_notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            text(&b.kind)?,
            b.title.trim(),
            b.author.trim(),
            b.url.trim(),
            b.publisher.trim(),
            b.published_on.trim(),
            b.reliability_notes,
            text(&input.media_kind)?,
            input.summary,
            concepts_json(input)?,
            input.personal_notes
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn create_source(
    conn: &mut Connection,
    input: &LearningSourceInput,
) -> AppResult<SourceDetail> {
    let id = insert_source_tx(conn, input)?;
    get_detail(conn, id)
}

pub fn update_source(
    conn: &mut Connection,
    id: i64,
    input: &LearningSourceInput,
) -> AppResult<SourceDetail> {
    update_source_tx(conn, id, input)?;
    get_detail(conn, id)
}

pub(crate) fn update_source_tx(
    conn: &Connection,
    id: i64,
    input: &LearningSourceInput,
) -> AppResult<()> {
    check(input)?;
    let b = &input.base;
    let n = conn.execute(
        &format!(
            "UPDATE knowledge_source SET kind = ?2, title = ?3, author = ?4, url = ?5, publisher = ?6,
                published_on = ?7, reliability_notes = ?8, media_kind = ?9, summary = ?10,
                main_concepts_json = ?11, personal_notes = ?12, updated_at = {NOW}
             WHERE id = ?1"
        ),
        params![
            id,
            text(&b.kind)?,
            b.title.trim(),
            b.author.trim(),
            b.url.trim(),
            b.publisher.trim(),
            b.published_on.trim(),
            b.reliability_notes,
            text(&input.media_kind)?,
            input.summary,
            concepts_json(input)?,
            input.personal_notes
        ],
    )?;
    if n == 0 {
        return Err(AppError::NotFound("La fuente no existe".into()));
    }
    Ok(())
}

pub fn set_archived(conn: &mut Connection, id: i64, archived: bool) -> AppResult<SourceDetail> {
    let n = conn.execute(
        &format!(
            "UPDATE knowledge_source SET archived_at = CASE WHEN ?2 THEN ifnull(archived_at, {NOW}) ELSE NULL END WHERE id = ?1"
        ),
        params![id, archived],
    )?;
    if n == 0 {
        return Err(AppError::NotFound("La fuente no existe".into()));
    }
    get_detail(conn, id)
}

fn ensure_source(conn: &Connection, id: i64) -> AppResult<LearningSource> {
    get_source(conn, id)
}

pub(crate) fn insert_excerpt(
    conn: &Connection,
    source_id: i64,
    e: &ExcerptInput,
) -> AppResult<i64> {
    ensure_source(conn, source_id)?;
    let issues = validate_excerpt(e);
    if !issues.is_empty() {
        return Err(invalid(issues));
    }
    conn.execute(
        "INSERT INTO source_excerpt (source_id, text, chapter, page, notes) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![source_id, e.text, e.chapter.trim(), e.page.trim(), e.notes],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn add_excerpt(
    conn: &mut Connection,
    source_id: i64,
    e: &ExcerptInput,
) -> AppResult<SourceDetail> {
    insert_excerpt(conn, source_id, e)?;
    get_detail(conn, source_id)
}

pub(crate) fn insert_timestamp_seconds(
    conn: &Connection,
    source_id: i64,
    seconds: u32,
    label: &str,
    notes: &str,
) -> AppResult<i64> {
    let source = ensure_source(conn, source_id)?;
    if source.input.base.kind != SourceKind::Video {
        return Err(invalid(vec![Issue::new(
            "at",
            "Las marcas de tiempo solo se aplican a vídeos",
        )]));
    }
    conn.execute(
        "INSERT INTO video_timestamp (source_id, seconds, label, notes) VALUES (?1, ?2, ?3, ?4)",
        params![source_id, seconds, label.trim(), notes],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn add_timestamp(
    conn: &mut Connection,
    source_id: i64,
    t: &TimestampInput,
) -> AppResult<SourceDetail> {
    let seconds = validate_timestamp(t).map_err(invalid)?;
    insert_timestamp_seconds(conn, source_id, seconds, &t.label, &t.notes)?;
    get_detail(conn, source_id)
}

pub(crate) fn insert_attachment(
    conn: &Connection,
    source_id: i64,
    a: &AttachmentInput,
) -> AppResult<i64> {
    ensure_source(conn, source_id)?;
    let issues = validate_attachment(a);
    if !issues.is_empty() {
        return Err(invalid(issues));
    }
    conn.execute(
        "INSERT INTO source_attachment (source_id, kind, title, body, origin, origin_url) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![source_id, text(&a.kind)?, a.title.trim(), a.body, text(&a.origin)?, a.origin_url.trim()],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn add_attachment(
    conn: &mut Connection,
    source_id: i64,
    a: &AttachmentInput,
) -> AppResult<SourceDetail> {
    insert_attachment(conn, source_id, a)?;
    get_detail(conn, source_id)
}

/// Archives (or restores) an excerpt, timestamp or attachment. Returns the owning source.
pub fn set_part_archived(
    conn: &mut Connection,
    part: SourcePart,
    id: i64,
    archived: bool,
) -> AppResult<SourceDetail> {
    let table = match part {
        SourcePart::Excerpt => "source_excerpt",
        SourcePart::Timestamp => "video_timestamp",
        SourcePart::Attachment => "source_attachment",
    };
    let source_id: i64 = conn
        .query_row(
            &format!("SELECT source_id FROM {table} WHERE id = ?1"),
            [id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("El elemento no existe".into()))?;
    conn.execute(
        &format!(
            "UPDATE {table} SET archived_at = CASE WHEN ?2 THEN ifnull(archived_at, {NOW}) ELSE NULL END WHERE id = ?1"
        ),
        params![id, archived],
    )?;
    get_detail(conn, source_id)
}

/// Citation data for a link: the excerpt text/page and timestamp seconds are copied so that the
/// card shows them even if the part is later archived.
pub(crate) fn citation_for(
    conn: &Connection,
    source_id: i64,
    excerpt_id: Option<i64>,
    timestamp_id: Option<i64>,
    page: &str,
    notes: &str,
) -> AppResult<CitationInput> {
    ensure_source(conn, source_id)?;
    let mut c = CitationInput {
        id: None,
        source_id: Some(source_id),
        new_source: None,
        page: page.trim().to_string(),
        timestamp_seconds: None,
        excerpt: String::new(),
        captured_at: None,
        notes: notes.to_string(),
        excerpt_id,
        timestamp_id,
    };
    if let Some(eid) = excerpt_id {
        let (text, ex_page): (String, String) = conn
            .query_row(
                "SELECT text, page FROM source_excerpt WHERE id = ?1 AND source_id = ?2",
                params![eid, source_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| {
                invalid(vec![Issue::new(
                    "excerptId",
                    "La cita no pertenece a esta fuente",
                )])
            })?;
        c.excerpt = text;
        if c.page.is_empty() {
            c.page = ex_page;
        }
    }
    if let Some(tid) = timestamp_id {
        let secs: i64 = conn
            .query_row(
                "SELECT seconds FROM video_timestamp WHERE id = ?1 AND source_id = ?2",
                params![tid, source_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| {
                invalid(vec![Issue::new(
                    "timestampId",
                    "La marca no pertenece a esta fuente",
                )])
            })?;
        c.timestamp_seconds = Some(secs);
    }
    Ok(c)
}

/// Links a source to a card by saving a new card version that adds the citation.
pub fn link_to_item(conn: &mut Connection, l: &LinkInput) -> AppResult<SourceDetail> {
    let cit = citation_for(
        conn,
        l.source_id,
        l.excerpt_id,
        l.timestamp_id,
        &l.page,
        &l.notes,
    )?;
    let item = cards::get_item(conn, l.item_id)?;
    let mut content = item.content.clone();
    content.citations.push(cit);
    cards::update_item(conn, l.item_id, item.current_version, &content)?;
    get_detail(conn, l.source_id)
}

/// The URL to open for a source (optionally at a timestamp). Never fetches anything.
pub fn open_target(
    conn: &Connection,
    source_id: i64,
    timestamp_id: Option<i64>,
) -> AppResult<OpenTarget> {
    let source = ensure_source(conn, source_id)?;
    let url = source.input.base.url.trim().to_string();
    if url.is_empty() || !validate_web_url(&url) {
        return Err(invalid(vec![Issue::new(
            "url",
            "La fuente no tiene un enlace web válido",
        )]));
    }
    let Some(tid) = timestamp_id else {
        return Ok(OpenTarget {
            url,
            seek_hint: None,
        });
    };
    let secs: u32 = conn
        .query_row(
            "SELECT seconds FROM video_timestamp WHERE id = ?1 AND source_id = ?2",
            params![tid, source_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("La marca no existe".into()))?;
    Ok(match video_url_at(&url, secs) {
        Some(at) => OpenTarget {
            url: at,
            seek_hint: None,
        },
        None => OpenTarget {
            url,
            seek_hint: Some(format!("Ve al minuto {}", format_timestamp(secs))),
        },
    })
}

#[cfg(test)]
#[path = "sources_tests.rs"]
mod tests;

#[cfg(test)]
pub(crate) mod tests_support {
    pub(crate) use super::tests::source_input;
}
