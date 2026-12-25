//! After-video consolidation: concepts, card proposals from what the user wrote during the session,
//! verification of doubtful notes, follow-up reviews and the session history. No model is called and
//! no card is created here: proposals wait for the user's approval in the card editor.
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::db::extraction::{self, Candidate};
use crate::db::video_sessions::{self as vs, Activity, Note, Session};
use crate::domain::knowledge::{normalize, TITLE_MAX};
use crate::domain::source::format_timestamp;
use crate::domain::video_consolidation::{self as rules, Origin};
use crate::domain::video_session::{NoteKind, MAX_FIELD_CHARS};
use crate::error::{AppError, AppResult, Issue};

fn invalid(path: &str, msg: impl Into<String>) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

fn short(s: &str) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    one.chars().take(TITLE_MAX).collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ConceptProposal {
    pub text: String,
    /// Already one of the source's main concepts.
    pub confirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct FollowUp {
    pub id: i64,
    pub session_id: i64,
    pub due_on: String,
    pub done_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "VideoConsolidation")]
pub struct Consolidation {
    pub session: Session,
    pub main_concepts: Vec<String>,
    pub concept_proposals: Vec<ConceptProposal>,
    pub questions: Vec<Note>,
    pub verify_notes: Vec<Note>,
    /// Claims written in "Verificación de fuentes" activities (to check outside the app).
    pub source_checks: Vec<String>,
    pub candidates: Vec<Candidate>,
    pub follow_ups: Vec<FollowUp>,
}

fn source_concepts(conn: &Connection, source_id: i64) -> AppResult<Vec<String>> {
    let j: String = conn.query_row(
        "SELECT main_concepts_json FROM knowledge_source WHERE id = ?1",
        [source_id],
        |r| r.get(0),
    )?;
    Ok(serde_json::from_str(&j)?)
}

fn completed(conn: &Connection, session_id: i64, now: i64) -> AppResult<Session> {
    let s = vs::get_session(conn, session_id, now)?;
    if s.status != "completed" {
        return Err(AppError::Conflict(
            "La consolidación se hace al terminar la sesión".into(),
        ));
    }
    Ok(s)
}

fn follow_ups(conn: &Connection, session_id: i64) -> AppResult<Vec<FollowUp>> {
    Ok(conn
        .prepare("SELECT id, session_id, due_on, done_at FROM video_follow_up WHERE session_id = ?1 ORDER BY due_on, id")?
        .query_map([session_id], |r| Ok(FollowUp { id: r.get(0)?, session_id: r.get(1)?, due_on: r.get(2)?, done_at: r.get(3)? }))?
        .collect::<Result<Vec<_>, _>>()?)
}

fn session_candidates(conn: &Connection, session: &Session) -> AppResult<Vec<Candidate>> {
    Ok(extraction::list_candidates(conn, session.source_id)?
        .into_iter()
        .filter(|c| c.video_session_id == Some(session.id))
        .collect())
}

pub fn get_consolidation(conn: &Connection, session_id: i64, now: i64) -> AppResult<Consolidation> {
    let session = completed(conn, session_id, now)?;
    let main_concepts = source_concepts(conn, session.source_id)?;
    let known: std::collections::BTreeSet<String> =
        main_concepts.iter().map(|c| normalize(c)).collect();
    let live = |k: NoteKind| {
        session
            .notes
            .iter()
            .filter(move |n| n.kind == k && n.archived_at.is_none())
    };
    let mut seen = std::collections::BTreeSet::new();
    let concept_proposals = live(NoteKind::Concept)
        .filter(|n| seen.insert(normalize(&n.body)))
        .map(|n| ConceptProposal {
            text: n.body.clone(),
            confirmed: known.contains(&normalize(&n.body)),
        })
        .collect();
    let questions = live(NoteKind::Question).cloned().collect();
    let verify_notes = live(NoteKind::Verify).cloned().collect();
    let source_checks = session
        .activities
        .iter()
        .filter(|a| a.type_key == "hi_source_check")
        .flat_map(|a| items(a, "claims"))
        .collect();
    Ok(Consolidation {
        candidates: session_candidates(conn, &session)?,
        follow_ups: follow_ups(conn, session_id)?,
        session,
        main_concepts,
        concept_proposals,
        questions,
        verify_notes,
        source_checks,
    })
}

