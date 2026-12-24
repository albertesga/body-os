//! Repository for video sources: the 1:1 `video_source` row of a `knowledge_source` of kind video,
//! plus marks and chapters (`video_timestamp.kind`). The video itself is never copied or stored:
//! a web video is a URL, a local video is a path.
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use ts_rs::TS;

use crate::db::sources::{self, LearningSource};
use crate::domain::knowledge::SourceKind;
use crate::domain::source::{
    format_timestamp, parse_timestamp, validate_learning_source, LearningSourceInput, MediaKind,
};
use crate::domain::video::{
    embed_url, validate_local_video_path, validate_video_source, youtube_id, MarkerKind, VideoKind,
    VideoLocation, VideoSourceInput,
};
use crate::error::{AppError, AppResult, Issue};

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "VideoData")]
pub struct VideoSourceDto {
    pub video_kind: VideoKind,
    pub location: VideoLocation,
    /// Where the file is. It never leaves Rust: the interface gets `file_name`.
    #[serde(skip)]
    pub local_path: String,
    /// Name of the file, only for local videos.
    pub file_name: Option<String>,
    pub duration_seconds: Option<u32>,
    pub duration_display: String,
    pub language: String,
    /// Only for local videos: whether the file exists now (the path is kept either way).
    pub file_exists: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "VideoMarker")]
