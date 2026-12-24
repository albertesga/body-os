//! Repository of learning goals: CRUD with immutable history, links, manual checks and the
//! deterministic measurement queries. Nothing is deleted; there is no aggregate across goals.
use std::collections::HashMap;

use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Transaction};
use serde::Serialize;
use ts_rs::TS;

use super::knowledge::json;
use super::review::{db_now, get_settings as review_settings, remember_offset};
use super::starter_pack::own_card;
use crate::domain::goal_templates::{self, Template};
use crate::domain::goals::{self as g, Deadline, GoalInput, Measure, MeasureKind, Progress};
use crate::domain::historical_date::iso_day_number;
use crate::domain::knowledge::{KnowledgeStatus, TEXT_MAX};
use crate::domain::review::{local_date_string, local_day};
use crate::error::{AppError, AppResult, Issue};

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "GoalMilestone")]
pub struct Milestone {
    pub id: i64,
    pub title: String,
    pub target_value: Option<i64>,
    pub done_at: Option<String>,
    pub reached: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "GoalCheck")]
pub struct Check {
    pub id: i64,
    pub occurred_on: String,
    pub note: String,
    pub rubric_ratio: Option<f64>,
    pub voids_id: Option<i64>,
    pub voided: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Goal {
    pub id: i64,
    pub domain_id: String,
    pub title: String,
    pub start_level: String,
    pub target_value: i64,
    pub unit: String,
    pub deadline_on: Option<String>,
    pub priority: i64,
    pub status: String,
    pub measure_kind: MeasureKind,
    pub measure: Measure,
    pub started_on: String,
    pub created_at: String,
    pub updated_at: String,
    pub milestones: Vec<Milestone>,
    pub card_ids: Vec<i64>,
    pub skill_keys: Vec<String>,
    pub checks: Vec<Check>,
    pub progress: Progress,
    pub deadline: Deadline,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "GoalHistoryEntry")]
pub struct HistoryEntry {
    pub id: i64,
    pub created_at: String,
    pub snapshot: serde_json::Value,
}

fn invalid(path: &str, msg: impl Into<String>) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

fn today(conn: &Connection, offset: Option<i32>) -> AppResult<(i64, String)> {
    remember_offset(conn, offset)?;
    let off = review_settings(conn)?.utc_offset_minutes;
    let day = local_day(db_now(conn)?, off);
    Ok((day, local_date_string(day)))
}

// ---------- measurement ----------

fn status_set(min: Option<KnowledgeStatus>) -> Vec<&'static str> {
    let Some(m) = min else {
        return vec![];
    };
    KnowledgeStatus::ALL
        .into_iter()
        .filter(|s| *s >= m)
        .map(KnowledgeStatus::as_str)
        .collect()
}

