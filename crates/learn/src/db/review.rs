//! Review engine repository: settings, the daily queue, reviews (FSRS), corrections, postponements
//! and consolidation policy. The review log and the deferrals are append-only (triggers in
//! migration 0022); the schedule table is a cache that `rebuild_schedule` can always recompute from
//! the valid history.
use std::collections::{BTreeMap, HashMap};

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::knowledge::{self as kn, EvidenceInput};
use super::retrieval_prompts::{get_prompt, RetrievalPrompt};
use crate::domain::knowledge_status::{
    RetrievalOutcome, StateEvidence, StatePolicy, StatePolicyFacts,
};
use crate::domain::profile_rules::has_unsafe_chars;
use crate::domain::retrieval_prompt::{KnowledgeState, Scheduler};
use crate::domain::review::{
    self as rv, iso_from_secs, local_day, local_midnight, parse_iso_secs, LogEntry, MemState,
    Phase, Rating, Settings, Window, SECS_PER_DAY,
};
use crate::domain::review_queue::{
    build_queue, window_status, Candidate, DeferReason, DoneToday, WindowStatus,
};
use crate::error::{AppError, AppResult, Issue};

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";
pub const ANSWER_MAX: usize = 5_000;
pub const FEEDBACK_MAX: usize = 1_000;
pub const DEFERRED_LIST_MAX: usize = 200;

fn invalid(path: &str, msg: impl Into<String>) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

fn internal(e: String) -> AppError {
    AppError::Internal(format!("programador FSRS: {e}"))
}

pub fn db_now(conn: &Connection) -> AppResult<i64> {
    Ok(
        conn.query_row("SELECT CAST(strftime('%s', 'now') AS INTEGER)", [], |r| {
            r.get(0)
        })?,
    )
}

// ---------- settings ----------

pub fn get_settings(conn: &Connection) -> AppResult<Settings> {
    Ok(conn.query_row(
        "SELECT max_reviews_per_day, max_minutes_per_day, new_per_day, windows_json, desired_retention,
                max_interval_days, relearn_minutes, default_seconds_per_review, domain_priority_json,
                utc_offset_minutes
         FROM review_settings WHERE id = 1",
        [],
        |r| {
            Ok(Settings {
                max_reviews_per_day: r.get(0)?,
                max_minutes_per_day: r.get(1)?,
                new_per_day: r.get(2)?,
                windows: kn::json::<Vec<Window>>(r.get(3)?)?,
                desired_retention: r.get::<_, f64>(4)? as f32,
                max_interval_days: r.get(5)?,
                relearn_minutes: r.get(6)?,
                default_seconds_per_review: r.get(7)?,
                domain_priority: kn::json::<BTreeMap<String, u8>>(r.get(8)?)?,
                utc_offset_minutes: r.get(9)?,
            })
        },
    )?)
}

pub fn update_settings(conn: &mut Connection, s: &Settings) -> AppResult<Settings> {
    let issues = rv::validate_settings(s);
    if !issues.is_empty() {
        return Err(AppError::issues(issues));
    }
    conn.execute(
        &format!(
            "UPDATE review_settings SET max_reviews_per_day = ?1, max_minutes_per_day = ?2, new_per_day = ?3,
               windows_json = ?4, desired_retention = ?5, max_interval_days = ?6, relearn_minutes = ?7,
               default_seconds_per_review = ?8, domain_priority_json = ?9, utc_offset_minutes = ?10,
               updated_at = {NOW}
             WHERE id = 1"
        ),
        params![
            s.max_reviews_per_day,
            s.max_minutes_per_day,
            s.new_per_day,
            serde_json::to_string(&s.windows)?,
            f64::from(s.desired_retention),
            s.max_interval_days,
            s.relearn_minutes,
            s.default_seconds_per_review,
            serde_json::to_string(&s.domain_priority)?,
            s.utc_offset_minutes,
        ],
    )?;
    get_settings(conn)
}

/// The UI knows the local time zone; the backend remembers the last offset it was told.
pub(crate) fn remember_offset(conn: &Connection, offset: Option<i32>) -> AppResult<()> {
    if let Some(o) = offset {
        if !(-840..=840).contains(&o) {
            return Err(invalid("utcOffsetMinutes", "Desfase horario no válido"));
        }
        conn.execute(
            "UPDATE review_settings SET utc_offset_minutes = ?1 WHERE id = 1 AND utc_offset_minutes <> ?1",
            [o],
        )?;
    }
    Ok(())
}

// ---------- schedule cache ----------

#[derive(Debug, Clone)]
struct ScheduleRow {
    phase: Phase,
    mem: Option<MemState>,
    due_secs: i64,
    last_reviewed_secs: Option<i64>,
    interval_days: f64,
    reps: u32,
    lapses: u32,
}

fn load_schedule(conn: &Connection, prompt_id: i64) -> AppResult<Option<ScheduleRow>> {
    Ok(conn
        .query_row(
            "SELECT phase, stability, difficulty, stability_fast, due_at, last_reviewed_at, interval_days, reps, lapses
             FROM review_schedule WHERE prompt_id = ?1",
            [prompt_id],
            |r| {
                let stability: Option<f64> = r.get(1)?;
                let difficulty: Option<f64> = r.get(2)?;
                let fast: Option<f64> = r.get(3)?;
                Ok(ScheduleRow {
                    phase: Phase::parse(&r.get::<_, String>(0)?).unwrap_or(Phase::New),
                    mem: match (stability, difficulty, fast) {
                        (Some(s), Some(d), Some(f)) => Some(MemState {
                            stability: s as f32,
                            difficulty: d as f32,
                            stability_fast: f as f32,
                        }),
                        _ => None,
                    },
                    due_secs: parse_iso_secs(&r.get::<_, String>(4)?).unwrap_or(0),
                    last_reviewed_secs: r.get::<_, Option<String>>(5)?.and_then(|s| parse_iso_secs(&s)),
                    interval_days: r.get(6)?,
                    reps: r.get(7)?,
                    lapses: r.get(8)?,
                })
            },
        )
        .optional()?)
}

fn upsert_schedule(tx: &Connection, prompt_id: i64, row: &ScheduleRow) -> AppResult<()> {
    tx.execute(
        &format!(
            "INSERT INTO review_schedule (prompt_id, phase, stability, difficulty, stability_fast, due_at,
               last_reviewed_at, interval_days, reps, lapses)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(prompt_id) DO UPDATE SET phase = excluded.phase, stability = excluded.stability,
               difficulty = excluded.difficulty, stability_fast = excluded.stability_fast, due_at = excluded.due_at,
               last_reviewed_at = excluded.last_reviewed_at, interval_days = excluded.interval_days,
               reps = excluded.reps, lapses = excluded.lapses, updated_at = {NOW}"
        ),
        params![
            prompt_id,
            row.phase.as_str(),
            row.mem.map(|m| f64::from(m.stability)),
            row.mem.map(|m| f64::from(m.difficulty)),
            row.mem.map(|m| f64::from(m.stability_fast)),
            iso_from_secs(row.due_secs),
            row.last_reviewed_secs.map(iso_from_secs),
            row.interval_days,
            row.reps,
            row.lapses,
        ],
    )?;
    Ok(())
}

/// The card's next review is the nearest due date of its reviewed FSRS prompts. A card without any
/// reviewed FSRS prompt keeps whatever date the user set by hand.
pub(crate) fn refresh_card_schedule(tx: &Connection, item_id: i64) -> AppResult<()> {
    let row: Option<(String, bool)> = tx
        .query_row(
            "SELECT min(s.due_at), max(s.phase IN ('learning', 'relearning'))
             FROM review_schedule s JOIN retrieval_prompt p ON p.id = s.prompt_id
             WHERE p.item_id = ?1 AND p.scheduler = 'fsrs' AND p.archived_at IS NULL AND s.phase <> 'new'",
            [item_id],
            |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<bool>>(1)?)),
        )
        .map(|(d, l)| d.map(|d| (d, l.unwrap_or(false))))?;
    if let Some((due, learning)) = row {
        tx.execute(
            "UPDATE knowledge_item SET next_review_at = ?2, review_state = ?3 WHERE id = ?1",
            params![item_id, due, if learning { "learning" } else { "review" }],
        )?;
    }
    Ok(())
}