fn items(a: &Activity, field: &str) -> Vec<String> {
    a.response
        .get(field)
        .and_then(Value::as_array)
        .map(|v| {
            v.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Adds the confirmed concepts to the source's main concepts, without duplicates.
pub fn confirm_concepts(
    conn: &mut Connection,
    session_id: i64,
    concepts: &[String],
    now: i64,
) -> AppResult<Consolidation> {
    let s = completed(conn, session_id, now)?;
    if concepts.iter().any(|c| c.chars().count() > TITLE_MAX) {
        return Err(invalid("concepts", "Un concepto es demasiado largo"));
    }
    let before = source_concepts(conn, s.source_id)?;
    let merged = rules::merge_concepts(&before, concepts);
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE knowledge_source SET main_concepts_json = ?2 WHERE id = ?1",
        params![s.source_id, serde_json::to_string(&merged)?],
    )?;
    // Each concept confirmed now gets its proposal, with the text the user confirmed (maybe edited).
    for c in merged
        .iter()
        .filter(|c| !before.iter().any(|b| normalize(b) == normalize(c)))
    {
        let d = Draft {
            origin_kind: "concept",
            origin_key: format!("concept:{}", normalize(c)),
            timestamp_id: None,
            title: short(c),
            body: String::new(),
            origin: Origin::Concept,
        };
        insert_draft(&tx, &s, &d)?;
    }
    tx.commit()?;
    get_consolidation(conn, session_id, now)
}

/// Resolves the suggested card type: the convention table, or `note` if the catalog lacks it.
fn resolve_type(
    conn: &Connection,
    domain_id: &str,
    key: &str,
) -> AppResult<(Option<String>, String)> {
    let found: i64 = conn.query_row(
        "SELECT count(*) FROM knowledge_card_type WHERE key = ?1 AND archived_at IS NULL AND (domain_id = ?2)",
        params![key, domain_id],
        |r| r.get(0),
    )?;
    Ok(if found > 0 {
        (Some(domain_id.to_string()), key.to_string())
    } else {
        (Some(domain_id.to_string()), "note".to_string())
    })
}

struct Draft {
    origin_kind: &'static str,
    origin_key: String,
    timestamp_id: Option<i64>,
    title: String,
    body: String,
    origin: Origin,
}

fn insert_draft(conn: &Connection, s: &Session, d: &Draft) -> AppResult<()> {
    let (domain, key) = resolve_type(
        conn,
        &s.domain_id,
        rules::suggested_type(&s.domain_id, d.origin),
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO extraction_candidate
           (source_id, origin_kind, origin_key, timestamp_id, title, body, suggested_domain_id, suggested_type_key, video_session_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![s.source_id, d.origin_kind, d.origin_key, d.timestamp_id, d.title, d.body, domain, key, s.id],
    )?;
    Ok(())
}

/// Generates card proposals from the session: confirmed concepts, questions, list items of the
/// timeline/vocabulary-style activities and marks captured during the session. Existing proposals
/// (any status) are never duplicated.
pub fn generate_candidates(
    conn: &mut Connection,
    session_id: i64,
    now: i64,
) -> AppResult<Consolidation> {
    let s = completed(conn, session_id, now)?;
    let known: std::collections::BTreeSet<String> = source_concepts(conn, s.source_id)?
        .iter()
        .map(|c| normalize(c))
        .collect();
    let mut drafts: Vec<Draft> = vec![];
    for n in s.notes.iter().filter(|n| n.archived_at.is_none()) {
        match n.kind {
            NoteKind::Concept if known.contains(&normalize(&n.body)) => drafts.push(Draft {
                origin_kind: "concept",
                origin_key: format!("concept:{}", normalize(&n.body)),
                timestamp_id: None,
                title: short(&n.body),
                body: String::new(),
                origin: Origin::Concept,
            }),
            // What is left to check is not known yet, so it is not proposed.
            NoteKind::Note | NoteKind::Question => drafts.push(Draft {
                origin_kind: "manual",
                origin_key: format!("vnote:{}", n.id),
                timestamp_id: None,
                title: short(&n.body),
                body: if n.display.is_empty() {
                    String::new()
                } else {
                    format!("Minuto {}", n.display)
                },
                origin: Origin::Written,
            }),
            NoteKind::Concept | NoteKind::Verify => {}
        }
    }
    for a in &s.activities {
        let min = a.seconds.map(format_timestamp).unwrap_or_default();
        for (field, _) in a.response.as_object().into_iter().flatten() {
            let Some(origin) = rules::item_origin(&a.type_key, field) else {
                continue;
            };
            for (i, text) in items(a, field).iter().enumerate() {
                drafts.push(Draft {
                    origin_kind: "manual",
                    origin_key: format!("vact:{}:{field}:{i}", a.id),
                    timestamp_id: None,
                    title: short(text),
                    body: format!("{} (minuto {min})", a.label),
                    origin,
                });
            }
        }
    }
    let marks: Vec<(i64, String, String)> = conn
        .prepare(
            "SELECT id, label, notes FROM video_timestamp
             WHERE session_id = ?1 AND kind = 'mark' AND archived_at IS NULL AND length(trim(label)) > 0 ORDER BY seconds, id",
        )?
        .query_map([session_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    for (id, label, notes) in marks {
        drafts.push(Draft {
            origin_kind: "timestamp",
            origin_key: format!("timestamp:{id}"),
            timestamp_id: Some(id),
            title: short(&label),
            body: notes,
            origin: Origin::Mark,
        });
    }
    let tx = conn.transaction()?;
    for d in &drafts {
        let (domain, key) = resolve_type(
            &tx,
            &s.domain_id,
            rules::suggested_type(&s.domain_id, d.origin),
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO extraction_candidate
               (source_id, origin_kind, origin_key, timestamp_id, title, body, suggested_domain_id, suggested_type_key, video_session_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![s.source_id, d.origin_kind, d.origin_key, d.timestamp_id, d.title, d.body, domain, key, session_id],
        )?;
    }
    tx.commit()?;
    get_consolidation(conn, session_id, now)
}

/// Marks a "to verify" note as verified, once.
pub fn verify_note(conn: &mut Connection, note_id: i64) -> AppResult<Note> {
    let kind: Option<(String, Option<String>)> = conn
        .query_row(
            "SELECT kind, verified_at FROM video_note WHERE id = ?1",
            [note_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    match kind {
        None => return Err(AppError::NotFound("La nota no existe".into())),
        Some((k, _)) if k != "verify" => {
            return Err(invalid(
                "noteId",
                "Solo las notas «por verificar» se verifican",
            ))
        }
        Some((_, Some(_))) => return Err(AppError::Conflict("La nota ya está verificada".into())),
        _ => {}
    }
    conn.execute(
        "UPDATE video_note SET verified_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
        [note_id],
    )?;
    vs::get_note(conn, note_id)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PendingVerification {
    pub note: Note,
    pub source_title: String,
}

pub fn list_pending_verification(conn: &Connection) -> AppResult<Vec<PendingVerification>> {
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM video_note WHERE kind = 'verify' AND verified_at IS NULL AND archived_at IS NULL ORDER BY id DESC")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    ids.into_iter()
        .map(|id| {
            let note = vs::get_note(conn, id)?;
            let source_title = conn.query_row(
                "SELECT k.title FROM video_note n JOIN knowledge_source k ON k.id = n.source_id WHERE n.id = ?1",
                [id],
                |r| r.get(0),
            )?;
            Ok(PendingVerification { note, source_title })
        })
        .collect()
}

// ---------- follow-ups ----------

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FollowUpInput")]
pub struct ScheduleInput {
    pub session_id: i64,
    /// 1, 3 or 7 days from today (local).
    #[serde(default)]
    pub in_days: Option<u32>,
    /// A custom local date `YYYY-MM-DD`; used when `in_days` is absent.
    #[serde(default)]
    pub date: Option<String>,
}

pub fn schedule_follow_up(
    conn: &mut Connection,
    input: &ScheduleInput,
    now: i64,
) -> AppResult<Consolidation> {
    completed(conn, input.session_id, now)?;
    let due: String = match (input.in_days, &input.date) {
        (Some(d), _) => {
            if !rules::FOLLOW_UP_DAYS.contains(&d) {
                return Err(invalid("inDays", "Elige mañana, 3 días o 1 semana"));
            }
            conn.query_row(
                "SELECT date('now', 'localtime', ?1)",
                [format!("+{d} days")],
                |r| r.get(0),
            )?
        }
        (None, Some(date)) => {
            let ok: Option<String> = conn.query_row("SELECT date(?1)", [date], |r| r.get(0))?;
            if ok.as_deref() != Some(date.as_str()) || date.len() != 10 {
                return Err(invalid("date", "Fecha no válida (usa AAAA-MM-DD)"));
            }
            let today: String =
                conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?;
            if *date < today {
                return Err(invalid("date", "La fecha ya ha pasado"));
            }
            date.clone()
        }
        (None, None) => return Err(invalid("date", "Elige cuándo quieres repasar")),
    };
    conn.execute(
        "INSERT INTO video_follow_up (session_id, due_on) VALUES (?1, ?2)",
        params![input.session_id, due],
    )?;
    get_consolidation(conn, input.session_id, now)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct DueFollowUp {
    pub id: i64,
    pub session_id: i64,
    pub source_id: i64,
    pub source_title: String,
    pub domain_id: String,
    pub due_on: String,
    pub overdue: bool,
}

/// Pending follow-ups due today or earlier (local date), oldest first.
pub fn list_due_follow_ups(conn: &Connection) -> AppResult<Vec<DueFollowUp>> {
    Ok(conn
        .prepare(
            "SELECT f.id, f.session_id, s.source_id, k.title, s.domain_id, f.due_on, f.due_on < date('now', 'localtime')
             FROM video_follow_up f JOIN video_session s ON s.id = f.session_id JOIN knowledge_source k ON k.id = s.source_id
             WHERE f.done_at IS NULL AND f.due_on <= date('now', 'localtime') ORDER BY f.due_on, f.id",
        )?
        .query_map([], |r| {
            Ok(DueFollowUp {
                id: r.get(0)?,
                session_id: r.get(1)?,
                source_id: r.get(2)?,
                source_title: r.get(3)?,
                domain_id: r.get(4)?,
                due_on: r.get(5)?,
                overdue: r.get::<_, i64>(6)? == 1,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct FollowUpQuestions {
    pub follow_up: DueFollowUp,
    /// Questions to answer from memory. The notes are only returned after the answers are saved.
    pub questions: Vec<Note>,
    /// Key points when the session had no question: concepts and the user's own reflection prompt.
    pub concepts: Vec<String>,
}

fn follow_up_row(conn: &Connection, id: i64) -> AppResult<(DueFollowUp, Option<String>)> {
    let (f, done): (DueFollowUp, Option<String>) = conn
        .query_row(
            "SELECT f.id, f.session_id, s.source_id, k.title, s.domain_id, f.due_on, f.due_on < date('now', 'localtime'), f.done_at
             FROM video_follow_up f JOIN video_session s ON s.id = f.session_id JOIN knowledge_source k ON k.id = s.source_id
             WHERE f.id = ?1",
            [id],
            |r| {
                Ok((
                    DueFollowUp {
                        id: r.get(0)?,
                        session_id: r.get(1)?,
                        source_id: r.get(2)?,
                        source_title: r.get(3)?,
                        domain_id: r.get(4)?,
                        due_on: r.get(5)?,
                        overdue: r.get::<_, i64>(6)? == 1,
                    },
                    r.get(7)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("El seguimiento no existe".into()))?;
    Ok((f, done))
}

pub fn get_follow_up(conn: &Connection, id: i64, now: i64) -> AppResult<FollowUpQuestions> {
    let (f, done) = follow_up_row(conn, id)?;
    if done.is_some() {
        return Err(AppError::Conflict("El seguimiento ya está hecho".into()));
    }
    let s = vs::get_session(conn, f.session_id, now)?;
    let questions = s
        .notes
        .iter()
        .filter(|n| n.kind == NoteKind::Question && n.archived_at.is_none())
        .cloned()
        .collect();
    let concepts = s
        .notes
        .iter()
        .filter(|n| n.kind == NoteKind::Concept && n.archived_at.is_none())
        .map(|n| n.body.clone())
        .collect();
    Ok(FollowUpQuestions {
        follow_up: f,
        questions,
        concepts,
    })
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FollowUpAnswer")]
pub struct Answer {
    pub note_id: i64,
    pub answer: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "VideoCardRef")]
pub struct CardRef {
    pub item_id: i64,
    pub title: String,
    pub domain_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct FollowUpResult {
    pub follow_up: FollowUp,
    /// The session notes, shown after the answers were saved.
    pub notes: Vec<Note>,
    /// Cards created from this video, to practice with the Phase 3 exercises.
    pub cards: Vec<CardRef>,
}

/// Completes a follow-up (once) with the answers given from memory, and only then returns the notes.
pub fn complete_follow_up(
    conn: &mut Connection,
    id: i64,
    answers: &[Answer],
    now: i64,
) -> AppResult<FollowUpResult> {
    let (f, done) = follow_up_row(conn, id)?;
    if done.is_some() {
        return Err(AppError::Conflict("El seguimiento ya está hecho".into()));
    }
    let s = vs::get_session(conn, f.session_id, now)?;
    let question_ids: Vec<i64> = s
        .notes
        .iter()
        .filter(|n| n.kind == NoteKind::Question && n.archived_at.is_none())
        .map(|n| n.id)
        .collect();
    for a in answers {
        if !question_ids.contains(&a.note_id) {
            return Err(invalid(
                "answers",
                "Respuesta a una pregunta que no es de esta sesión",
            ));
        }
        if a.answer.chars().count() > MAX_FIELD_CHARS {
            return Err(invalid("answers", "Una respuesta es demasiado larga"));
        }
    }
    if !question_ids.is_empty() && answers.iter().all(|a| a.answer.trim().is_empty()) {
        return Err(invalid(
            "answers",
            "Responde de memoria al menos una pregunta antes de ver las notas",
        ));
    }
    let stored: Vec<Value> = answers
        .iter()
        .map(|a| serde_json::json!({"noteId": a.note_id, "answer": a.answer.trim()}))
        .collect();
    conn.execute(
        "UPDATE video_follow_up SET done_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), answers_json = ?2 WHERE id = ?1",
        params![id, serde_json::to_string(&stored)?],
    )?;
    let cards = conn
        .prepare(
            "SELECT i.id, i.title, i.domain_id FROM extraction_candidate x JOIN knowledge_item i ON i.id = x.item_id
             WHERE x.video_session_id = ?1 AND x.status = 'approved' ORDER BY i.id",
        )?
        .query_map([f.session_id], |r| Ok(CardRef { item_id: r.get(0)?, title: r.get(1)?, domain_id: r.get(2)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    let fu = follow_ups(conn, f.session_id)?
        .into_iter()
        .find(|x| x.id == id)
        .ok_or_else(|| AppError::NotFound("El seguimiento no existe".into()))?;
    Ok(FollowUpResult {
        follow_up: fu,
        notes: s
            .notes
            .into_iter()
            .filter(|n| n.archived_at.is_none())
            .collect(),
        cards,
    })
}

// ---------- history ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "VideoHistoryRow")]
pub struct HistoryRow {
    pub id: i64,
    pub source_id: i64,
    pub source_title: String,
    pub domain_id: String,
    pub status: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    /// Time spent (watched time), kept apart from the counts below: there is no combined score.
    pub active_seconds: i64,
    pub note_count: i64,
    pub activity_count: i64,
    pub card_count: i64,
}

pub fn list_sessions(conn: &Connection, source_id: Option<i64>) -> AppResult<Vec<HistoryRow>> {
    Ok(conn
        .prepare(
            "SELECT s.id, s.source_id, k.title, s.domain_id, s.status, s.started_at, s.ended_at, ifnull(s.active_seconds, 0),
                (SELECT count(*) FROM video_note n WHERE n.session_id = s.id AND n.archived_at IS NULL),
                (SELECT count(*) FROM video_learning_activity a WHERE a.session_id = s.id),
                (SELECT count(*) FROM extraction_candidate x WHERE x.video_session_id = s.id AND x.status = 'approved')
             FROM video_session s JOIN knowledge_source k ON k.id = s.source_id
             WHERE (?1 IS NULL OR s.source_id = ?1) ORDER BY s.started_at DESC, s.id DESC LIMIT 200",
        )?
        .query_map([source_id], |r| {
            Ok(HistoryRow {
                id: r.get(0)?,
                source_id: r.get(1)?,
                source_title: r.get(2)?,
                domain_id: r.get(3)?,
                status: r.get(4)?,
                started_at: r.get(5)?,
                ended_at: r.get(6)?,
                active_seconds: r.get(7)?,
                note_count: r.get(8)?,
                activity_count: r.get(9)?,
                card_count: r.get(10)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?)
}

#[cfg(test)]
#[path = "video_consolidation_tests.rs"]
mod tests;
