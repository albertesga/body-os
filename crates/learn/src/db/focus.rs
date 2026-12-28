//! Focus sessions repository: setup, scope by origin, review queue, plan, events (pause, resume,
//! stages), notes, linked cards, completion, detail and history. Time spent is derived from
//! append-only events; demonstrated learning comes from the linked practice attempts.
use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::analytics::{FROM_MEMORY, STANDING};
use super::knowledge::json;
use super::methodology::{engine_for_domain, ensure_domain, load_valid_registry};
use super::practice::{attempt_row, AttemptRecord, ATTEMPT_COLS};
use crate::domain::focus::{
    self as f, check_transition, iso_seconds, plan_stages, recovery_pause_at, summarize, timeline,
    AttemptBrief, DailyPlan, Event, EventKind, FocusResults, Origin, PlanDomain, PlanInput,
    PlannedStage, StageDef, StageRequest, StageState,
};
use crate::domain::methodology::{
    AssessmentKind, EvidenceStrength, Interaction, Registry, GENERIC_ENGINE,
};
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

fn secs(s: &str) -> AppResult<i64> {
    iso_seconds(s).ok_or_else(|| AppError::Internal(format!("fecha no válida: {s}")))
}

fn iso_from_secs(conn: &Connection, s: i64) -> AppResult<String> {
    Ok(conn.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ?1, 'unixepoch')",
        [s],
        |r| r.get(0),
    )?)
}

// ---------- Registry: stages and stage → method map ----------

