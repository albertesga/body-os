//! Read-only analytics queries over the existing learning records. Nothing here writes; every
//! figure is recomputed from the source tables on demand, so history is never overwritten.
use rusqlite::{params, Connection};
use serde::Serialize;

use super::calendar::{list_kinds, today_string, EntryKind};
use super::review::db_now;
use super::starter_pack::own_card;
use crate::domain::analytics::model::{
    count_value, median, rubric_bands, Indicator, IndicatorKind, IndicatorValue,
    RubricDistribution, RUBRIC_NOTE,
};
use crate::domain::analytics::period::{windows, Period, Windows};
use crate::domain::analytics::stats::{compare_proportions, ProportionComparison};
use crate::error::{AppError, AppResult};

/// Recall counts as "long-term" when the previous review was at least this many days earlier.
/// Product convention, configurable later; not a scientific threshold.
pub const LONG_TERM_DAYS: f64 = 30.0;
/// Minimum comparable observations per period to declare a trend (product convention).
pub const MIN_OBSERVATIONS: u32 = crate::domain::analytics::stats::DEFAULT_MIN_OBSERVATIONS;

pub(crate) const SECS: &str = "CAST(strftime('%s', {c}) AS INTEGER)";

pub(crate) fn secs(col: &str) -> String {
    SECS.replace("{c}", col)
}

