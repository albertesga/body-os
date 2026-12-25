//! Practice repository: generates exercises from the user's cards, stores append-only attempts
//! (with evidence on the cards), summarizes them per capability dimension and lists the
//! creative portfolio. No global score and no CEFR level is ever computed here.
use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::knowledge::{self as kn, json, EvidenceInput};
use super::methodology::{engine_for_domain, ensure_domain, load_valid_registry};
use crate::domain::exercise::{
    self, accepts, days_between, evaluate, feedback, AttemptAnswer, CardData, Exercise, Feedback,
    Generated,
};
use crate::domain::knowledge::{FieldDef, ItemInput, SHORT_TEXT_MAX, TITLE_MAX};
use crate::domain::knowledge_status::RetrievalOutcome;
use crate::domain::methodology::{Interaction, PracticeMethod, Registry, GENERIC_ENGINE};
use crate::error::{AppError, AppResult, Issue};

fn invalid(path: &str, msg: impl Into<String>) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

fn now(conn: &Connection) -> AppResult<String> {
    Ok(
        conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |r| {
            r.get(0)
        })?,
    )
}

/// The method if it belongs to the domain's engine or to the generic engine.
fn method_for<'a>(
    reg: &'a Registry,
    domain_id: &str,
    method_key: &str,
) -> AppResult<&'a PracticeMethod> {
    let engine = engine_for_domain(reg, domain_id)?;
    let m = reg
        .methods
        .iter()
        .find(|m| m.key == method_key)
        .ok_or_else(|| AppError::NotFound("El método no existe".into()))?;
    if m.engine_id != engine.id && m.engine_id != GENERIC_ENGINE {
        return Err(invalid(
            "methodKey",
            "Ese método no pertenece al motor de este dominio",
        ));
    }
    Ok(m)
}

const EXAMPLE_KINDS: &str = "('example', 'sentence', 'own')";

/// Columns read by `card_from_row` (card joined with its type).
pub(crate) const CARD_SELECT: &str = "SELECT i.id, i.title, t.key, t.label, t.fields_json, i.short_definition, i.explanation,
                    i.own_explanation, i.context, i.notes, i.personal_example, i.real_world_application,
                    i.type_fields_json, i.created_at
             FROM knowledge_item i JOIN knowledge_card_type t ON t.id = i.card_type_id";

pub(crate) fn card_from_row(r: &rusqlite::Row) -> rusqlite::Result<CardData> {
    let defs: Vec<FieldDef> = json(r.get(4)?)?;
    let names = [
        "short_definition",
        "explanation",
        "own_explanation",
        "context",
        "notes",
        "personal_example",
        "real_world_application",
    ];
    let mut general = BTreeMap::new();
    for (i, n) in names.iter().enumerate() {
        general.insert(n.to_string(), r.get::<_, String>(5 + i)?);
    }
    Ok(CardData {
        id: r.get(0)?,
        title: r.get(1)?,
        type_key: r.get(2)?,
        type_label: r.get(3)?,
        general,
        type_fields: json::<Map<String, Value>>(r.get(12)?)?,
        type_field_labels: defs.into_iter().map(|d| (d.key, d.label)).collect(),
        examples: vec![],
        created_at: r.get(13)?,
    })
}

pub(crate) fn load_examples(conn: &Connection, cards: &mut [CardData]) -> AppResult<()> {
    let mut stmt = conn.prepare(&format!(
        "SELECT text FROM knowledge_example WHERE item_id = ?1 AND archived_at IS NULL AND kind IN {EXAMPLE_KINDS} ORDER BY sort_order, id"
    ))?;
    for c in cards {
        c.examples = stmt
            .query_map([c.id], |r| r.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
    }
    Ok(())
}

/// Active cards of the domain accepted by the method, as the exercise engine sees them.
pub fn load_cards(
    conn: &Connection,
    domain_id: &str,
    method: &PracticeMethod,
) -> AppResult<Vec<CardData>> {
    let rows = conn
        .prepare(&format!(
            "{CARD_SELECT} WHERE i.domain_id = ?1 AND i.archived_at IS NULL ORDER BY i.id"
        ))?
        .query_map([domain_id], card_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    let mut out: Vec<CardData> = rows
        .into_iter()
        .filter(|c| accepts(method, &c.type_key))
        .collect();
    load_examples(conn, &mut out)?;
    Ok(out)
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "ExerciseInput")]
pub struct GenerateInput {
    pub domain_id: String,
    pub method_key: String,
    #[serde(default)]
    pub item_ids: Vec<i64>,
    #[serde(default)]
    pub seed: Option<u32>,
    /// Picks the main cards within this Focus session's scope.
    #[serde(default)]
    pub focus_session_id: Option<i64>,
}

fn fresh_seed() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() ^ (d.as_secs() as u32))
        .unwrap_or(1)
        & 0x7fff_ffff
}

