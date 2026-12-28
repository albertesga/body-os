//! Workshop sessions: an hour with a video, a practice outside the app and what is left of it.
//! Each one is a module of the path and is kept as a session the user set up, without tables of
//! its own.
use std::collections::BTreeSet;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::calendar::today_string;
use super::focus::{
    self, CompleteInput, EventInput, FocusSessionDetail, FocusStartInput, NotesInput,
};
use super::lesson;
use super::starter_pack::{pack_for, topic_id};
use super::study_week;
use crate::domain::documentary::{catalog, offered_on, Documentary};
use crate::domain::focus::StageRequest;
use crate::domain::starter_pack::{
    is_workshop, Module, PackFile, Workshop, WORKSHOP_MINUTES as MINUTES,
};
use crate::error::{AppError, AppResult};

/// First word of the objective of these sessions, followed by the number of the module.
const WORKSHOP: &str = "Taller";
/// First line of the notes: the steps already ticked.
const STEPS: &str = "Pasos hechos:";
const NO_STEPS: &str = "ninguno";
const CLOSE_MINUTES: u32 = 5;
/// The practice is never shorter than this.
const PRACTICE_MIN: u32 = 30;
/// Used when the length of the video is not known.
const VIDEO_MINUTES: u32 = 15;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct WorkshopRef {
    pub module_key: String,
    pub title: String,
}

/// What the user wrote in another session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct WorkshopNote {
    pub title: String,
    pub text: String,
}