/// `[start, end)` filter over a timestamp column, parameters ?1 and ?2.
pub(crate) fn within(col: &str) -> String {
    format!("{s} >= ?1 AND {s} < ?2", s = secs(col))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndicatorGroup {
    pub kind: IndicatorKind,
    pub title: String,
    pub indicators: Vec<Indicator>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DimensionResult {
    pub dimension_key: String,
    pub label: String,
    pub comparison: ProportionComparison,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainAnalytics {
    pub domain_id: String,
    pub domain_name: String,
    /// `None` for custom windows such as a calendar month or year (reports).
    pub period: Option<Period>,
    pub windows: Windows,
    pub groups: Vec<IndicatorGroup>,
    pub practice_by_dimension: Vec<DimensionResult>,
    pub rubrics: Vec<RubricDistribution>,
    pub rubric_note: String,
    pub limitations: Vec<String>,
}

fn domain_name(conn: &Connection, id: &str) -> AppResult<String> {
    conn.query_row(
        "SELECT name FROM learning_domain WHERE id = ?1",
        [id],
        |r| r.get(0),
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => AppError::NotFound(format!("Dominio {id}")),
        other => other.into(),
    })
}

pub(crate) fn scalar(
    conn: &Connection,
    sql: &str,
    start: i64,
    end: i64,
    domain: Option<&str>,
) -> AppResult<i64> {
    Ok(conn.query_row(sql, params![start, end, domain], |r| r.get(0))?)
}

/// Counts in the current window and, when there is one, in the previous window.
fn pair(
    conn: &Connection,
    sql: &str,
    w: &Windows,
    domain: Option<&str>,
) -> AppResult<(i64, Option<i64>)> {
    let cur = scalar(conn, sql, w.current_start, w.current_end, domain)?;
    let prev = match (w.previous_start, w.previous_end) {
        (Some(s), Some(e)) => Some(scalar(conn, sql, s, e, domain)?),
        _ => None,
    };
    Ok((cur, prev))
}

#[allow(clippy::too_many_arguments)]
fn count_indicator(
    conn: &Connection,
    w: &Windows,
    domain: Option<&str>,
    key: &str,
    label: &str,
    kind: IndicatorKind,
    unit: &str,
    description: &str,
    sql: &str,
) -> AppResult<Indicator> {
    let (cur, prev) = pair(conn, sql, w, domain)?;
    Ok(Indicator {
        key: key.into(),
        label: label.into(),
        kind,
        unit: unit.into(),
        description: description.into(),
        value: count_value(cur, prev),
    })
}

/// `(successes, n)` of a proportion query returning two columns.
fn rate_pair(
    conn: &Connection,
    sql: &str,
    start: i64,
    end: i64,
    domain: Option<&str>,
) -> AppResult<(u32, u32)> {
    Ok(conn.query_row(sql, params![start, end, domain], |r| {
        let s: i64 = r.get(0)?;
        let n: i64 = r.get(1)?;
        Ok((s as u32, n as u32))
    })?)
}

#[allow(clippy::too_many_arguments)]
fn proportion_indicator(
    conn: &Connection,
    w: &Windows,
    domain: Option<&str>,
    key: &str,
    label: &str,
    kind: IndicatorKind,
    description: &str,
    sql: &str,
) -> AppResult<Indicator> {
    let (cs, cn) = rate_pair(conn, sql, w.current_start, w.current_end, domain)?;
    let (ps, pn) = match (w.previous_start, w.previous_end) {
        (Some(s), Some(e)) => rate_pair(conn, sql, s, e, domain)?,
        _ => (0, 0),
    };
    let value = if cn == 0 && pn == 0 {
        IndicatorValue::NoData
    } else {
        IndicatorValue::Proportion {
            comparison: compare_proportions(cs, cn, ps, pn, MIN_OBSERVATIONS),
        }
    };
    Ok(Indicator {
        key: key.into(),
        label: label.into(),
        kind,
        unit: "% correcto".into(),
        description: description.into(),
        value,
    })
}

/// SQL condition: no correction replaces this row of `review_log l`, so each answer counts once.
pub(crate) const STANDING: &str = "NOT EXISTS (SELECT 1 FROM review_log v WHERE v.voids_id = l.id)";

/// SQL condition: the answer of `review_log l` was not in view. Choosing among options or ordering
/// facts that are on screen is not recalling them.
pub(crate) const FROM_MEMORY: &str =
    "l.knowledge_state <> 'recognition' AND l.question_type <> 'timeline_reconstruction'";

fn review_rate_sql(extra: &str) -> String {
    format!(
        "SELECT COALESCE(SUM(l.outcome = 'success'), 0), COUNT(*)
         FROM review_log l JOIN knowledge_item i ON i.id = l.item_id
         WHERE {STANDING} AND {} AND (?3 IS NULL OR i.domain_id = ?3) {extra}",
        within("l.reviewed_at")
    )
}

pub fn domain_analytics(
    conn: &Connection,
    domain_id: &str,
    period: Period,
    offset_minutes: Option<i32>,
) -> AppResult<DomainAnalytics> {
    let (_, _, off) = today_string(conn, offset_minutes)?;
    let now = db_now(conn)?;
    let w = windows(period, now, off);
    domain_analytics_in(conn, domain_id, Some(period), w, off)
}

/// Analytics of one domain over explicit windows (current and optional previous).
pub fn domain_analytics_in(
    conn: &Connection,
    domain_id: &str,
    period: Option<Period>,
    w: Windows,
    off: i32,
) -> AppResult<DomainAnalytics> {
    let name = domain_name(conn, domain_id)?;
    let d = Some(domain_id);
    use IndicatorKind::*;

    let consumption = vec![
        count_indicator(
            conn, &w, d, "captured", "Tarjetas tuyas añadidas", Consumption, "tarjetas",
            "Tarjetas creadas por ti en el periodo; las que trae la app no cuentan. Añadir no es haber aprendido.",
            &format!("SELECT COUNT(*) FROM knowledge_item WHERE (?3 IS NULL OR domain_id = ?3) AND {} AND {}", own_card("knowledge_item.id"), within("created_at")),
        )?,
        count_indicator(
            conn, &w, d, "video_minutes", "Vídeo visto", Consumption, "min",
            "Minutos activos de sesiones de vídeo completadas.",
            &format!("SELECT COALESCE(SUM(active_seconds), 0) / 60 FROM video_session WHERE status = 'completed' AND (?3 IS NULL OR domain_id = ?3) AND {}", within("ended_at")),
        )?,
    ];

    let recall = vec![
        proportion_indicator(
            conn, &w, d, "recall_all", "Recuerdo de un día para otro", Recall,
            "Respuestas correctas de memoria en un día posterior al del repaso anterior. Elegir entre opciones y ordenar no cuentan.",
            &review_rate_sql(&format!(
                "AND {FROM_MEMORY} AND date(julianday(l.reviewed_at) - l.elapsed_days, '{off} minutes') < date(l.reviewed_at, '{off} minutes')"
            )),
        )?,
        proportion_indicator(
            conn, &w, d, "recall_meaning", "Recuerdo de significado", Recall,
            "Solo preguntas de recuerdo de significado; se muestra aparte del recuerdo de forma.",
            &review_rate_sql("AND l.knowledge_state = 'meaning_recall'"),
        )?,
        proportion_indicator(
            conn, &w, d, "recall_form", "Recuerdo de forma", Recall,
            "Solo preguntas de recuerdo de la forma (cómo se dice o escribe).",
            &review_rate_sql("AND l.knowledge_state = 'form_recall'"),
        )?,
        proportion_indicator(
            conn, &w, d, "recall_long_term", "Recuerdo a largo plazo", Recall,
            &format!("Respuestas de memoria con al menos {LONG_TERM_DAYS} días desde el repaso anterior (convención de la app)."),
            &review_rate_sql(&format!("AND {FROM_MEMORY} AND l.elapsed_days >= {LONG_TERM_DAYS}")),
        )?,
        count_indicator(
            conn, &w, d, "reviews_done", "Repasos realizados", Recall, "repasos",
            "Número de repasos registrados.",
            &format!("SELECT COUNT(*) FROM review_log l JOIN knowledge_item i ON i.id = l.item_id WHERE {STANDING} AND (?3 IS NULL OR i.domain_id = ?3) AND {}", within("l.reviewed_at")),
        )?,
    ];

    let application = vec![
        count_indicator(
            conn, &w, d, "applications", "Aplicaciones registradas", Application, "aplicaciones",
            "Usos del conocimiento en escritura, habla o la vida real (sin correcciones duplicadas).",
            &format!(
                "SELECT COUNT(*) FROM knowledge_application a JOIN knowledge_item i ON i.id = a.item_id
                 WHERE (?3 IS NULL OR i.domain_id = ?3)
                   AND a.id NOT IN (SELECT corrects_id FROM knowledge_application WHERE corrects_id IS NOT NULL)
                   AND {}", within("a.occurred_on")),
        )?,
        proportion_indicator(
            conn, &w, d, "production_success", "Producción evaluada", Application,
            "Intentos de práctica de producción o aplicación con resultado correcto.",
            &format!(
                "SELECT COALESCE(SUM(p.outcome = 'success'), 0), COUNT(*) FROM practice_attempt p
                 WHERE p.outcome IS NOT NULL AND p.dimension_key IN (
                   SELECT key FROM capability_dimension
                   WHERE key IN ('ge_application','en_productive','en_written','en_oral','rh_written','rh_oral','hu_ideas','hu_delivery'))
                   AND (?3 IS NULL OR p.domain_id = ?3) AND {}", within("p.occurred_at")),
        )?,
    ];

    let activity = vec![
        count_indicator(
            conn, &w, d, "focus_sessions", "Sesiones de estudio completadas", Activity, "sesiones",
            "Sesiones de estudio completadas.",
            &format!("SELECT COUNT(*) FROM focus_session WHERE status = 'completed' AND (?3 IS NULL OR domain_id = ?3) AND {}", within("ended_at")),
        )?,
        count_indicator(
            conn, &w, d, "focus_minutes", "Tiempo en sesiones de estudio", Activity, "min",
            "Minutos activos de sesiones de estudio completadas.",
            &format!("SELECT COALESCE(SUM(active_seconds), 0) / 60 FROM focus_session WHERE status = 'completed' AND (?3 IS NULL OR domain_id = ?3) AND {}", within("ended_at")),
        )?,
        count_indicator(
            conn, &w, d, "review_days", "Días con repaso", Activity, "días",
            "Días locales con al menos un repaso (consistencia, no rendimiento).",
            &format!(
                "SELECT COUNT(DISTINCT date(l.reviewed_at, printf('%+d minutes', {off})))
                 FROM review_log l JOIN knowledge_item i ON i.id = l.item_id
                 WHERE (?3 IS NULL OR i.domain_id = ?3) AND {}", within("l.reviewed_at")),
        )?,
    ];

    let groups = vec![
        group(Consumption, "Consumo", consumption),
        group(Recall, "Recuerdo", recall),
        group(Application, "Aplicación", application),
        group(Activity, "Actividad", activity),
    ];

    let practice_by_dimension = practice_by_dimension(conn, &w, domain_id)?;
    let rubrics = rubrics(conn, &w, domain_id)?;
    let mut limitations = vec![
        format!("Una tendencia solo se declara con al menos {MIN_OBSERVATIONS} respuestas en cada periodo y si el intervalo de la diferencia no incluye el cero (convención de la app)."),
        "Muchos aciertos los valoras tú y varias respuestas pueden ser de la misma tarjeta: el intervalo es orientativo.".into(),
        "Los repasos se adaptan a ti: cambian los intervalos y la dificultad, así que dos periodos nunca son del todo comparables.".into(),
    ];
    if w.previous_start.is_none() {
        limitations.push("«Todo el tiempo» no tiene periodo previo con el que comparar.".into());
    }
    Ok(DomainAnalytics {
        domain_id: domain_id.into(),
        domain_name: name,
        period,
        windows: w,
        groups,
        practice_by_dimension,
        rubrics,
        rubric_note: RUBRIC_NOTE.into(),
        limitations,
    })
}

fn group(kind: IndicatorKind, title: &str, indicators: Vec<Indicator>) -> IndicatorGroup {
    IndicatorGroup {
        kind,
        title: title.into(),
        indicators,
    }
}

fn practice_by_dimension(
    conn: &Connection,
    w: &Windows,
    domain_id: &str,
) -> AppResult<Vec<DimensionResult>> {
    let sql = format!(
        "SELECT p.dimension_key, cd.label, COALESCE(SUM(p.outcome = 'success'), 0), COUNT(*)
         FROM practice_attempt p JOIN capability_dimension cd ON cd.key = p.dimension_key
         WHERE p.outcome IS NOT NULL AND p.domain_id = ?3 AND {} GROUP BY p.dimension_key, cd.label",
        within("p.occurred_at")
    );
    let read = |start: i64, end: i64| -> AppResult<Vec<(String, String, u32, u32)>> {
        let mut st = conn.prepare(&sql)?;
        let rows = st.query_map(params![start, end, domain_id], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get::<_, i64>(2)? as u32,
                r.get::<_, i64>(3)? as u32,
            ))
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    };
    let cur = read(w.current_start, w.current_end)?;
    let prev = match (w.previous_start, w.previous_end) {
        (Some(s), Some(e)) => read(s, e)?,
        _ => Vec::new(),
    };
    let mut keys: Vec<(String, String)> = cur.iter().map(|c| (c.0.clone(), c.1.clone())).collect();
    for p in &prev {
        if !keys.iter().any(|k| k.0 == p.0) {
            keys.push((p.0.clone(), p.1.clone()));
        }
    }
    keys.sort();
    Ok(keys
        .into_iter()
        .map(|(key, label)| {
            let c = cur
                .iter()
                .find(|x| x.0 == key)
                .map_or((0, 0), |x| (x.2, x.3));
            let p = prev
                .iter()
                .find(|x| x.0 == key)
                .map_or((0, 0), |x| (x.2, x.3));
            DimensionResult {
                dimension_key: key,
                label,
                comparison: compare_proportions(c.0, c.1, p.0, p.1, MIN_OBSERVATIONS),
            }
        })
        .collect())
}

fn rubrics(conn: &Connection, w: &Windows, domain_id: &str) -> AppResult<Vec<RubricDistribution>> {
    let sql = format!(
        "SELECT p.dimension_key, cd.label, s.rubric_ratio
         FROM skill_practice_log s
         JOIN practice_attempt p ON p.id = s.practice_attempt_id
         JOIN capability_dimension cd ON cd.key = p.dimension_key
         WHERE s.rubric_ratio IS NOT NULL AND p.domain_id = ?3 AND {}
         ORDER BY p.dimension_key",
        within("s.occurred_at")
    );
    let mut st = conn.prepare(&sql)?;
    let rows = st
        .query_map(params![w.current_start, w.current_end, domain_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, f64>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut out: Vec<(String, String, Vec<f64>)> = Vec::new();
    for (k, l, v) in rows {
        match out.last_mut() {
            Some(last) if last.0 == k => last.2.push(v),
            _ => out.push((k, l, vec![v])),
        }
    }
    Ok(out
        .into_iter()
        .map(|(k, l, v)| RubricDistribution {
            dimension_key: k,
            dimension_label: l,
            n: v.len() as u32,
            bands: rubric_bands(&v),
            median: median(&v),
        })
        .collect())
}

// ---------- cross-domain ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrossDomain {
    pub period: Period,
    pub windows: Windows,
    /// One independent panel per domain; there is no total across domains.
    pub domains: Vec<DomainAnalytics>,
    /// Indicators that are not tied to one domain, each on its own.
    pub shared: Vec<Indicator>,
    pub planned_vs_completed: PlannedVsCompleted,
    pub goals: GoalCounts,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedVsCompleted {
    pub planned: i64,
    pub completed: i64,
    pub skipped_or_deferred: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalCounts {
    pub active: i64,
    pub achieved: i64,
    pub paused: i64,
}

pub fn cross_domain(
    conn: &Connection,
    period: Period,
    offset_minutes: Option<i32>,
) -> AppResult<CrossDomain> {
    let (_, _, off) = today_string(conn, offset_minutes)?;
    let now = db_now(conn)?;
    let w = windows(period, now, off);
    let ids: Vec<String> = conn
        .prepare(
            "SELECT id FROM learning_domain WHERE archived_at IS NULL ORDER BY sort_order, name",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let domains = ids
        .iter()
        .map(|id| domain_analytics(conn, id, period, Some(off)))
        .collect::<AppResult<Vec<_>>>()?;
    let shared = vec![count_indicator(
        conn, &w, None, "connections", "Conexiones entre conocimientos", IndicatorKind::Consumption, "relaciones",
        "Relaciones entre tarjetas creadas en el periodo y no eliminadas.",
        &format!("SELECT COUNT(*) FROM knowledge_relation WHERE removed_at IS NULL AND (?3 IS NULL OR 1 = 1) AND {}", within("created_at")),
    )?];
    let planned = pair(
        conn,
        &format!("SELECT COUNT(*) FROM calendar_entry WHERE status <> 'discarded' AND (?3 IS NULL OR 1 = 1) AND {}", within("planned_on")),
        &w,
        None,
    )?
    .0;
    let completed = scalar(
        conn,
        &format!("SELECT COUNT(*) FROM calendar_entry WHERE status = 'done' AND (?3 IS NULL OR 1 = 1) AND {}", within("planned_on")),
        w.current_start,
        w.current_end,
        None,
    )?;
    let skipped = scalar(
        conn,
        &format!("SELECT COUNT(*) FROM calendar_entry WHERE status IN ('skipped','deferred') AND (?3 IS NULL OR 1 = 1) AND {}", within("planned_on")),
        w.current_start,
        w.current_end,
        None,
    )?;
    let goal = |s: &str| -> AppResult<i64> {
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM study_goal WHERE status = ?1",
            [s],
            |r| r.get(0),
        )?)
    };
    Ok(CrossDomain {
        period,
        windows: w,
        domains,
        shared,
        planned_vs_completed: PlannedVsCompleted {
            planned,
            completed,
            skipped_or_deferred: skipped,
        },
        goals: GoalCounts {
            active: goal("active")?,
            achieved: goal("achieved")?,
            paused: goal("paused")?,
        },
    })
}

// ---------- dashboard ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodayEntry {
    pub id: i64,
    pub title: String,
    pub kind_label: String,
    pub domain_id: Option<String>,
    pub minutes: i64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainCount {
    pub domain_id: String,
    pub domain_name: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalBrief {
    pub id: i64,
    pub title: String,
    pub domain_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentCard {
    pub id: i64,
    pub title: String,
    pub domain_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentActivity {
    pub kind: String,
    pub domain_id: Option<String>,
    pub label: String,
    pub at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub today: String,
    pub plan: Vec<TodayEntry>,
    pub plan_planned: i64,
    pub plan_completed: i64,
    pub overdue_reviews: Vec<DomainCount>,
    pub available_sessions: Vec<EntryKind>,
    pub active_goals: Vec<GoalBrief>,
    pub recent_cards: Vec<RecentCard>,
    pub recent_activity: Vec<RecentActivity>,
}

pub fn dashboard(conn: &Connection, offset_minutes: Option<i32>) -> AppResult<Dashboard> {
    let (today, _, _) = today_string(conn, offset_minutes)?;
    let plan = conn
        .prepare(
            "SELECT e.id, e.title, k.label, e.domain_id, e.planned_minutes, e.status, e.kind_key
             FROM calendar_entry e JOIN calendar_entry_kind k ON k.key = e.kind_key
             WHERE e.planned_on = ?1 AND e.status <> 'discarded'
             ORDER BY COALESCE(e.start_time, '99:99'), e.id",
        )?
        .query_map([&today], |r| {
            Ok(TodayEntry {
                id: r.get(0)?,
                title: r.get(1)?,
                kind_label: super::calendar::kind_label(&r.get::<_, String>(6)?, r.get(2)?),
                domain_id: r.get(3)?,
                minutes: r.get(4)?,
                status: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let plan_planned = plan.len() as i64;
    let plan_completed = plan.iter().filter(|e| e.status == "done").count() as i64;
    let overdue_reviews = conn
        .prepare(
            "SELECT d.id, d.name, COUNT(*)
             FROM review_schedule s
             JOIN retrieval_prompt p ON p.id = s.prompt_id AND p.archived_at IS NULL
             JOIN knowledge_item i ON i.id = p.item_id AND i.archived_at IS NULL
             JOIN learning_domain d ON d.id = i.domain_id
             WHERE s.phase <> 'new' AND s.due_at <= strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             GROUP BY d.id, d.name ORDER BY d.sort_order, d.name",
        )?
        .query_map([], |r| {
            Ok(DomainCount {
                domain_id: r.get(0)?,
                domain_name: r.get(1)?,
                count: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let active_goals = conn
        .prepare("SELECT id, title, domain_id FROM study_goal WHERE status = 'active' ORDER BY priority DESC, id")?
        .query_map([], |r| Ok(GoalBrief { id: r.get(0)?, title: r.get(1)?, domain_id: r.get(2)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    let recent_cards = conn
        .prepare(&format!("SELECT id, title, domain_id, created_at FROM knowledge_item WHERE archived_at IS NULL AND {} ORDER BY created_at DESC, id DESC LIMIT 5", own_card("knowledge_item.id")))?
        .query_map([], |r| {
            Ok(RecentCard { id: r.get(0)?, title: r.get(1)?, domain_id: r.get(2)?, created_at: r.get(3)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let recent_activity = conn
        .prepare(
            "SELECT kind, domain_id, label, at FROM (
               SELECT 'focus' AS kind, domain_id, 'Sesión de estudio completada' AS label, ended_at AS at
                 FROM focus_session WHERE status = 'completed'
               UNION ALL
               SELECT 'video', domain_id, 'Sesión de vídeo completada', ended_at
                 FROM video_session WHERE status = 'completed'
               UNION ALL
               SELECT 'practice', domain_id, 'Práctica registrada', occurred_at
                 FROM practice_attempt WHERE outcome IS NOT NULL
               UNION ALL
               SELECT 'application', i.domain_id, 'Aplicación registrada', a.created_at
                 FROM knowledge_application a JOIN knowledge_item i ON i.id = a.item_id
             ) ORDER BY at DESC LIMIT 8",
        )?
        .query_map([], |r| {
            Ok(RecentActivity {
                kind: r.get(0)?,
                domain_id: r.get(1)?,
                label: r.get(2)?,
                at: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Dashboard {
        today,
        plan,
        plan_planned,
        plan_completed,
        overdue_reviews,
        available_sessions: list_kinds(conn)?
            .into_iter()
            .filter(|k| k.launchable)
            .collect(),
        active_goals,
        recent_cards,
        recent_activity,
    })
}

#[cfg(test)]
#[path = "analytics_tests.rs"]
mod tests;
