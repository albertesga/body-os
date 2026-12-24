//! Repository of the productive-skill scheduler: catalog, plans, the immutable practice log, the
//! daily skill queue and difficulty suggestions. Performance comes from the Phase 3 attempt
//! (outcome + share of rubric criteria met). No FSRS and no recall probability is used here.
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::knowledge::json;
use super::review::{db_now, get_settings as review_settings, remember_offset};
use crate::domain::knowledge_status::RetrievalOutcome;
use crate::domain::review::{iso_from_secs, local_day, parse_iso_secs, SECS_PER_DAY};
use crate::domain::skill_schedule::{
    self as sk, Direction, Pending, Perf, SkillSettings, Suggestion,
};
use crate::error::{AppError, AppResult, Issue};

const GOAL_MAX: usize = 500;

fn invalid(path: &str, msg: impl Into<String>) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

fn outcome_text(o: RetrievalOutcome) -> &'static str {
    match o {
        RetrievalOutcome::Success => "success",
        RetrievalOutcome::Partial => "partial",
        RetrievalOutcome::Fail => "fail",
    }
}

fn parse_outcome(s: &str) -> RetrievalOutcome {
    match s {
        "success" => RetrievalOutcome::Success,
        "partial" => RetrievalOutcome::Partial,
        _ => RetrievalOutcome::Fail,
    }
}

fn outcome_label(o: RetrievalOutcome) -> &'static str {
    match o {
        RetrievalOutcome::Success => "acierto",
        RetrievalOutcome::Partial => "parcial",
        RetrievalOutcome::Fail => "fallo",
    }
}

// ---------- settings ----------

pub fn get_settings(conn: &Connection) -> AppResult<SkillSettings> {
    Ok(conn.query_row(
        "SELECT max_per_day, fail_factor, partial_factor, ladder_json, suggest_after, suggest_ratio
         FROM skill_settings WHERE id = 1",
        [],
        |r| {
            Ok(SkillSettings {
                max_per_day: r.get(0)?,
                fail_factor: r.get(1)?,
                partial_factor: r.get(2)?,
                ladder: json(r.get(3)?)?,
                suggest_after: r.get(4)?,
                suggest_ratio: r.get(5)?,
            })
        },
    )?)
}

pub fn update_settings(conn: &Connection, s: &SkillSettings) -> AppResult<SkillSettings> {
    let issues = sk::validate_settings(s);
    if !issues.is_empty() {
        return Err(AppError::issues(issues));
    }
    conn.execute(
        "UPDATE skill_settings SET max_per_day = ?1, fail_factor = ?2, partial_factor = ?3, ladder_json = ?4,
           suggest_after = ?5, suggest_ratio = ?6, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1",
        params![s.max_per_day, s.fail_factor, s.partial_factor, serde_json::to_string(&s.ladder)?, s.suggest_after, s.suggest_ratio],
    )?;
    get_settings(conn)
}

// ---------- catalog ----------

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PracticeSkill {
    pub key: String,
    pub label: String,
    pub description: String,
    pub domains: Vec<String>,
    pub method_keys: Vec<String>,
}

