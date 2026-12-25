//! Repository for video sessions: sessions with their append-only events, notes and activity
//! responses. Nothing here calls a model or the network: prompts, rotation, reveal and validation
//! are deterministic rules over the user's own data.
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::db::transcripts;
use crate::domain::focus::{iso_seconds, Event, EventKind};
use crate::domain::knowledge::SourceKind;
use crate::domain::source::{format_timestamp, parse_timestamp};
use crate::domain::video_session::{self as rules, FieldDef, NoteKind, Outcome, SelfCheck};
use crate::error::{AppError, AppResult, Issue};

fn invalid(path: &str, msg: impl Into<String>) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

fn iso_from_secs(conn: &Connection, s: i64) -> AppResult<String> {
    Ok(conn.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ?1, 'unixepoch')",
        [s],
        |r| r.get(0),
    )?)
}

fn secs(s: &str) -> AppResult<i64> {
    iso_seconds(s).ok_or_else(|| AppError::Internal(format!("fecha no válida: {s}")))
}

/// Current time in Unix seconds (the commands pass it in; tests pass fixed values).
pub fn now_secs(conn: &Connection) -> AppResult<i64> {
    Ok(
        conn.query_row("SELECT CAST(strftime('%s', 'now') AS INTEGER)", [], |r| {
            r.get(0)
        })?,
    )
}

// ---------- catalog ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "SelfCriterion")]
pub struct Criterion {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "PauseActivityType")]
pub struct ActivityType {
    pub key: String,
    pub domain_id: Option<String>,
    pub label: String,
    pub instructions: String,
    pub fields: Vec<FieldDef>,
    pub criteria: Vec<Criterion>,
    pub rubric_label: Option<String>,
    pub retrieval_first: bool,
}

const TYPE_SELECT: &str =
    "SELECT t.key, t.domain_id, t.label, t.instructions, t.fields_json, t.retrieval_first,
        m.label, m.criteria_json
     FROM video_activity_type t LEFT JOIN assessment_method m ON m.key = t.assessment_key";

fn type_row(r: &rusqlite::Row) -> rusqlite::Result<ActivityType> {
    let bad = |e: serde_json::Error| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    };
    let fields: Vec<FieldDef> = serde_json::from_str(&r.get::<_, String>(4)?).map_err(bad)?;
    let criteria_json: Option<String> = r.get(7)?;
    let criteria: Vec<Criterion> = match criteria_json {
        Some(j) => {
            let v: Vec<Value> = serde_json::from_str(&j).map_err(bad)?;
            v.iter()
                .filter_map(|c| {
                    Some(Criterion {
                        key: c.get("key")?.as_str()?.to_string(),
                        label: c.get("label")?.as_str()?.to_string(),
                    })
                })
                .collect()
        }
        None => vec![],
    };
    Ok(ActivityType {
        key: r.get(0)?,
        domain_id: r.get(1)?,
        label: r.get(2)?,
        instructions: r.get(3)?,
        fields,
        criteria,
        rubric_label: r.get(6)?,
        retrieval_first: r.get::<_, i64>(5)? == 1,
    })
}

/// Generic activities plus those of the domain (a custom domain gets only the generic ones).
pub fn list_types(conn: &Connection, domain_id: &str) -> AppResult<Vec<ActivityType>> {
    Ok(conn
        .prepare(&format!(
            "{TYPE_SELECT} WHERE t.domain_id IS NULL OR t.domain_id = ?1 ORDER BY t.sort_order"
        ))?
        .query_map([domain_id], type_row)?
        .collect::<Result<Vec<_>, _>>()?)
}

fn get_type(conn: &Connection, key: &str) -> AppResult<ActivityType> {
    conn.query_row(&format!("{TYPE_SELECT} WHERE t.key = ?1"), [key], type_row)
        .optional()?
        .ok_or_else(|| AppError::NotFound("La actividad no existe".into()))
}

// ---------- setup ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "VideoSetup")]
pub struct Setup {
    pub domain_id: String,
    /// Interval of the last session (None = it was continuous), or the default for a first session.
    pub pause_interval_minutes: Option<u32>,
    pub min_pause_minutes: u32,
    pub max_pause_minutes: u32,
    pub types: Vec<ActivityType>,
}

