//! Monthly and yearly reports and the milestone timeline. A report is built from the same
//! queries as the analytics (so figures always match) and stored as an immutable snapshot:
//! regenerating a period creates another snapshot and never touches earlier ones.
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::analytics::{self as an, scalar, secs, within, DomainAnalytics, FROM_MEMORY, STANDING};
use super::calendar::today_string;
use super::starter_pack::own_card;
use crate::domain::analytics::model::{IndicatorKind, IndicatorValue};
use crate::domain::analytics::period::Windows;
use crate::domain::knowledge::{TEXT_MAX, TITLE_MAX};
use crate::domain::reports::period::{month_windows, year_windows};
use crate::domain::reports::rules::{evaluate, DomainFacts, Facts, Findings};
use crate::domain::review::{local_date_string, local_day};
use crate::error::{AppError, AppResult, Issue};

pub const SCHEMA_VERSION: i64 = 1;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "ReportActivity")]
pub struct Activity {
    pub planned: i64,
    pub completed: i64,
    pub skipped_or_deferred: i64,
    pub focus_sessions: i64,
    pub video_sessions: i64,
    pub reviews: i64,
    pub applications: i64,
    pub captured: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct StatusReached {
    pub domain_id: String,
    pub status: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ApplicationItem {
    pub item_id: i64,
    pub item_title: String,
    pub domain_id: String,
    pub kind: String,
    pub description: String,
    pub occurred_on: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct GoalsSection {
    pub active: i64,
    pub achieved: i64,
    pub paused: i64,
    /// Goals first marked as achieved inside the period.
    pub achieved_in_period: Vec<GoalRef>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct GoalRef {
    pub id: i64,
    pub title: String,
    pub domain_id: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct TimelineEvent {
    pub date: String,
    /// `derived` from real records or `manual` (created by the user).
    pub origin: String,
    pub title: String,
    pub domain_id: Option<String>,
    pub note: String,
    pub milestone_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct RetentionAchievement {
    pub item_id: i64,
    pub title: String,
    pub domain_id: String,
    pub interval_days: f64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SelfAssessment {
    pub date: String,
    pub domain_id: String,
    pub skill_key: Option<String>,
    pub level: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct MonthlyCount {
    pub month: u32,
    pub domain_id: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "YearlySummary")]
pub struct Yearly {
    pub captured_by_month: Vec<MonthlyCount>,
    pub strongest_retention: Vec<RetentionAchievement>,
    /// Self-assessment history (a reference framework, never a certification or a measured level).
    pub english_self_assessments: Vec<SelfAssessment>,
    pub connections_created: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Report {
    pub kind: String,
    pub period_start: String,
    pub period_end: String,
    pub activity: Activity,
    pub domains: Vec<DomainAnalytics>,
    pub status_reached: Vec<StatusReached>,
    pub applications: Vec<ApplicationItem>,
    pub goals: GoalsSection,
    pub findings: Findings,
    pub milestones: Vec<TimelineEvent>,
    pub yearly: Option<Yearly>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct StoredReport {
    pub id: i64,
    pub generated_at: String,
    /// The stored payload exactly as generated (a serialized `Report`).
    #[ts(as = "Report")]
    pub report: Value,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ReportSummary {
    pub id: i64,
    pub kind: String,
    pub period_start: String,
    pub period_end: String,
    pub generated_at: String,
}

fn invalid(path: &str, msg: &str) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

fn offset(conn: &Connection, o: Option<i32>) -> AppResult<i32> {
    Ok(today_string(conn, o)?.2)
}

fn date_of(secs_utc: i64, off: i32) -> String {
    local_date_string(local_day(secs_utc, off))
}

fn count(conn: &Connection, sql: &str, w: &Windows) -> AppResult<i64> {
    scalar(conn, sql, w.current_start, w.current_end, None)
}

fn activity(conn: &Connection, w: &Windows) -> AppResult<Activity> {
    let q = |sql: String| count(conn, &format!("{sql} AND (?3 IS NULL OR 1 = 1)"), w);
    Ok(Activity {
        planned: q(format!("SELECT COUNT(*) FROM calendar_entry WHERE status <> 'discarded' AND {}", within("planned_on")))?,
        completed: q(format!("SELECT COUNT(*) FROM calendar_entry WHERE status = 'done' AND {}", within("planned_on")))?,
        skipped_or_deferred: q(format!("SELECT COUNT(*) FROM calendar_entry WHERE status IN ('skipped','deferred') AND {}", within("planned_on")))?,
        focus_sessions: q(format!("SELECT COUNT(*) FROM focus_session WHERE status = 'completed' AND {}", within("ended_at")))?,
        video_sessions: q(format!("SELECT COUNT(*) FROM video_session WHERE status = 'completed' AND {}", within("ended_at")))?,
        reviews: q(format!("SELECT COUNT(*) FROM review_log l WHERE {STANDING} AND {}", within("l.reviewed_at")))?,
        applications: q(format!(
            "SELECT COUNT(*) FROM knowledge_application WHERE id NOT IN (SELECT corrects_id FROM knowledge_application WHERE corrects_id IS NOT NULL) AND {}",
            within("occurred_on")))?,
        captured: q(format!("SELECT COUNT(*) FROM knowledge_item WHERE {} AND {}", own_card("knowledge_item.id"), within("created_at")))?,
    })
}

/// Cards that went up to a state that needs having recalled them. Going down is not an advance.
fn status_reached(conn: &Connection, w: &Windows) -> AppResult<Vec<StatusReached>> {
    let sql = format!(
        "WITH up(status, n) AS (VALUES ('retrieved', 1), ('applied', 2), ('consolidating', 3), ('consolidated', 4))
         SELECT i.domain_id, h.to_status, COUNT(DISTINCT h.item_id)
         FROM knowledge_status_history h JOIN knowledge_item i ON i.id = h.item_id
         JOIN up t ON t.status = h.to_status LEFT JOIN up b ON b.status = h.from_status
         WHERE t.n > ifnull(b.n, 0)
           AND {} GROUP BY i.domain_id, h.to_status ORDER BY i.domain_id, h.to_status",
        within("h.created_at")
    );
    let mut st = conn.prepare(&sql)?;
    let rows = st
        .query_map(params![w.current_start, w.current_end], |r| {
            Ok(StatusReached {
                domain_id: r.get(0)?,
                status: r.get(1)?,
                count: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn applications(conn: &Connection, w: &Windows) -> AppResult<Vec<ApplicationItem>> {
    let sql = format!(
        "SELECT i.id, i.title, i.domain_id, a.kind, a.description, a.occurred_on
         FROM knowledge_application a JOIN knowledge_item i ON i.id = a.item_id
         WHERE a.id NOT IN (SELECT corrects_id FROM knowledge_application WHERE corrects_id IS NOT NULL)
           AND {} ORDER BY a.occurred_on DESC, a.id DESC LIMIT 100",
        within("a.occurred_on")
    );
    let mut st = conn.prepare(&sql)?;
    let rows = st
        .query_map(params![w.current_start, w.current_end], |r| {
            Ok(ApplicationItem {
                item_id: r.get(0)?,
                item_title: r.get(1)?,
                domain_id: r.get(2)?,
                kind: r.get(3)?,
                description: r.get(4)?,
                occurred_on: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn goals(conn: &Connection, w: &Windows) -> AppResult<GoalsSection> {
    let by = |s: &str| -> AppResult<i64> {
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM study_goal WHERE status = ?1",
            [s],
            |r| r.get(0),
        )?)
    };
    let first_achieved = format!(
        "(SELECT MIN({}) FROM study_goal_history h WHERE h.goal_id = g.id
          AND json_extract(h.snapshot_json, '$.status') = 'achieved')",
        secs("h.created_at")
    );
    let sql = format!(
        "SELECT g.id, g.title, g.domain_id FROM study_goal g
         WHERE {first_achieved} >= ?1 AND {first_achieved} < ?2 ORDER BY g.id"
    );
    let mut st = conn.prepare(&sql)?;
    let achieved_in_period = st
        .query_map(params![w.current_start, w.current_end], |r| {
            Ok(GoalRef {
                id: r.get(0)?,
                title: r.get(1)?,
                domain_id: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(GoalsSection {
        active: by("active")?,
        achieved: by("achieved")?,
        paused: by("paused")?,
        achieved_in_period,
    })
}

fn indicator_count(a: &DomainAnalytics, key: &str) -> (i64, Option<i64>) {
    a.groups
        .iter()
        .flat_map(|g| g.indicators.iter())
        .find(|i| i.key == key)
        .map_or((0, None), |i| match &i.value {
            IndicatorValue::Count {
                current, previous, ..
            } => (*current, *previous),
            _ => (0, None),
        })
}

fn recall_n(a: &DomainAnalytics) -> u32 {
    a.groups
        .iter()
        .filter(|g| g.kind == IndicatorKind::Recall)
        .flat_map(|g| g.indicators.iter())
        .find(|i| i.key == "recall_all")
        .map_or(0, |i| match &i.value {
            IndicatorValue::Proportion { comparison } => comparison.current_n,
            _ => 0,
        })
}

fn facts(domains: &[DomainAnalytics], act: &Activity, overdue: i64) -> Facts {
    Facts {
        overdue_reviews: overdue,
        planned: act.planned,
        completed: act.completed,
        domains: domains
            .iter()
            .map(|a| {
                let (focus, focus_prev) = indicator_count(a, "focus_minutes");
                let (video, video_prev) = indicator_count(a, "video_minutes");
                DomainFacts {
                    domain_id: a.domain_id.clone(),
                    domain_name: a.domain_name.clone(),
                    captured: indicator_count(a, "captured").0,
                    reviews: indicator_count(a, "reviews_done").0,
                    recall_n: recall_n(a),
                    applications: indicator_count(a, "applications").0,
                    minutes: focus + video,
                    previous_minutes: match (focus_prev, video_prev) {
                        (Some(f), Some(v)) => Some(f + v),
                        _ => None,
                    },
                }
            })
            .collect(),
    }
}

fn overdue_total(conn: &Connection) -> AppResult<i64> {
    Ok(an::dashboard(conn, None)?
        .overdue_reviews
        .iter()
        .map(|d| d.count)
        .sum())
}

fn build(conn: &Connection, kind: &str, w: Windows, off: i32) -> AppResult<Report> {
    let ids: Vec<String> = conn
        .prepare(
            "SELECT id FROM learning_domain WHERE archived_at IS NULL ORDER BY sort_order, name",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let domains = ids
        .iter()
        .map(|id| an::domain_analytics_in(conn, id, None, w, off))
        .collect::<AppResult<Vec<_>>>()?;
    let act = activity(conn, &w)?;
    let findings = evaluate(&facts(&domains, &act, overdue_total(conn)?));
    let period_start = date_of(w.current_start, off);
    let period_end = date_of(w.current_end - 1, off);
    let milestones = timeline(conn, Some(&period_start), Some(&period_end))?;
    let yearly = if kind == "yearly" {
        Some(yearly(conn, &w, off)?)
    } else {
        None
    };
    Ok(Report {
        kind: kind.into(),
        period_start,
        period_end,
        activity: act,
        domains,
        status_reached: status_reached(conn, &w)?,
        applications: applications(conn, &w)?,
        goals: goals(conn, &w)?,
        findings,
        milestones,
        yearly,
    })
}

fn yearly(conn: &Connection, w: &Windows, off: i32) -> AppResult<Yearly> {
    let year: i64 = date_of(w.current_start, off)[..4].parse().unwrap_or(0);
    let ids: Vec<String> = conn
        .prepare(
            "SELECT id FROM learning_domain WHERE archived_at IS NULL ORDER BY sort_order, name",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut captured_by_month = Vec::new();
    for m in 1..=12u32 {
        let mw =
            month_windows(year, m, off).ok_or_else(|| invalid("year", "Año fuera de rango"))?;
        for id in &ids {
            let n = scalar(
                conn,
                &format!(
                    "SELECT COUNT(*) FROM knowledge_item WHERE domain_id = ?3 AND {} AND {}",
                    own_card("knowledge_item.id"),
                    within("created_at")
                ),
                mw.current_start,
                mw.current_end,
                Some(id),
            )?;
            if n > 0 {
                captured_by_month.push(MonthlyCount {
                    month: m,
                    domain_id: id.clone(),
                    count: n,
                });
            }
        }
    }
    let sql = format!(
        "SELECT i.id, i.title, i.domain_id, MAX(l.elapsed_days)
         FROM review_log l JOIN knowledge_item i ON i.id = l.item_id
         WHERE l.outcome = 'success' AND l.elapsed_days >= 1 AND {STANDING} AND {FROM_MEMORY} AND {} GROUP BY i.id ORDER BY 4 DESC, i.id LIMIT 5",
        within("l.reviewed_at")
    );
    let mut st = conn.prepare(&sql)?;
    let strongest_retention = st
        .query_map(params![w.current_start, w.current_end], |r| {
            Ok(RetentionAchievement {
                item_id: r.get(0)?,
                title: r.get(1)?,
                domain_id: r.get(2)?,
                interval_days: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Yearly {
        captured_by_month,
        strongest_retention,
        english_self_assessments: self_assessments(conn, w, off)?,
        connections_created: scalar(
            conn,
            &format!("SELECT COUNT(*) FROM knowledge_relation WHERE removed_at IS NULL AND (?3 IS NULL OR 1 = 1) AND {}", within("created_at")),
            w.current_start,
            w.current_end,
            None,
        )?,
    })
}

/// CEFR self-assessments recorded in profile snapshots (one entry per change of level).
fn self_assessments(conn: &Connection, w: &Windows, off: i32) -> AppResult<Vec<SelfAssessment>> {
    let sql = format!(
        "SELECT created_at, payload_json FROM profile_snapshot WHERE {} ORDER BY id",
        within("created_at")
    );
    let mut st = conn.prepare(&sql)?;
    let rows = st
        .query_map(params![w.current_start, w.current_end], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut out: Vec<SelfAssessment> = Vec::new();
    for (created, payload) in rows {
        let v: Value = serde_json::from_str(&payload)?;
        let Some(goals) = v.pointer("/data/goals").and_then(Value::as_array) else {
            continue;
        };
        let date = crate::domain::review::parse_iso_secs(&created)
            .map_or_else(|| created.clone(), |s| date_of(s, off));
        for g in goals {
            if g.get("framework").and_then(Value::as_str) != Some("cefr") {
                continue;
            }
            let Some(level) = g.get("currentLevel").and_then(Value::as_str) else {
                continue;
            };
            let domain_id = g
                .get("domainId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let skill_key = g.get("skillKey").and_then(Value::as_str).map(String::from);
            let last = out
                .iter()
                .rev()
                .find(|e| e.domain_id == domain_id && e.skill_key == skill_key);
            if last.is_none_or(|e| e.level != level) {
                out.push(SelfAssessment {
                    date: date.clone(),
                    domain_id,
                    skill_key,
                    level: level.into(),
                });
            }
        }
    }
    Ok(out)
}

// ---------- timeline ----------

fn ev(
    date: &str,
    origin: &str,
    title: String,
    domain_id: Option<String>,
    note: String,
    id: Option<i64>,
) -> TimelineEvent {
    TimelineEvent {
        date: date.chars().take(10).collect(),
        origin: origin.into(),
        title,
        domain_id,
        note,
        milestone_id: id,
    }
}

/// Significant events derived from real records plus the user's own milestones, in date order.
pub fn timeline(
    conn: &Connection,
    from: Option<&str>,
    to: Option<&str>,
) -> AppResult<Vec<TimelineEvent>> {
    let mut out: Vec<TimelineEvent> = Vec::new();
    let mut collect = |sql: &str,
                       f: &dyn Fn(&rusqlite::Row<'_>) -> rusqlite::Result<TimelineEvent>|
     -> AppResult<()> {
        let mut st = conn.prepare(sql)?;
        for e in st.query_map([], |r| f(r))? {
            out.push(e?);
        }
        Ok(())
    };
    collect(
        "SELECT i.domain_id, i.title, MIN(h.created_at), d.name
         FROM knowledge_status_history h JOIN knowledge_item i ON i.id = h.item_id
         JOIN learning_domain d ON d.id = i.domain_id
         WHERE h.to_status = 'consolidated' GROUP BY i.domain_id",
        &|r| {
            Ok(ev(
                &r.get::<_, String>(2)?,
                "derived",
                format!(
                    "Primera tarjeta de {} que recuerdas al cabo de mucho tiempo: {}",
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(1)?
                ),
                Some(r.get(0)?),
                String::new(),
                None,
            ))
        },
    )?;
    collect(
        "SELECT i.domain_id, i.title, MIN(a.occurred_on), d.name
         FROM knowledge_application a JOIN knowledge_item i ON i.id = a.item_id
         JOIN learning_domain d ON d.id = i.domain_id GROUP BY i.domain_id",
        &|r| {
            Ok(ev(
                &r.get::<_, String>(2)?,
                "derived",
                format!(
                    "Primera vez que usas algo de {}: {}",
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(1)?
                ),
                Some(r.get(0)?),
                String::new(),
                None,
            ))
        },
    )?;
    collect(
        "SELECT g.domain_id, g.title, (SELECT MIN(h.created_at) FROM study_goal_history h
            WHERE h.goal_id = g.id AND json_extract(h.snapshot_json, '$.status') = 'achieved')
         FROM study_goal g WHERE g.status = 'achieved'",
        &|r| {
            let at: Option<String> = r.get(2)?;
            Ok(ev(
                &at.unwrap_or_default(),
                "derived",
                format!("Meta conseguida: {}", r.get::<_, String>(1)?),
                Some(r.get(0)?),
                String::new(),
                None,
            ))
        },
    )?;
    collect(
        "SELECT NULL, 'Primera sesión de estudio terminada', MIN(ended_at) FROM focus_session WHERE status = 'completed' HAVING COUNT(*) > 0",
        &|r| Ok(ev(&r.get::<_, String>(2)?, "derived", r.get(1)?, None, String::new(), None)),
    )?;
    collect(
        "SELECT NULL, 'Primer vídeo estudiado hasta el final', MIN(ended_at) FROM video_session WHERE status = 'completed' HAVING COUNT(*) > 0",
        &|r| Ok(ev(&r.get::<_, String>(2)?, "derived", r.get(1)?, None, String::new(), None)),
    )?;
    collect(
        "SELECT m.domain_id, m.title, m.occurred_on, m.note, m.id FROM milestone m
         WHERE m.id NOT IN (SELECT supersedes_id FROM milestone WHERE supersedes_id IS NOT NULL)",
        &|r| {
            Ok(ev(
                &r.get::<_, String>(2)?,
                "manual",
                r.get(1)?,
                r.get(0)?,
                r.get(3)?,
                Some(r.get(4)?),
            ))
        },
    )?;
    out.retain(|e| {
        !e.date.is_empty()
            && from.is_none_or(|f| e.date.as_str() >= f)
            && to.is_none_or(|t| e.date.as_str() <= t)
    });
    out.sort_by(|a, b| a.date.cmp(&b.date).then(a.title.cmp(&b.title)));
    Ok(out)
}

pub fn add_milestone(
    conn: &Connection,
    occurred_on: &str,
    title: &str,
    domain_id: Option<&str>,
    note: &str,
    supersedes: Option<i64>,
) -> AppResult<i64> {
    if title.trim().is_empty() {
        return Err(invalid("title", "El título es obligatorio"));
    }
    for (path, text, max) in [("title", title, TITLE_MAX), ("note", note, TEXT_MAX)] {
        if text.chars().count() > max {
            return Err(invalid(
                path,
                &format!("Escribe como mucho {max} caracteres"),
            ));
        }
    }
    let ok: bool = conn
        .query_row("SELECT date(?1) = ?1", [occurred_on], |r| {
            r.get::<_, Option<bool>>(0)
        })?
        .unwrap_or(false);
    if !ok {
        return Err(invalid("occurredOn", "Fecha no válida (AAAA-MM-DD)"));
    }
    conn.execute(
        "INSERT INTO milestone (occurred_on, title, domain_id, note, supersedes_id) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![occurred_on, title.trim(), domain_id, note, supersedes],
    )
    .map_err(|e| match e {
        rusqlite::Error::SqliteFailure(f, _) if f.extended_code == 787 || f.extended_code == 2067 => {
            invalid("supersedesId", "Ese hito no existe o ya tiene una corrección")
        }
        other => other.into(),
    })?;
    Ok(conn.last_insert_rowid())
}

// ---------- snapshots ----------

pub fn generate(
    conn: &Connection,
    kind: &str,
    year: i64,
    month: Option<u32>,
    offset_minutes: Option<i32>,
) -> AppResult<StoredReport> {
    let off = offset(conn, offset_minutes)?;
    let w = match (kind, month) {
        ("monthly", Some(m)) => month_windows(year, m, off),
        ("yearly", None) => year_windows(year, off),
        ("monthly", None) => return Err(invalid("month", "El informe mensual necesita un mes")),
        ("yearly", Some(_)) => return Err(invalid("month", "El informe anual no lleva mes")),
        _ => return Err(invalid("kind", "Tipo de informe desconocido")),
    }
    .ok_or_else(|| invalid("period", "Periodo fuera de rango"))?;
    let report = build(conn, kind, w, off)?;
    conn.execute(
        "INSERT INTO report_snapshot (kind, period_start, period_end, utc_offset_minutes, schema_version, payload_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![kind, report.period_start, report.period_end, off, SCHEMA_VERSION, serde_json::to_string(&report)?],
    )?;
    let id = conn.last_insert_rowid();
    get(conn, id)
}

pub fn get(conn: &Connection, id: i64) -> AppResult<StoredReport> {
    let (generated_at, payload): (String, String) = conn
        .query_row(
            "SELECT generated_at, payload_json FROM report_snapshot WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AppError::NotFound(format!("Informe {id}")),
            other => other.into(),
        })?;
    Ok(StoredReport {
        id,
        generated_at,
        report: serde_json::from_str(&payload)?,
    })
}

pub fn list(conn: &Connection) -> AppResult<Vec<ReportSummary>> {
    let mut st = conn.prepare("SELECT id, kind, period_start, period_end, generated_at FROM report_snapshot ORDER BY id DESC")?;
    let rows = st
        .query_map([], |r| {
            Ok(ReportSummary {
                id: r.get(0)?,
                kind: r.get(1)?,
                period_start: r.get(2)?,
                period_end: r.get(3)?,
                generated_at: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

#[cfg(test)]
#[path = "reports_tests.rs"]
mod tests;