pub fn generate_exercise(conn: &Connection, input: &GenerateInput) -> AppResult<Generated> {
    ensure_domain(conn, &input.domain_id)?;
    if input.item_ids.len() > 10 {
        return Err(invalid("itemIds", "Demasiadas tarjetas"));
    }
    let reg = load_valid_registry(conn)?;
    let m = method_for(&reg, &input.domain_id, &input.method_key)?;
    let cards = load_cards(conn, &input.domain_id, m)?;
    let seed = input.seed.unwrap_or_else(fresh_seed) & 0x7fff_ffff;
    let scope = match input.focus_session_id {
        Some(id) => Some(super::focus::open_session_scope(
            conn,
            id,
            &input.domain_id,
        )?),
        None => None,
    };
    Ok(exercise::generate_scoped(
        m,
        &cards,
        &input.item_ids,
        seed,
        scope.as_deref(),
    ))
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct AttemptInput {
    pub domain_id: String,
    pub method_key: String,
    #[serde(default)]
    pub item_ids: Vec<i64>,
    pub seed: u32,
    pub answer: AttemptAnswer,
    #[serde(default)]
    pub duration_seconds: Option<i64>,
    #[serde(default)]
    pub repeats_attempt_id: Option<i64>,
    /// Links the attempt to an open Focus session (same transaction).
    #[serde(default)]
    pub focus_session_id: Option<i64>,
    /// Stage of that session in which the attempt was made.
    #[serde(default)]
    pub stage_position: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "ExerciseRevealInput")]
pub struct RevealInput {
    pub domain_id: String,
    pub method_key: String,
    #[serde(default)]
    pub item_ids: Vec<i64>,
    pub seed: u32,
}