pub fn get_setup(conn: &Connection, domain_id: &str) -> AppResult<Setup> {
    let last: Option<Option<u32>> = conn
        .query_row(
            "SELECT pause_interval_minutes FROM video_session ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    Ok(Setup {
        domain_id: domain_id.to_string(),
        pause_interval_minutes: last.unwrap_or(Some(rules::DEFAULT_PAUSE_MINUTES)),
        min_pause_minutes: rules::MIN_PAUSE_MINUTES,
        max_pause_minutes: rules::MAX_PAUSE_MINUTES,
        types: list_types(conn, domain_id)?,
    })
}

// ---------- DTOs ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "VideoNote")]
pub struct Note {
    pub id: i64,
    pub session_id: Option<i64>,
    pub seconds: Option<u32>,
    pub display: String,
    pub kind: NoteKind,
    pub body: String,
    pub verified_at: Option<String>,
    pub created_at: String,
    pub archived_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "VideoActivity")]
pub struct Activity {
    pub id: i64,
    pub session_id: i64,
    pub type_key: String,
    pub label: String,
    pub seconds: Option<u32>,
    pub window_start_seconds: Option<u32>,
    pub response: Value,
    pub self_check: Option<Value>,
    pub outcome: Option<Outcome>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "VideoSession")]
pub struct Session {
    pub id: i64,
    pub source_id: i64,
    pub source_title: String,
    pub domain_id: String,
    pub objective: String,
    pub pause_interval_minutes: Option<u32>,
    pub activity_keys: Vec<String>,
    pub status: String,
    pub position_seconds: u32,
    pub last_pause_position: u32,
    pub next_pause_at: Option<u32>,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub active_seconds: i64,
    pub running: bool,
    pub reflection: String,
    pub notes: Vec<Note>,
    pub activities: Vec<Activity>,
    pub mark_count: i64,
}

struct Row {
    id: i64,
    source_id: i64,
    domain_id: String,
    objective: String,
    interval: Option<u32>,
    keys: Vec<String>,
    prompt_count: u32,
    last_pause: u32,
    position: u32,
    status: String,
    last_seen: String,
    reflection: String,
    started_at: String,
    ended_at: Option<String>,
}

fn load_row(conn: &Connection, id: i64) -> AppResult<Row> {
    conn.query_row(
        "SELECT id, source_id, domain_id, objective, pause_interval_minutes, activity_keys_json, prompt_count,
                last_pause_position, position_seconds, status, last_seen_at, reflection, started_at, ended_at
         FROM video_session WHERE id = ?1",
        [id],
        |r| {
            let keys: String = r.get(5)?;
            Ok(Row {
                id: r.get(0)?,
                source_id: r.get(1)?,
                domain_id: r.get(2)?,
                objective: r.get(3)?,
                interval: r.get(4)?,
                keys: serde_json::from_str(&keys).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(5, rusqlite::types::Type::Text, Box::new(e))
                })?,
                prompt_count: r.get(6)?,
                last_pause: r.get(7)?,
                position: r.get(8)?,
                status: r.get(9)?,
                last_seen: r.get(10)?,
                reflection: r.get(11)?,
                started_at: r.get(12)?,
                ended_at: r.get(13)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("La sesión de vídeo no existe".into()))
}

fn load_events(conn: &Connection, id: i64) -> AppResult<Vec<Event>> {
    conn.prepare(
        "SELECT kind, position, at FROM video_session_event WHERE session_id = ?1 ORDER BY id",
    )?
    .query_map([id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<u32>>(1)?,
            r.get::<_, String>(2)?,
        ))
    })?
    .collect::<Result<Vec<_>, _>>()?
    .into_iter()
    .map(|(k, p, at)| {
        Ok(Event {
            kind: EventKind::parse(&k)
                .ok_or_else(|| AppError::Internal(format!("evento desconocido: {k}")))?,
            position: p,
            at: secs(&at)?,
        })
    })
    .collect()
}