pub fn list_skills(conn: &Connection) -> AppResult<Vec<PracticeSkill>> {
    Ok(conn
        .prepare("SELECT key, label, description, domains_json, method_keys_json FROM practice_skill ORDER BY sort_order, key")?
        .query_map([], |r| {
            Ok(PracticeSkill {
                key: r.get(0)?,
                label: r.get(1)?,
                description: r.get(2)?,
                domains: json(r.get(3)?)?,
                method_keys: json(r.get(4)?)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?)
}

fn get_skill(conn: &Connection, key: &str) -> AppResult<PracticeSkill> {
    list_skills(conn)?
        .into_iter()
        .find(|s| s.key == key)
        .ok_or_else(|| invalid("skillKey", "Habilidad desconocida"))
}

// ---------- plans ----------

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "SkillPlanInput")]
pub struct PlanInput {
    pub skill_key: String,
    pub domain_id: String,
    #[serde(default)]
    pub goal: String,
    pub frequency_per_week: u32,
    pub difficulty: u32,
    pub assessment_key: String,
    #[serde(default)]
    pub target_repetitions: Option<u32>,
}

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SkillPlan {
    pub id: i64,
    pub skill_key: String,
    pub skill_label: String,
    pub domain_id: String,
    pub goal: String,
    pub frequency_per_week: u32,
    pub difficulty: u32,
    pub assessment_key: String,
    pub method_keys: Vec<String>,
    pub target_repetitions: Option<u32>,
    pub reference_attempt_id: Option<i64>,
    pub status: String,
    pub repetitions_done: u32,
    /// Latest attempt of the plan: the next repetition of a narrative repeats this one.
    pub last_attempt_id: Option<i64>,
    pub last_outcome: Option<String>,
    pub last_practiced_at: Option<String>,
    pub next_due_at: Option<String>,
    pub next_reason: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

struct PlanRow {
    id: i64,
    skill_key: String,
    domain_id: String,
    goal: String,
    freq: u32,
    difficulty: u32,
    assessment_key: String,
    target: Option<u32>,
    reference: Option<i64>,
    status: String,
    created_at: String,
    updated_at: String,
}

const PLAN_COLS: &str =
    "id, skill_key, domain_id, goal, frequency_per_week, difficulty, assessment_key,
    target_repetitions, reference_attempt_id, status, created_at, updated_at";

fn plan_row(r: &rusqlite::Row) -> rusqlite::Result<PlanRow> {
    Ok(PlanRow {
        id: r.get(0)?,
        skill_key: r.get(1)?,
        domain_id: r.get(2)?,
        goal: r.get(3)?,
        freq: r.get(4)?,
        difficulty: r.get(5)?,
        assessment_key: r.get(6)?,
        target: r.get(7)?,
        reference: r.get(8)?,
        status: r.get(9)?,
        created_at: r.get(10)?,
        updated_at: r.get(11)?,
    })
}

fn last_perfs(conn: &Connection, plan_id: i64, n: i64) -> AppResult<Vec<(Perf, i64)>> {
    let mut v: Vec<(Perf, i64)> = conn
        .prepare(
            "SELECT outcome, rubric_ratio, ifnull(difficulty, 1), occurred_at, practice_attempt_id
             FROM skill_practice_log WHERE plan_id = ?1 ORDER BY occurred_at DESC, id DESC LIMIT ?2",
        )?
        .query_map(params![plan_id, n], |r| {
            let at: String = r.get(3)?;
            Ok((
                Perf {
                    outcome: parse_outcome(&r.get::<_, String>(0)?),
                    rubric_ratio: r.get(1)?,
                    difficulty: r.get(2)?,
                    at_secs: parse_iso_secs(&at).unwrap_or(0),
                },
                r.get::<_, i64>(4)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    v.reverse(); // oldest first
    Ok(v)
}

fn reason_text(p: &PlanRow, last: Option<&Perf>, reason: &sk::Reason, now: i64) -> String {
    match last {
        None => format!(
            "Sin prácticas todavía: pendiente hoy{}",
            goal_suffix(&p.goal)
        ),
        Some(l) => {
            let days = (now - l.at_secs).max(0) / SECS_PER_DAY;
            format!(
                "Última práctica: {} hace {} {}. Plan de {} por semana (cada {} d), intervalo calculado: {} d{}",
                outcome_label(l.outcome),
                days,
                if days == 1 { "día" } else { "días" },
                p.freq,
                format!("{:.1}", reason.base_days).trim_end_matches(".0"),
                reason.interval_days,
                goal_suffix(&p.goal),
            )
        }
    }
}

fn goal_suffix(goal: &str) -> String {
    if goal.trim().is_empty() {
        String::new()
    } else {
        format!(". Objetivo: {goal}")
    }
}

fn build_plan(
    conn: &Connection,
    p: PlanRow,
    settings: &SkillSettings,
    offset: i32,
    now: i64,
) -> AppResult<SkillPlan> {
    let skill = get_skill(conn, &p.skill_key)?;
    let count: u32 = conn.query_row(
        "SELECT count(*) FROM skill_practice_log WHERE plan_id = ?1",
        [p.id],
        |r| r.get(0),
    )?;
    let last = last_perfs(conn, p.id, 1)?.pop();
    let (due, reason) =
        sk::next_plan_due(p.freq, last.as_ref().map(|(x, _)| x), now, offset, settings);
    let active = p.status == "active";
    Ok(SkillPlan {
        id: p.id,
        skill_label: skill.label,
        method_keys: skill.method_keys,
        next_reason: active.then(|| reason_text(&p, last.as_ref().map(|(x, _)| x), &reason, now)),
        next_due_at: active.then(|| iso_from_secs(due)),
        repetitions_done: count,
        last_attempt_id: last.as_ref().map(|(_, a)| *a),
        last_outcome: last
            .as_ref()
            .map(|(x, _)| outcome_text(x.outcome).to_string()),
        last_practiced_at: last.as_ref().map(|(x, _)| iso_from_secs(x.at_secs)),
        skill_key: p.skill_key,
        domain_id: p.domain_id,
        goal: p.goal,
        frequency_per_week: p.freq,
        difficulty: p.difficulty,
        assessment_key: p.assessment_key,
        target_repetitions: p.target,
        reference_attempt_id: p.reference,
        status: p.status,
        created_at: p.created_at,
        updated_at: p.updated_at,
    })
}

fn load_plan_row(conn: &Connection, id: i64) -> AppResult<PlanRow> {
    conn.query_row(
        &format!("SELECT {PLAN_COLS} FROM skill_practice_plan WHERE id = ?1"),
        [id],
        plan_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("El plan no existe".into()))
}

pub fn get_plan(conn: &Connection, id: i64) -> AppResult<SkillPlan> {
    let now = db_now(conn)?;
    let settings = get_settings(conn)?;
    let offset = review_settings(conn)?.utc_offset_minutes;
    build_plan(conn, load_plan_row(conn, id)?, &settings, offset, now)
}

pub fn list_plans(conn: &Connection, domain_id: Option<&str>) -> AppResult<Vec<SkillPlan>> {
    let now = db_now(conn)?;
    let settings = get_settings(conn)?;
    let offset = review_settings(conn)?.utc_offset_minutes;
    let rows = conn
        .prepare(&format!(
            "SELECT {PLAN_COLS} FROM skill_practice_plan WHERE (?1 IS NULL OR domain_id = ?1)
             ORDER BY CASE status WHEN 'active' THEN 0 WHEN 'paused' THEN 1 ELSE 2 END, id"
        ))?
        .query_map([domain_id], plan_row)?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|p| build_plan(conn, p, &settings, offset, now))
        .collect()
}

fn validate_plan(conn: &Connection, i: &PlanInput) -> AppResult<()> {
    let mut issues = vec![];
    let skill = get_skill(conn, &i.skill_key)?;
    if !skill.domains.contains(&i.domain_id) {
        issues.push(Issue::new(
            "domainId",
            "Esta habilidad no se practica en ese dominio",
        ));
    }
    if i.goal.chars().count() > GOAL_MAX || i.goal.chars().any(|c| c.is_control() && c != '\n') {
        issues.push(Issue::new(
            "goal",
            format!("El objetivo admite hasta {GOAL_MAX} caracteres y sin caracteres de control"),
        ));
    }
    if !(1..=7).contains(&i.frequency_per_week) {
        issues.push(Issue::new(
            "frequencyPerWeek",
            "La frecuencia va de 1 a 7 veces por semana",
        ));
    }
    if !(1..=5).contains(&i.difficulty) {
        issues.push(Issue::new("difficulty", "La dificultad va de 1 a 5"));
    }
    let valid_assessment: i64 = conn.query_row(
        "SELECT count(*) FROM practice_method WHERE assessment_key = ?1
           AND key IN (SELECT value FROM json_each((SELECT method_keys_json FROM practice_skill WHERE key = ?2)))",
        params![i.assessment_key, i.skill_key],
        |r| r.get(0),
    )?;
    if valid_assessment == 0 {
        issues.push(Issue::new(
            "assessmentKey",
            "La rúbrica no corresponde a un método de esta habilidad",
        ));
    }
    match (i.skill_key.as_str(), i.target_repetitions) {
        ("repeated_narratives", Some(n)) if !(2..=20).contains(&n) => {
            issues.push(Issue::new(
                "targetRepetitions",
                "Las repeticiones van de 2 a 20",
            ));
        }
        ("repeated_narratives", None) => issues.push(Issue::new(
            "targetRepetitions",
            "Indica cuántas repeticiones quieres",
        )),
        (k, Some(_)) if k != "repeated_narratives" => {
            issues.push(Issue::new(
                "targetRepetitions",
                "Solo las narraciones repetidas tienen repeticiones objetivo",
            ));
        }
        _ => {}
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(AppError::issues(issues))
    }
}

fn snapshot(conn: &Connection, plan_id: i64, reason: &str) -> AppResult<()> {
    let p = load_plan_row(conn, plan_id)?;
    let snap = serde_json::json!({
        "goal": p.goal, "frequencyPerWeek": p.freq, "difficulty": p.difficulty, "assessmentKey": p.assessment_key,
        "targetRepetitions": p.target, "status": p.status,
    });
    conn.execute(
        "INSERT INTO skill_plan_history (plan_id, snapshot_json, reason) VALUES (?1, ?2, ?3)",
        params![plan_id, snap.to_string(), reason],
    )?;
    Ok(())
}

pub fn create_plan(conn: &mut Connection, i: &PlanInput) -> AppResult<SkillPlan> {
    validate_plan(conn, i)?;
    let tx = conn.transaction()?;
    let existing: i64 = tx.query_row(
        "SELECT count(*) FROM skill_practice_plan WHERE skill_key = ?1 AND domain_id = ?2 AND status <> 'completed'",
        params![i.skill_key, i.domain_id],
        |r| r.get(0),
    )?;
    if existing > 0 {
        return Err(invalid(
            "skillKey",
            "Ya hay un plan de esta habilidad en ese dominio: edítalo o páusalo",
        ));
    }
    tx.execute(
        "INSERT INTO skill_practice_plan (skill_key, domain_id, goal, frequency_per_week, difficulty, assessment_key, target_repetitions)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![i.skill_key, i.domain_id, i.goal.trim(), i.frequency_per_week, i.difficulty, i.assessment_key, i.target_repetitions],
    )?;
    let id = tx.last_insert_rowid();
    snapshot(&tx, id, "Plan creado")?;
    tx.commit()?;
    get_plan(conn, id)
}

pub fn update_plan(conn: &mut Connection, id: i64, i: &PlanInput) -> AppResult<SkillPlan> {
    validate_plan(conn, i)?;
    let current = load_plan_row(conn, id)?;
    if current.skill_key != i.skill_key || current.domain_id != i.domain_id {
        return Err(invalid(
            "skillKey",
            "La habilidad y el dominio de un plan no se cambian: crea otro plan",
        ));
    }
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE skill_practice_plan SET goal = ?2, frequency_per_week = ?3, difficulty = ?4, assessment_key = ?5,
           target_repetitions = ?6, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
        params![id, i.goal.trim(), i.frequency_per_week, i.difficulty, i.assessment_key, i.target_repetitions],
    )?;
    snapshot(&tx, id, "Plan editado")?;
    tx.commit()?;
    get_plan(conn, id)
}

pub fn set_plan_status(conn: &mut Connection, id: i64, status: &str) -> AppResult<SkillPlan> {
    if !["active", "paused"].contains(&status) {
        return Err(invalid("status", "Estado no válido (activo o pausado)"));
    }
    let current = load_plan_row(conn, id)?;
    if current.status == "completed" {
        return Err(invalid(
            "status",
            "Un plan completado no se reactiva: crea uno nuevo",
        ));
    }
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE skill_practice_plan SET status = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
        params![id, status],
    )?;
    snapshot(
        &tx,
        id,
        if status == "paused" {
            "Plan pausado"
        } else {
            "Plan reanudado"
        },
    )?;
    tx.commit()?;
    get_plan(conn, id)
}

// ---------- logging practices ----------

/// Called inside the attempt transaction: every active plan of the attempt's domain whose skill
/// includes the method counts it as a practice (Focus and any other origin alike).
pub(crate) fn on_attempt(
    tx: &Connection,
    attempt_id: i64,
    domain_id: &str,
    method_key: &str,
    outcome: Option<RetrievalOutcome>,
    rubric_ratio: Option<f64>,
    occurred_at: &str,
) -> AppResult<()> {
    let Some(outcome) = outcome else {
        return Ok(());
    };
    let at = parse_iso_secs(occurred_at).unwrap_or(0);
    let settings = get_settings(tx)?;
    let offset = review_settings(tx)?.utc_offset_minutes;
    let plans: Vec<(PlanRow, String)> = tx
        .prepare(&format!(
            "SELECT {}, s.method_keys_json FROM skill_practice_plan p JOIN practice_skill s ON s.key = p.skill_key
             WHERE p.domain_id = ?1 AND p.status = 'active'",
            PLAN_COLS.split(',').map(|c| format!("p.{}", c.trim())).collect::<Vec<_>>().join(", ")
        ))?
        .query_map([domain_id], |r| Ok((plan_row(r)?, r.get::<_, String>(12)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    for (plan, methods) in plans {
        let methods: Vec<String> = serde_json::from_str(&methods)?;
        if !methods.iter().any(|m| m == method_key) {
            continue;
        }
        let perf = Perf {
            outcome,
            rubric_ratio,
            difficulty: i64::from(plan.difficulty),
            at_secs: at,
        };
        let (due, reason) = sk::next_plan_due(plan.freq, Some(&perf), at, offset, &settings);
        tx.execute(
            "INSERT INTO skill_practice_log (plan_id, practice_attempt_id, outcome, rubric_ratio, difficulty, occurred_at, next_due_at, reason_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                plan.id,
                attempt_id,
                outcome_text(outcome),
                rubric_ratio,
                plan.difficulty,
                occurred_at,
                iso_from_secs(due),
                serde_json::to_string(&reason)?,
            ],
        )?;
        if let Some(target) = plan.target {
            if plan.reference.is_none() {
                tx.execute(
                    "UPDATE skill_practice_plan SET reference_attempt_id = ?2 WHERE id = ?1",
                    params![plan.id, attempt_id],
                )?;
            }
            let done: u32 = tx.query_row(
                "SELECT count(*) FROM skill_practice_log WHERE plan_id = ?1",
                [plan.id],
                |r| r.get(0),
            )?;
            if done >= target {
                tx.execute(
                    "UPDATE skill_practice_plan SET status = 'completed', updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
                    [plan.id],
                )?;
                snapshot(tx, plan.id, "Repeticiones objetivo alcanzadas")?;
            }
        }
    }
    Ok(())
}

/// Links an attempt to a production prompt (scheduler `skill`) and moves its ladder step.
pub fn log_prompt_practice(
    conn: &mut Connection,
    prompt_id: i64,
    attempt_id: i64,
) -> AppResult<PromptPractice> {
    let tx = conn.transaction()?;
    let (scheduler, item_domain, needs_review, archived): (String, String, i64, Option<String>) =
        tx.query_row(
            "SELECT p.scheduler, i.domain_id, p.needs_review, p.archived_at FROM retrieval_prompt p
             JOIN knowledge_item i ON i.id = p.item_id WHERE p.id = ?1",
            [prompt_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("La pregunta no existe".into()))?;
    if scheduler != "skill" || archived.is_some() || needs_review != 0 {
        return Err(invalid(
            "promptId",
            "Esta pregunta no se programa como práctica de habilidad",
        ));
    }
    let (attempt_domain, outcome, occurred_at, answer_json): (String, Option<String>, String, String) = tx
        .query_row(
            "SELECT domain_id, outcome, occurred_at, answer_json FROM practice_attempt WHERE id = ?1",
            [attempt_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("El intento no existe".into()))?;
    if attempt_domain != item_domain {
        return Err(invalid("attemptId", "El intento es de otro dominio"));
    }
    let outcome = outcome
        .map(|o| parse_outcome(&o))
        .ok_or_else(|| invalid("attemptId", "El intento no tiene resultado"))?;
    let already: i64 = tx.query_row(
        "SELECT count(*) FROM skill_practice_log WHERE prompt_id = ?1 AND practice_attempt_id = ?2",
        params![prompt_id, attempt_id],
        |r| r.get(0),
    )?;
    if already > 0 {
        return Err(invalid(
            "attemptId",
            "Este intento ya se registró para la pregunta",
        ));
    }
    let settings = get_settings(&tx)?;
    let offset = review_settings(&tx)?.utc_offset_minutes;
    let step: usize = tx
        .query_row(
            "SELECT ladder_step FROM skill_practice_log WHERE prompt_id = ?1 ORDER BY occurred_at DESC, id DESC LIMIT 1",
            [prompt_id],
            |r| r.get::<_, Option<i64>>(0),
        )
        .optional()?
        .flatten()
        .map_or(0, |s| s as usize);
    let (new_step, days) = sk::next_prompt_step(step, outcome, &settings.ladder);
    let at = parse_iso_secs(&occurred_at).unwrap_or(0);
    let due = sk::next_prompt_due(at, days, offset);
    let ratio = rubric_ratio_of(&answer_json);
    tx.execute(
        "INSERT INTO skill_practice_log (prompt_id, practice_attempt_id, outcome, rubric_ratio, occurred_at, next_due_at, ladder_step, reason_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            prompt_id,
            attempt_id,
            outcome_text(outcome),
            ratio,
            occurred_at,
            iso_from_secs(due),
            new_step as i64,
            serde_json::json!({"fromStep": step, "toStep": new_step, "intervalDays": days, "lastOutcome": outcome_text(outcome)}).to_string(),
        ],
    )?;
    tx.commit()?;
    Ok(PromptPractice {
        next_due_at: iso_from_secs(due),
        interval_days: days,
        ladder_step: new_step as u32,
    })
}

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PromptPractice {
    pub next_due_at: String,
    pub interval_days: u32,
    pub ladder_step: u32,
}

/// Share of rubric criteria marked as met in an attempt's answer.
pub(crate) fn rubric_ratio_of(answer_json: &str) -> Option<f64> {
    let v: serde_json::Value = serde_json::from_str(answer_json).ok()?;
    let rubric = v.get("rubric")?.as_object()?;
    if rubric.is_empty() {
        return None;
    }
    let met = rubric
        .values()
        .filter(|b| b.as_bool() == Some(true))
        .count();
    Some(met as f64 / rubric.len() as f64)
}

// ---------- history ----------

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SkillPracticeLog {
    pub id: i64,
    pub attempt_id: i64,
    pub outcome: String,
    pub rubric_ratio: Option<f64>,
    pub difficulty: Option<i64>,
    pub occurred_at: String,
    pub next_due_at: String,
    pub ladder_step: Option<i64>,
    pub reason: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PlanEdit {
    pub created_at: String,
    pub reason: String,
    pub snapshot: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PlanHistory {
    pub practices: Vec<SkillPracticeLog>,
    pub edits: Vec<PlanEdit>,
}

fn log_row(r: &rusqlite::Row) -> rusqlite::Result<SkillPracticeLog> {
    Ok(SkillPracticeLog {
        id: r.get(0)?,
        attempt_id: r.get(1)?,
        outcome: r.get(2)?,
        rubric_ratio: r.get(3)?,
        difficulty: r.get(4)?,
        occurred_at: r.get(5)?,
        next_due_at: r.get(6)?,
        ladder_step: r.get(7)?,
        reason: json(r.get(8)?)?,
    })
}

const LOG_COLS: &str = "id, practice_attempt_id, outcome, rubric_ratio, difficulty, occurred_at, next_due_at, ladder_step, reason_json";

pub fn plan_history(conn: &Connection, plan_id: i64) -> AppResult<PlanHistory> {
    load_plan_row(conn, plan_id)?;
    let practices = conn
        .prepare(&format!("SELECT {LOG_COLS} FROM skill_practice_log WHERE plan_id = ?1 ORDER BY occurred_at DESC, id DESC"))?
        .query_map([plan_id], log_row)?
        .collect::<Result<Vec<_>, _>>()?;
    let edits = conn
        .prepare("SELECT created_at, reason, snapshot_json FROM skill_plan_history WHERE plan_id = ?1 ORDER BY id DESC")?
        .query_map([plan_id], |r| Ok(PlanEdit { created_at: r.get(0)?, reason: r.get(1)?, snapshot: json(r.get(2)?)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(PlanHistory { practices, edits })
}

pub fn prompt_practices(conn: &Connection, prompt_id: i64) -> AppResult<Vec<SkillPracticeLog>> {
    Ok(conn
        .prepare(&format!("SELECT {LOG_COLS} FROM skill_practice_log WHERE prompt_id = ?1 ORDER BY occurred_at DESC, id DESC"))?
        .query_map([prompt_id], log_row)?
        .collect::<Result<Vec<_>, _>>()?)
}

// ---------- daily queue ----------

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SkillDue {
    /// "plan" or "prompt"
    pub kind: &'static str,
    pub plan_id: Option<i64>,
    pub prompt_id: Option<i64>,
    pub item_id: Option<i64>,
    pub title: String,
    pub skill_key: Option<String>,
    pub skill_label: Option<String>,
    pub domain_id: String,
    pub method_keys: Vec<String>,
    pub assessment_key: Option<String>,
    pub goal: String,
    pub difficulty: Option<u32>,
    pub due_at: String,
    pub overdue_ratio: f64,
    /// Plain-language reason (last result, days since, goal). Never a recall percentage.
    pub reason: String,
    pub last_attempt_id: Option<i64>,
    pub repetitions_done: Option<u32>,
    pub target_repetitions: Option<u32>,
}

#[derive(Debug, Clone, Serialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct DifficultySuggestion {
    pub plan_id: i64,
    pub title: String,
    pub direction: Direction,
    pub from: i64,
    pub to: i64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SkillQueue {
    pub today: Vec<SkillDue>,
    pub deferred: Vec<SkillDue>,
    pub suggestions: Vec<DifficultySuggestion>,
    pub done_today: u32,
    pub remaining: u32,
    pub explanation: Option<String>,
    pub settings: SkillSettings,
}

pub fn get_queue(
    conn: &Connection,
    domain_id: Option<&str>,
    utc_offset: Option<i32>,
) -> AppResult<SkillQueue> {
    let now = db_now(conn)?;
    get_queue_at(conn, domain_id, utc_offset, now)
}

pub fn get_queue_at(
    conn: &Connection,
    domain_id: Option<&str>,
    utc_offset: Option<i32>,
    now: i64,
) -> AppResult<SkillQueue> {
    queue_at(conn, domain_id, utc_offset, now, true)
}

/// Only the skills the user asked to repeat. The production questions of the cards have their
/// own place in the sessions, and here they would take the room of the plans.
pub fn get_plan_queue(conn: &Connection, utc_offset: Option<i32>) -> AppResult<SkillQueue> {
    let now = db_now(conn)?;
    queue_at(conn, None, utc_offset, now, false)
}

fn queue_at(
    conn: &Connection,
    domain_id: Option<&str>,
    utc_offset: Option<i32>,
    now: i64,
    with_prompts: bool,
) -> AppResult<SkillQueue> {
    remember_offset(conn, utc_offset)?;
    let settings = get_settings(conn)?;
    let offset = review_settings(conn)?.utc_offset_minutes;
    let today_day = local_day(now, offset);
    let done_today: u32 = {
        let stamps: Vec<String> = conn
            .prepare(
                "SELECT occurred_at FROM skill_practice_log
                 WHERE occurred_at >= ?1 AND (?2 OR plan_id IS NOT NULL)",
            )?
            .query_map(
                params![iso_from_secs(now - 2 * SECS_PER_DAY), with_prompts],
                |r| r.get(0),
            )?
            .collect::<Result<Vec<_>, _>>()?;
        stamps
            .iter()
            .filter_map(|s| parse_iso_secs(s))
            .filter(|t| local_day(*t, offset) == today_day)
            .count() as u32
    };

    let mut due: Vec<SkillDue> = vec![];
    let mut suggestions = vec![];
    for plan in list_plans(conn, domain_id)?
        .into_iter()
        .filter(|p| p.status == "active")
    {
        let due_secs = plan
            .next_due_at
            .as_deref()
            .and_then(parse_iso_secs)
            .unwrap_or(now);
        let title = format!("{} · {}", plan.skill_label, plan.domain_id);
        // difficulty suggestions come from the practices at the current difficulty
        let recent: Vec<Perf> = last_perfs(conn, plan.id, i64::from(settings.suggest_after) * 3)?
            .into_iter()
            .map(|(p, _)| p)
            .collect();
        if let Some(Suggestion {
            direction,
            from,
            to,
        }) = sk::difficulty_suggestion(&recent, i64::from(plan.difficulty), &settings)
        {
            suggestions.push(DifficultySuggestion {
                plan_id: plan.id,
                title: title.clone(),
                direction,
                from,
                to,
                message: match direction {
                    Direction::Up => format!("Tus últimas {} prácticas fueron aciertos con la rúbrica casi completa: ¿subes la dificultad de {from} a {to}?", settings.suggest_after),
                    Direction::Down => format!("Tus últimas {} prácticas fallaron: ¿bajas la dificultad de {from} a {to}?", settings.suggest_after),
                },
            });
        }
        if due_secs > now {
            continue;
        }
        let interval = 7.0 / f64::from(plan.frequency_per_week);
        let ref_secs = plan
            .last_practiced_at
            .as_deref()
            .and_then(parse_iso_secs)
            .or_else(|| parse_iso_secs(&plan.created_at))
            .unwrap_or(now);
        due.push(SkillDue {
            kind: "plan",
            plan_id: Some(plan.id),
            prompt_id: None,
            item_id: None,
            title,
            skill_key: Some(plan.skill_key.clone()),
            skill_label: Some(plan.skill_label.clone()),
            domain_id: plan.domain_id.clone(),
            method_keys: plan.method_keys.clone(),
            assessment_key: Some(plan.assessment_key.clone()),
            goal: plan.goal.clone(),
            difficulty: Some(plan.difficulty),
            due_at: iso_from_secs(due_secs),
            overdue_ratio: sk::overdue_ratio(ref_secs, interval, now),
            reason: plan.next_reason.clone().unwrap_or_default(),
            last_attempt_id: plan.last_attempt_id,
            repetitions_done: plan.target_repetitions.map(|_| plan.repetitions_done),
            target_repetitions: plan.target_repetitions,
        });
    }
    if with_prompts {
        due.extend(prompt_dues(conn, domain_id, &settings, now)?);
    }

    let room = (settings.max_per_day.saturating_sub(done_today)) as usize;
    let pending: Vec<Pending> = due
        .iter()
        .enumerate()
        .map(|(i, d)| Pending {
            id: i as i64,
            overdue_ratio: d.overdue_ratio,
        })
        .collect();
    let (today_idx, deferred_idx) = sk::pick_today(&pending, room);
    let mut slots: Vec<Option<SkillDue>> = due.into_iter().map(Some).collect();
    let today: Vec<SkillDue> = today_idx
        .iter()
        .filter_map(|&i| slots[i as usize].take())
        .collect();
    let deferred: Vec<SkillDue> = deferred_idx
        .iter()
        .filter_map(|&i| slots[i as usize].take())
        .collect();
    let explanation = (!deferred.is_empty()).then(|| {
        format!(
            "Hoy caben {} prácticas de habilidad ({} ya hechas); {} pasan a otro día por el límite diario, empezando por las menos atrasadas.",
            settings.max_per_day,
            done_today,
            deferred.len()
        )
    });
    Ok(SkillQueue {
        today,
        deferred,
        suggestions,
        done_today,
        remaining: room as u32,
        explanation,
        settings,
    })
}

fn prompt_dues(
    conn: &Connection,
    domain_id: Option<&str>,
    settings: &SkillSettings,
    now: i64,
) -> AppResult<Vec<SkillDue>> {
    struct Row {
        prompt_id: i64,
        item_id: i64,
        title: String,
        prompt: String,
        domain: String,
        created: String,
        last: Option<(String, String, String, Option<i64>)>,
    }
    let rows: Vec<Row> = conn
        .prepare(
            "SELECT p.id, p.item_id, i.title, p.prompt, i.domain_id, p.created_at FROM retrieval_prompt p
             JOIN knowledge_item i ON i.id = p.item_id
             WHERE p.scheduler = 'skill' AND p.archived_at IS NULL AND p.needs_review = 0 AND i.archived_at IS NULL
               AND (?1 IS NULL OR i.domain_id = ?1) ORDER BY p.id",
        )?
        .query_map([domain_id], |r| {
            Ok(Row { prompt_id: r.get(0)?, item_id: r.get(1)?, title: r.get(2)?, prompt: r.get(3)?, domain: r.get(4)?, created: r.get(5)?, last: None })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = vec![];
    for mut r in rows {
        r.last = conn
            .query_row(
                "SELECT outcome, occurred_at, next_due_at, ladder_step FROM skill_practice_log WHERE prompt_id = ?1
                 ORDER BY occurred_at DESC, id DESC LIMIT 1",
                [r.prompt_id],
                |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?)),
            )
            .optional()?;
        let (due_secs, ref_secs, interval, reason) = match &r.last {
            None => {
                let created = parse_iso_secs(&r.created).unwrap_or(now);
                (
                    now,
                    created,
                    f64::from(settings.ladder.first().copied().unwrap_or(1)),
                    "Todavía no la has practicado: pendiente hoy.".to_string(),
                )
            }
            Some((outcome, at, next, step)) => {
                let at_secs = parse_iso_secs(at).unwrap_or(now);
                let next_secs = parse_iso_secs(next).unwrap_or(now);
                let interval = f64::from(
                    settings
                        .ladder
                        .get(step.unwrap_or(0) as usize)
                        .copied()
                        .unwrap_or(1),
                );
                let days = (now - at_secs).max(0) / SECS_PER_DAY;
                (
                    next_secs,
                    at_secs,
                    interval,
                    format!(
                        "Última práctica: {} hace {} {}; peldaño de {} d en la escalera.",
                        outcome_label(parse_outcome(outcome)),
                        days,
                        if days == 1 { "día" } else { "días" },
                        interval as i64
                    ),
                )
            }
        };
        if due_secs > now {
            continue;
        }
        out.push(SkillDue {
            kind: "prompt",
            plan_id: None,
            prompt_id: Some(r.prompt_id),
            item_id: Some(r.item_id),
            title: format!("{}: {}", r.title, r.prompt),
            skill_key: None,
            skill_label: None,
            domain_id: r.domain,
            method_keys: vec![],
            assessment_key: None,
            goal: String::new(),
            difficulty: None,
            due_at: iso_from_secs(due_secs),
            overdue_ratio: sk::overdue_ratio(ref_secs, interval, now),
            reason,
            last_attempt_id: None,
            repetitions_done: None,
            target_repetitions: None,
        });
    }
    Ok(out)
}

#[cfg(test)]
#[path = "skill_practice_tests.rs"]
mod tests;
