//! Repository for structured transcripts. A transcript is a `source_attachment` of kind transcript
//! (original text and declared origin, immutable); its segments are immutable rows. Segments come
//! only from the text the user supplied: gaps are reported, never filled, and nothing is fetched.
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::db::extraction::{self, Candidate};
use crate::db::sources;
use crate::domain::extraction::{excerpt_title, CandidateDraft, OriginKind};
use crate::domain::knowledge::SourceKind;
use crate::domain::source::{
    format_timestamp, validate_excerpt, AttachmentInput, AttachmentKind, AttachmentOrigin,
    ExcerptInput,
};
use crate::domain::transcript::{self as t, Gap, ParsedSegment};
use crate::domain::video::{chapter_at, Chapter};
use crate::error::{AppError, AppResult, Issue};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "TranscriptSegment")]
pub struct Segment {
    pub id: i64,
    pub ordinal: i64,
    pub start_seconds: Option<u32>,
    pub start_display: String,
    pub end_seconds: Option<u32>,
    pub speaker: String,
    pub section: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "TranscriptGap")]
pub struct GapDto {
    pub from_seconds: u32,
    pub to_seconds: u32,
    pub label: String,
}

impl From<Gap> for GapDto {
    fn from(g: Gap) -> Self {
        Self {
            from_seconds: g.from,
            to_seconds: g.to,
            label: g.label(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Transcript {
    pub attachment_id: i64,
    pub title: String,
    pub origin: AttachmentOrigin,
    pub origin_url: String,
    pub created_at: String,
    pub segments: Vec<Segment>,
    pub gaps: Vec<GapDto>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct TranscriptInput {
    #[serde(default)]
    pub title: String,
    pub body: String,
    pub origin: AttachmentOrigin,
    #[serde(default)]
    pub origin_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ExcerptFromSegments {
    pub excerpt_id: i64,
    pub candidate: Candidate,
}

fn chapters(conn: &Connection, source_id: i64) -> AppResult<Vec<Chapter>> {
    Ok(conn
        .prepare(
            "SELECT id, seconds, label FROM video_timestamp
             WHERE source_id = ?1 AND kind = 'chapter' AND archived_at IS NULL ORDER BY seconds, id",
        )?
        .query_map([source_id], |r| {
            Ok(Chapter {
                id: r.get(0)?,
                seconds: r.get(1)?,
                title: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?)
}

fn insert_segments(
    conn: &Connection,
    source_id: i64,
    attachment_id: i64,
    parsed: &[ParsedSegment],
) -> AppResult<()> {
    let chapters = chapters(conn, source_id)?;
    for (i, s) in parsed.iter().enumerate() {
        // Explicit section wins; otherwise the video chapter in force at the segment's start.
        let section = if s.section.is_empty() {
            s.start
                .and_then(|st| chapter_at(&chapters, st))
                .map(|c| c.title.clone())
                .unwrap_or_default()
        } else {
            s.section.clone()
        };
        conn.execute(
            "INSERT INTO transcript_segment (attachment_id, ordinal, start_seconds, end_seconds, speaker, section, text)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![attachment_id, i as i64, s.start, s.end, s.speaker, section, s.text],
        )?;
    }
    Ok(())
}

fn require_video(conn: &Connection, source_id: i64) -> AppResult<()> {
    let s = sources::get_source(conn, source_id)?;
    if s.input.base.kind != SourceKind::Video {
        return Err(AppError::validation(
            "Las transcripciones solo se añaden a vídeos",
        ));
    }
    Ok(())
}

/// Saves a transcript (pasted or imported text) with its declared origin and splits it into
/// segments, all or nothing.
pub fn add_transcript(
    conn: &mut Connection,
    source_id: i64,
    input: &TranscriptInput,
) -> AppResult<Transcript> {
    require_video(conn, source_id)?;
    let parsed = t::parse(&input.body).map_err(AppError::issues)?;
    let tx = conn.transaction()?;
    let id = sources::insert_attachment(
        &tx,
        source_id,
        &AttachmentInput {
            kind: AttachmentKind::Transcript,
            title: input.title.clone(),
            body: input.body.clone(),
            origin: input.origin,
            origin_url: input.origin_url.clone(),
        },
    )?;
    insert_segments(&tx, source_id, id, &parsed)?;
    tx.commit()?;
    load(conn, id)
}

fn load(conn: &Connection, attachment_id: i64) -> AppResult<Transcript> {
    let (title, origin, origin_url, created_at): (String, String, String, String) = conn
        .query_row(
            "SELECT title, origin, origin_url, created_at FROM source_attachment WHERE id = ?1 AND kind = 'transcript'",
            [attachment_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("La transcripción no existe".into()))?;
    let segments = conn
        .prepare(
            "SELECT id, ordinal, start_seconds, end_seconds, speaker, section, text
             FROM transcript_segment WHERE attachment_id = ?1 ORDER BY ordinal",
        )?
        .query_map([attachment_id], |r| {
            let start: Option<u32> = r.get(2)?;
            Ok(Segment {
                id: r.get(0)?,
                ordinal: r.get(1)?,
                start_seconds: start,
                start_display: start.map(format_timestamp).unwrap_or_default(),
                end_seconds: r.get(3)?,
                speaker: r.get(4)?,
                section: r.get(5)?,
                text: r.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let timed: Vec<(u32, Option<u32>)> = segments
        .iter()
        .filter_map(|s| s.start_seconds.map(|st| (st, s.end_seconds)))
        .collect();
    let gaps = t::gaps(&timed).into_iter().map(GapDto::from).collect();
    let origin = serde_json::from_value(serde_json::Value::String(origin))?;
    Ok(Transcript {
        attachment_id,
        title,
        origin,
        origin_url,
        created_at,
        segments,
        gaps,
    })
}

/// Active transcripts of a video, oldest first. A transcript pasted in Phase 4 has no segments
/// yet: they are created the first time it is opened, from its own text (the same deterministic
/// parser; if the text cannot be segmented, it is shown without segments).
pub fn get_transcripts(conn: &mut Connection, source_id: i64) -> AppResult<Vec<Transcript>> {
    require_video(conn, source_id)?;
    let pending: Vec<(i64, String)> = conn
        .prepare(
            "SELECT a.id, a.body FROM source_attachment a
             WHERE a.source_id = ?1 AND a.kind = 'transcript' AND a.archived_at IS NULL
               AND NOT EXISTS (SELECT 1 FROM transcript_segment g WHERE g.attachment_id = a.id)",
        )?
        .query_map([source_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    for (id, body) in pending {
        if let Ok(parsed) = t::parse(&body) {
            let tx = conn.transaction()?;
            insert_segments(&tx, source_id, id, &parsed)?;
            tx.commit()?;
        }
    }
    let ids: Vec<i64> = conn
        .prepare(
            "SELECT id FROM source_attachment WHERE source_id = ?1 AND kind = 'transcript' AND archived_at IS NULL ORDER BY id",
        )?
        .query_map([source_id], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    ids.into_iter().map(|id| load(conn, id)).collect()
}

/// Turns consecutive segments into a literal excerpt of the source (exact text, time range,
/// section and transcript) and a pending card candidate for it. No card is created: the candidate
/// still needs the user's approval in the card editor.
pub fn create_excerpt_from_segments(
    conn: &mut Connection,
    attachment_id: i64,
    ordinals: &[i64],
) -> AppResult<ExcerptFromSegments> {
    let bad = |m: &str| AppError::issues(vec![Issue::new("ordinals", m)]);
    if !t::is_contiguous(ordinals) {
        return Err(bad("Selecciona segmentos contiguos"));
    }
    let source_id: i64 = conn
        .query_row(
            "SELECT source_id FROM source_attachment WHERE id = ?1 AND kind = 'transcript' AND archived_at IS NULL",
            [attachment_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("La transcripción no existe".into()))?;
    let (first, last) = (ordinals[0], ordinals[ordinals.len() - 1]);
    let rows: Vec<(Option<u32>, Option<u32>, String, String)> = conn
        .prepare(
            "SELECT start_seconds, end_seconds, section, text FROM transcript_segment
             WHERE attachment_id = ?1 AND ordinal BETWEEN ?2 AND ?3 ORDER BY ordinal",
        )?
        .query_map(params![attachment_id, first, last], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    if rows.len() as i64 != last - first + 1 {
        return Err(bad("Algún segmento seleccionado no existe"));
    }
    let text = rows
        .iter()
        .map(|r| r.3.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let start = rows[0].0;
    let end = rows[rows.len() - 1].1.or(rows[rows.len() - 1].0);
    let chapter = rows[0].2.clone();
    let issues = validate_excerpt(&ExcerptInput {
        text: text.clone(),
        chapter: chapter.clone(),
        page: String::new(),
        notes: String::new(),
    });
    if !issues.is_empty() {
        return Err(AppError::issues(issues));
    }
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO source_excerpt (source_id, text, chapter, start_seconds, end_seconds, attachment_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![source_id, text, chapter, start, end, attachment_id],
    )?;
    let excerpt_id = tx.last_insert_rowid();
    extraction::insert(
        &tx,
        source_id,
        &CandidateDraft {
            origin_kind: OriginKind::Excerpt,
            origin_key: excerpt_id.to_string(),
            excerpt_id: Some(excerpt_id),
            timestamp_id: None,
            title: excerpt_title(&text),
            body: text,
        },
    )?;
    let candidate_id: i64 = tx.query_row(
        "SELECT id FROM extraction_candidate WHERE source_id = ?1 AND origin_kind = 'excerpt' AND origin_key = ?2",
        params![source_id, excerpt_id.to_string()],
        |r| r.get(0),
    )?;
    tx.commit()?;
    Ok(ExcerptFromSegments {
        excerpt_id,
        candidate: extraction::get_candidate(conn, candidate_id)?,
    })
}

#[cfg(test)]
#[path = "transcripts_tests.rs"]
mod tests;