fn insert_event(
    conn: &Connection,
    id: i64,
    kind: EventKind,
    position: Option<u32>,
    at: i64,
) -> AppResult<()> {
    let at = iso_from_secs(conn, at)?;
    conn.execute(
        "INSERT INTO video_session_event (session_id, kind, position, at) VALUES (?1, ?2, ?3, ?4)",
        params![id, kind.as_str(), position, at],
    )?;
    Ok(())
}

fn note_row(r: &rusqlite::Row) -> rusqlite::Result<Note> {
    let seconds: Option<u32> = r.get(3)?;
    let kind: String = r.get(4)?;
    Ok(Note {
        id: r.get(0)?,
        session_id: r.get(2)?,
        seconds,
        display: seconds.map(format_timestamp).unwrap_or_default(),
        kind: NoteKind::parse(&kind).unwrap_or(NoteKind::Note),
        body: r.get(5)?,
        verified_at: r.get(6)?,
        created_at: r.get(7)?,
        archived_at: r.get(8)?,
    })
}

const NOTE_COLS: &str =
    "id, source_id, session_id, seconds, kind, body, verified_at, created_at, archived_at";

pub(crate) fn get_note(conn: &Connection, id: i64) -> AppResult<Note> {
    conn.query_row(
        &format!("SELECT {NOTE_COLS} FROM video_note WHERE id = ?1"),
        [id],
        note_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("La nota no existe".into()))
}

pub(crate) fn session_notes(conn: &Connection, session_id: i64) -> AppResult<Vec<Note>> {
    Ok(conn
        .prepare(&format!(
            "SELECT {NOTE_COLS} FROM video_note WHERE session_id = ?1 ORDER BY (seconds IS NULL), seconds, id"
        ))?
        .query_map([session_id], note_row)?
        .collect::<Result<Vec<_>, _>>()?)
}

fn activity_row(r: &rusqlite::Row) -> rusqlite::Result<Activity> {
    let bad = |e: serde_json::Error| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    };
    let response: String = r.get(5)?;
    let check: Option<String> = r.get(6)?;
    let outcome: Option<String> = r.get(7)?;
    Ok(Activity {
        id: r.get(0)?,
        session_id: r.get(1)?,
        type_key: r.get(2)?,
        label: r.get(9)?,
        seconds: r.get(3)?,
        window_start_seconds: r.get(4)?,
        response: serde_json::from_str(&response).map_err(bad)?,
        self_check: check
            .map(|c| serde_json::from_str(&c))
            .transpose()
            .map_err(bad)?,
        outcome: outcome
            .map(|o| serde_json::from_value(Value::String(o)))
            .transpose()
            .map_err(bad)?,
        created_at: r.get(8)?,
    })
}

const ACTIVITY_SELECT: &str =
    "SELECT a.id, a.session_id, a.type_key, a.seconds, a.window_start_seconds, a.response_json,
        a.self_check_json, a.outcome, a.created_at, t.label
     FROM video_learning_activity a JOIN video_activity_type t ON t.key = a.type_key";

fn load_activity(conn: &Connection, id: i64) -> AppResult<Activity> {
    conn.query_row(
        &format!("{ACTIVITY_SELECT} WHERE a.id = ?1"),
        [id],
        activity_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("La actividad no existe".into()))
}