pub fn load_stages(conn: &Connection) -> AppResult<Vec<StageDef>> {
    Ok(conn
        .prepare("SELECT key, label, description, weight, offers_methods FROM focus_stage ORDER BY sort_order")?
        .query_map([], |r| {
            Ok(StageDef {
                key: r.get(0)?,
                label: r.get(1)?,
                description: r.get(2)?,
                weight: r.get(3)?,
                offers_methods: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?)
}

fn load_stage_map(conn: &Connection) -> AppResult<Vec<(String, String)>> {
    Ok(conn
        .prepare("SELECT stage_key, method_key FROM focus_stage_method ORDER BY stage_key, sort_order, method_key")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?)
}

struct StageRegistry {
    reg: Registry,
    stages: Vec<StageDef>,
    map: Vec<(String, String)>,
}

/// Problems of the stage registry against the methodology registry (empty when valid).
pub fn stage_registry_problems(conn: &Connection) -> AppResult<Vec<String>> {
    let reg = load_valid_registry(conn)?;
    let stages = load_stages(conn)?;
    let map = load_stage_map(conn)?;
    Ok(f::stage_map_problems(&stages, &map, |k| {
        reg.methods
            .iter()
            .find(|m| m.key == k)
            .map(|m| m.interaction)
    }))
}

fn load_stage_registry(conn: &Connection) -> AppResult<StageRegistry> {
    let problems = stage_registry_problems(conn)?;
    if !problems.is_empty() {
        eprintln!("[learn-os] etapas Focus no válidas: {problems:?}");
        return Err(AppError::Internal(
            "El registro de etapas Focus no es válido".into(),
        ));
    }
    Ok(StageRegistry {
        reg: load_valid_registry(conn)?,
        stages: load_stages(conn)?,
        map: load_stage_map(conn)?,
    })
}

impl StageRegistry {
    /// Methods the domain can use in a stage: its engine's first, then the generic engine's.
    fn offered(&self, domain_id: &str, stage: &str) -> AppResult<Vec<String>> {
        let engine = engine_for_domain(&self.reg, domain_id)?;
        let mut own = Vec::new();
        let mut generic = Vec::new();
        for (s, key) in &self.map {
            if s != stage {
                continue;
            }
            if let Some(m) = self.reg.methods.iter().find(|m| &m.key == key) {
                if m.engine_id == engine.id && engine.id != GENERIC_ENGINE {
                    own.push(key.clone());
                } else if m.engine_id == GENERIC_ENGINE {
                    generic.push(key.clone());
                }
            }
        }
        own.extend(generic);
        Ok(own)
    }

    fn method_label(&self, key: &str) -> String {
        self.reg
            .methods
            .iter()
            .find(|m| m.key == key)
            .map(|m| m.label.clone())
            .unwrap_or_default()
    }

    fn stage_label(&self, key: &str) -> String {
        self.stages
            .iter()
            .find(|s| s.key == key)
            .map(|s| s.label.clone())
            .unwrap_or_default()
    }
}

// ---------- Setup ----------

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusMethod")]
pub struct OfferedMethod {
    pub key: String,
    pub label: String,
    pub description: String,
    pub interaction: Interaction,
    pub evidence_strength: EvidenceStrength,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusSetupStage")]
pub struct SetupStage {
    #[serde(flatten)]
    pub def: StageDef,
    pub methods: Vec<OfferedMethod>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct FocusSetup {
    pub domain_id: String,
    pub stages: Vec<SetupStage>,
    pub preset_minutes: Vec<u32>,
    pub min_minutes: u32,
    pub max_minutes: u32,
    pub default_minutes: u32,
    pub due_count: u32,
    pub new_count: u32,
    pub max_new_concepts: u32,
}

const DEFAULT_FOCUS_MINUTES: u32 = 25;
const DEFAULT_MAX_NEW: u32 = 5;

fn focus_default_minutes(conn: &Connection) -> AppResult<u32> {
    Ok(conn
        .query_row(
            "SELECT default_minutes FROM session_preference WHERE session_type = 'focus'",
            [],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(DEFAULT_FOCUS_MINUTES))
}

fn max_new_concepts(conn: &Connection) -> AppResult<u32> {
    Ok(conn
        .query_row(
            "SELECT max_new_concepts FROM learning_budget WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(DEFAULT_MAX_NEW))
}

/// Active cards without any practice or retrieval evidence (optionally: before `before`).
const NO_EVIDENCE: &str = "NOT EXISTS (SELECT 1 FROM knowledge_evidence e WHERE e.item_id = i.id AND (?2 IS NULL OR e.occurred_at < ?2))";

pub(crate) fn count_new(conn: &Connection, domain_id: &str) -> AppResult<u32> {
    Ok(conn.query_row(
        &format!("SELECT count(*) FROM knowledge_item i WHERE i.domain_id = ?1 AND i.archived_at IS NULL AND {NO_EVIDENCE}"),
        params![domain_id, Option::<String>::None],
        |r| r.get(0),
    )?)
}

pub fn get_setup(conn: &Connection, domain_id: &str) -> AppResult<FocusSetup> {
    ensure_domain(conn, domain_id)?;
    let sr = load_stage_registry(conn)?;
    let mut stages = Vec::new();
    for def in &sr.stages {
        let methods = sr
            .offered(domain_id, &def.key)?
            .into_iter()
            .filter_map(|k| sr.reg.methods.iter().find(|m| m.key == k))
            .map(|m| OfferedMethod {
                key: m.key.clone(),
                label: m.label.clone(),
                description: m.description.clone(),
                interaction: m.interaction,
                evidence_strength: m.evidence_strength,
            })
            .collect();
        stages.push(SetupStage {
            def: def.clone(),
            methods,
        });
    }
    Ok(FocusSetup {
        domain_id: domain_id.into(),
        stages,
        preset_minutes: f::PRESET_MINUTES.to_vec(),
        min_minutes: f::MIN_MINUTES,
        max_minutes: f::MAX_MINUTES,
        default_minutes: focus_default_minutes(conn)?.clamp(f::MIN_MINUTES, f::MAX_MINUTES),
        due_count: review_queue(conn, domain_id)?.len() as u32,
        new_count: count_new(conn, domain_id)?,
        max_new_concepts: max_new_concepts(conn)?,
    })
}

// ---------- Review queue and scope ----------

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ReviewQueueItem {
    pub id: i64,
    pub title: String,
    pub type_label: String,
    pub next_review_at: String,
}

/// Cards with something to review now: the review engine's queue (questions due or new within the
/// day's limits), plus cards with a hand-set date and no FSRS question. Most urgent first.
pub fn review_queue(conn: &Connection, domain_id: &str) -> AppResult<Vec<ReviewQueueItem>> {
    Ok(
        crate::db::review::due_cards(conn, domain_id, f::MAX_SCOPE_ITEMS)?
            .into_iter()
            .map(|(id, title, type_label, next_review_at)| ReviewQueueItem {
                id,
                title,
                type_label,
                next_review_at,
            })
            .collect(),
    )
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct FocusStartInput {
    pub domain_id: String,
    pub origin: String,
    #[serde(default)]
    pub topic_id: Option<i64>,
    #[serde(default)]
    pub item_id: Option<i64>,
    #[serde(default)]
    pub objective: String,
    pub planned_minutes: u32,
    pub stages: Vec<StageRequest>,
}

struct ResolvedStart {
    origin: Origin,
    topic_id: Option<i64>,
    item_id: Option<i64>,
    objective: String,
    scope: Vec<i64>,
    plan: Vec<PlannedStage>,
}

/// Starter-path cards first (see `starter_pack::order_join`), then the rest by age.
pub(crate) const PATH_ORDER: &str = "sp.pos IS NULL, sp.pos, i.id";

pub(crate) fn domain_item_ids(conn: &Connection, domain_id: &str) -> AppResult<Vec<i64>> {
    let join = super::starter_pack::order_join(conn, domain_id)?;
    Ok(conn
        .prepare(&format!(
            "SELECT i.id FROM knowledge_item i {join}
             WHERE i.domain_id = ?1 AND i.archived_at IS NULL ORDER BY {PATH_ORDER} LIMIT ?2"
        ))?
        .query_map(params![domain_id, f::MAX_SCOPE_ITEMS as i64], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?)
}

fn topic_item_ids(conn: &Connection, domain_id: &str, topic_id: i64) -> AppResult<Vec<i64>> {
    let topic_domain: Option<Option<String>> = conn
        .query_row(
            "SELECT domain_id FROM knowledge_topic WHERE id = ?1",
            [topic_id],
            |r| r.get(0),
        )
        .optional()?;
    match topic_domain {
        None => return Err(AppError::NotFound("El tema no existe".into())),
        Some(Some(d)) if d != domain_id => {
            return Err(invalid("topicId", "Ese tema es de otro dominio"))
        }
        _ => {}
    }
    let join = super::starter_pack::order_join(conn, domain_id)?;
    Ok(conn
        .prepare(
            &format!("WITH RECURSIVE sub(id) AS (SELECT ?2 UNION SELECT kt.id FROM knowledge_topic kt JOIN sub ON kt.parent_id = sub.id)
             SELECT i.id FROM knowledge_item i {join}
             WHERE i.id IN (SELECT it.item_id FROM knowledge_item_topic it WHERE it.topic_id IN (SELECT id FROM sub))
               AND i.domain_id = ?1 AND i.archived_at IS NULL
             ORDER BY {PATH_ORDER} LIMIT ?3"),
        )?
        .query_map(params![domain_id, topic_id, f::MAX_SCOPE_ITEMS as i64], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?)
}

fn resolve_start(conn: &Connection, input: &FocusStartInput) -> AppResult<ResolvedStart> {
    ensure_domain(conn, &input.domain_id)?;
    let origin =
        Origin::parse(&input.origin).ok_or_else(|| invalid("origin", "Origen no válido"))?;
    let objective = input.objective.trim().to_string();
    if objective.chars().count() > f::OBJECTIVE_MAX {
        return Err(invalid("objective", "El objetivo es demasiado largo"));
    }
    let mut topic_id = None;
    let mut item_id = None;
    let scope = match origin {
        Origin::Domain | Origin::DailyPlan => domain_item_ids(conn, &input.domain_id)?,
        Origin::Objective => {
            if objective.is_empty() {
                return Err(invalid("objective", "Escribe el objetivo de la sesión"));
            }
            match input.topic_id {
                Some(t) => {
                    topic_id = Some(t);
                    topic_item_ids(conn, &input.domain_id, t)?
                }
                None => domain_item_ids(conn, &input.domain_id)?,
            }
        }
        Origin::Topic => {
            let t = input
                .topic_id
                .ok_or_else(|| invalid("topicId", "Elige un tema"))?;
            topic_id = Some(t);
            topic_item_ids(conn, &input.domain_id, t)?
        }
        Origin::Card => {
            let id = input
                .item_id
                .ok_or_else(|| invalid("itemId", "Elige una tarjeta"))?;
            let d: Option<(String, Option<String>)> = conn
                .query_row(
                    "SELECT domain_id, archived_at FROM knowledge_item WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            match d {
                None => return Err(AppError::NotFound("La tarjeta no existe".into())),
                Some((dom, _)) if dom != input.domain_id => {
                    return Err(invalid("itemId", "La tarjeta es de otro dominio"))
                }
                Some((_, Some(_))) => return Err(invalid("itemId", "La tarjeta está archivada")),
                _ => {}
            }
            item_id = Some(id);
            vec![id]
        }
        Origin::ReviewQueue => {
            let q: Vec<i64> = review_queue(conn, &input.domain_id)?
                .into_iter()
                .map(|r| r.id)
                .collect();
            if q.is_empty() {
                return Err(invalid("origin", "No hay repasos vencidos en este dominio"));
            }
            q
        }
    };
    let sr = load_stage_registry(conn)?;
    let mut offered: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for s in &sr.stages {
        offered.insert(s.key.clone(), sr.offered(&input.domain_id, &s.key)?);
    }
    let plan = plan_stages(input.planned_minutes, &input.stages, &sr.stages, |k| {
        offered.get(k).cloned().unwrap_or_default()
    })
    .map_err(AppError::issues)?;
    Ok(ResolvedStart {
        origin,
        topic_id,
        item_id,
        objective,
        scope,
        plan,
    })
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusPreviewStage")]
pub struct PlanPreviewStage {
    #[serde(flatten)]
    pub stage: PlannedStage,
    pub label: String,
    pub method_label: Option<String>,
}

pub fn preview_plan(
    conn: &Connection,
    input: &FocusStartInput,
) -> AppResult<Vec<PlanPreviewStage>> {
    let r = resolve_start(conn, input)?;
    let sr = load_stage_registry(conn)?;
    Ok(r.plan
        .into_iter()
        .map(|s| PlanPreviewStage {
            label: sr.stage_label(&s.stage),
            method_label: s.method_key.as_deref().map(|k| sr.method_label(k)),
            stage: s,
        })
        .collect())
}

pub(crate) fn open_session_id(conn: &Connection) -> AppResult<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM focus_session WHERE status IN ('active', 'paused')",
            [],
            |r| r.get(0),
        )
        .optional()?)
}

fn insert_event(
    tx: &Transaction,
    session_id: i64,
    kind: EventKind,
    position: Option<u32>,
    at: &str,
) -> AppResult<()> {
    tx.execute(
        "INSERT INTO focus_session_event (session_id, kind, position, at) VALUES (?1, ?2, ?3, ?4)",
        params![session_id, kind.as_str(), position, at],
    )?;
    Ok(())
}

pub fn start_session(
    conn: &mut Connection,
    input: &FocusStartInput,
) -> AppResult<FocusSessionDetail> {
    if open_session_id(conn)?.is_some() {
        return Err(AppError::Conflict(
            "Ya tienes una sesión de estudio abierta: reanúdala o termínala antes de empezar otra"
                .into(),
        ));
    }
    let r = resolve_start(conn, input)?;
    let tx = conn.transaction()?;
    let at = now(&tx)?;
    tx.execute(
        "INSERT INTO focus_session (domain_id, origin, topic_id, item_id, objective, planned_minutes,
            scope_item_ids_json, status, started_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'active', ?8)",
        params![
            input.domain_id,
            r.origin.as_str(),
            r.topic_id,
            r.item_id,
            r.objective,
            input.planned_minutes,
            serde_json::to_string(&r.scope)?,
            at,
        ],
    )?;
    let id = tx.last_insert_rowid();
    for s in &r.plan {
        tx.execute(
            "INSERT INTO focus_session_stage (session_id, position, stage_key, method_key, planned_minutes)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, s.position, s.stage, s.method_key, s.minutes],
        )?;
    }
    insert_event(&tx, id, EventKind::Start, None, &at)?;
    insert_event(&tx, id, EventKind::StageStart, Some(0), &at)?;
    tx.commit()?;
    get_session(conn, id)
}

// ---------- Session state ----------

struct SessionRow {
    id: i64,
    domain_id: String,
    domain_name: String,
    origin: String,
    topic_id: Option<i64>,
    topic_name: Option<String>,
    item_id: Option<i64>,
    item_title: Option<String>,
    objective: String,
    planned_minutes: u32,
    scope: Vec<i64>,
    status: String,
    notes: String,
    difficulties: String,
    reflection: String,
    confidence: Option<u8>,
    active_seconds: Option<i64>,
    started_at: String,
    ended_at: Option<String>,
}

fn load_row(conn: &Connection, id: i64) -> AppResult<SessionRow> {
    conn.query_row(
        "SELECT s.id, s.domain_id, d.name, s.origin, s.topic_id, t.name, s.item_id, i.title, s.objective,
                s.planned_minutes, s.scope_item_ids_json, s.status, s.notes, s.difficulties, s.reflection,
                s.confidence, s.active_seconds, s.started_at, s.ended_at
         FROM focus_session s JOIN learning_domain d ON d.id = s.domain_id
         LEFT JOIN knowledge_topic t ON t.id = s.topic_id
         LEFT JOIN knowledge_item i ON i.id = s.item_id
         WHERE s.id = ?1",
        [id],
        |r| {
            Ok(SessionRow {
                id: r.get(0)?,
                domain_id: r.get(1)?,
                domain_name: r.get(2)?,
                origin: r.get(3)?,
                topic_id: r.get(4)?,
                topic_name: r.get(5)?,
                item_id: r.get(6)?,
                item_title: r.get(7)?,
                objective: r.get(8)?,
                planned_minutes: r.get(9)?,
                scope: json(r.get(10)?)?,
                status: r.get(11)?,
                notes: r.get(12)?,
                difficulties: r.get(13)?,
                reflection: r.get(14)?,
                confidence: r.get(15)?,
                active_seconds: r.get(16)?,
                started_at: r.get(17)?,
                ended_at: r.get(18)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("La sesión no existe".into()))
}

fn load_events(conn: &Connection, id: i64) -> AppResult<Vec<Event>> {
    let rows: Vec<(String, Option<u32>, String)> = conn
        .prepare(
            "SELECT kind, position, at FROM focus_session_event WHERE session_id = ?1 ORDER BY id",
        )?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(k, p, at)| {
            Ok(Event {
                kind: EventKind::parse(&k)
                    .ok_or_else(|| AppError::Internal(format!("evento desconocido {k}")))?,
                position: p,
                at: secs(&at)?,
            })
        })
        .collect()
}

fn stage_count(conn: &Connection, id: i64) -> AppResult<usize> {
    Ok(conn.query_row(
        "SELECT count(*) FROM focus_session_stage WHERE session_id = ?1",
        [id],
        |r| r.get::<_, i64>(0),
    )? as usize)
}

/// Scope of an open session, for exercise generation (checks the domain).
pub fn open_session_scope(conn: &Connection, id: i64, domain_id: &str) -> AppResult<Vec<i64>> {
    let s = load_row(conn, id)?;
    if s.domain_id != domain_id {
        return Err(invalid("focusSessionId", "La sesión es de otro dominio"));
    }
    if s.status == "completed" {
        return Err(AppError::Conflict("La sesión ya está terminada".into()));
    }
    Ok(s.scope)
}

/// An attempt can be linked only to a running session of the same domain and one of its stages.
pub fn ensure_running(
    conn: &Connection,
    id: i64,
    domain_id: &str,
    stage_position: Option<u32>,
) -> AppResult<()> {
    let s = load_row(conn, id)?;
    if s.domain_id != domain_id {
        return Err(invalid("focusSessionId", "La sesión es de otro dominio"));
    }
    if stage_position.is_some_and(|p| p as usize >= stage_count(conn, id).unwrap_or(0)) {
        return Err(invalid("stagePosition", "Etapa no válida"));
    }
    match s.status.as_str() {
        "active" => Ok(()),
        "paused" => Err(AppError::Conflict(
            "La sesión está en pausa: reanúdala para guardar el intento".into(),
        )),
        _ => Err(AppError::Conflict("La sesión ya está terminada".into())),
    }
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusEventInput")]
pub struct EventInput {
    pub session_id: i64,
    pub kind: String,
    #[serde(default)]
    pub position: Option<u32>,
}

pub fn record_event(conn: &mut Connection, input: &EventInput) -> AppResult<FocusSessionDetail> {
    let kind = EventKind::parse(&input.kind).ok_or_else(|| invalid("kind", "Evento no válido"))?;
    load_row(conn, input.session_id)?;
    if recover_if_idle(conn, input.session_id)? && kind == EventKind::Pause {
        // Already paused at the end of the last activity.
        return get_session(conn, input.session_id);
    }
    let s = load_row(conn, input.session_id)?;
    let n = stage_count(conn, s.id)?;
    let events = load_events(conn, s.id)?;
    let tx = conn.transaction()?;
    let at = now(&tx)?;
    let t = timeline(&events, n, secs(&at)?);
    check_transition(&s.status, &t, kind, input.position, n).map_err(AppError::Conflict)?;
    insert_event(&tx, s.id, kind, input.position, &at)?;
    match kind {
        EventKind::Pause => {
            tx.execute(
                "UPDATE focus_session SET status = 'paused' WHERE id = ?1",
                [s.id],
            )?;
        }
        EventKind::Resume => {
            tx.execute(
                "UPDATE focus_session SET status = 'active' WHERE id = ?1",
                [s.id],
            )?;
        }
        EventKind::StageComplete | EventKind::StageSkip if s.status == "active" => {
            // Finishing the current stage moves on to the next pending one.
            let was_current = input.position.is_some() && input.position == t.current;
            if was_current {
                let next = t
                    .stage_states
                    .iter()
                    .enumerate()
                    .find(|(i, st)| {
                        Some(*i as u32) != input.position && **st == StageState::Pending
                    })
                    .map(|(i, _)| i as u32);
                if let Some(p) = next {
                    insert_event(&tx, s.id, EventKind::StageStart, Some(p), &at)?;
                }
            }
        }
        _ => {}
    }
    tx.commit()?;
    get_session(conn, s.id)
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusNotesInput")]
pub struct NotesInput {
    pub session_id: i64,
    pub notes: String,
}

pub fn save_notes(conn: &Connection, input: &NotesInput) -> AppResult<()> {
    let s = load_row(conn, input.session_id)?;
    if s.status == "completed" {
        return Err(AppError::Conflict("La sesión ya está terminada".into()));
    }
    if input.notes.chars().count() > f::NOTES_MAX {
        return Err(invalid("notes", "Las notas son demasiado largas"));
    }
    conn.execute(
        "UPDATE focus_session SET notes = ?2 WHERE id = ?1",
        params![s.id, input.notes],
    )?;
    Ok(())
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusMarkInput")]
pub struct MarkItemInput {
    pub session_id: i64,
    pub item_id: i64,
    pub role: String,
}

pub fn mark_item(conn: &Connection, input: &MarkItemInput) -> AppResult<()> {
    let s = load_row(conn, input.session_id)?;
    if s.status == "completed" {
        return Err(AppError::Conflict("La sesión ya está terminada".into()));
    }
    if input.role != "studied" && input.role != "created" {
        return Err(invalid("role", "Rol no válido"));
    }
    let item: Option<(String, String)> = conn
        .query_row(
            "SELECT domain_id, created_at FROM knowledge_item WHERE id = ?1",
            [input.item_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((domain, created_at)) = item else {
        return Err(AppError::NotFound("La tarjeta no existe".into()));
    };
    if domain != s.domain_id {
        return Err(invalid("itemId", "La tarjeta es de otro dominio"));
    }
    if input.role == "created" && created_at < s.started_at {
        return Err(invalid("itemId", "La tarjeta no se creó durante la sesión"));
    }
    let at = now(conn)?;
    conn.execute(
        "INSERT OR IGNORE INTO focus_session_item (session_id, item_id, role, at) VALUES (?1, ?2, ?3, ?4)",
        params![s.id, input.item_id, input.role, at],
    )?;
    // A card created in the session can be practised in its later stages.
    if input.role == "created" && !s.scope.contains(&input.item_id) {
        let mut scope = s.scope.clone();
        scope.push(input.item_id);
        conn.execute(
            "UPDATE focus_session SET scope_item_ids_json = ?2 WHERE id = ?1",
            params![s.id, serde_json::to_string(&scope)?],
        )?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusScopeItem")]
pub struct ScopeItem {
    pub id: i64,
    pub title: String,
    pub type_label: String,
    pub short_definition: String,
    pub is_new: bool,
    pub studied: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusScopeItems")]
pub struct ScopeItems {
    /// New cards (no evidence before the session), limited to the profile's max per session.
    pub new_items: Vec<ScopeItem>,
    pub new_total: u32,
    pub max_new_concepts: u32,
    /// The rest of the scope (already practised), up to 50.
    pub other_items: Vec<ScopeItem>,
}

pub fn scope_items(conn: &Connection, session_id: i64) -> AppResult<ScopeItems> {
    let s = load_row(conn, session_id)?;
    let max_new = max_new_concepts(conn)?;
    let studied: BTreeSet<i64> = conn
        .prepare(
            "SELECT item_id FROM focus_session_item WHERE session_id = ?1 AND role = 'studied'",
        )?
        .query_map([s.id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut stmt = conn.prepare(&format!(
        "SELECT i.id, i.title, t.label, i.short_definition, {NO_EVIDENCE}
         FROM knowledge_item i JOIN knowledge_card_type t ON t.id = i.card_type_id
         WHERE i.id = ?1 AND i.archived_at IS NULL"
    ))?;
    let mut new_items = Vec::new();
    let mut other_items = Vec::new();
    let mut new_total = 0u32;
    for id in &s.scope {
        let Some(item) = stmt
            .query_row(params![id, s.started_at], |r| {
                Ok(ScopeItem {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    type_label: r.get(2)?,
                    short_definition: r.get(3)?,
                    is_new: r.get(4)?,
                    studied: studied.contains(id),
                })
            })
            .optional()?
        else {
            continue;
        };
        if item.is_new {
            new_total += 1;
            if new_items.len() < max_new as usize {
                new_items.push(item);
            }
        } else if other_items.len() < 50 {
            other_items.push(item);
        }
    }
    Ok(ScopeItems {
        new_items,
        new_total,
        max_new_concepts: max_new,
        other_items,
    })
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusCompleteInput")]
pub struct CompleteInput {
    pub session_id: i64,
    #[serde(default)]
    pub difficulties: String,
    #[serde(default)]
    pub reflection: String,
    #[serde(default)]
    pub confidence: Option<u8>,
}

pub fn complete_session(
    conn: &mut Connection,
    input: &CompleteInput,
) -> AppResult<FocusSessionDetail> {
    load_row(conn, input.session_id)?;
    recover_if_idle(conn, input.session_id)?;
    let s = load_row(conn, input.session_id)?;
    if s.status == "completed" {
        return Err(AppError::Conflict("La sesión ya está terminada".into()));
    }
    let mut issues = Vec::new();
    if input.confidence.is_some_and(|c| !(1..=5).contains(&c)) {
        issues.push(Issue::new("confidence", "La confianza va de 1 a 5"));
    }
    for (path, v) in [
        ("difficulties", &input.difficulties),
        ("reflection", &input.reflection),
    ] {
        if v.chars().count() > f::REFLECTION_MAX {
            issues.push(Issue::new(path, "El texto es demasiado largo"));
        }
    }
    if !issues.is_empty() {
        return Err(AppError::issues(issues));
    }
    let n = stage_count(conn, s.id)?;
    let mut events = load_events(conn, s.id)?;
    let tx = conn.transaction()?;
    let at = now(&tx)?;
    let at_s = secs(&at)?;
    insert_event(&tx, s.id, EventKind::Complete, None, &at)?;
    events.push(Event {
        kind: EventKind::Complete,
        position: None,
        at: at_s,
    });
    let t = timeline(&events, n, at_s);
    tx.execute(
        "UPDATE focus_session SET status = 'completed', ended_at = ?2, active_seconds = ?3,
            difficulties = ?4, reflection = ?5, confidence = ?6
         WHERE id = ?1",
        params![
            s.id,
            at,
            t.active_seconds,
            input.difficulties.trim(),
            input.reflection.trim(),
            input.confidence,
        ],
    )?;
    tx.commit()?;
    get_session(conn, s.id)
}

/// Pauses an interrupted session (app closed or computer asleep while it ran; see
/// `domain::focus::recovery_pause_at`). Returns true if it did.
fn recover_if_idle(conn: &mut Connection, id: i64) -> AppResult<bool> {
    let s = load_row(conn, id)?;
    if s.status != "active" {
        return Ok(false);
    }
    let n = stage_count(conn, id)?;
    let events = load_events(conn, id)?;
    let last_activity = last_activity(conn, id)?;
    let now_s = secs(&now(conn)?)?;
    let Some(at) = recovery_pause_at(&events, n, s.planned_minutes, last_activity, now_s) else {
        return Ok(false);
    };
    pause_at(conn, id, at)?;
    Ok(true)
}

/// Last answer or card of a session, if there is any.
fn last_activity(conn: &Connection, id: i64) -> AppResult<Option<i64>> {
    let at: Option<String> = conn.query_row(
        "SELECT max(at) FROM (
           SELECT a.occurred_at AS at FROM practice_attempt a JOIN focus_session_attempt fa ON fa.attempt_id = a.id WHERE fa.session_id = ?1
           UNION ALL SELECT reviewed_at FROM review_log WHERE focus_session_id = ?1
           UNION ALL SELECT at FROM focus_session_item WHERE session_id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    Ok(at.as_deref().and_then(iso_seconds))
}

fn pause_at(conn: &mut Connection, id: i64, at: i64) -> AppResult<()> {
    let tx = conn.transaction()?;
    let at = iso_from_secs(&tx, at)?;
    insert_event(&tx, id, EventKind::AutoPause, None, &at)?;
    tx.execute(
        "UPDATE focus_session SET status = 'paused' WHERE id = ?1",
        [id],
    )?;
    tx.commit()?;
    Ok(())
}

/// Stops the clock of a session nobody is in any more at its last answer.
pub(crate) fn pause_at_last_activity(conn: &mut Connection, id: i64) -> AppResult<()> {
    let s = load_row(conn, id)?;
    if s.status != "active" {
        return Ok(());
    }
    let last_event = load_events(conn, id)?.iter().map(|e| e.at).max();
    let at = last_event.max(last_activity(conn, id)?);
    match at {
        Some(at) => pause_at(conn, id, at),
        None => Ok(()),
    }
}

/// Whether the open session is one of the daily ones, that end by themselves.
pub fn open_is_guided(conn: &Connection) -> AppResult<bool> {
    match open_session_id(conn)? {
        Some(id) => super::lesson::is_guided(conn, id),
        None => Ok(false),
    }
}

/// The open session, if any. An interrupted session is paused first.
pub fn get_open_session(conn: &mut Connection) -> AppResult<Option<FocusSessionDetail>> {
    let Some(id) = open_session_id(conn)? else {
        return Ok(None);
    };
    recover_if_idle(conn, id)?;
    get_session(conn, id).map(Some)
}

// ---------- Detail, results and history ----------

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusStage")]
pub struct SessionStage {
    pub position: u32,
    pub stage: String,
    pub label: String,
    pub method_key: Option<String>,
    pub method_label: Option<String>,
    pub planned_minutes: u32,
    pub state: StageState,
    pub active_seconds: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusItemRef")]
pub struct ItemRef {
    pub id: i64,
    pub title: String,
    pub type_label: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusAttempt")]
pub struct SessionAttempt {
    #[serde(flatten)]
    pub attempt: AttemptRecord,
    pub stage_position: Option<u32>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct FocusSessionDetail {
    pub id: i64,
    pub domain_id: String,
    pub domain_name: String,
    pub origin: String,
    pub topic_id: Option<i64>,
    pub topic_name: Option<String>,
    pub item_id: Option<i64>,
    pub item_title: Option<String>,
    pub objective: String,
    pub planned_minutes: u32,
    pub status: String,
    pub notes: String,
    pub difficulties: String,
    pub reflection: String,
    pub confidence: Option<u8>,
    pub started_at: String,
    pub ended_at: Option<String>,
    /// Time spent (pauses excluded), at `computed_at`.
    pub active_seconds: i64,
    pub running: bool,
    pub computed_at: String,
    pub current_position: Option<u32>,
    pub stages: Vec<SessionStage>,
    pub scope_count: u32,
    /// Module of the path, when it is a workshop session.
    pub workshop: Option<String>,
    pub attempts: Vec<SessionAttempt>,
    pub studied: Vec<ItemRef>,
    pub created: Vec<ItemRef>,
    /// Cards touched by the session (attempts, studied, created).
    pub concepts: Vec<ItemRef>,
    /// Of those, the ones without evidence before the session or created in it.
    pub new_concepts: Vec<ItemRef>,
    pub results: FocusResults,
}

fn item_refs(conn: &Connection, ids: &[i64]) -> AppResult<Vec<ItemRef>> {
    let mut stmt = conn.prepare(
        "SELECT i.id, i.title, t.label FROM knowledge_item i JOIN knowledge_card_type t ON t.id = i.card_type_id WHERE i.id = ?1",
    )?;
    let mut out = Vec::new();
    for id in ids {
        if let Some(r) = stmt
            .query_row([id], |r| {
                Ok(ItemRef {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    type_label: r.get(2)?,
                })
            })
            .optional()?
        {
            out.push(r);
        }
    }
    Ok(out)
}

fn session_items(conn: &Connection, id: i64, role: &str) -> AppResult<Vec<i64>> {
    Ok(conn
        .prepare("SELECT item_id FROM focus_session_item WHERE session_id = ?1 AND role = ?2 ORDER BY at, item_id")?
        .query_map(params![id, role], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?)
}

fn session_attempts(conn: &Connection, id: i64) -> AppResult<Vec<SessionAttempt>> {
    Ok(conn
        .prepare(&format!(
            "SELECT {ATTEMPT_COLS}, fa.position FROM practice_attempt a
             JOIN practice_method m ON m.key = a.method_key
             JOIN focus_session_attempt fa ON fa.attempt_id = a.id
             WHERE fa.session_id = ?1 ORDER BY a.occurred_at, a.id"
        ))?
        .query_map([id], |r| {
            Ok(SessionAttempt {
                attempt: attempt_row(r)?,
                stage_position: r.get(14)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?)
}

fn briefs(reg: &Registry, attempts: &[SessionAttempt]) -> Vec<AttemptBrief> {
    attempts
        .iter()
        .filter_map(|a| {
            let a = &a.attempt;
            let m = reg.methods.iter().find(|m| m.key == a.method_key)?;
            Some(AttemptBrief {
                interaction: m.interaction,
                outcome: a.outcome.map(|o| {
                    match o {
                        crate::domain::knowledge_status::RetrievalOutcome::Success => "success",
                        crate::domain::knowledge_status::RetrievalOutcome::Partial => "partial",
                        crate::domain::knowledge_status::RetrievalOutcome::Fail => "fail",
                    }
                    .to_string()
                }),
                is_delayed: a.is_delayed,
                dimension_key: a.dimension_key.clone(),
                dimension_label: reg
                    .dimensions
                    .iter()
                    .find(|d| d.key == a.dimension_key)
                    .map(|d| d.label.clone())
                    .unwrap_or_else(|| a.dimension_key.clone()),
                item_ids: a.item_ids.clone(),
                rubric: reg
                    .assessments
                    .iter()
                    .any(|x| x.key == m.assessment_key && x.kind == AssessmentKind::Rubric),
            })
        })
        .collect()
}

/// Guided sessions save their questions as reviews, not as practice attempts.
fn add_guided_answers(conn: &Connection, id: i64, r: &mut FocusResults) -> AppResult<()> {
    let sql = format!(
        "SELECT count(*), ifnull(sum(l.outcome = 'success'), 0), ifnull(sum(l.outcome = 'partial'), 0),
                ifnull(sum(l.outcome = 'fail'), 0),
                ifnull(sum(l.outcome = 'success' AND l.elapsed_days >= 1 AND {FROM_MEMORY}), 0)
         FROM review_log l WHERE l.focus_session_id = ?1 AND {STANDING}"
    );
    let n: [u32; 5] = conn.query_row(&sql, [id], |r| {
        Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?])
    })?;
    r.reviews_completed += n[0];
    r.reviews_success += n[1];
    r.reviews_partial += n[2];
    r.reviews_fail += n[3];
    r.delayed_reviews_success += n[4];
    Ok(())
}

pub fn get_session(conn: &Connection, id: i64) -> AppResult<FocusSessionDetail> {
    let sr = load_stage_registry(conn)?;
    session_detail(conn, &sr, id)
}

fn session_detail(conn: &Connection, sr: &StageRegistry, id: i64) -> AppResult<FocusSessionDetail> {
    let s = load_row(conn, id)?;
    let plan: Vec<(u32, String, Option<String>, u32)> = conn
        .prepare("SELECT position, stage_key, method_key, planned_minutes FROM focus_session_stage WHERE session_id = ?1 ORDER BY position")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    let events = load_events(conn, id)?;
    let computed_at = now(conn)?;
    let t = timeline(&events, plan.len(), secs(&computed_at)?);
    let stages = plan
        .into_iter()
        .map(|(pos, key, method, minutes)| SessionStage {
            position: pos,
            label: sr.stage_label(&key),
            method_label: method.as_deref().map(|k| sr.method_label(k)),
            stage: key,
            method_key: method,
            planned_minutes: minutes,
            state: t
                .stage_states
                .get(pos as usize)
                .copied()
                .unwrap_or(StageState::Pending),
            active_seconds: t.stage_seconds.get(pos as usize).copied().unwrap_or(0),
        })
        .collect();
    let attempts = session_attempts(conn, id)?;
    let b = briefs(&sr.reg, &attempts);
    let mut results = summarize(&b);
    if super::lesson::is_guided(conn, id)? {
        add_guided_answers(conn, id, &mut results)?;
    }
    let studied_ids = session_items(conn, id, "studied")?;
    let created_ids = session_items(conn, id, "created")?;
    let touched = f::touched_items(&b, &studied_ids, &created_ids);
    let mut had_before = conn.prepare(
        "SELECT EXISTS (SELECT 1 FROM knowledge_evidence WHERE item_id = ?1 AND occurred_at < ?2)",
    )?;
    let mut new_ids = Vec::new();
    for item in &touched {
        let before: bool = had_before.query_row(params![item, s.started_at], |r| r.get(0))?;
        if created_ids.contains(item) || !before {
            new_ids.push(*item);
        }
    }
    let workshop = super::workshop::module_of(&s.domain_id, &s.objective);
    Ok(FocusSessionDetail {
        id: s.id,
        domain_id: s.domain_id,
        domain_name: s.domain_name,
        origin: s.origin,
        topic_id: s.topic_id,
        topic_name: s.topic_name,
        item_id: s.item_id,
        item_title: s.item_title,
        objective: s.objective,
        planned_minutes: s.planned_minutes,
        notes: s.notes,
        difficulties: s.difficulties,
        reflection: s.reflection,
        confidence: s.confidence,
        started_at: s.started_at,
        ended_at: s.ended_at,
        active_seconds: s.active_seconds.unwrap_or(t.active_seconds),
        running: s.status == "active" && t.running,
        status: s.status,
        computed_at,
        current_position: t.current,
        stages,
        scope_count: s.scope.len() as u32,
        workshop,
        results,
        attempts,
        studied: item_refs(conn, &studied_ids)?,
        created: item_refs(conn, &created_ids)?,
        concepts: item_refs(conn, &touched)?,
        new_concepts: item_refs(conn, &new_ids)?,
    })
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct FocusSessionSummary {
    pub id: i64,
    pub domain_id: String,
    pub domain_name: String,
    pub origin: String,
    pub topic_name: Option<String>,
    pub item_title: Option<String>,
    pub objective: String,
    pub status: String,
    pub planned_minutes: u32,
    pub active_seconds: i64,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub stages_done: u32,
    pub stages_total: u32,
    pub new_concepts: u32,
    pub confidence: Option<u8>,
    pub results: FocusResults,
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusSessionFilter")]
pub struct SessionFilter {
    #[serde(default)]
    pub domain_id: Option<String>,
    #[serde(default)]
    pub limit: Option<u32>,
}

/// History, most recent first.
pub fn list_sessions(
    conn: &Connection,
    filter: &SessionFilter,
) -> AppResult<Vec<FocusSessionSummary>> {
    let limit = filter.limit.unwrap_or(50).clamp(1, 200);
    let ids: Vec<i64> = conn
        .prepare(
            "SELECT id FROM focus_session WHERE (?1 IS NULL OR domain_id = ?1)
             ORDER BY started_at DESC, id DESC LIMIT ?2",
        )?
        .query_map(params![filter.domain_id, limit], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let sr = load_stage_registry(conn)?;
    ids.into_iter()
        .map(|id| {
            let d = session_detail(conn, &sr, id)?;
            Ok(FocusSessionSummary {
                id: d.id,
                stages_done: d
                    .stages
                    .iter()
                    .filter(|s| s.state == StageState::Done)
                    .count() as u32,
                stages_total: d.stages.len() as u32,
                new_concepts: d.new_concepts.len() as u32,
                domain_id: d.domain_id,
                domain_name: d.domain_name,
                origin: d.origin,
                topic_name: d.topic_name,
                item_title: d.item_title,
                objective: d.objective,
                status: d.status,
                planned_minutes: d.planned_minutes,
                active_seconds: d.active_seconds,
                started_at: d.started_at,
                ended_at: d.ended_at,
                confidence: d.confidence,
                results: d.results,
            })
        })
        .collect()
}

// ---------- Daily plan ----------

/// Gathers the profile and history (local calendar: today and the ISO week) and applies
/// `domain::focus::daily_plan`.
pub fn daily_plan(conn: &Connection) -> AppResult<DailyPlan> {
    let completed: Option<String> = conn
        .query_row(
            "SELECT onboarding_completed_at FROM user_profile WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let (week_start, weekday): (String, i64) = conn.query_row(
        "SELECT date('now', 'localtime', 'weekday 0', '-6 days'), (CAST(strftime('%w', 'now', 'localtime') AS INTEGER) + 6) % 7",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let spent: BTreeMap<String, i64> = conn
        .prepare(
            "SELECT domain_id, sum(active_seconds) FROM (
                 SELECT domain_id, active_seconds, started_at FROM focus_session WHERE status = 'completed'
                 UNION ALL
                 SELECT domain_id, active_seconds, started_at FROM video_session WHERE status = 'completed')
             WHERE date(started_at, 'localtime') >= ?1 GROUP BY domain_id",
        )?
        .query_map([&week_start], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let spent_today: i64 = conn.query_row(
        "SELECT ifnull(sum(active_seconds), 0) FROM (
             SELECT active_seconds, started_at FROM focus_session WHERE status = 'completed'
             UNION ALL
             SELECT active_seconds, started_at FROM video_session WHERE status = 'completed')
         WHERE date(started_at, 'localtime') = date('now', 'localtime')",
        [],
        |r| r.get(0),
    )?;
    let configs: Vec<(String, String, u32, Option<u32>)> = conn
        .prepare(
            "SELECT c.domain_id, d.name, c.weekly_minutes, c.priority_rank
             FROM user_domain_config c JOIN learning_domain d ON d.id = c.domain_id
             WHERE c.is_selected = 1 ORDER BY c.domain_id",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut domains = Vec::new();
    for (id, name, weekly, rank) in configs {
        domains.push(PlanDomain {
            spent_week_seconds: spent.get(&id).copied().unwrap_or(0),
            due_count: review_queue(conn, &id)?.len() as u32,
            new_count: count_new(conn, &id)?,
            id,
            name,
            weekly_minutes: weekly,
            priority_rank: rank,
        });
    }
    let today: Option<(bool, u32)> = conn
        .query_row(
            "SELECT is_study_day, available_minutes FROM weekly_availability WHERE day_of_week = ?1",
            [weekday],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (study, avail) = today.unwrap_or((false, 0));
    Ok(f::daily_plan(&PlanInput {
        onboarding_completed: completed.is_some(),
        domains,
        focus_default_minutes: focus_default_minutes(conn)?,
        today_is_study_day: study,
        today_available_minutes: avail,
        spent_today_seconds: spent_today,
    }))
}

#[cfg(test)]
#[path = "focus_tests.rs"]
mod tests;