fn skill_methods(conn: &Connection, keys: &[String]) -> AppResult<Vec<String>> {
    let mut out = Vec::new();
    for k in keys {
        let raw: Option<String> = conn
            .query_row(
                "SELECT method_keys_json FROM practice_skill WHERE key = ?1",
                [k],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(raw) = raw {
            out.extend(serde_json::from_str::<Vec<String>>(&raw)?);
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// Progress of a goal. With `since`, only what it gained from that instant on.
fn gained(
    conn: &Connection,
    id: i64,
    goal: &GoalRow,
    skills: &[String],
    since: Option<&str>,
) -> AppResult<i64> {
    let m = &goal.measure;
    match goal.kind {
        MeasureKind::CardsCreated | MeasureKind::CardsStatus => {
            let mut sql = String::from(
                "SELECT count(*) FROM knowledge_item i JOIN knowledge_card_type ct ON ct.id = i.card_type_id
                 WHERE i.domain_id = ?1 AND i.archived_at IS NULL",
            );
            let mut args: Vec<rusqlite::types::Value> = vec![goal.domain_id.clone().into()];
            if goal.kind == MeasureKind::CardsCreated {
                // Adding topics that come with the app is not creating cards.
                sql.push_str(&format!(" AND {}", own_card("i.id")));
                sql.push_str(&format!(
                    " AND substr(i.created_at, 1, 10) >= ?{}",
                    args.len() + 1
                ));
                args.push(goal.started_on.clone().into());
                if let Some(s) = since {
                    sql.push_str(&format!(" AND i.created_at >= ?{}", args.len() + 1));
                    args.push(s.to_string().into());
                }
            }
            if m.linked_cards {
                sql.push_str(&format!(
                    " AND i.id IN (SELECT item_id FROM study_goal_card WHERE goal_id = ?{})",
                    args.len() + 1
                ));
                args.push(id.into());
            }
            if let Some(t) = &m.card_type_key {
                sql.push_str(&format!(" AND ct.key = ?{}", args.len() + 1));
                args.push(t.clone().into());
            }
            if let Some(t) = m.topic_id {
                sql.push_str(&format!(
                    " AND i.id IN (SELECT item_id FROM knowledge_item_topic WHERE topic_id IN (
                         WITH RECURSIVE sub(id) AS (
                           SELECT ?{} UNION SELECT kt.id FROM knowledge_topic kt JOIN sub ON kt.parent_id = sub.id)
                         SELECT id FROM sub))",
                    args.len() + 1
                ));
                args.push(t.into());
            }
            if goal.kind == MeasureKind::CardsStatus {
                let min = m.min_status.as_deref().and_then(KnowledgeStatus::parse);
                let from = args.len() + 1;
                args.push(since.unwrap_or("").to_string().into());
                if min == Some(KnowledgeStatus::Applied) {
                    // Using a card is a fact of its own: a card remembered on several days has a
                    // higher status without having been used.
                    sql.push_str(&format!(
                        " AND EXISTS (SELECT 1 FROM knowledge_application a WHERE a.item_id = i.id AND a.created_at >= ?{from}
                           AND NOT EXISTS (SELECT 1 FROM knowledge_application c WHERE c.corrects_id = a.id))"
                    ));
                } else {
                    let set = status_set(min);
                    if set.is_empty() {
                        return Ok(0);
                    }
                    let ph = (0..set.len())
                        .map(|n| format!("?{}", from + n + 1))
                        .collect::<Vec<_>>()
                        .join(",");
                    sql.push_str(&format!(
                        " AND i.status IN ({ph}) AND (?{from} = '' OR EXISTS (
                           SELECT 1 FROM knowledge_status_history h WHERE h.item_id = i.id AND h.created_at >= ?{from}
                             AND h.to_status IN ({ph}) AND ifnull(h.from_status, '') NOT IN ({ph})))"
                    ));
                    args.extend(set.into_iter().map(|s| s.to_string().into()));
                }
            }
            Ok(conn.query_row(&sql, params_from_iter(args), |r| r.get(0))?)
        }
        MeasureKind::PracticeSuccesses => {
            let mut methods = skill_methods(conn, skills)?;
            if let Some(k) = &m.method_key {
                methods.push(k.clone());
            }
            if methods.is_empty() {
                return Ok(0);
            }
            let ph = (0..methods.len())
                .map(|n| format!("?{}", n + 4))
                .collect::<Vec<_>>()
                .join(",");
            let sql = format!(
                "SELECT count(*) FROM practice_attempt WHERE domain_id = ?1 AND outcome = 'success'
                   AND substr(occurred_at, 1, 10) >= ?2 AND occurred_at >= ?3 AND method_key IN ({ph})"
            );
            let mut args: Vec<rusqlite::types::Value> = vec![
                goal.domain_id.clone().into(),
                goal.started_on.clone().into(),
                since.unwrap_or("").to_string().into(),
            ];
            args.extend(methods.into_iter().map(Into::into));
            Ok(conn.query_row(&sql, params_from_iter(args), |r| r.get(0))?)
        }
        MeasureKind::ManualChecks => Ok(conn.query_row(
            "SELECT count(*) FROM study_goal_check c WHERE c.goal_id = ?1 AND c.voids_id IS NULL
               AND c.occurred_on >= ?2 AND c.created_at >= ?3
               AND c.id NOT IN (SELECT voids_id FROM study_goal_check WHERE voids_id IS NOT NULL)",
            params![id, goal.started_on, since.unwrap_or("")],
            |r| r.get(0),
        )?),
    }
}

/// Whether a goal gained something from that instant on (e.g. during a session).
pub(crate) fn gained_since(conn: &Connection, goal: &Goal, since: &str) -> AppResult<bool> {
    let row = GoalRow {
        domain_id: goal.domain_id.clone(),
        kind: goal.measure_kind,
        measure: goal.measure.clone(),
        started_on: goal.started_on.clone(),
    };
    Ok(gained(conn, goal.id, &row, &goal.skill_keys, Some(since))? > 0)
}

// ---------- loading ----------

struct GoalRow {
    domain_id: String,
    kind: MeasureKind,
    measure: Measure,
    started_on: String,
}