pub struct Marker {
    pub id: i64,
    pub kind: MarkerKind,
    pub seconds: u32,
    pub display: String,
    pub label: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct VideoPlayer {
    pub source: LearningSource,
    pub video: VideoSourceDto,
    /// Present only for YouTube URLs whose id could be extracted; enables the embedded player.
    pub youtube_id: Option<String>,
    pub supports_seek: bool,
    /// Active marks and chapters, ordered by time.
    pub markers: Vec<Marker>,
}

fn media_kind(k: VideoKind) -> MediaKind {
    match k {
        VideoKind::Youtube => MediaKind::Youtube,
        VideoKind::Documentary => MediaKind::Documentary,
        VideoKind::Lecture => MediaKind::Lecture,
        VideoKind::Talk => MediaKind::Talk,
        VideoKind::Interview | VideoKind::Other => MediaKind::Other,
    }
}

fn from_media_kind(m: MediaKind) -> VideoKind {
    match m {
        MediaKind::Youtube => VideoKind::Youtube,
        MediaKind::Documentary => VideoKind::Documentary,
        MediaKind::Lecture => VideoKind::Lecture,
        MediaKind::Talk => VideoKind::Talk,
        MediaKind::Other | MediaKind::None => VideoKind::Other,
    }
}

fn check(input: &LearningSourceInput, video: &VideoSourceInput) -> AppResult<Option<u32>> {
    if input.base.kind != SourceKind::Video {
        return Err(AppError::issues(vec![Issue::new(
            "kind",
            "Solo las fuentes de tipo vídeo tienen reproductor",
        )]));
    }
    let mut issues = validate_learning_source(input);
    let duration = match validate_video_source(video, &input.base.url) {
        Ok(d) => d,
        Err(mut i) => {
            issues.append(&mut i);
            None
        }
    };
    if issues.is_empty() {
        Ok(duration)
    } else {
        Err(AppError::issues(issues))
    }
}

fn with_media_kind(input: &LearningSourceInput, video: &VideoSourceInput) -> LearningSourceInput {
    let mut i = input.clone();
    i.media_kind = media_kind(video.video_kind);
    i.base.url = i.base.url.trim().to_string();
    i
}

fn write_video_row(
    conn: &Connection,
    source_id: i64,
    v: &VideoSourceInput,
    duration: Option<u32>,
) -> AppResult<()> {
    conn.execute(
        &format!(
            "INSERT INTO video_source (source_id, video_kind, location, local_path, duration_seconds, language, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, {NOW})
             ON CONFLICT (source_id) DO UPDATE SET video_kind = excluded.video_kind,
               location = excluded.location, local_path = excluded.local_path,
               duration_seconds = excluded.duration_seconds, language = excluded.language,
               updated_at = excluded.updated_at"
        ),
        params![
            source_id,
            v.video_kind.as_str(),
            v.location.as_str(),
            v.local_path.trim(),
            duration,
            v.language.trim(),
        ],
    )?;
    Ok(())
}

pub fn create_video_source(
    conn: &mut Connection,
    input: &LearningSourceInput,
    video: &VideoSourceInput,
) -> AppResult<VideoPlayer> {
    let duration = check(input, video)?;
    let tx = conn.transaction()?;
    let id = sources::insert_source_tx(&tx, &with_media_kind(input, video))?;
    write_video_row(&tx, id, video, duration)?;
    tx.commit()?;
    get_player(conn, id)
}

pub fn update_video_source(
    conn: &mut Connection,
    id: i64,
    input: &LearningSourceInput,
    video: &VideoSourceInput,
) -> AppResult<VideoPlayer> {
    let duration = check(input, video)?;
    let tx = conn.transaction()?;
    sources::update_source_tx(&tx, id, &with_media_kind(input, video))?;
    write_video_row(&tx, id, video, duration)?;
    tx.commit()?;
    get_player(conn, id)
}

struct Row {
    video_kind: String,
    location: String,
    local_path: String,
    duration: Option<u32>,
    language: String,
}

fn read_row(conn: &Connection, id: i64) -> AppResult<Option<Row>> {
    Ok(conn
        .query_row(
            "SELECT video_kind, location, local_path, duration_seconds, language FROM video_source WHERE source_id = ?1",
            [id],
            |r| {
                Ok(Row {
                    video_kind: r.get(0)?,
                    location: r.get(1)?,
                    local_path: r.get(2)?,
                    duration: r.get(3)?,
                    language: r.get(4)?,
                })
            },
        )
        .optional()?)
}

/// Last part of a saved path, also of one written by another system.
pub(super) fn file_name(path: &str) -> String {
    path.rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_string()
}

/// The video data of a source; a video created through the generic source commands gets its row
/// the first time it is opened (web, subtype from the source).
pub fn ensure_video(conn: &Connection, id: i64) -> AppResult<(LearningSource, VideoSourceDto)> {
    let source = sources::get_source(conn, id)?;
    if source.input.base.kind != SourceKind::Video {
        return Err(AppError::validation(
            "Solo las fuentes de tipo vídeo tienen reproductor",
        ));
    }
    let row = match read_row(conn, id)? {
        Some(r) => r,
        None => {
            let v = VideoSourceInput {
                video_kind: from_media_kind(source.input.media_kind),
                location: VideoLocation::Web,
                local_path: String::new(),
                duration: String::new(),
                language: String::new(),
            };
            write_video_row(conn, id, &v, None)?;
            read_row(conn, id)?
                .ok_or_else(|| AppError::Internal("video_source row missing".into()))?
        }
    };
    let location = VideoLocation::parse(&row.location)
        .ok_or_else(|| AppError::Internal("ubicación de vídeo desconocida".into()))?;
    let dto = VideoSourceDto {
        video_kind: VideoKind::parse(&row.video_kind)
            .ok_or_else(|| AppError::Internal("subtipo de vídeo desconocido".into()))?,
        location,
        file_exists: (location == VideoLocation::Local)
            // Only looked for if it can be played: on Windows, asking for a file of the network
            // already talks to that computer.
            .then(|| {
                validate_local_video_path(&row.local_path).is_ok()
                    && Path::new(&row.local_path).is_file()
            }),
        file_name: (location == VideoLocation::Local).then(|| file_name(&row.local_path)),
        local_path: row.local_path,
        duration_seconds: row.duration,
        duration_display: row.duration.map(format_timestamp).unwrap_or_default(),
        language: row.language,
    };
    Ok((source, dto))
}

pub fn get_player(conn: &Connection, id: i64) -> AppResult<VideoPlayer> {
    let (source, video) = ensure_video(conn, id)?;
    let url = source.input.base.url.trim().to_string();
    let youtube = (video.location == VideoLocation::Web)
        .then(|| youtube_id(&url))
        .flatten();
    let markers = conn
        .prepare(
            "SELECT id, kind, seconds, label, notes, created_at FROM video_timestamp
             WHERE source_id = ?1 AND archived_at IS NULL ORDER BY seconds, id",
        )?
        .query_map([id], |r| {
            let seconds: u32 = r.get(2)?;
            let kind: String = r.get(1)?;
            Ok(Marker {
                id: r.get(0)?,
                kind: MarkerKind::parse(&kind).unwrap_or(MarkerKind::Mark),
                seconds,
                display: format_timestamp(seconds),
                label: r.get(3)?,
                notes: r.get(4)?,
                created_at: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(VideoPlayer {
        supports_seek: crate::domain::source::is_youtube(&url),
        source,
        video,
        youtube_id: youtube,
        markers,
    })
}

/// Where a new version of a source keeps its video, for a form that does not say it again.
pub fn saved_local_path(conn: &Connection, id: i64) -> AppResult<Option<String>> {
    Ok(read_row(conn, id)?
        .filter(|r| r.location == VideoLocation::Local.as_str())
        .map(|r| r.local_path))
}

/// Adds a mark or chapter at `at` (`h:mm:ss`, `mm:ss` or seconds). A chapter needs a title.
pub fn add_marker(
    conn: &mut Connection,
    source_id: i64,
    kind: MarkerKind,
    at: &str,
    label: &str,
    notes: &str,
) -> AppResult<VideoPlayer> {
    ensure_video(conn, source_id)?;
    let Some(seconds) = parse_timestamp(at) else {
        return Err(AppError::issues(vec![Issue::new(
            "at",
            "Marca de tiempo no válida (usa h:mm:ss, mm:ss o segundos)",
        )]));
    };
    if kind == MarkerKind::Chapter && label.trim().is_empty() {
        return Err(AppError::issues(vec![Issue::new(
            "label",
            "El capítulo necesita un título",
        )]));
    }
    if label.chars().count() > 200 || notes.chars().count() > 20_000 {
        return Err(AppError::issues(vec![Issue::new(
            "label",
            "Texto demasiado largo",
        )]));
    }
    // A mark captured while a session on this video is open belongs to that session.
    let session_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM video_session WHERE source_id = ?1 AND status IN ('active', 'paused')",
            [source_id],
            |r| r.get(0),
        )
        .optional()?;
    conn.execute(
        "INSERT INTO video_timestamp (source_id, seconds, label, notes, kind, session_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![source_id, seconds, label.trim(), notes, kind.as_str(), session_id],
    )?;
    get_player(conn, source_id)
}

/// Official privacy-enhanced embed URL for a YouTube source, starting at `start_seconds`.
pub fn youtube_embed(conn: &Connection, source_id: i64, start_seconds: u32) -> AppResult<String> {
    let player = get_player(conn, source_id)?;
    let id = player.youtube_id.ok_or_else(|| {
        AppError::validation("Este vídeo no se puede reproducir embebido; ábrelo en el navegador")
    })?;
    Ok(embed_url(&id, start_seconds))
}

/// The saved path of a local video (revalidated; the file must exist).
pub fn local_video_path(conn: &Connection, source_id: i64) -> AppResult<String> {
    let (_, video) = ensure_video(conn, source_id)?;
    if video.location != VideoLocation::Local {
        return Err(AppError::validation("Este vídeo no es un archivo local"));
    }
    validate_local_video_path(&video.local_path).map_err(AppError::validation)?;
    if video.file_exists != Some(true) {
        return Err(AppError::validation(
            "missing_file: No se encuentra el archivo",
        ));
    }
    Ok(video.local_path)
}

#[cfg(test)]
#[path = "video_tests.rs"]
mod tests;