pub fn get_session(conn: &Connection, id: i64, now: i64) -> AppResult<Session> {
    let s = load_row(conn, id)?;
    let events = load_events(conn, id)?;
    let t = crate::domain::focus::timeline(&events, 0, now);
    let title: String = conn.query_row(
        "SELECT title FROM knowledge_source WHERE id = ?1",
        [s.source_id],
        |r| r.get(0),
    )?;
    let activities = conn
        .prepare(&format!(
            "{ACTIVITY_SELECT} WHERE a.session_id = ?1 ORDER BY a.id"
        ))?
        .query_map([id], activity_row)?
        .collect::<Result<Vec<_>, _>>()?;
    let mark_count: i64 = conn.query_row(
        "SELECT count(*) FROM video_timestamp WHERE session_id = ?1 AND kind = 'mark' AND archived_at IS NULL",
        [id],
        |r| r.get(0),
    )?;
    let open = s.status != "completed";
    Ok(Session {
        id: s.id,
        source_id: s.source_id,
        source_title: title,
        domain_id: s.domain_id,
        objective: s.objective,
        pause_interval_minutes: s.interval,
        activity_keys: s.keys,
        next_pause_at: if open {
            rules::next_pause_at(s.last_pause, s.interval)
        } else {
            None
        },
        status: s.status,
        position_seconds: s.position,
        last_pause_position: s.last_pause,
        started_at: s.started_at,
        ended_at: s.ended_at,
        active_seconds: t.active_seconds,
        running: t.running,
        reflection: s.reflection,
        notes: session_notes(conn, id)?,
        activities,
        mark_count,
    })
}

// ---------- start, events, mode ----------

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "VideoStartInput")]
pub struct StartInput {
    pub source_id: i64,
    pub domain_id: String,
    #[serde(default)]
    pub objective: String,
    pub pause_interval_minutes: Option<u32>,
    #[serde(default)]
    pub activity_keys: Vec<String>,
}