/// A session with the steps ticked and what has been written in it.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct WorkshopRun {
    pub session: FocusSessionDetail,
    /// Positions of the ticked steps, from 0.
    pub steps: Vec<u32>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct WorkshopView {
    pub domain_id: String,
    pub module_key: String,
    pub title: String,
    /// Song or stage it belongs to.
    pub block: String,
    pub style: String,
    pub description: String,
    pub order: u32,
    pub total: u32,
    pub steps: Vec<String>,
    pub result: String,
    pub alternative: Option<String>,
    /// `null` when it is no longer in the catalog.
    pub video: Option<Documentary>,
    pub minutes: u32,
    pub video_minutes: u32,
    pub practice_minutes: u32,
    pub done: bool,
    /// Last thing written in an earlier session of the same block.
    pub previous: Option<WorkshopNote>,
    /// This session, when it was left halfway.
    pub open: Option<WorkshopRun>,
    /// Another one that was left halfway and goes first.
    pub other_open: Option<WorkshopRef>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct WorkshopSaveInput {
    pub session_id: i64,
    pub steps: Vec<u32>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct WorkshopEnd {
    /// The practice was finished. Without it, the session is still the next one.
    pub done: bool,
    pub minutes: u32,
    pub result: String,
    pub next: Option<WorkshopRef>,
}

fn gone() -> AppError {
    AppError::NotFound("Esta sesión de taller ya no existe.".into())
}

/// The number at the end of a module key, "07" in "mp-07". Keys never change.
fn number(key: &str) -> &str {
    key.rsplit('-').next().unwrap_or(key)
}

fn objective(m: &Module) -> String {
    format!("{WORKSHOP} {} · {}", number(&m.key), m.title)
}

/// Module of a session, from its objective.
pub(crate) fn module_of(domain_id: &str, objective: &str) -> Option<String> {
    if !is_workshop(domain_id) {
        return None;
    }
    let n = objective
        .strip_prefix(WORKSHOP)?
        .split(" · ")
        .next()?
        .trim();
    let pack = pack_for(domain_id).ok()?;
    let m = pack.modules.iter().find(|m| number(&m.key) == n)?;
    Some(m.key.clone())
}

/// Modules whose practice has been finished in some session.
pub(crate) fn done(conn: &Connection, pack: &PackFile) -> AppResult<BTreeSet<String>> {
    if !is_workshop(&pack.domain_id) {
        return Ok(BTreeSet::new());
    }
    let objectives: Vec<String> = conn
        .prepare(
            "SELECT DISTINCT s.objective FROM focus_session s
             JOIN focus_session_stage st ON st.session_id = s.id AND st.stage_key = 'application'
             JOIN focus_session_event e ON e.session_id = s.id AND e.kind = 'stage_complete'
                  AND e.position = st.position
             WHERE s.domain_id = ?1 AND s.status = 'completed'",
        )?
        .query_map([&pack.domain_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(objectives
        .iter()
        .filter_map(|o| module_of(&pack.domain_id, o))
        .collect())
}

fn write_notes(steps: &[u32], note: &str) -> String {
    let steps: BTreeSet<u32> = steps.iter().map(|s| s + 1).collect();
    let list = if steps.is_empty() {
        NO_STEPS.to_string()
    } else {
        let numbers: Vec<_> = steps.iter().map(u32::to_string).collect();
        numbers.join(", ")
    };
    format!("{STEPS} {list}\n\n{}", note.trim_end())
}

/// Ticked steps and text of the notes of a session. The user can have changed them by hand.
fn read_notes(notes: &str) -> (Vec<u32>, String) {
    let Some(rest) = notes.strip_prefix(STEPS) else {
        return (vec![], notes.to_string());
    };
    let (list, note) = rest.split_once('\n').unwrap_or((rest, ""));
    let steps = list
        .split(',')
        .filter_map(|n| n.trim().parse::<u32>().ok()?.checked_sub(1))
        .collect();
    (steps, note.trim_start_matches('\n').to_string())
}

fn find<'a>(pack: &'a PackFile, key: &str) -> AppResult<(&'a Module, &'a Workshop)> {
    let m = pack
        .modules
        .iter()
        .find(|m| m.key == key)
        .ok_or_else(gone)?;
    Ok((m, m.workshop.as_ref().ok_or_else(gone)?))
}

fn run(session: FocusSessionDetail) -> WorkshopRun {
    let (steps, note) = read_notes(&session.notes);
    WorkshopRun {
        session,
        steps,
        note,
    }
}

/// The session left halfway, if it is a workshop: its domain, its module and how it is.
fn open(conn: &mut Connection) -> AppResult<Option<(String, String, WorkshopRun)>> {
    Ok(focus::get_open_session(conn)?.and_then(|s| {
        let key = s.workshop.clone()?;
        Some((s.domain_id.clone(), key, run(s)))
    }))
}

fn video(conn: &Connection, key: &str) -> AppResult<Option<Documentary>> {
    let today: String = conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?;
    Ok(offered_on(catalog().map_err(AppError::Internal)?, &today)
        .items
        .into_iter()
        .find(|d| d.key == key))
}

/// Minutes of the video, the practice and the close.
fn split(video: Option<&Documentary>) -> (u32, u32, u32) {
    let v = video
        .and_then(|d| d.minutes)
        .unwrap_or(VIDEO_MINUTES)
        .clamp(1, MINUTES - CLOSE_MINUTES - PRACTICE_MIN);
    (v, MINUTES - CLOSE_MINUTES - v, CLOSE_MINUTES)
}

/// Last text written in an earlier session of the block: the closest one that has any.
fn previous(conn: &Connection, pack: &PackFile, m: &Module) -> AppResult<Option<WorkshopNote>> {
    let mut st = conn.prepare(
        "SELECT notes FROM focus_session WHERE domain_id = ?1 AND objective LIKE ?2 || ' ·%'
         ORDER BY id DESC",
    )?;
    for before in pack
        .modules
        .iter()
        .rev()
        .filter(|b| b.order < m.order && b.era == m.era)
    {
        let head = format!("{WORKSHOP} {}", number(&before.key));
        let notes: Vec<String> = st
            .query_map(params![pack.domain_id, head], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let text = notes.iter().map(|n| read_notes(n).1);
        if let Some(text) = text.into_iter().find(|t| !t.trim().is_empty()) {
            return Ok(Some(WorkshopNote {
                title: before.title.clone(),
                text: text.trim().to_string(),
            }));
        }
    }
    Ok(None)
}

/// A session of the workshop: the one asked for or, without it, the one left halfway or the next.
pub fn view(
    conn: &mut Connection,
    domain_id: &str,
    module_key: Option<&str>,
) -> AppResult<WorkshopView> {
    let pack = pack_for(domain_id)?;
    let done = done(conn, pack)?;
    let open = open(conn)?.filter(|o| o.0 == domain_id);
    let next = || pack.modules.iter().find(|m| !done.contains(&m.key));
    let key = module_key
        .map(str::to_string)
        .or_else(|| open.as_ref().map(|o| o.1.clone()))
        .or_else(|| next().or(pack.modules.last()).map(|m| m.key.clone()))
        .ok_or_else(gone)?;
    let (m, w) = find(pack, &key)?;
    let video = video(conn, &w.video)?;
    let (video_minutes, practice_minutes, _) = split(video.as_ref());
    let (mine, other) = match open {
        Some((_, k, r)) if k == key => (Some(r), None),
        Some((_, k, _)) => (None, Some(k)),
        None => (None, None),
    };
    Ok(WorkshopView {
        domain_id: domain_id.into(),
        title: m.title.clone(),
        block: m.era.clone().unwrap_or_default(),
        style: w.style.clone(),
        description: m.description.clone(),
        order: m.order,
        total: pack.modules.len() as u32,
        steps: w.steps.clone(),
        result: w.result.clone(),
        alternative: w.alternative.clone(),
        video,
        minutes: MINUTES,
        video_minutes,
        practice_minutes,
        done: done.contains(&key),
        previous: previous(conn, pack, m)?,
        open: mine,
        other_open: other.and_then(|k| reference(pack, &k)),
        module_key: key,
    })
}

fn reference(pack: &PackFile, key: &str) -> Option<WorkshopRef> {
    let m = pack.modules.iter().find(|m| m.key == key)?;
    Some(WorkshopRef {
        module_key: m.key.clone(),
        title: m.title.clone(),
    })
}

/// Starts a session, and its cards join the library. One already open goes on.
pub fn start(conn: &mut Connection, domain_id: &str, module_key: &str) -> AppResult<WorkshopRun> {
    let pack = pack_for(domain_id)?;
    let (m, w) = find(pack, module_key)?;
    lesson::close_abandoned(conn)?;
    if let Some((d, k, r)) = open(conn)? {
        if d == domain_id && k == module_key {
            return Ok(r);
        }
    }
    if focus::open_session_id(conn)?.is_some() {
        return Err(AppError::Conflict(
            "Tienes otra sesión a medias: síguela o termínala antes de empezar esta.".into(),
        ));
    }
    lesson::add_module(conn, domain_id, module_key)?;
    let (watch, practice, close) = split(video(conn, &w.video)?.as_ref());
    // The user can have deleted or renamed the topic.
    let topic = topic_id(conn, &m.topic_path)?;
    let stage = |stage: &str, minutes| StageRequest {
        stage: stage.into(),
        method_key: None,
        minutes: Some(minutes),
    };
    let session = focus::start_session(
        conn,
        &FocusStartInput {
            domain_id: domain_id.into(),
            origin: if topic.is_some() { "topic" } else { "domain" }.into(),
            topic_id: topic,
            item_id: None,
            objective: objective(m),
            planned_minutes: MINUTES,
            stages: vec![
                stage("input", watch),
                stage("application", practice),
                stage("reflection", close),
            ],
        },
    )?;
    Ok(run(session))
}

fn own_session(conn: &Connection, id: i64) -> AppResult<(FocusSessionDetail, String)> {
    let s = focus::get_session(conn, id)?;
    let key = s.workshop.clone().ok_or_else(gone)?;
    Ok((s, key))
}

/// Keeps the ticked steps and what is written, also while it is paused.
pub fn save(conn: &Connection, input: &WorkshopSaveInput) -> AppResult<()> {
    let (s, key) = own_session(conn, input.session_id)?;
    let (_, w) = find(pack_for(&s.domain_id)?, &key)?;
    if input.steps.iter().any(|i| *i as usize >= w.steps.len()) {
        return Err(AppError::validation("Ese paso no existe."));
    }
    focus::save_notes(
        conn,
        &NotesInput {
            session_id: s.id,
            notes: write_notes(&input.steps, &input.note),
        },
    )
}

/// Moves the session on. The practice happens in another program, so the app can have stopped
/// the clock meanwhile: going to the next part starts it again.
pub fn record(conn: &mut Connection, input: &EventInput) -> AppResult<WorkshopRun> {
    own_session(conn, input.session_id)?;
    focus::get_open_session(conn)?;
    let (s, _) = own_session(conn, input.session_id)?;
    let moves = !matches!(input.kind.as_str(), "pause" | "resume");
    if s.status == "paused" && moves {
        focus::record_event(
            conn,
            &EventInput {
                session_id: s.id,
                kind: "resume".into(),
                position: None,
            },
        )?;
    }
    if s.status == "paused" && input.kind == "pause" {
        return Ok(run(s));
    }
    focus::record_event(conn, input).map(run)
}

/// Ends the session. Its entry of the week is done only when the practice is.
pub fn finish(
    conn: &mut Connection,
    session_id: i64,
    from_block: Option<i64>,
    offset: Option<i32>,
) -> AppResult<WorkshopEnd> {
    let (_, key) = own_session(conn, session_id)?;
    // Checked before ending it: a session is ended only once.
    today_string(conn, offset)?;
    let s = focus::complete_session(
        conn,
        &CompleteInput {
            session_id,
            difficulties: String::new(),
            reflection: String::new(),
            confidence: None,
        },
    )?;
    let pack = pack_for(&s.domain_id)?;
    let practised = s
        .stages
        .iter()
        .any(|x| x.stage == "application" && x.state == crate::domain::focus::StageState::Done);
    if practised {
        match study_week::close_block(conn, from_block, session_id, offset) {
            // It was removed from the week meanwhile: the session is finished anyway.
            Err(AppError::NotFound(_)) => {}
            r => drop(r?),
        }
    }
    let done = done(conn, pack)?;
    let next = pack.modules.iter().find(|m| !done.contains(&m.key));
    let (_, w) = find(pack, &key)?;
    Ok(WorkshopEnd {
        done: practised,
        minutes: ((s.active_seconds + 30) / 60) as u32,
        result: w.result.clone(),
        next: next.and_then(|m| reference(pack, &m.key)),
    })
}

#[cfg(test)]
#[path = "workshop_tests.rs"]
mod tests;