fn load_goal(conn: &Connection, id: i64, today_day: i64) -> AppResult<Goal> {
    let row = conn
        .query_row(
            "SELECT id, domain_id, title, start_level, target_value, unit, deadline_on, priority, status,
                    measure_kind, measure_json, started_on, created_at, updated_at
             FROM study_goal WHERE id = ?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?, r.get::<_, String>(5)?, r.get::<_, Option<String>>(6)?, r.get::<_, i64>(7)?,
                    r.get::<_, String>(8)?, r.get::<_, String>(9)?, r.get::<_, String>(10)?, r.get::<_, String>(11)?,
                    r.get::<_, String>(12)?, r.get::<_, String>(13)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("El objetivo no existe".into()))?;
    let kind = MeasureKind::parse(&row.9)
        .ok_or_else(|| AppError::Internal("método de medición desconocido".into()))?;
    let measure: Measure = json(row.10)?;
    let card_ids = ids(
        conn,
        "SELECT item_id FROM study_goal_card WHERE goal_id = ?1 ORDER BY item_id",
        id,
    )?;
    let skill_keys = {
        let mut st = conn.prepare(
            "SELECT skill_key FROM study_goal_skill WHERE goal_id = ?1 ORDER BY skill_key",
        )?;
        let v = st
            .query_map([id], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        v
    };
    let grow = GoalRow {
        domain_id: row.1.clone(),
        kind,
        measure: measure.clone(),
        started_on: row.11.clone(),
    };
    let current = gained(conn, id, &grow, &skill_keys, None)?;
    let milestones = {
        let mut st = conn.prepare("SELECT id, title, target_value, done_at FROM study_goal_milestone WHERE goal_id = ?1 ORDER BY sort_order, id")?;
        let v = st
            .query_map([id], |r| {
                let target: Option<i64> = r.get(2)?;
                let done: Option<String> = r.get(3)?;
                Ok(Milestone {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    target_value: target,
                    reached: g::milestone_reached(target, done.is_some(), current),
                    done_at: done,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        v
    };
    let checks = if kind == MeasureKind::ManualChecks {
        let mut st = conn.prepare(
            "SELECT c.id, c.occurred_on, c.note, c.rubric_ratio, c.voids_id,
                    EXISTS (SELECT 1 FROM study_goal_check v WHERE v.voids_id = c.id), c.created_at
             FROM study_goal_check c WHERE c.goal_id = ?1 ORDER BY c.id DESC",
        )?;
        let v = st
            .query_map([id], |r| {
                Ok(Check {
                    id: r.get(0)?,
                    occurred_on: r.get(1)?,
                    note: r.get(2)?,
                    rubric_ratio: r.get(3)?,
                    voids_id: r.get(4)?,
                    voided: r.get::<_, i64>(5)? == 1,
                    created_at: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        v
    } else {
        vec![]
    };
    let status: String = row.8.clone();
    let explanation = g::explain(kind, &measure, card_ids.len());
    let progress = Progress {
        current,
        target: row.4,
        explanation,
    };
    let deadline = if status == "abandoned" || status == "paused" {
        Deadline::None
    } else if status == "achieved" {
        Deadline::Achieved
    } else {
        g::deadline_state(current, row.4, row.6.as_deref(), today_day)
    };
    Ok(Goal {
        id: row.0,
        domain_id: row.1,
        title: row.2,
        start_level: row.3,
        target_value: row.4,
        unit: row.5,
        deadline_on: row.6,
        priority: row.7,
        status,
        measure_kind: kind,
        measure,
        started_on: row.11,
        created_at: row.12,
        updated_at: row.13,
        milestones,
        card_ids,
        skill_keys,
        checks,
        progress,
        deadline,
    })
}

fn ids(conn: &Connection, sql: &str, id: i64) -> AppResult<Vec<i64>> {
    let mut st = conn.prepare(sql)?;
    let v = st
        .query_map([id], |r| r.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

pub fn get_goal(conn: &Connection, id: i64, offset: Option<i32>) -> AppResult<Goal> {
    let (day, _) = today(conn, offset)?;
    load_goal(conn, id, day)
}

pub fn list_goals(
    conn: &Connection,
    domain_id: Option<&str>,
    status: Option<&str>,
    offset: Option<i32>,
) -> AppResult<Vec<Goal>> {
    let (day, _) = today(conn, offset)?;
    let mut st = conn.prepare(
        "SELECT id FROM study_goal WHERE (?1 IS NULL OR domain_id = ?1) AND (?2 IS NULL OR status = ?2)
         ORDER BY CASE status WHEN 'active' THEN 0 WHEN 'paused' THEN 1 WHEN 'achieved' THEN 2 ELSE 3 END,
                  priority DESC, ifnull(deadline_on, '9999-12-31'), id",
    )?;
    let ids = st
        .query_map(params![domain_id, status], |r| r.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    ids.into_iter().map(|id| load_goal(conn, id, day)).collect()
}

// ---------- writing ----------

fn snapshot(tx: &Transaction, id: i64, today_day: i64) -> AppResult<()> {
    let goal = load_goal(tx, id, today_day)?;
    tx.execute(
        "INSERT INTO study_goal_history (goal_id, snapshot_json) VALUES (?1, ?2)",
        params![id, serde_json::to_string(&goal)?],
    )?;
    Ok(())
}

fn check_refs(tx: &Transaction, i: &GoalInput) -> AppResult<()> {
    let exists: i64 = tx.query_row(
        "SELECT count(*) FROM learning_domain WHERE id = ?1",
        [&i.domain_id],
        |r| r.get(0),
    )?;
    if exists == 0 {
        return Err(invalid("domainId", "El dominio no existe"));
    }
    for c in &i.card_ids {
        let n: i64 = tx.query_row(
            "SELECT count(*) FROM knowledge_item WHERE id = ?1",
            [c],
            |r| r.get(0),
        )?;
        if n == 0 {
            return Err(invalid("cardIds", "Alguna tarjeta vinculada no existe"));
        }
    }
    for k in &i.skill_keys {
        let n: i64 = tx.query_row(
            "SELECT count(*) FROM practice_skill WHERE key = ?1",
            [k],
            |r| r.get(0),
        )?;
        if n == 0 {
            return Err(invalid("skillKeys", "Alguna habilidad no existe"));
        }
    }
    Ok(())
}

/// Creates (`id = None`) or edits a goal atomically and keeps a snapshot of the resulting state.
pub fn save_goal(
    conn: &mut Connection,
    id: Option<i64>,
    i: &GoalInput,
    offset: Option<i32>,
) -> AppResult<Goal> {
    let issues = g::validate(i);
    if !issues.is_empty() {
        return Err(AppError::issues(issues));
    }
    let (day, today_s) = today(conn, offset)?;
    let tx = conn.transaction()?;
    check_refs(&tx, i)?;
    let started = i.started_on.clone().unwrap_or(today_s);
    let measure = serde_json::to_string(&i.measure)?;
    let id = match id {
        None => {
            tx.execute(
                "INSERT INTO study_goal (domain_id, title, start_level, target_value, unit, deadline_on, priority,
                                         measure_kind, measure_json, started_on)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![i.domain_id, i.title.trim(), i.start_level, i.target_value, i.unit, i.deadline_on, i.priority,
                        i.measure_kind.as_str(), measure, started],
            )?;
            tx.last_insert_rowid()
        }
        Some(id) => {
            let n = tx.execute(
                "UPDATE study_goal SET domain_id=?2, title=?3, start_level=?4, target_value=?5, unit=?6, deadline_on=?7,
                        priority=?8, measure_kind=?9, measure_json=?10, started_on=?11,
                        updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?1",
                params![id, i.domain_id, i.title.trim(), i.start_level, i.target_value, i.unit, i.deadline_on, i.priority,
                        i.measure_kind.as_str(), measure, started],
            )?;
            if n == 0 {
                return Err(AppError::NotFound("El objetivo no existe".into()));
            }
            id
        }
    };
    // Milestones: keep (and update) the listed existing ones, drop the rest, insert the new ones.
    let keep: Vec<i64> = i.milestones.iter().filter_map(|m| m.id).collect();
    let existing = ids(
        &tx,
        "SELECT id FROM study_goal_milestone WHERE goal_id = ?1",
        id,
    )?;
    for e in existing.iter().filter(|e| !keep.contains(e)) {
        tx.execute("DELETE FROM study_goal_milestone WHERE id = ?1", [e])?;
    }
    for (n, m) in i.milestones.iter().enumerate() {
        match m.id {
            Some(mid) if existing.contains(&mid) => {
                tx.execute("UPDATE study_goal_milestone SET title=?2, target_value=?3, sort_order=?4 WHERE id=?1", params![mid, m.title.trim(), m.target_value, n as i64])?;
            }
            _ => {
                tx.execute("INSERT INTO study_goal_milestone (goal_id, title, target_value, sort_order) VALUES (?1,?2,?3,?4)", params![id, m.title.trim(), m.target_value, n as i64])?;
            }
        }
    }
    tx.execute("DELETE FROM study_goal_card WHERE goal_id = ?1", [id])?;
    for c in &i.card_ids {
        tx.execute(
            "INSERT OR IGNORE INTO study_goal_card (goal_id, item_id) VALUES (?1, ?2)",
            params![id, c],
        )?;
    }
    tx.execute("DELETE FROM study_goal_skill WHERE goal_id = ?1", [id])?;
    for k in &i.skill_keys {
        tx.execute(
            "INSERT OR IGNORE INTO study_goal_skill (goal_id, skill_key) VALUES (?1, ?2)",
            params![id, k],
        )?;
    }
    snapshot(&tx, id, day)?;
    let goal = load_goal(&tx, id, day)?;
    tx.commit()?;
    Ok(goal)
}

pub fn set_status(
    conn: &mut Connection,
    id: i64,
    status: &str,
    offset: Option<i32>,
) -> AppResult<Goal> {
    if !["active", "paused", "achieved", "abandoned"].contains(&status) {
        return Err(invalid("status", "Estado no válido"));
    }
    let (day, _) = today(conn, offset)?;
    let tx = conn.transaction()?;
    let n = tx.execute("UPDATE study_goal SET status = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1", params![id, status])?;
    if n == 0 {
        return Err(AppError::NotFound("El objetivo no existe".into()));
    }
    snapshot(&tx, id, day)?;
    let goal = load_goal(&tx, id, day)?;
    tx.commit()?;
    Ok(goal)
}

pub fn set_milestone_done(
    conn: &mut Connection,
    milestone_id: i64,
    done: bool,
    offset: Option<i32>,
) -> AppResult<Goal> {
    let (day, _) = today(conn, offset)?;
    let tx = conn.transaction()?;
    let goal_id: i64 = tx
        .query_row(
            "SELECT goal_id FROM study_goal_milestone WHERE id = ?1",
            [milestone_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("El hito no existe".into()))?;
    tx.execute(
        "UPDATE study_goal_milestone SET done_at = CASE WHEN ?2 = 1 THEN strftime('%Y-%m-%dT%H:%M:%fZ','now') ELSE NULL END WHERE id = ?1",
        params![milestone_id, done],
    )?;
    snapshot(&tx, goal_id, day)?;
    let goal = load_goal(&tx, goal_id, day)?;
    tx.commit()?;
    Ok(goal)
}

pub fn add_check(
    conn: &mut Connection,
    goal_id: i64,
    occurred_on: Option<&str>,
    note: &str,
    rubric_ratio: Option<f64>,
    offset: Option<i32>,
) -> AppResult<Goal> {
    let (day, today_s) = today(conn, offset)?;
    let on = occurred_on.map(str::to_string).unwrap_or(today_s);
    if !g::is_valid_date(&on) {
        return Err(invalid("occurredOn", "Fecha no válida (AAAA-MM-DD)"));
    }
    if rubric_ratio.is_some_and(|r| !(0.0..=1.0).contains(&r)) {
        return Err(invalid(
            "rubricRatio",
            "El porcentaje de rúbrica va de 0 a 1",
        ));
    }
    if note.chars().count() > TEXT_MAX {
        return Err(invalid(
            "note",
            format!("Escribe como mucho {TEXT_MAX} caracteres"),
        ));
    }
    let tx = conn.transaction()?;
    let kind: String = tx
        .query_row(
            "SELECT measure_kind FROM study_goal WHERE id = ?1",
            [goal_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("El objetivo no existe".into()))?;
    if kind != "manual_checks" {
        return Err(invalid(
            "goalId",
            "Este objetivo no se mide con comprobaciones manuales",
        ));
    }
    tx.execute("INSERT INTO study_goal_check (goal_id, occurred_on, note, rubric_ratio) VALUES (?1,?2,?3,?4)", params![goal_id, on, note.trim(), rubric_ratio])?;
    snapshot(&tx, goal_id, day)?;
    let goal = load_goal(&tx, goal_id, day)?;
    tx.commit()?;
    Ok(goal)
}

pub fn void_check(conn: &mut Connection, check_id: i64, offset: Option<i32>) -> AppResult<Goal> {
    let (day, _) = today(conn, offset)?;
    let tx = conn.transaction()?;
    let (goal_id, on, voids): (i64, String, Option<i64>) = tx
        .query_row(
            "SELECT goal_id, occurred_on, voids_id FROM study_goal_check WHERE id = ?1",
            [check_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("La comprobación no existe".into()))?;
    if voids.is_some() {
        return Err(invalid("checkId", "Una anulación no se puede anular"));
    }
    let already: i64 = tx.query_row(
        "SELECT count(*) FROM study_goal_check WHERE voids_id = ?1",
        [check_id],
        |r| r.get(0),
    )?;
    if already > 0 {
        return Err(invalid("checkId", "La comprobación ya está anulada"));
    }
    tx.execute("INSERT INTO study_goal_check (goal_id, occurred_on, note, voids_id) VALUES (?1,?2,'Anulación',?3)", params![goal_id, on, check_id])?;
    snapshot(&tx, goal_id, day)?;
    let goal = load_goal(&tx, goal_id, day)?;
    tx.commit()?;
    Ok(goal)
}

pub fn history(conn: &Connection, goal_id: i64) -> AppResult<Vec<HistoryEntry>> {
    let mut st = conn.prepare("SELECT id, created_at, snapshot_json FROM study_goal_history WHERE goal_id = ?1 ORDER BY id DESC")?;
    let rows = st
        .query_map([goal_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(id, created_at, s)| {
            Ok(HistoryEntry {
                id,
                created_at,
                snapshot: serde_json::from_str(&s)?,
            })
        })
        .collect()
}

/// The fixed templates plus one per topic of the path that is in the library (and per period in
/// history), each marked when the user already has that goal active.
pub fn templates(conn: &Connection, domain_id: Option<&str>) -> AppResult<Vec<Template>> {
    let mut out = goal_templates::templates(domain_id);
    // Topics of the path with cards: the second level is a period in history and a topic elsewhere.
    let rows: Vec<(String, i64, String, i64, i64)> = conn
        .prepare(
            "WITH RECURSIVE
               linked AS (SELECT DISTINCT s.item_id, i.domain_id FROM starter_pack_item s
                          JOIN knowledge_item i ON i.id = s.item_id WHERE i.archived_at IS NULL),
               up(item_id, domain_id, id, parent_id, name) AS (
                 SELECT l.item_id, l.domain_id, t.id, t.parent_id, t.name FROM linked l
                 JOIN knowledge_item_topic it ON it.item_id = l.item_id JOIN knowledge_topic t ON t.id = it.topic_id
                 UNION
                 SELECT up.item_id, up.domain_id, t.id, t.parent_id, t.name FROM up JOIN knowledge_topic t ON t.id = up.parent_id)
             SELECT up.domain_id, up.id, up.name, count(DISTINCT up.item_id),
                    EXISTS (SELECT 1 FROM knowledge_topic c WHERE c.parent_id = up.id)
             FROM up JOIN knowledge_topic root ON root.id = up.parent_id OR root.id = (SELECT parent_id FROM knowledge_topic WHERE id = up.parent_id)
             WHERE root.parent_id IS NULL AND root.name LIKE 'Ruta de inicio · %' AND (?1 IS NULL OR up.domain_id = ?1)
             GROUP BY up.domain_id, up.id ORDER BY up.domain_id, up.name",
        )?
        .query_map([domain_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    out.extend(rows.into_iter().map(|(domain, id, name, cards, parent)| {
        goal_templates::topic_template(&domain, id, &name, cards, parent != 0)
    }));
    let mut active: HashMap<(String, String), i64> = HashMap::new();
    for row in conn
        .prepare(
            "SELECT domain_id, title, id FROM study_goal WHERE status = 'active' ORDER BY id DESC",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
    {
        let (domain, title, id) = row?;
        active.insert((domain, title), id);
    }
    for t in &mut out {
        t.active_goal_id = active.get(&(t.domain_id.clone(), t.title.clone())).copied();
    }
    Ok(out)
}

/// Active goals with their deadline day, for the calendar and the daily plan.
pub fn active_deadlines(
    conn: &Connection,
    from: &str,
    to: &str,
) -> AppResult<Vec<(i64, String, String, String)>> {
    let mut st = conn.prepare(
        "SELECT id, domain_id, title, deadline_on FROM study_goal
         WHERE status = 'active' AND deadline_on BETWEEN ?1 AND ?2 ORDER BY deadline_on, id",
    )?;
    let v = st
        .query_map([from, to], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let _ = iso_day_number;
    Ok(v)
}

#[cfg(test)]
#[path = "goals_tests.rs"]
mod tests;