/// Feedback of an exercise without saving anything. The UI asks for it only after the user has
/// written an answer (retrieval before answer); the attempt is saved afterwards with its rating.
pub fn reveal_feedback(conn: &Connection, input: &RevealInput) -> AppResult<Feedback> {
    ensure_domain(conn, &input.domain_id)?;
    let reg = load_valid_registry(conn)?;
    let m = method_for(&reg, &input.domain_id, &input.method_key)?;
    let cards = load_cards(conn, &input.domain_id, m)?;
    match exercise::generate(m, &cards, &input.item_ids, input.seed) {
        Generated::Ready(ex) if ex.item_ids == input.item_ids => Ok(feedback(m, &ex, &cards)),
        _ => Err(invalid(
            "itemIds",
            "Las tarjetas no coinciden con el ejercicio",
        )),
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct AttemptRecord {
    pub id: i64,
    pub method_key: String,
    pub method_label: String,
    pub domain_id: String,
    pub item_ids: Vec<i64>,
    pub prompt: String,
    pub answer: AttemptAnswer,
    pub outcome: Option<RetrievalOutcome>,
    pub dimension_key: String,
    pub is_delayed: Option<bool>,
    pub response_count: i64,
    pub duration_seconds: Option<i64>,
    pub repeats_attempt_id: Option<i64>,
    pub occurred_at: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct AttemptResult {
    pub attempt: AttemptRecord,
    pub feedback: Feedback,
    /// The attempt this one repeats, if any, and the whole days between them.
    pub previous: Option<AttemptRecord>,
    pub days_since_previous: Option<i64>,
    /// Card created by a log exercise (e.g. a humor observation).
    pub created_item_id: Option<i64>,
}

pub(crate) const ATTEMPT_COLS: &str = "a.id, a.method_key, m.label, a.domain_id, a.item_ids_json, a.exercise_json, a.answer_json, a.outcome, a.dimension_key, a.is_delayed, a.response_count, a.duration_seconds, a.repeats_attempt_id, a.occurred_at";

pub(crate) fn attempt_row(r: &rusqlite::Row) -> rusqlite::Result<AttemptRecord> {
    let ex: Value = json(r.get(5)?)?;
    let outcome: Option<String> = r.get(7)?;
    Ok(AttemptRecord {
        id: r.get(0)?,
        method_key: r.get(1)?,
        method_label: r.get(2)?,
        domain_id: r.get(3)?,
        item_ids: json(r.get(4)?)?,
        prompt: ex
            .get("prompt")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        answer: json(r.get(6)?)?,
        outcome: outcome
            .map(|o| json(Value::String(o).to_string()))
            .transpose()?,
        dimension_key: r.get(8)?,
        is_delayed: r.get(9)?,
        response_count: r.get(10)?,
        duration_seconds: r.get(11)?,
        repeats_attempt_id: r.get(12)?,
        occurred_at: r.get(13)?,
    })
}

pub fn get_attempt(conn: &Connection, id: i64) -> AppResult<AttemptRecord> {
    conn.query_row(
        &format!(
            "SELECT {ATTEMPT_COLS} FROM practice_attempt a JOIN practice_method m ON m.key = a.method_key WHERE a.id = ?1"
        ),
        [id],
        attempt_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("El intento no existe".into()))
}

fn truncate(s: &str, max: usize) -> String {
    s.trim().chars().take(max).collect()
}

fn field_text(fields: &Map<String, Value>, key: &str) -> String {
    match fields.get(key) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("; "),
        _ => String::new(),
    }
}

/// Creates the card of a log exercise (e.g. an observation) from its fields.
fn create_log_card(
    tx: &Transaction,
    domain_id: &str,
    method: &PracticeMethod,
    answer: &AttemptAnswer,
) -> AppResult<i64> {
    let type_key = method
        .params
        .card_type
        .clone()
        .ok_or_else(|| AppError::Internal("log sin cardType".into()))?;
    let type_id: i64 = tx
        .query_row(
            "SELECT id FROM knowledge_card_type
             WHERE key = ?1 AND (domain_id = ?2 OR domain_id IS NULL) AND archived_at IS NULL
             ORDER BY domain_id IS NULL LIMIT 1",
            params![type_key, domain_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::Internal("tipo de tarjeta del registro no encontrado".into()))?;
    let keys: Vec<&str> = method
        .params
        .fields
        .iter()
        .map(|f| f.key.as_str())
        .collect();
    let first = keys
        .first()
        .map(|k| field_text(&answer.fields, k))
        .unwrap_or_default();
    if first.is_empty() {
        return Err(invalid(
            &format!("answer.fields.{}", keys.first().copied().unwrap_or("")),
            "Describe la situación",
        ));
    }
    let second = keys
        .get(1)
        .map(|k| field_text(&answer.fields, k))
        .unwrap_or_default();
    let rest: Vec<String> = keys
        .iter()
        .skip(2)
        .map(|k| field_text(&answer.fields, k))
        .filter(|s| !s.is_empty())
        .collect();
    let input = ItemInput {
        title: truncate(&first, 80.min(TITLE_MAX)),
        domain_id: domain_id.to_string(),
        card_type_id: type_id,
        explanation: first,
        short_definition: truncate(&second, SHORT_TEXT_MAX),
        notes: rest.join("\n"),
        ..Default::default()
    };
    kn::create_item_tx(tx, &input, kn::ChangeKind::Create, None)
}

pub fn submit_attempt(conn: &mut Connection, input: &AttemptInput) -> AppResult<AttemptResult> {
    submit_attempt_at(conn, input, None)
}

/// `occurred_at` overrides the current time (tests only need it; the app always uses now).
pub(crate) fn submit_attempt_at(
    conn: &mut Connection,
    input: &AttemptInput,
    occurred_at: Option<&str>,
) -> AppResult<AttemptResult> {
    ensure_domain(conn, &input.domain_id)?;
    let reg = load_valid_registry(conn)?;
    let m = method_for(&reg, &input.domain_id, &input.method_key)?.clone();
    let assessment = reg
        .assessments
        .iter()
        .find(|a| a.key == m.assessment_key)
        .cloned()
        .ok_or_else(|| AppError::Internal("evaluación del registro no encontrada".into()))?;
    if let Some(d) = input.duration_seconds {
        if !(0..=86_400).contains(&d) {
            return Err(invalid("durationSeconds", "Duración no válida"));
        }
    }
    if let Some(id) = input.focus_session_id {
        super::focus::ensure_running(conn, id, &input.domain_id, input.stage_position)?;
    }
    let cards = load_cards(conn, &input.domain_id, &m)?;
    // A task done without cards is saved without them: none is picked in its place.
    let without_cards = m.params.item_optional && input.item_ids.is_empty();
    let candidates = if without_cards { &[][..] } else { &cards[..] };
    let ex: Exercise = match exercise::generate(&m, candidates, &input.item_ids, input.seed) {
        Generated::Ready(ex) => ex,
        Generated::Insufficient { reason } => return Err(invalid("itemIds", reason)),
    };
    if ex.item_ids != input.item_ids {
        return Err(invalid(
            "itemIds",
            "Las tarjetas no coinciden con el ejercicio",
        ));
    }
    let outcome =
        evaluate(&m, &assessment, &ex, &cards, &input.answer).map_err(AppError::issues)?;
    let fb = feedback(&m, &ex, &cards);

    let previous = match input.repeats_attempt_id {
        Some(id) => {
            let p = get_attempt(conn, id)?;
            if p.method_key != m.key || p.domain_id != input.domain_id {
                return Err(invalid(
                    "repeatsAttemptId",
                    "Solo se puede repetir un intento del mismo método",
                ));
            }
            Some(p)
        }
        None => None,
    };

    let tx = conn.transaction()?;
    let occurred_at = match occurred_at {
        Some(t) => t.to_string(),
        None => now(&tx)?,
    };
    let mut item_ids = input.item_ids.clone();
    let created_item_id = if m.interaction == Interaction::Log {
        let id = create_log_card(&tx, &input.domain_id, &m, &input.answer)?;
        item_ids = vec![id];
        Some(id)
    } else {
        None
    };
    let is_delayed = match item_ids.as_slice() {
        [one] => {
            let prev: Option<String> = tx
                .query_row(
                    "SELECT max(occurred_at) FROM practice_attempt WHERE item_id = ?1 AND method_key = ?2",
                    params![one, m.key],
                    |r| r.get(0),
                )?;
            let created: String = tx.query_row(
                "SELECT created_at FROM knowledge_item WHERE id = ?1",
                [one],
                |r| r.get(0),
            )?;
            exercise::is_delayed(prev.as_deref(), &created, &occurred_at)
        }
        _ => None,
    };
    let response_count = input
        .answer
        .responses
        .iter()
        .filter(|r| !r.trim().is_empty())
        .count() as i64;
    tx.execute(
        "INSERT INTO practice_attempt (method_key, domain_id, item_id, item_ids_json, seed, exercise_json,
            answer_json, feedback_json, outcome, dimension_key, is_delayed, response_count, duration_seconds,
            repeats_attempt_id, occurred_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            m.key,
            input.domain_id,
            item_ids.first(),
            serde_json::to_string(&item_ids)?,
            i64::from(input.seed),
            serde_json::to_string(&ex)?,
            serde_json::to_string(&input.answer)?,
            serde_json::to_string(&fb)?,
            outcome.map(outcome_text),
            m.dimension_key,
            is_delayed,
            response_count,
            input.duration_seconds,
            input.repeats_attempt_id,
            occurred_at,
        ],
    )?;
    let attempt_id = tx.last_insert_rowid();
    if let Some(sid) = input.focus_session_id {
        tx.execute(
            "INSERT INTO focus_session_attempt (session_id, attempt_id, position) VALUES (?1, ?2, ?3)",
            params![sid, attempt_id, input.stage_position],
        )?;
    }
    let retrieval = matches!(
        m.interaction,
        Interaction::Recall | Interaction::Cloze | Interaction::Choice | Interaction::Ordering
    );
    for id in &item_ids {
        let (kind, out) = match (retrieval, outcome) {
            (true, Some(o)) => ("retrieval", Some(o)),
            _ => ("practice", None),
        };
        kn::record_evidence_tx(
            &tx,
            &EvidenceInput {
                item_id: *id,
                kind: kind.into(),
                outcome: out,
                notes: format!("Práctica: {}", m.label),
                occurred_at: occurred_at.clone(),
                corrects_id: None,
            },
            "review",
        )?;
        if outcome == Some(RetrievalOutcome::Success) {
            kn::advance_status_tx(&tx, *id)?;
        }
    }
    super::skill_practice::on_attempt(
        &tx,
        attempt_id,
        &input.domain_id,
        &m.key,
        outcome,
        super::skill_practice::rubric_ratio_of(&serde_json::to_string(&input.answer)?),
        &occurred_at,
    )?;
    tx.commit()?;
    let attempt = get_attempt(conn, attempt_id)?;
    let days_since_previous = previous
        .as_ref()
        .and_then(|p| days_between(&p.occurred_at, &attempt.occurred_at));
    Ok(AttemptResult {
        attempt,
        feedback: fb,
        previous,
        days_since_previous,
        created_item_id,
    })
}

fn outcome_text(o: RetrievalOutcome) -> &'static str {
    match o {
        RetrievalOutcome::Success => "success",
        RetrievalOutcome::Partial => "partial",
        RetrievalOutcome::Fail => "fail",
    }
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct AttemptFilter {
    #[serde(default)]
    pub domain_id: Option<String>,
    #[serde(default)]
    pub method_key: Option<String>,
    #[serde(default)]
    pub item_id: Option<i64>,
    #[serde(default)]
    pub limit: Option<u32>,
}

pub fn list_attempts(conn: &Connection, f: &AttemptFilter) -> AppResult<Vec<AttemptRecord>> {
    let limit = f.limit.unwrap_or(50).clamp(1, 500);
    let rows = conn
        .prepare(&format!(
            "SELECT {ATTEMPT_COLS} FROM practice_attempt a JOIN practice_method m ON m.key = a.method_key
             WHERE (?1 IS NULL OR a.domain_id = ?1) AND (?2 IS NULL OR a.method_key = ?2)
               AND (?3 IS NULL OR EXISTS (SELECT 1 FROM json_each(a.item_ids_json) WHERE value = ?3))
             ORDER BY a.occurred_at DESC, a.id DESC LIMIT ?4"
        ))?
        .query_map(
            params![f.domain_id, f.method_key, f.item_id, limit],
            attempt_row,
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct RecallSplit {
    pub total: i64,
    pub success: i64,
}

/// Attempts of one capability dimension. Separate per dimension; never combined into a score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct DimensionSummary {
    pub key: String,
    pub label: String,
    pub description: String,
    pub attempts: i64,
    pub success: i64,
    pub partial: i64,
    pub fail: i64,
    pub immediate: RecallSplit,
    pub delayed: RecallSplit,
    pub last_at: Option<String>,
}

pub fn capability_summary(conn: &Connection, domain_id: &str) -> AppResult<Vec<DimensionSummary>> {
    ensure_domain(conn, domain_id)?;
    let reg = load_valid_registry(conn)?;
    let engine = engine_for_domain(&reg, domain_id)?;
    let mut dims: Vec<_> = reg
        .dimensions
        .iter()
        .filter(|d| d.engine_id == engine.id)
        .chain(
            reg.dimensions
                .iter()
                .filter(|d| d.engine_id == GENERIC_ENGINE && engine.id != GENERIC_ENGINE),
        )
        .collect();
    dims.dedup_by_key(|d| d.key.clone());
    let mut stmt = conn.prepare(
        "SELECT count(*),
                sum(outcome = 'success'), sum(outcome = 'partial'), sum(outcome = 'fail'),
                sum(is_delayed = 0), sum(is_delayed = 0 AND outcome = 'success'),
                sum(is_delayed = 1), sum(is_delayed = 1 AND outcome = 'success'),
                max(occurred_at)
         FROM practice_attempt WHERE domain_id = ?1 AND dimension_key = ?2",
    )?;
    let mut out = Vec::new();
    for d in dims {
        let s = stmt.query_row(params![domain_id, d.key], |r| {
            let n = |i: usize| -> rusqlite::Result<i64> {
                Ok(r.get::<_, Option<i64>>(i)?.unwrap_or(0))
            };
            Ok(DimensionSummary {
                key: d.key.clone(),
                label: d.label.clone(),
                description: d.description.clone(),
                attempts: n(0)?,
                success: n(1)?,
                partial: n(2)?,
                fail: n(3)?,
                immediate: RecallSplit {
                    total: n(4)?,
                    success: n(5)?,
                },
                delayed: RecallSplit {
                    total: n(6)?,
                    success: n(7)?,
                },
                last_at: r.get(8)?,
            })
        })?;
        out.push(s);
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
#[ts(export, export_to = "learn/")]
pub enum PortfolioEntry {
    Card {
        item_id: i64,
        title: String,
        type_label: String,
        text: String,
        created_at: String,
    },
    Production {
        attempt_id: i64,
        method_label: String,
        prompt: String,
        texts: Vec<String>,
        occurred_at: String,
    },
}

impl PortfolioEntry {
    fn at(&self) -> &str {
        match self {
            Self::Card { created_at, .. } => created_at,
            Self::Production { occurred_at, .. } => occurred_at,
        }
    }
}

/// What the user made, newest first: their cards of the engine's portfolio types plus what they
/// wrote, or noted down of what they said, in the engine's practice. The cards that came with the
/// themes are not theirs.
pub fn portfolio(conn: &Connection, domain_id: &str) -> AppResult<Vec<PortfolioEntry>> {
    ensure_domain(conn, domain_id)?;
    let reg = load_valid_registry(conn)?;
    let engine = engine_for_domain(&reg, domain_id)?;
    let types = serde_json::to_string(&engine.portfolio_card_types)?;
    let mut out: Vec<PortfolioEntry> = conn
        .prepare(
            "SELECT i.id, i.title, t.label, i.short_definition, i.explanation, i.created_at
             FROM knowledge_item i JOIN knowledge_card_type t ON t.id = i.card_type_id
             WHERE i.domain_id = ?1 AND i.archived_at IS NULL
               AND t.key IN (SELECT value FROM json_each(?2))
               AND NOT EXISTS (SELECT 1 FROM starter_pack_item s
                 WHERE s.item_id = i.id AND s.linked_existing = 0)
             ORDER BY i.created_at DESC, i.id DESC",
        )?
        .query_map(params![domain_id, types], |r| {
            let short: String = r.get(3)?;
            let long: String = r.get(4)?;
            Ok(PortfolioEntry::Card {
                item_id: r.get(0)?,
                title: r.get(1)?,
                type_label: r.get(2)?,
                text: if long.trim().is_empty() { short } else { long },
                created_at: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let productive: Vec<&str> = reg
        .methods
        .iter()
        .filter(|m| {
            m.engine_id == engine.id
                && matches!(
                    m.interaction,
                    Interaction::MultiResponse | Interaction::Structured | Interaction::Oral
                )
        })
        .map(|m| m.key.as_str())
        .collect();
    let attempts = list_attempts(
        conn,
        &AttemptFilter {
            domain_id: Some(domain_id.to_string()),
            limit: Some(500),
            ..Default::default()
        },
    )?;
    for a in attempts
        .into_iter()
        .filter(|a| productive.contains(&a.method_key.as_str()))
    {
        let mut texts: Vec<String> = a
            .answer
            .responses
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        for v in a.answer.fields.values() {
            match v {
                Value::String(s) if !s.trim().is_empty() => texts.push(s.trim().to_string()),
                Value::Array(items) => texts.extend(
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .filter(|s| !s.trim().is_empty())
                        .map(String::from),
                ),
                _ => {}
            }
        }
        // Of something said aloud only the notes are left.
        if texts.is_empty() && !a.answer.notes.trim().is_empty() {
            texts.push(a.answer.notes.trim().to_string());
        }
        if !texts.is_empty() {
            out.push(PortfolioEntry::Production {
                attempt_id: a.id,
                method_label: a.method_label,
                prompt: a.prompt,
                texts,
                occurred_at: a.occurred_at,
            });
        }
    }
    // Stable: within the same instant each list keeps its own order.
    out.sort_by(|a, b| b.at().cmp(a.at()));
    Ok(out)
}

#[cfg(test)]
#[path = "practice_tests.rs"]
mod tests;