fn check_keys(
    conn: &Connection,
    domain_id: &str,
    keys: &[String],
    interval: Option<u32>,
) -> AppResult<()> {
    let available: Vec<String> = list_types(conn, domain_id)?
        .into_iter()
        .map(|t| t.key)
        .collect();
    for k in keys {
        if !available.contains(k) {
            return Err(invalid(
                "activityKeys",
                format!("La actividad «{k}» no está disponible en este dominio"),
            ));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    if !keys.iter().all(|k| seen.insert(k)) {
        return Err(invalid("activityKeys", "Hay actividades repetidas"));
    }
    if interval.is_some() && keys.is_empty() {
        return Err(invalid(
            "activityKeys",
            "Elige al menos una actividad para las pausas",
        ));
    }
    Ok(())
}

pub fn start_session(conn: &mut Connection, input: &StartInput, now: i64) -> AppResult<Session> {
    let kind: Option<String> = conn
        .query_row(
            "SELECT kind FROM knowledge_source WHERE id = ?1",
            [input.source_id],
            |r| r.get(0),
        )
        .optional()?;
    match kind.as_deref().map(|k| k == "video") {
        None => return Err(AppError::NotFound("La fuente no existe".into())),
        Some(false) => {
            return Err(invalid(
                "sourceId",
                "Solo las fuentes de vídeo tienen sesión de vídeo",
            ))
        }
        Some(true) => {}
    }
    let domain_ok: i64 = conn.query_row(
        "SELECT count(*) FROM learning_domain WHERE id = ?1",
        [&input.domain_id],
        |r| r.get(0),
    )?;
    if domain_ok == 0 {
        return Err(invalid("domainId", "El dominio no existe"));
    }
    rules::validate_pause(input.pause_interval_minutes)
        .map_err(|m| invalid("pauseIntervalMinutes", m))?;
    check_keys(
        conn,
        &input.domain_id,
        &input.activity_keys,
        input.pause_interval_minutes,
    )?;
    if input.objective.chars().count() > 500 {
        return Err(invalid("objective", "El objetivo es demasiado largo"));
    }
    let open: i64 = conn.query_row(
        "SELECT count(*) FROM video_session WHERE status IN ('active', 'paused')",
        [],
        |r| r.get(0),
    )?;
    if open > 0 {
        return Err(AppError::Conflict(
            "Ya hay una sesión de vídeo abierta; termínala o reanúdala".into(),
        ));
    }
    let tx = conn.transaction()?;
    let at = iso_from_secs(&tx, now)?;
    tx.execute(
        "INSERT INTO video_session (source_id, domain_id, objective, pause_interval_minutes, activity_keys_json, last_seen_at, started_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![input.source_id, input.domain_id, input.objective.trim(), input.pause_interval_minutes, serde_json::to_string(&input.activity_keys)?, at],
    )?;
    let id = tx.last_insert_rowid();
    insert_event(&tx, id, EventKind::Start, Some(0), now)?;
    tx.commit()?;
    get_session(conn, id, now)
}

/// The open session, if any. A running session that was not seen for a while (the app was closed)
/// is first paused at the last moment it was seen.
pub fn get_open_session(conn: &mut Connection, now: i64) -> AppResult<Option<Session>> {
    let id: Option<i64> = conn
        .query_row(
            "SELECT id FROM video_session WHERE status IN ('active', 'paused')",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let Some(id) = id else { return Ok(None) };
    recover_if_idle(conn, id, now)?;
    get_session(conn, id, now).map(Some)
}

fn recover_if_idle(conn: &mut Connection, id: i64, now: i64) -> AppResult<bool> {
    let s = load_row(conn, id)?;
    if s.status != "active" {
        return Ok(false);
    }
    let events = load_events(conn, id)?;
    let Some(at) = rules::idle_pause_at(&events, secs(&s.last_seen)?, now) else {
        return Ok(false);
    };
    let tx = conn.transaction()?;
    insert_event(&tx, id, EventKind::AutoPause, Some(s.position), at)?;
    tx.execute(
        "UPDATE video_session SET status = 'paused' WHERE id = ?1",
        [id],
    )?;
    tx.commit()?;
    Ok(true)
}

fn open_row(conn: &Connection, id: i64) -> AppResult<Row> {
    let s = load_row(conn, id)?;
    if s.status == "completed" {
        return Err(AppError::Conflict("La sesión ya ha terminado".into()));
    }
    Ok(s)
}

/// Pause, resume or auto-pause, saving the video position.
pub fn record_event(
    conn: &mut Connection,
    id: i64,
    kind: EventKind,
    position: Option<u32>,
    now: i64,
) -> AppResult<Session> {
    if !matches!(
        kind,
        EventKind::Pause | EventKind::Resume | EventKind::AutoPause
    ) {
        return Err(invalid("kind", "Evento no válido"));
    }
    if recover_if_idle(conn, id, now)? && kind == EventKind::Pause {
        return get_session(conn, id, now); // already paused where it was last seen
    }
    let s = open_row(conn, id)?;
    rules::check_event(&s.status, kind).map_err(AppError::Conflict)?;
    let tx = conn.transaction()?;
    insert_event(&tx, id, kind, position, now)?;
    let status = if kind == EventKind::Resume {
        "active"
    } else {
        "paused"
    };
    let at = iso_from_secs(&tx, now)?;
    tx.execute(
        "UPDATE video_session SET status = ?2, position_seconds = coalesce(?3, position_seconds), last_seen_at = ?4 WHERE id = ?1",
        params![id, status, position, at],
    )?;
    tx.commit()?;
    get_session(conn, id, now)
}

/// Heartbeat while the video is being watched: saves the position and when the session was last
/// seen (used to recover a session whose app was closed).
pub fn touch(conn: &mut Connection, id: i64, position: u32, now: i64) -> AppResult<()> {
    open_row(conn, id)?;
    let at = iso_from_secs(conn, now)?;
    conn.execute(
        "UPDATE video_session SET position_seconds = ?2, last_seen_at = ?3 WHERE id = ?1",
        params![id, position, at],
    )?;
    Ok(())
}

/// Changes the pause interval (None = continuous viewing) and, optionally, the prompt activities.
pub fn set_pause_mode(
    conn: &mut Connection,
    id: i64,
    interval: Option<u32>,
    keys: Option<Vec<String>>,
    position: u32,
    now: i64,
) -> AppResult<Session> {
    let s = open_row(conn, id)?;
    rules::validate_pause(interval).map_err(|m| invalid("pauseIntervalMinutes", m))?;
    let keys = keys.unwrap_or_else(|| s.keys.clone());
    check_keys(conn, &s.domain_id, &keys, interval)?;
    // Prompts count from the current position when the user (re)enables them.
    conn.execute(
        "UPDATE video_session SET pause_interval_minutes = ?2, activity_keys_json = ?3, last_pause_position = ?4 WHERE id = ?1",
        params![id, interval, serde_json::to_string(&keys)?, position],
    )?;
    get_session(conn, id, now)
}

// ---------- prompts ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "PausePrompt")]
pub struct Prompt {
    pub activity: ActivityType,
    pub window_start: u32,
    pub position: u32,
}

/// The pause prompt due at `position`, if any. Continuous sessions never get one.
pub fn next_prompt(conn: &Connection, id: i64, position: u32) -> AppResult<Option<Prompt>> {
    let s = load_row(conn, id)?;
    if s.status != "active" || !rules::due_pause(position, s.last_pause, s.interval) {
        return Ok(None);
    }
    let Some(key) = rules::rotate(&s.keys, s.prompt_count) else {
        return Ok(None);
    };
    Ok(Some(Prompt {
        activity: get_type(conn, key)?,
        window_start: s.last_pause,
        position,
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "PauseAction")]
pub enum PromptAction {
    /// The activity was done (recorded by `record_activity` with `from_prompt`).
    Skip,
    Snooze,
}

/// Skips (no activity recorded) or snoozes the current prompt.
pub fn resolve_prompt(
    conn: &mut Connection,
    id: i64,
    position: u32,
    action: PromptAction,
    now: i64,
) -> AppResult<Session> {
    let s = open_row(conn, id)?;
    let Some(interval) = s.interval else {
        return get_session(conn, id, now);
    };
    match action {
        PromptAction::Skip => conn.execute(
            "UPDATE video_session SET last_pause_position = ?2, prompt_count = prompt_count + 1 WHERE id = ?1",
            params![id, position],
        )?,
        PromptAction::Snooze => conn.execute(
            "UPDATE video_session SET last_pause_position = ?2 WHERE id = ?1",
            params![id, rules::snoozed_last_pause(position, interval)],
        )?,
    };
    get_session(conn, id, now)
}

// ---------- notes ----------

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "VideoNoteInput")]
pub struct NoteInput {
    /// `h:mm:ss`, `mm:ss` or seconds; empty = no minute.
    #[serde(default)]
    pub at: String,
    pub kind: NoteKind,
    pub body: String,
}

pub fn add_note(conn: &mut Connection, id: i64, input: &NoteInput, now: i64) -> AppResult<Session> {
    let s = open_row(conn, id)?;
    let seconds = if input.at.trim().is_empty() {
        None
    } else {
        Some(
            parse_timestamp(&input.at)
                .ok_or_else(|| invalid("at", "Minuto no válido (usa h:mm:ss, mm:ss o segundos)"))?,
        )
    };
    if input.body.trim().is_empty() {
        return Err(invalid("body", "Escribe la nota"));
    }
    if input.body.chars().count() > rules::MAX_FIELD_CHARS {
        return Err(invalid("body", "La nota es demasiado larga"));
    }
    conn.execute(
        "INSERT INTO video_note (source_id, session_id, seconds, kind, body) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![s.source_id, id, seconds, input.kind.as_str(), input.body.trim()],
    )?;
    get_session(conn, id, now)
}

pub fn set_note_archived(
    conn: &mut Connection,
    note_id: i64,
    archived: bool,
    now: i64,
) -> AppResult<Session> {
    let session_id: i64 = conn
        .query_row(
            "SELECT session_id FROM video_note WHERE id = ?1",
            [note_id],
            |r| r.get::<_, Option<i64>>(0),
        )
        .optional()?
        .flatten()
        .ok_or_else(|| AppError::NotFound("La nota no existe".into()))?;
    conn.execute(
        "UPDATE video_note SET archived_at = CASE WHEN ?2 THEN ifnull(archived_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) ELSE NULL END WHERE id = ?1",
        params![note_id, archived],
    )?;
    get_session(conn, session_id, now)
}

// ---------- activities ----------

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "VideoActivityInput")]
pub struct ActivityInput {
    pub session_id: i64,
    pub type_key: String,
    /// Video position when the activity was done.
    pub seconds: u32,
    /// Start of the segment this activity is about (from the prompt).
    #[serde(default)]
    pub window_start: Option<u32>,
    pub response: Value,
    /// The activity answered a pause prompt: the prompt is resolved.
    #[serde(default)]
    pub from_prompt: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct RevealMark {
    pub seconds: u32,
    pub display: String,
    pub label: String,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct RevealSegment {
    pub display: String,
    pub speaker: String,
    pub text: String,
}

/// What the user wrote or the transcript says for the segment, shown only after the recall answer
/// was saved. Never generated: only the user's own notes and marks and the transcript they supplied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "PauseReveal")]
pub struct Reveal {
    pub window_start: u32,
    pub window_end: u32,
    pub notes: Vec<Note>,
    pub marks: Vec<RevealMark>,
    pub segments: Vec<RevealSegment>,
    pub no_transcript: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "VideoActivityResult")]
pub struct ActivityResult {
    pub activity: Activity,
    pub reveal: Option<Reveal>,
}

fn reveal(conn: &mut Connection, s: &Row, window: (u32, u32)) -> AppResult<Reveal> {
    // Segments the user's own transcript already has; a Phase 4 text is segmented on first open.
    let _ = transcripts::get_transcripts(conn, s.source_id);
    let notes = conn
        .prepare(&format!(
            "SELECT {NOTE_COLS} FROM video_note WHERE source_id = ?1 AND archived_at IS NULL AND seconds BETWEEN ?2 AND ?3 ORDER BY seconds, id"
        ))?
        .query_map(params![s.source_id, window.0, window.1], note_row)?
        .collect::<Result<Vec<_>, _>>()?;
    let marks = conn
        .prepare(
            "SELECT seconds, label, notes FROM video_timestamp
             WHERE source_id = ?1 AND kind = 'mark' AND archived_at IS NULL AND seconds BETWEEN ?2 AND ?3 ORDER BY seconds, id",
        )?
        .query_map(params![s.source_id, window.0, window.1], |r| {
            let seconds: u32 = r.get(0)?;
            Ok(RevealMark { seconds, display: format_timestamp(seconds), label: r.get(1)?, notes: r.get(2)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let has_transcript: i64 = conn.query_row(
        "SELECT count(*) FROM transcript_segment g JOIN source_attachment a ON a.id = g.attachment_id
         WHERE a.source_id = ?1 AND a.kind = 'transcript' AND a.archived_at IS NULL",
        [s.source_id],
        |r| r.get(0),
    )?;
    let segments = conn
        .prepare(
            "SELECT g.start_seconds, g.speaker, g.text FROM transcript_segment g JOIN source_attachment a ON a.id = g.attachment_id
             WHERE a.source_id = ?1 AND a.kind = 'transcript' AND a.archived_at IS NULL AND g.start_seconds BETWEEN ?2 AND ?3
             ORDER BY g.start_seconds, g.attachment_id, g.ordinal",
        )?
        .query_map(params![s.source_id, window.0, window.1], |r| {
            let start: u32 = r.get(0)?;
            Ok(RevealSegment { display: format_timestamp(start), speaker: r.get(1)?, text: r.get(2)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Reveal {
        window_start: window.0,
        window_end: window.1,
        notes,
        marks,
        no_transcript: has_transcript == 0 || segments.is_empty(),
        segments,
    })
}

pub fn record_activity(conn: &mut Connection, input: &ActivityInput) -> AppResult<ActivityResult> {
    let s = open_row(conn, input.session_id)?;
    let t = get_type(conn, &input.type_key)?;
    if t.domain_id.as_deref().is_some_and(|d| d != s.domain_id) {
        return Err(invalid(
            "typeKey",
            "Esa actividad no pertenece al dominio de la sesión",
        ));
    }
    let response =
        rules::validate_response(&t.fields, &input.response).map_err(AppError::issues)?;
    let window_start = input.window_start.unwrap_or(s.last_pause);
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO video_learning_activity (session_id, type_key, seconds, window_start_seconds, response_json)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![s.id, t.key, input.seconds, window_start.min(input.seconds), serde_json::to_string(&response)?],
    )?;
    let id = tx.last_insert_rowid();
    if input.from_prompt {
        tx.execute(
            "UPDATE video_session SET last_pause_position = ?2, prompt_count = prompt_count + 1 WHERE id = ?1",
            params![s.id, input.seconds],
        )?;
    }
    tx.commit()?;
    let reveal = if t.retrieval_first {
        Some(reveal(
            conn,
            &s,
            rules::recall_window(window_start, input.seconds),
        )?)
    } else {
        None
    };
    Ok(ActivityResult {
        activity: load_activity(conn, id)?,
        reveal,
    })
}

/// Saves the self-assessment of an activity (once): ticked rubric criteria and, in "pause and
/// recall", how much was remembered.
pub fn save_self_check(
    conn: &mut Connection,
    activity_id: i64,
    check: &SelfCheck,
) -> AppResult<Activity> {
    let a = load_activity(conn, activity_id)?;
    open_row(conn, a.session_id)?;
    if a.self_check.is_some() {
        return Err(AppError::Conflict(
            "La autoevaluación ya está guardada".into(),
        ));
    }
    let t = get_type(conn, &a.type_key)?;
    let keys: Vec<String> = t.criteria.iter().map(|c| c.key.clone()).collect();
    rules::validate_self_check(check, &keys, t.retrieval_first).map_err(AppError::issues)?;
    conn.execute(
        "UPDATE video_learning_activity SET self_check_json = ?2 WHERE id = ?1",
        params![activity_id, serde_json::to_string(check)?],
    )?;
    load_activity(conn, activity_id)
}

/// Checks a prediction (once).
pub fn set_prediction_outcome(
    conn: &mut Connection,
    activity_id: i64,
    outcome: Outcome,
) -> AppResult<Activity> {
    let a = load_activity(conn, activity_id)?;
    open_row(conn, a.session_id)?;
    if a.type_key != "predict" {
        return Err(invalid("activityId", "Solo las predicciones se comprueban"));
    }
    if a.outcome.is_some() {
        return Err(AppError::Conflict(
            "La predicción ya está comprobada".into(),
        ));
    }
    conn.execute(
        "UPDATE video_learning_activity SET outcome = ?2 WHERE id = ?1",
        params![activity_id, outcome.as_str()],
    )?;
    load_activity(conn, activity_id)
}

// ---------- finish ----------

pub fn finish_session(
    conn: &mut Connection,
    id: i64,
    reflection: &str,
    position: Option<u32>,
    now: i64,
) -> AppResult<Session> {
    recover_if_idle(conn, id, now)?;
    let s = open_row(conn, id)?;
    if reflection.chars().count() > rules::MAX_FIELD_CHARS {
        return Err(invalid("reflection", "La reflexión es demasiado larga"));
    }
    let events = load_events(conn, id)?;
    let tx = conn.transaction()?;
    insert_event(&tx, id, EventKind::Complete, position, now)?;
    let mut all = events;
    all.push(Event {
        kind: EventKind::Complete,
        position,
        at: now,
    });
    let active = rules::active_seconds(&all, now);
    let at = iso_from_secs(&tx, now)?;
    tx.execute(
        "UPDATE video_session SET status = 'completed', ended_at = ?2, active_seconds = ?3, reflection = ?4,
            position_seconds = coalesce(?5, position_seconds), last_seen_at = ?2 WHERE id = ?1",
        params![id, at, active, reflection.trim(), position],
    )?;
    tx.commit()?;
    let _ = s;
    get_session(conn, id, now)
}

/// Whether the source is a video (used by commands that only have the source id).
pub fn require_video(conn: &Connection, source_id: i64) -> AppResult<()> {
    let k: Option<String> = conn
        .query_row(
            "SELECT kind FROM knowledge_source WHERE id = ?1",
            [source_id],
            |r| r.get(0),
        )
        .optional()?;
    match k
        .as_deref()
        .and_then(|k| serde_json::from_value::<SourceKind>(Value::String(k.into())).ok())
    {
        Some(SourceKind::Video) => Ok(()),
        Some(_) => Err(invalid("sourceId", "No es un vídeo")),
        None => Err(AppError::NotFound("La fuente no existe".into())),
    }
}

#[cfg(test)]
#[path = "video_sessions_tests.rs"]
mod tests;