// ---------- history ----------

#[derive(Debug, Clone)]
struct Effective {
    id: i64,
    rating: Rating,
    reviewed_secs: i64,
    evidence_id: Option<i64>,
    reviewed_at: String,
}

/// Valid history of a prompt: every row not superseded by a correction, in time order.
fn effective_history(conn: &Connection, prompt_id: i64) -> AppResult<Vec<Effective>> {
    Ok(conn
        .prepare(
            "SELECT l.id, l.rating, l.reviewed_at, l.evidence_id
             FROM review_log l
             WHERE l.prompt_id = ?1 AND NOT EXISTS (SELECT 1 FROM review_log v WHERE v.voids_id = l.id)
             ORDER BY l.reviewed_at, l.attempt_no, l.id",
        )?
        .query_map([prompt_id], |r| {
            let reviewed_at: String = r.get(2)?;
            Ok(Effective {
                id: r.get(0)?,
                rating: Rating::from_number(r.get(1)?).unwrap_or(Rating::Good),
                reviewed_secs: parse_iso_secs(&reviewed_at).unwrap_or(0),
                reviewed_at,
                evidence_id: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?)
}

/// Rebuilds the schedule cache from the valid history and the postponements after the last review.
pub fn rebuild_schedule(
    tx: &Connection,
    prompt_id: i64,
    settings: &Settings,
) -> AppResult<Option<ScheduleSummary>> {
    let history = effective_history(tx, prompt_id)?;
    if history.is_empty() {
        return Ok(None);
    }
    let entries: Vec<LogEntry> = history
        .iter()
        .map(|h| LogEntry {
            rating: h.rating,
            reviewed_secs: h.reviewed_secs,
        })
        .collect();
    let steps = rv::replay(&entries, settings).map_err(internal)?;
    let last = steps
        .last()
        .copied()
        .ok_or_else(|| AppError::Internal("historial vacío".into()))?;
    let last_reviewed = history.last().map(|h| h.reviewed_secs);
    let mut due = last.due_secs;
    if let Some(l) = history.last() {
        let deferred: Option<String> = tx
            .query_row(
                "SELECT to_due FROM review_deferral WHERE prompt_id = ?1 AND created_at >= ?2 ORDER BY id DESC LIMIT 1",
                params![prompt_id, l.reviewed_at],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(d) = deferred.and_then(|d| parse_iso_secs(&d)) {
            due = d;
        }
    }
    let row = ScheduleRow {
        phase: last.phase,
        mem: Some(last.after),
        due_secs: due,
        last_reviewed_secs: last_reviewed,
        interval_days: last.interval_days,
        reps: entries.len() as u32,
        lapses: rv::lapses(&entries),
    };
    upsert_schedule(tx, prompt_id, &row)?;
    let item_id: i64 = tx.query_row(
        "SELECT item_id FROM retrieval_prompt WHERE id = ?1",
        [prompt_id],
        |r| r.get(0),
    )?;
    refresh_card_schedule(tx, item_id)?;
    Ok(Some(ScheduleSummary {
        phase: row.phase,
        due_secs: row.due_secs,
        reps: row.reps,
        lapses: row.lapses,
    }))
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduleSummary {
    pub phase: Phase,
    pub due_secs: i64,
    pub reps: u32,
    pub lapses: u32,
}

// ---------- reviewing ----------

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ReviewInput {
    pub prompt_id: i64,
    /// 1 Otra vez, 2 Difícil, 3 Bien, 4 Fácil.
    pub rating: i64,
    /// When the question was shown (ISO-8601 UTC); the time to answer is measured from it.
    #[serde(default)]
    pub shown_at: Option<String>,
    #[serde(default)]
    pub answer_text: String,
    #[serde(default)]
    pub feedback: String,
    #[serde(default)]
    pub perceived_difficulty: Option<i64>,
    #[serde(default = "default_origin")]
    pub origin: String,
    #[serde(default)]
    pub focus_session_id: Option<i64>,
    #[serde(default)]
    pub utc_offset_minutes: Option<i32>,
}

fn default_origin() -> String {
    "review".into()
}

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ReviewResult {
    pub review_id: i64,
    pub rating: i64,
    pub outcome: String,
    pub phase: String,
    pub next_due_at: String,
    pub interval_days: f64,
    pub interval_label: String,
}

pub fn interval_label(days: f64, relearn_minutes: u32) -> String {
    if days <= 0.0 {
        return format!("{relearn_minutes} min");
    }
    if days < 31.0 {
        return format!("{} d", days.round() as i64);
    }
    if days < 365.0 {
        let months = days / 30.4;
        return format!("{} meses", format!("{months:.1}").trim_end_matches(".0"));
    }
    let years = days / 365.0;
    format!("{} años", format!("{years:.1}").trim_end_matches(".0"))
}

struct PromptHead {
    item_id: i64,
    state: KnowledgeState,
    question_type: String,
}

fn fsrs_prompt(conn: &Connection, prompt_id: i64) -> AppResult<PromptHead> {
    let row: Option<(i64, String, String, String, bool, bool)> = conn
        .query_row(
            "SELECT p.item_id, p.knowledge_state, p.question_type, p.scheduler, p.archived_at IS NOT NULL, i.archived_at IS NOT NULL
             FROM retrieval_prompt p JOIN knowledge_item i ON i.id = p.item_id WHERE p.id = ?1",
            [prompt_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()?;
    let (item_id, state, question_type, scheduler, p_arch, i_arch) =
        row.ok_or_else(|| AppError::NotFound("La pregunta no existe".into()))?;
    if p_arch || i_arch {
        return Err(invalid(
            "promptId",
            "La pregunta o su tarjeta están archivadas",
        ));
    }
    if Scheduler::parse(&scheduler) != Some(Scheduler::Fsrs) {
        return Err(invalid(
            "promptId",
            "Esta pregunta no usa el repaso espaciado: se programa con el programador de habilidades",
        ));
    }
    Ok(PromptHead {
        item_id,
        state: KnowledgeState::parse(&state)
            .ok_or_else(|| AppError::Internal(format!("estado {state}")))?,
        question_type,
    })
}

fn validate_text(path: &str, v: &str, max: usize) -> AppResult<()> {
    if v.chars().count() > max || has_unsafe_chars(v) {
        return Err(invalid(path, "Texto no válido o demasiado largo"));
    }
    Ok(())
}

fn latest_evidence_id(tx: &Connection, item_id: i64) -> AppResult<i64> {
    Ok(tx.query_row(
        "SELECT id FROM knowledge_evidence WHERE item_id = ?1 ORDER BY id DESC LIMIT 1",
        [item_id],
        |r| r.get(0),
    )?)
}

pub fn record_review(conn: &mut Connection, input: &ReviewInput) -> AppResult<ReviewResult> {
    let now = db_now(conn)?;
    record_review_at(conn, input, now)
}

pub fn record_review_at(
    conn: &mut Connection,
    input: &ReviewInput,
    now: i64,
) -> AppResult<ReviewResult> {
    let rating = Rating::from_number(input.rating)
        .ok_or_else(|| invalid("rating", "Valoración no válida (1 a 4)"))?;
    validate_text("answerText", &input.answer_text, ANSWER_MAX)?;
    validate_text("feedback", &input.feedback, FEEDBACK_MAX)?;
    if input
        .perceived_difficulty
        .is_some_and(|d| !(1..=5).contains(&d))
    {
        return Err(invalid(
            "perceivedDifficulty",
            "La dificultad percibida va de 1 a 5",
        ));
    }
    if !["review", "focus"].contains(&input.origin.as_str()) {
        return Err(invalid("origin", "Origen no válido"));
    }
    let tx = conn.transaction()?;
    remember_offset(&tx, input.utc_offset_minutes)?;
    let head = fsrs_prompt(&tx, input.prompt_id)?;
    let settings = get_settings(&tx)?;
    let schedule = load_schedule(&tx, input.prompt_id)?;
    let (prev, last) = match &schedule {
        Some(s) if s.mem.is_some() => (s.mem, s.last_reviewed_secs),
        _ => (None, None),
    };
    let step = rv::schedule(prev.as_ref(), last, rating, now, &settings).map_err(internal)?;
    let due_before = schedule.as_ref().map(|s| iso_from_secs(s.due_secs));
    let duration = input
        .shown_at
        .as_deref()
        .and_then(parse_iso_secs)
        .map(|shown| (now - shown).clamp(0, 3600));

    kn::record_evidence_tx(
        &tx,
        &EvidenceInput {
            item_id: head.item_id,
            kind: "retrieval".into(),
            outcome: Some(rating.outcome()),
            notes: format!("Repaso · {} · {}", head.state.label(), rating.label()),
            occurred_at: iso_from_secs(now),
            corrects_id: None,
        },
        "review",
    )?;
    let evidence_id = latest_evidence_id(&tx, head.item_id)?;
    let attempt_no: i64 = tx.query_row(
        "SELECT count(*) + 1 FROM review_log WHERE prompt_id = ?1 AND voids_id IS NULL",
        [input.prompt_id],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT INTO review_log (prompt_id, item_id, knowledge_state, question_type, attempt_no, rating, outcome,
           reviewed_at, shown_at, duration_seconds, elapsed_days, due_before, state_before_json, state_after_json,
           next_due_at, interval_days, perceived_difficulty, feedback, answer_text, origin, focus_session_id,
           algorithm, desired_retention, evidence_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24)",
        params![
            input.prompt_id,
            head.item_id,
            head.state.as_str(),
            head.question_type,
            attempt_no,
            rating.number(),
            outcome_text(rating),
            iso_from_secs(now),
            input.shown_at.as_deref().and_then(parse_iso_secs).map(iso_from_secs),
            duration,
            step.elapsed_days,
            due_before,
            step.before.map(|b| serde_json::to_string(&b)).transpose()?,
            serde_json::to_string(&step.after)?,
            iso_from_secs(step.due_secs),
            step.interval_days,
            input.perceived_difficulty,
            input.feedback.trim(),
            input.answer_text.trim(),
            input.origin,
            input.focus_session_id,
            rv::ALGORITHM,
            f64::from(settings.desired_retention),
            evidence_id,
        ],
    )?;
    let review_id = tx.last_insert_rowid();
    let reps = schedule.as_ref().map_or(0, |s| s.reps) + 1;
    let lapses =
        schedule.as_ref().map_or(0, |s| s.lapses) + u32::from(rating == Rating::Again && reps > 1);
    upsert_schedule(
        &tx,
        input.prompt_id,
        &ScheduleRow {
            phase: step.phase,
            mem: Some(step.after),
            due_secs: step.due_secs,
            last_reviewed_secs: Some(now),
            interval_days: step.interval_days,
            reps,
            lapses,
        },
    )?;
    refresh_card_schedule(&tx, head.item_id)?;
    if rating.outcome() == RetrievalOutcome::Success {
        kn::advance_status_tx(&tx, head.item_id)?;
    }
    tx.commit()?;
    Ok(ReviewResult {
        review_id,
        rating: rating.number(),
        outcome: outcome_text(rating).into(),
        phase: step.phase.as_str().into(),
        next_due_at: iso_from_secs(step.due_secs),
        interval_days: step.interval_days,
        interval_label: interval_label(step.interval_days, settings.relearn_minutes),
    })
}

fn outcome_text(r: Rating) -> &'static str {
    use crate::domain::knowledge_status::RetrievalOutcome::*;
    match r.outcome() {
        Success => "success",
        Partial => "partial",
        Fail => "fail",
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IntervalPreview {
    pub rating: i64,
    pub label: String,
    pub due_at: String,
    pub interval_days: f64,
    pub interval_label: String,
}

/// What each rating would do (shown on the rating buttons). Writes nothing.
pub fn preview_intervals(conn: &Connection, prompt_id: i64) -> AppResult<Vec<IntervalPreview>> {
    let now = db_now(conn)?;
    preview_intervals_at(conn, prompt_id, now)
}

pub fn preview_intervals_at(
    conn: &Connection,
    prompt_id: i64,
    now: i64,
) -> AppResult<Vec<IntervalPreview>> {
    fsrs_prompt(conn, prompt_id)?;
    let settings = get_settings(conn)?;
    let schedule = load_schedule(conn, prompt_id)?;
    let (prev, last) = match &schedule {
        Some(s) if s.mem.is_some() => (s.mem, s.last_reviewed_secs),
        _ => (None, None),
    };
    let all = rv::schedule_all(prev.as_ref(), last, now, &settings).map_err(internal)?;
    Ok(Rating::ALL
        .into_iter()
        .zip(all)
        .map(|(r, st)| IntervalPreview {
            rating: r.number(),
            label: r.label().into(),
            due_at: iso_from_secs(st.due_secs),
            interval_days: st.interval_days,
            interval_label: interval_label(st.interval_days, settings.relearn_minutes),
        })
        .collect())
}

/// Corrects the rating of a past review. The old row stays; a new one supersedes it and the
/// schedule is recomputed by replaying the valid history.
pub fn correct_review(
    conn: &mut Connection,
    review_id: i64,
    new_rating: i64,
) -> AppResult<ReviewResult> {
    let rating = Rating::from_number(new_rating)
        .ok_or_else(|| invalid("rating", "Valoración no válida (1 a 4)"))?;
    let tx = conn.transaction()?;
    let prompt_id: i64 = tx
        .query_row(
            "SELECT prompt_id FROM review_log WHERE id = ?1",
            [review_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("El repaso no existe".into()))?;
    let head = fsrs_prompt(&tx, prompt_id)?;
    let history = effective_history(&tx, prompt_id)?;
    let Some(pos) = history.iter().position(|h| h.id == review_id) else {
        return Err(invalid(
            "reviewId",
            "Ese repaso ya fue corregido: corrige el más reciente",
        ));
    };
    let target = history[pos].clone();
    if target.rating == rating {
        return Err(invalid("rating", "La valoración es la misma"));
    }
    let settings = get_settings(&tx)?;
    let mut entries: Vec<LogEntry> = history
        .iter()
        .map(|h| LogEntry {
            rating: h.rating,
            reviewed_secs: h.reviewed_secs,
        })
        .collect();
    entries[pos].rating = rating;
    let steps = rv::replay(&entries, &settings).map_err(internal)?;
    let step = steps[pos];

    kn::record_evidence_tx(
        &tx,
        &EvidenceInput {
            item_id: head.item_id,
            kind: "retrieval".into(),
            outcome: Some(rating.outcome()),
            notes: format!(
                "Corrección de repaso · {} · {}",
                head.state.label(),
                rating.label()
            ),
            occurred_at: target.reviewed_at.clone(),
            corrects_id: target.evidence_id,
        },
        "review",
    )?;
    let evidence_id = latest_evidence_id(&tx, head.item_id)?;
    tx.execute(
        "INSERT INTO review_log (prompt_id, item_id, knowledge_state, question_type, attempt_no, rating, outcome,
           reviewed_at, shown_at, duration_seconds, elapsed_days, due_before, state_before_json, state_after_json,
           next_due_at, interval_days, feedback, answer_text, origin, focus_session_id, algorithm, desired_retention,
           evidence_id, voids_id)
         SELECT prompt_id, item_id, knowledge_state, question_type, attempt_no, ?2, ?3,
           reviewed_at, shown_at, duration_seconds, ?4, due_before, ?5, ?6,
           ?7, ?8, 'Corrección de la valoración', answer_text, origin, focus_session_id, ?9, ?10,
           ?11, id
         FROM review_log WHERE id = ?1",
        params![
            review_id,
            rating.number(),
            outcome_text(rating),
            step.elapsed_days,
            step.before.map(|b| serde_json::to_string(&b)).transpose()?,
            serde_json::to_string(&step.after)?,
            iso_from_secs(step.due_secs),
            step.interval_days,
            rv::ALGORITHM,
            f64::from(settings.desired_retention),
            evidence_id,
        ],
    )?;
    let new_id = tx.last_insert_rowid();
    let summary = rebuild_schedule(&tx, prompt_id, &settings)?
        .ok_or_else(|| AppError::Internal("historial vacío tras corregir".into()))?;
    if rating.outcome() == RetrievalOutcome::Success {
        kn::advance_status_tx(&tx, head.item_id)?;
    }
    tx.commit()?;
    let row = load_schedule(conn, prompt_id)?;
    Ok(ReviewResult {
        review_id: new_id,
        rating: rating.number(),
        outcome: outcome_text(rating).into(),
        phase: summary.phase.as_str().into(),
        next_due_at: iso_from_secs(summary.due_secs),
        interval_days: row.map_or(0.0, |r| r.interval_days),
        interval_label: interval_label(step.interval_days, settings.relearn_minutes),
    })
}

// ---------- queue ----------

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct QueueItem {
    pub prompt: RetrievalPrompt,
    pub item_title: String,
    pub domain_id: String,
    pub is_new: bool,
    pub due_at: Option<String>,
    pub overdue_ratio: f64,
    /// Estimate of the FSRS model, not a measure of what the user knows.
    pub model_retrievability: Option<f32>,
}

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct DeferredItem {
    pub prompt_id: i64,
    pub item_id: i64,
    pub item_title: String,
    pub prompt: String,
    pub is_new: bool,
    pub reason: DeferReason,
    pub reason_label: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct DeferredCount {
    pub reason: DeferReason,
    pub label: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PostponedItem {
    pub prompt_id: i64,
    pub item_id: i64,
    pub item_title: String,
    pub prompt: String,
    pub until: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct DoneTodaySummary {
    pub reviews: u32,
    pub new_introduced: u32,
    pub minutes: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ReviewQueue {
    pub items: Vec<QueueItem>,
    pub deferred: Vec<DeferredItem>,
    pub deferred_counts: Vec<DeferredCount>,
    pub postponed: Vec<PostponedItem>,
    pub due_total: u32,
    pub new_available: u32,
    pub new_paused: bool,
    pub remaining_reviews: u32,
    pub remaining_minutes: u32,
    pub catch_up_days: Option<u32>,
    pub done_today: DoneTodaySummary,
    pub window: WindowStatus,
    /// Plain-language account of what was left for later and why.
    pub explanation: Option<String>,
    pub settings: Settings,
}

struct Loaded {
    cand: Candidate,
    title: String,
}

fn median_seconds(conn: &Connection, default: u32) -> AppResult<HashMap<String, u32>> {
    let mut by_type: HashMap<String, Vec<u32>> = HashMap::new();
    for row in conn
        .prepare(
            "SELECT question_type, duration_seconds FROM review_log
             WHERE duration_seconds IS NOT NULL AND voids_id IS NULL ORDER BY id DESC LIMIT 2000",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
    {
        let (t, d) = row?;
        let v = by_type.entry(t).or_default();
        if v.len() < 200 {
            v.push(d.max(1) as u32);
        }
    }
    Ok(by_type
        .into_iter()
        .map(|(t, mut v)| {
            if v.len() < 3 {
                return (t, default);
            }
            v.sort_unstable();
            (t, v[v.len() / 2])
        })
        .collect())
}

fn load_candidates(
    conn: &Connection,
    domain_id: Option<&str>,
    settings: &Settings,
    now: i64,
) -> AppResult<Vec<Loaded>> {
    let est = median_seconds(conn, settings.default_seconds_per_review)?;
    let rows = conn
        .prepare(
            "SELECT p.id, p.item_id, i.domain_id, p.knowledge_state, p.question_type, i.review_priority, i.title,
                    s.phase, s.stability, s.difficulty, s.stability_fast, s.due_at, s.last_reviewed_at, s.interval_days,
                    (SELECT min(reviewed_at) FROM review_log WHERE item_id = p.item_id AND voids_id IS NULL)
             FROM retrieval_prompt p
             JOIN knowledge_item i ON i.id = p.item_id
             LEFT JOIN review_schedule s ON s.prompt_id = p.id
             WHERE p.scheduler = 'fsrs' AND p.archived_at IS NULL AND p.needs_review = 0
               AND i.archived_at IS NULL AND (?1 IS NULL OR i.domain_id = ?1)
             ORDER BY p.id",
        )?
        .query_map([domain_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, u8>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, Option<String>>(7)?,
                [r.get::<_, Option<f64>>(8)?, r.get::<_, Option<f64>>(9)?, r.get::<_, Option<f64>>(10)?],
                r.get::<_, Option<String>>(11)?,
                r.get::<_, Option<String>>(12)?,
                r.get::<_, Option<f64>>(13)?,
                r.get::<_, Option<String>>(14)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = vec![];
    for (
        id,
        item_id,
        domain,
        state,
        qtype,
        priority,
        title,
        phase,
        mem,
        due,
        last,
        interval,
        first,
    ) in rows
    {
        let Some(state) = KnowledgeState::parse(&state) else {
            continue;
        };
        let reviewed = phase.as_deref().is_some_and(|p| p != "new") && mem[0].is_some();
        let mem = match mem {
            [Some(s), Some(d), Some(f)] => Some(MemState {
                stability: s as f32,
                difficulty: d as f32,
                stability_fast: f as f32,
            }),
            _ => None,
        };
        let last_secs = last.as_deref().and_then(parse_iso_secs);
        let retrievability = match (reviewed, mem, last_secs) {
            (true, Some(m), Some(l)) => rv::retrievability(&m, l, now).ok(),
            _ => None,
        };
        out.push(Loaded {
            title,
            cand: Candidate {
                prompt_id: id,
                item_id,
                domain_id: domain,
                state,
                reviewed_before: reviewed,
                due_secs: due.as_deref().and_then(parse_iso_secs).unwrap_or(0),
                interval_days: interval.unwrap_or(0.0),
                retrievability,
                card_priority: priority,
                est_seconds: est
                    .get(&qtype)
                    .copied()
                    .unwrap_or(settings.default_seconds_per_review),
                card_first_review_secs: first.as_deref().and_then(parse_iso_secs),
            },
        });
    }
    Ok(out)
}

fn done_today(conn: &Connection, settings: &Settings, now: i64) -> AppResult<DoneToday> {
    let day = local_day(now, settings.utc_offset_minutes);
    let start = iso_from_secs(local_midnight(day, settings.utc_offset_minutes));
    let end = iso_from_secs(local_midnight(day + 1, settings.utc_offset_minutes));
    let (reviews, new, seconds): (u32, u32, u32) = conn.query_row(
        "SELECT count(*), ifnull(sum(attempt_no = 1), 0), ifnull(sum(ifnull(duration_seconds, ?3)), 0)
         FROM review_log WHERE voids_id IS NULL AND reviewed_at >= ?1 AND reviewed_at < ?2",
        params![start, end, settings.default_seconds_per_review],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok(DoneToday {
        reviews,
        new_introduced: new,
        seconds,
    })
}

/// What a guided session may ask about today in one domain, under the same daily limits as the
/// queue. The backlog is judged over the whole library, as the limits are.
pub(crate) fn lesson_candidates(
    conn: &Connection,
    domain_id: &str,
    now: i64,
) -> AppResult<LessonCandidates> {
    let settings = get_settings(conn)?;
    let done = done_today(conn, &settings, now)?;
    let own: Vec<Candidate> = load_candidates(conn, Some(domain_id), &settings, now)?
        .into_iter()
        .map(|l| l.cand)
        .collect();
    let all: Vec<Candidate> = load_candidates(conn, None, &settings, now)?
        .into_iter()
        .map(|l| l.cand)
        .collect();
    let queue = build_queue(&own, &settings, done, now);
    let by_id: HashMap<i64, &Candidate> = own.iter().map(|c| (c.prompt_id, c)).collect();
    let due: Vec<Candidate> = queue
        .entries
        .iter()
        .filter(|e| !e.is_new)
        .filter_map(|e| by_id.get(&e.prompt_id).map(|c| (*c).clone()))
        .collect();
    // New questions are reviews too: they only get what the due ones leave of today's limits.
    let reviews_left = settings
        .max_reviews_per_day
        .saturating_sub(done.reviews + due.len() as u32);
    let seconds_left = (settings.max_minutes_per_day * 60)
        .saturating_sub(done.seconds + due.iter().map(|c| c.est_seconds).sum::<u32>());
    let new_room = settings
        .new_per_day
        .saturating_sub(done.new_introduced)
        .min(reviews_left)
        .min(seconds_left / settings.default_seconds_per_review.max(1));
    let today = local_day(now, settings.utc_offset_minutes);
    let (mut fresh, mut deeper, mut known) = (vec![], vec![], vec![]);
    for c in &own {
        if c.reviewed_before {
            known.push(c.clone());
            continue;
        }
        if c.due_secs > now {
            continue;
        }
        match c.card_first_review_secs {
            None => fresh.push(c.clone()),
            Some(t) if local_day(t, settings.utc_offset_minutes) < today => deeper.push(c.clone()),
            Some(_) => {}
        }
    }
    Ok(LessonCandidates {
        due,
        fresh,
        deeper,
        known,
        new_room,
        new_paused: build_queue(&all, &settings, done, now).new_paused,
    })
}

pub(crate) struct LessonCandidates {
    /// Due reviews that fit in today's limits, in queue order.
    pub due: Vec<Candidate>,
    /// Questions of cards never reviewed.
    pub fresh: Vec<Candidate>,
    /// New questions of cards whose first review was on a previous day.
    pub deeper: Vec<Candidate>,
    /// Questions already reviewed at least once, due or not.
    pub known: Vec<Candidate>,
    /// New questions still allowed today.
    pub new_room: u32,
    pub new_paused: bool,
}

fn prompt_texts(conn: &Connection, ids: &[i64]) -> AppResult<HashMap<i64, (i64, String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.item_id, i.title, p.prompt FROM retrieval_prompt p JOIN knowledge_item i ON i.id = p.item_id WHERE p.id = ?1",
    )?;
    let mut out = HashMap::new();
    for id in ids {
        if let Some(t) = stmt
            .query_row([id], |r| {
                Ok((
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .optional()?
        {
            out.insert(*id, t);
        }
    }
    Ok(out)
}

pub fn get_queue(
    conn: &Connection,
    domain_id: Option<&str>,
    utc_offset: Option<i32>,
) -> AppResult<ReviewQueue> {
    let now = db_now(conn)?;
    get_queue_at(conn, domain_id, utc_offset, now)
}

pub fn get_queue_at(
    conn: &Connection,
    domain_id: Option<&str>,
    utc_offset: Option<i32>,
    now: i64,
) -> AppResult<ReviewQueue> {
    remember_offset(conn, utc_offset)?;
    let settings = get_settings(conn)?;
    let loaded = load_candidates(conn, domain_id, &settings, now)?;
    let cands: Vec<Candidate> = loaded.iter().map(|l| l.cand.clone()).collect();
    let titles: HashMap<i64, &str> = loaded
        .iter()
        .map(|l| (l.cand.prompt_id, l.title.as_str()))
        .collect();
    let done = done_today(conn, &settings, now)?;
    let q = build_queue(&cands, &settings, done, now);

    let mut items = vec![];
    for e in &q.entries {
        let prompt = get_prompt(conn, e.prompt_id)?;
        let cand = cands.iter().find(|c| c.prompt_id == e.prompt_id);
        items.push(QueueItem {
            item_title: titles
                .get(&e.prompt_id)
                .copied()
                .unwrap_or_default()
                .to_string(),
            domain_id: cand.map(|c| c.domain_id.clone()).unwrap_or_default(),
            is_new: e.is_new,
            due_at: (!e.is_new).then(|| iso_from_secs(e.due_secs)),
            overdue_ratio: e.overdue_ratio,
            model_retrievability: e.retrievability,
            prompt,
        });
    }

    let ids: Vec<i64> = q
        .deferred
        .iter()
        .take(DEFERRED_LIST_MAX)
        .map(|d| d.prompt_id)
        .collect();
    let texts = prompt_texts(conn, &ids)?;
    let deferred: Vec<DeferredItem> = q
        .deferred
        .iter()
        .take(DEFERRED_LIST_MAX)
        .filter_map(|d| {
            let (item_id, title, prompt) = texts.get(&d.prompt_id)?.clone();
            Some(DeferredItem {
                prompt_id: d.prompt_id,
                item_id,
                item_title: title,
                prompt,
                is_new: d.is_new,
                reason: d.reason,
                reason_label: d.reason.label().into(),
            })
        })
        .collect();
    let mut counts: Vec<DeferredCount> = vec![];
    for d in &q.deferred {
        match counts.iter_mut().find(|c| c.reason == d.reason) {
            Some(c) => c.count += 1,
            None => counts.push(DeferredCount {
                reason: d.reason,
                label: d.reason.label().into(),
                count: 1,
            }),
        }
    }
    let postponed = list_postponed(conn, domain_id, now)?;
    let explanation = explain(
        &counts,
        postponed.len() as u32,
        q.catch_up_days,
        q.new_paused,
    );
    let window = window_status(&settings.windows, now, settings.utc_offset_minutes);
    Ok(ReviewQueue {
        items,
        deferred,
        deferred_counts: counts,
        postponed,
        due_total: q.due_total,
        new_available: q.new_available,
        new_paused: q.new_paused,
        remaining_reviews: q.remaining_reviews,
        remaining_minutes: q.remaining_seconds / 60,
        catch_up_days: q.catch_up_days,
        done_today: DoneTodaySummary {
            reviews: done.reviews,
            new_introduced: done.new_introduced,
            minutes: done.seconds / 60,
        },
        window,
        explanation,
        settings,
    })
}

fn explain(
    counts: &[DeferredCount],
    postponed: u32,
    catch_up: Option<u32>,
    new_paused: bool,
) -> Option<String> {
    let total: u32 = counts.iter().map(|c| c.count).sum::<u32>() + postponed;
    if total == 0 {
        return None;
    }
    let mut parts: Vec<String> = counts
        .iter()
        .map(|c| format!("{} {}", c.count, c.label))
        .collect();
    if postponed > 0 {
        parts.push(format!("{postponed} pospuestas por ti"));
    }
    let mut text = format!("{total} aplazadas: {}", parts.join(", "));
    if new_paused {
        text.push_str(". Las preguntas nuevas se pausan hasta reducir el atraso");
    }
    if let Some(d) = catch_up {
        text.push_str(&format!(
            "; al ritmo actual te pondrás al día con las vencidas en {d} {}",
            if d == 1 { "día" } else { "días" }
        ));
    }
    Some(text)
}

fn list_postponed(
    conn: &Connection,
    domain_id: Option<&str>,
    now: i64,
) -> AppResult<Vec<PostponedItem>> {
    Ok(conn
        .prepare(
            "SELECT p.id, p.item_id, i.title, p.prompt, s.due_at,
                    (SELECT d.kind FROM review_deferral d WHERE d.prompt_id = p.id AND d.to_due = s.due_at ORDER BY d.id DESC LIMIT 1)
             FROM review_schedule s
             JOIN retrieval_prompt p ON p.id = s.prompt_id
             JOIN knowledge_item i ON i.id = p.item_id
             WHERE s.due_at > ?1 AND p.scheduler = 'fsrs' AND p.archived_at IS NULL AND i.archived_at IS NULL
               AND (?2 IS NULL OR i.domain_id = ?2)
               AND EXISTS (SELECT 1 FROM review_deferral d WHERE d.prompt_id = p.id AND d.to_due = s.due_at
                           AND d.created_at >= ifnull(s.last_reviewed_at, ''))
             ORDER BY s.due_at, p.id",
        )?
        .query_map(params![iso_from_secs(now), domain_id], |r| {
            Ok(PostponedItem {
                prompt_id: r.get(0)?,
                item_id: r.get(1)?,
                item_title: r.get(2)?,
                prompt: r.get(3)?,
                until: r.get(4)?,
                kind: r.get::<_, Option<String>>(5)?.unwrap_or_else(|| "manual".into()),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?)
}

// ---------- postponing ----------

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PostponeInput {
    /// "prompt", "card" or "today" (everything due now).
    pub scope: String,
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub domain_id: Option<String>,
    #[serde(default)]
    pub days: Option<u32>,
    /// YYYY-MM-DD (local).
    #[serde(default)]
    pub until: Option<String>,
    #[serde(default)]
    pub utc_offset_minutes: Option<i32>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PostponeResult {
    pub postponed: u32,
    pub until: String,
}

fn defer_prompt(tx: &Connection, prompt_id: i64, to: i64, kind: &str, now: i64) -> AppResult<bool> {
    let current = load_schedule(tx, prompt_id)?;
    let from = current.as_ref().map(|s| s.due_secs);
    if kind == "manual" && from.is_some_and(|f| f >= to) {
        return Ok(false);
    }
    if kind == "manual_date" && current.is_none() && to <= now {
        return Ok(false);
    }
    tx.execute(
        "INSERT INTO review_deferral (prompt_id, kind, from_due, to_due, reason) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            prompt_id,
            kind,
            from.map(iso_from_secs),
            iso_from_secs(to),
            if kind == "manual" { "Pospuesto por el usuario" } else { "Repasar en esta fecha" },
        ],
    )?;
    match current {
        Some(mut row) => {
            row.due_secs = to;
            upsert_schedule(tx, prompt_id, &row)?;
        }
        None => upsert_schedule(
            tx,
            prompt_id,
            &ScheduleRow {
                phase: Phase::New,
                mem: None,
                due_secs: to,
                last_reviewed_secs: None,
                interval_days: 0.0,
                reps: 0,
                lapses: 0,
            },
        )?,
    }
    Ok(true)
}

fn target_day(
    settings: &Settings,
    now: i64,
    days: Option<u32>,
    until: Option<&str>,
) -> AppResult<i64> {
    let today = local_day(now, settings.utc_offset_minutes);
    match (days, until) {
        (Some(d), None) if (1..=365).contains(&d) => Ok(local_midnight(
            today + i64::from(d),
            settings.utc_offset_minutes,
        )),
        (None, Some(u)) if u.len() == 10 => {
            let secs = parse_iso_secs(u)
                .ok_or_else(|| invalid("until", "Fecha no válida (AAAA-MM-DD)"))?;
            let day = secs.div_euclid(SECS_PER_DAY);
            if day <= today {
                return Err(invalid("until", "La fecha debe ser posterior a hoy"));
            }
            Ok(local_midnight(day, settings.utc_offset_minutes))
        }
        _ => Err(invalid(
            "days",
            "Indica un número de días (1 a 365) o una fecha, pero no ambos",
        )),
    }
}

pub fn postpone(conn: &mut Connection, input: &PostponeInput) -> AppResult<PostponeResult> {
    let now = db_now(conn)?;
    postpone_at(conn, input, now)
}

pub fn postpone_at(
    conn: &mut Connection,
    input: &PostponeInput,
    now: i64,
) -> AppResult<PostponeResult> {
    let tx = conn.transaction()?;
    remember_offset(&tx, input.utc_offset_minutes)?;
    let settings = get_settings(&tx)?;
    let to = target_day(&settings, now, input.days, input.until.as_deref())?;
    let ids: Vec<i64> = match input.scope.as_str() {
        "prompt" => {
            let id = input
                .id
                .ok_or_else(|| invalid("id", "Indica la pregunta"))?;
            fsrs_prompt(&tx, id)?;
            vec![id]
        }
        "card" => {
            let id = input.id.ok_or_else(|| invalid("id", "Indica la tarjeta"))?;
            tx.prepare(
                "SELECT id FROM retrieval_prompt WHERE item_id = ?1 AND scheduler = 'fsrs' AND archived_at IS NULL AND needs_review = 0",
            )?
            .query_map([id], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?
        }
        "today" => load_candidates(&tx, input.domain_id.as_deref(), &settings, now)?
            .into_iter()
            // A question never asked is not a review: it goes on waiting for a session.
            .filter(|l| l.cand.reviewed_before && l.cand.due_secs <= now)
            .map(|l| l.cand.prompt_id)
            .collect(),
        _ => return Err(invalid("scope", "Ámbito no válido")),
    };
    let mut n = 0;
    let mut items = std::collections::BTreeSet::new();
    for id in ids {
        if defer_prompt(&tx, id, to, "manual", now)? {
            n += 1;
            let item: i64 = tx.query_row(
                "SELECT item_id FROM retrieval_prompt WHERE id = ?1",
                [id],
                |r| r.get(0),
            )?;
            items.insert(item);
        }
    }
    for item in items {
        refresh_card_schedule(&tx, item)?;
    }
    tx.commit()?;
    Ok(PostponeResult {
        postponed: n,
        until: iso_from_secs(to),
    })
}

/// «Repasar en esta fecha»: moves every FSRS prompt of the card to that day (not a review). A card
/// without FSRS prompts keeps the date as a plain reminder.
pub fn set_card_review_date(
    conn: &mut Connection,
    item_id: i64,
    date: &str,
    utc_offset: Option<i32>,
) -> AppResult<()> {
    let now = db_now(conn)?;
    let tx = conn.transaction()?;
    remember_offset(&tx, utc_offset)?;
    set_card_date_tx(&tx, item_id, date, now)?;
    tx.commit()?;
    Ok(())
}

fn set_card_date_tx(tx: &Connection, item_id: i64, date: &str, now: i64) -> AppResult<()> {
    let date = date.get(..10).unwrap_or(date);
    let secs =
        parse_iso_secs(date).ok_or_else(|| invalid("date", "Fecha no válida (AAAA-MM-DD)"))?;
    let settings = get_settings(tx)?;
    let to = local_midnight(secs.div_euclid(SECS_PER_DAY), settings.utc_offset_minutes);
    let ids: Vec<i64> = tx
        .prepare("SELECT id FROM retrieval_prompt WHERE item_id = ?1 AND scheduler = 'fsrs' AND archived_at IS NULL AND needs_review = 0")?
        .query_map([item_id], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    if ids.is_empty() {
        tx.execute(
            "UPDATE knowledge_item SET next_review_at = ?2 WHERE id = ?1",
            params![item_id, date],
        )?;
        return Ok(());
    }
    for id in ids {
        defer_prompt(tx, id, to, "manual_date", now)?;
    }
    refresh_card_schedule(tx, item_id)
}

/// Hook of the card editor: a hand-edited next review becomes a «repasar en esta fecha» event.
pub(crate) fn on_card_saved(
    tx: &Transaction,
    item_id: i64,
    old: Option<String>,
    new: Option<String>,
) -> AppResult<()> {
    if let Some(d) = new
        .as_deref()
        .filter(|d| old.as_deref() != Some(*d) && d.len() >= 10)
    {
        let now = db_now(tx)?;
        set_card_date_tx(tx, item_id, d, now)?;
    }
    refresh_card_schedule(tx, item_id)
}

pub fn set_card_priority(conn: &Connection, item_id: i64, priority: u8) -> AppResult<()> {
    if priority > 2 {
        return Err(invalid("priority", "Prioridad no válida (0, 1 o 2)"));
    }
    let n = conn.execute(
        "UPDATE knowledge_item SET review_priority = ?2 WHERE id = ?1",
        params![item_id, priority],
    )?;
    if n == 0 {
        return Err(AppError::NotFound("La tarjeta no existe".into()));
    }
    Ok(())
}

// ---------- history and memory view ----------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewLogEntry {
    pub id: i64,
    pub attempt_no: i64,
    pub rating: i64,
    pub rating_label: String,
    pub outcome: String,
    pub reviewed_at: String,
    pub duration_seconds: Option<i64>,
    pub elapsed_days: Option<f64>,
    pub interval_days: f64,
    pub next_due_at: String,
    pub memory_difficulty: Option<f64>,
    pub perceived_difficulty: Option<i64>,
    pub feedback: String,
    pub answer_text: String,
    pub origin: String,
    /// This row corrects the one with this id.
    pub corrects_review_id: Option<i64>,
    /// A later correction replaced this row (it stays in the history).
    pub superseded: bool,
    pub algorithm: String,
}

pub fn prompt_history(conn: &Connection, prompt_id: i64) -> AppResult<Vec<ReviewLogEntry>> {
    Ok(conn
        .prepare(
            "SELECT l.id, l.attempt_no, l.rating, l.outcome, l.reviewed_at, l.duration_seconds, l.elapsed_days,
                    l.interval_days, l.next_due_at, l.state_after_json, l.perceived_difficulty, l.feedback,
                    l.answer_text, l.origin, l.voids_id,
                    EXISTS (SELECT 1 FROM review_log v WHERE v.voids_id = l.id), l.algorithm
             FROM review_log l WHERE l.prompt_id = ?1 ORDER BY l.reviewed_at DESC, l.id DESC",
        )?
        .query_map([prompt_id], |r| {
            let rating: i64 = r.get(2)?;
            let after: String = r.get(9)?;
            Ok(ReviewLogEntry {
                id: r.get(0)?,
                attempt_no: r.get(1)?,
                rating,
                rating_label: Rating::from_number(rating).map_or("", Rating::label).into(),
                outcome: r.get(3)?,
                reviewed_at: r.get(4)?,
                duration_seconds: r.get(5)?,
                elapsed_days: r.get(6)?,
                interval_days: r.get(7)?,
                next_due_at: r.get(8)?,
                memory_difficulty: serde_json::from_str::<serde_json::Value>(&after)
                    .ok()
                    .and_then(|v| v.get("difficulty").and_then(serde_json::Value::as_f64)),
                perceived_difficulty: r.get(10)?,
                feedback: r.get(11)?,
                answer_text: r.get(12)?,
                origin: r.get(13)?,
                corrects_review_id: r.get(14)?,
                superseded: r.get(15)?,
                algorithm: r.get(16)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?)
}

// ---------- consolidation policy ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConsolidationPolicy {
    pub domain_id: Option<String>,
    pub card_type_key: Option<String>,
    pub required_states: Vec<KnowledgeState>,
    pub long_interval_days: i64,
    pub needs_application: bool,
}

fn policy_row(r: &rusqlite::Row) -> rusqlite::Result<ConsolidationPolicy> {
    let states: Vec<String> = kn::json(r.get(2)?)?;
    Ok(ConsolidationPolicy {
        domain_id: r.get(0)?,
        card_type_key: r.get(1)?,
        required_states: states
            .iter()
            .filter_map(|s| KnowledgeState::parse(s))
            .collect(),
        long_interval_days: r.get(3)?,
        needs_application: r.get(4)?,
    })
}

const POLICY_COLUMNS: &str =
    "domain_id, card_type_key, required_states_json, long_interval_days, needs_application";

pub fn list_policies(conn: &Connection) -> AppResult<Vec<ConsolidationPolicy>> {
    Ok(conn
        .prepare(&format!(
            "SELECT {POLICY_COLUMNS} FROM consolidation_policy ORDER BY domain_id IS NOT NULL, domain_id, card_type_key IS NOT NULL, card_type_key"
        ))?
        .query_map([], policy_row)?
        .collect::<Result<Vec<_>, _>>()?)
}

/// The policy of a card type: its own, else its domain's, else the generic one.
pub fn resolve_policy(
    conn: &Connection,
    domain_id: &str,
    type_key: &str,
) -> AppResult<ConsolidationPolicy> {
    for (d, t) in [
        (Some(domain_id), Some(type_key)),
        (Some(domain_id), None),
        (None, None),
    ] {
        let found = conn
            .query_row(
                &format!(
                    "SELECT {POLICY_COLUMNS} FROM consolidation_policy WHERE ifnull(domain_id, '') = ?1 AND ifnull(card_type_key, '') = ?2"
                ),
                params![d.unwrap_or(""), t.unwrap_or("")],
                policy_row,
            )
            .optional()?;
        if let Some(p) = found {
            return Ok(p);
        }
    }
    Ok(ConsolidationPolicy {
        domain_id: None,
        card_type_key: None,
        required_states: vec![],
        long_interval_days: 7,
        needs_application: true,
    })
}

pub fn update_policy(
    conn: &mut Connection,
    p: &ConsolidationPolicy,
) -> AppResult<ConsolidationPolicy> {
    if let Some(bad) = p.required_states.iter().find(|s| !s.is_declarative()) {
        return Err(invalid(
            "requiredStates",
            format!(
                "«{}» no se repasa con FSRS: solo se pueden exigir estados declarativos. La aplicación se exige con su casilla",
                bad.label()
            ),
        ));
    }
    if !(1..=3650).contains(&p.long_interval_days) {
        return Err(invalid(
            "longIntervalDays",
            "El intervalo largo va de 1 a 3650 días",
        ));
    }
    if p.card_type_key.is_some() && p.domain_id.is_none() {
        return Err(invalid(
            "cardTypeKey",
            "Un tipo de tarjeta necesita su dominio",
        ));
    }
    let tx = conn.transaction()?;
    if let Some(d) = &p.domain_id {
        if !kn::domain_exists(&tx, d)? {
            return Err(invalid("domainId", "El dominio no existe"));
        }
    }
    let states: Vec<&str> = p.required_states.iter().map(|s| s.as_str()).collect();
    tx.execute(
        &format!(
            "INSERT INTO consolidation_policy (domain_id, card_type_key, required_states_json, long_interval_days, needs_application)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(ifnull(domain_id, ''), ifnull(card_type_key, '')) DO UPDATE SET
               required_states_json = excluded.required_states_json, long_interval_days = excluded.long_interval_days,
               needs_application = excluded.needs_application, updated_at = {NOW}"
        ),
        params![p.domain_id, p.card_type_key, serde_json::to_string(&states)?, p.long_interval_days, p.needs_application],
    )?;
    tx.execute(
        "INSERT INTO consolidation_policy_history (domain_id, card_type_key, policy_json) VALUES (?1, ?2, ?3)",
        params![p.domain_id, p.card_type_key, serde_json::to_string(p)?],
    )?;
    tx.commit()?;
    resolve_policy(
        conn,
        p.domain_id.as_deref().unwrap_or(""),
        p.card_type_key.as_deref().unwrap_or(""),
    )
}

/// Review evidence per knowledge state + the card's policy, for the status rules.
pub(crate) fn policy_facts(conn: &Connection, item_id: i64) -> AppResult<Option<StatePolicyFacts>> {
    let head: Option<(String, String)> = conn
        .query_row(
            "SELECT i.domain_id, t.key FROM knowledge_item i JOIN knowledge_card_type t ON t.id = i.card_type_id WHERE i.id = ?1",
            [item_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((domain, type_key)) = head else {
        return Ok(None);
    };
    // The per-state policy applies once the card has entered the review engine; a card with only
    // hand-recorded evidence keeps the general rules.
    let reviewed: i64 = conn.query_row(
        "SELECT count(*) FROM review_log WHERE item_id = ?1",
        [item_id],
        |r| r.get(0),
    )?;
    if reviewed == 0 {
        return Ok(None);
    }
    let policy = resolve_policy(conn, &domain, &type_key)?;
    let mut evidence: BTreeMap<String, StateEvidence> = BTreeMap::new();
    let rows = conn
        .prepare(
            "SELECT l.knowledge_state, l.elapsed_days FROM review_log l
             WHERE l.item_id = ?1 AND l.outcome = 'success'
               AND NOT EXISTS (SELECT 1 FROM review_log v WHERE v.voids_id = l.id)",
        )?
        .query_map([item_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<f64>>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (state, elapsed) in rows {
        let e = evidence.entry(state.clone()).or_insert(StateEvidence {
            state,
            successes: 0,
            long_successes: 0,
        });
        e.successes += 1;
        if elapsed.is_some_and(|d| d >= policy.long_interval_days as f64) {
            e.long_successes += 1;
        }
    }
    Ok(Some(StatePolicyFacts {
        policy: StatePolicy {
            required: policy
                .required_states
                .iter()
                .map(|s| (s.as_str().to_string(), s.label().to_string()))
                .collect(),
            long_interval_days: policy.long_interval_days,
            needs_application: policy.needs_application,
        },
        evidence: evidence.into_values().collect(),
    }))
}

// ---------- card memory view ----------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PromptMemory {
    pub prompt: RetrievalPrompt,
    pub phase: Option<String>,
    pub reps: u32,
    pub lapses: u32,
    pub last_reviewed_at: Option<String>,
    pub last_rating: Option<i64>,
    pub last_rating_label: Option<String>,
    pub interval_days: Option<f64>,
    pub due_at: Option<String>,
    /// Estimate of the FSRS model (not a measure of knowledge); only for FSRS prompts.
    pub model_retrievability: Option<f32>,
}

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Milestone {
    pub key: &'static str,
    pub label: &'static str,
    pub reached: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardMemory {
    pub prompts: Vec<PromptMemory>,
    pub milestones: Vec<Milestone>,
    pub priority: u8,
    pub policy: ConsolidationPolicy,
    pub note: &'static str,
}

pub fn card_memory(conn: &Connection, item_id: i64) -> AppResult<CardMemory> {
    let now = db_now(conn)?;
    card_memory_at(conn, item_id, now)
}

pub fn card_memory_at(conn: &Connection, item_id: i64, now: i64) -> AppResult<CardMemory> {
    let (domain, type_key, priority, status): (String, String, u8, String) = conn
        .query_row(
            "SELECT i.domain_id, t.key, i.review_priority, i.status FROM knowledge_item i
             JOIN knowledge_card_type t ON t.id = i.card_type_id WHERE i.id = ?1",
            [item_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("La tarjeta no existe".into()))?;
    let mut prompts = vec![];
    for p in super::retrieval_prompts::list_prompts(conn, item_id, false)? {
        let schedule = if p.scheduler == Scheduler::Fsrs {
            load_schedule(conn, p.id)?
        } else {
            None
        };
        let last: Option<(i64, String)> = conn
            .query_row(
                "SELECT rating, reviewed_at FROM review_log l WHERE prompt_id = ?1
                 AND NOT EXISTS (SELECT 1 FROM review_log v WHERE v.voids_id = l.id)
                 ORDER BY reviewed_at DESC, id DESC LIMIT 1",
                [p.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let reviewed = schedule.as_ref().filter(|s| s.mem.is_some());
        prompts.push(PromptMemory {
            phase: reviewed.map(|s| s.phase.as_str().to_string()),
            reps: reviewed.map_or(0, |s| s.reps),
            lapses: reviewed.map_or(0, |s| s.lapses),
            last_reviewed_at: last.as_ref().map(|l| l.1.clone()),
            last_rating: last.as_ref().map(|l| l.0),
            last_rating_label: last
                .as_ref()
                .and_then(|l| Rating::from_number(l.0))
                .map(|r| r.label().to_string()),
            interval_days: reviewed.map(|s| s.interval_days),
            due_at: schedule.as_ref().map(|s| iso_from_secs(s.due_secs)),
            model_retrievability: reviewed.and_then(|s| match (s.mem, s.last_reviewed_secs) {
                (Some(m), Some(l)) => rv::retrievability(&m, l, now).ok(),
                _ => None,
            }),
            prompt: p,
        });
    }
    let policy = resolve_policy(conn, &domain, &type_key)?;
    let facts = super::knowledge::current_facts(conn, item_id)?;
    let s = facts.summary();
    // Recognising the answer among others is not remembering it.
    let remembered = super::knowledge::recall_facts(conn, item_id)?.summary();
    let used = s.applications > 0 || super::progress::was_used(conn, item_id)?;
    let long: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM review_log l
           WHERE l.item_id = ?1 AND l.outcome = 'success' AND l.elapsed_days >= ?2
             AND l.knowledge_state <> 'recognition' AND l.question_type <> 'timeline_reconstruction'
             AND NOT EXISTS (SELECT 1 FROM review_log v WHERE v.voids_id = l.id))",
        params![item_id, policy.long_interval_days],
        |r| r.get(0),
    )?;
    let milestones = vec![
        Milestone {
            key: "captured",
            label: "Capturado",
            reached: true,
        },
        Milestone {
            key: "understood",
            label: "Comprendido (explicación propia)",
            reached: s.has_own_explanation,
        },
        Milestone {
            key: "practiced",
            label: "Practicado",
            reached: s.practices > 0,
        },
        Milestone {
            key: "recognised",
            label: "Reconocido",
            reached: s.successful_retrievals > 0,
        },
        Milestone {
            key: "recalled",
            label: "Recordado con éxito",
            reached: remembered.successful_retrievals > 0,
        },
        Milestone {
            key: "recalled_long",
            label: "Recordado tras un intervalo largo",
            reached: long,
        },
        Milestone {
            key: "applied",
            label: "Aplicado",
            reached: used,
        },
        Milestone {
            key: "consolidated",
            label: "Consolidado según tu política",
            reached: status == "consolidated",
        },
    ];
    Ok(CardMemory {
        prompts,
        milestones,
        priority,
        policy,
        note: "Indicadores basados en tu historial de repasos y evidencias. La retención mostrada es una estimación del modelo FSRS, no una medida de lo que sabes.",
    })
}

/// Cards of the domain with something to review now (for the Focus review queue): the engine's
/// queue, plus cards with a hand-set date and no FSRS prompt at all.
pub fn due_cards(
    conn: &Connection,
    domain_id: &str,
    limit: usize,
) -> AppResult<Vec<(i64, String, String, String)>> {
    let now = db_now(conn)?;
    let q = get_queue_at(conn, Some(domain_id), None, now)?;
    let mut cards: Vec<(i64, String, String, String)> = vec![];
    for it in q.items.iter().filter(|i| !i.is_new) {
        if cards.iter().any(|c| c.0 == it.prompt.item_id) {
            continue;
        }
        let type_label: String = conn.query_row(
            "SELECT t.label FROM knowledge_item i JOIN knowledge_card_type t ON t.id = i.card_type_id WHERE i.id = ?1",
            [it.prompt.item_id],
            |r| r.get(0),
        )?;
        cards.push((
            it.prompt.item_id,
            it.item_title.clone(),
            type_label,
            it.due_at.clone().unwrap_or_else(|| iso_from_secs(now)),
        ));
    }
    let manual = conn
        .prepare(
            "SELECT i.id, i.title, t.label, i.next_review_at FROM knowledge_item i
             JOIN knowledge_card_type t ON t.id = i.card_type_id
             WHERE i.domain_id = ?1 AND i.archived_at IS NULL AND i.next_review_at IS NOT NULL AND i.next_review_at <= ?2
               AND NOT EXISTS (SELECT 1 FROM retrieval_prompt p WHERE p.item_id = i.id AND p.scheduler = 'fsrs'
                               AND p.archived_at IS NULL AND p.needs_review = 0)
             ORDER BY i.next_review_at, i.id",
        )?
        .query_map(params![domain_id, iso_from_secs(now)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    cards.extend(manual);
    cards.truncate(limit);
    Ok(cards)
}

#[cfg(test)]
#[path = "review_tests.rs"]
mod tests;
