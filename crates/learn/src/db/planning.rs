//! Planning repository (Phase 9): builds the deterministic daily plan and the rule-based
//! recommendations from the current local data, accepts plan blocks as calendar entries and
//! records feedback on recommendations. Nothing here stores the plan itself.
use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use ts_rs::TS;

use super::calendar::{
    self as cal_db, availability, create_entry, day_info, local_date_of, session_max, today_string,
};
use super::focus::count_new;
use super::goals::list_goals;
use super::review::{get_queue, get_settings as review_settings};
use super::skill_practice::get_queue as skill_queue;
use crate::domain::calendar::{self as cal, EntryInput};
use crate::domain::daily_plan::{
    build_plan, DomainInput, GoalBrief, Plan, PlanInput, SkillBrief, StarterBrief,
};
use crate::domain::goals::Deadline;
use crate::domain::historical_date::iso_day_number;
use crate::domain::recommendations::{
    recommend, CardRef, Feedback, GoalPace, Overdue, Pair, Recommendations, Revisit, Snapshot,
    StaleSkill, Thresholds, TimelineGroup,
};
use crate::domain::review::{local_date_string, local_day, parse_iso_secs};
use crate::domain::starter_pack::is_workshop;
use crate::error::{AppError, AppResult, Issue};

fn invalid(path: &str, msg: impl Into<String>) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

fn no_profile(date: &str) -> Plan {
    Plan {
        date: date.into(),
        status: "no_profile".into(),
        budget_minutes: 0,
        planned_minutes: 0,
        blocks: vec![],
        notes: vec![
            "Completa tu perfil de aprendizaje (presupuesto de tiempo) para ver un plan diario."
                .into(),
        ],
        light: false,
    }
}

/// Minutes of completed Focus and video sessions per local date (last `days` days).
pub(crate) fn spent_by_day(
    conn: &Connection,
    off: i32,
    from_day: i64,
) -> AppResult<Vec<(String, String, i64)>> {
    let lo = format!("{}T00:00:00Z", local_date_string(from_day - 1));
    let mut out = Vec::new();
    for sql in [
        "SELECT domain_id, ended_at, active_seconds, planned_minutes * 60 FROM focus_session WHERE status = 'completed' AND ended_at >= ?1",
        "SELECT domain_id, ended_at, active_seconds, 0 FROM video_session WHERE status = 'completed' AND ended_at >= ?1",
    ] {
        let mut st = conn.prepare(sql)?;
        for r in st.query_map([&lo], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, i64>(3)?)))? {
            let (dom, ended, secs, fallback) = r?;
            if let Some(d) = local_date_of(&ended, off) {
                out.push((d, dom, (secs.unwrap_or(fallback) + 30) / 60));
            }
        }
    }
    Ok(out)
}

/// Minutes studied today in completed sessions.
pub fn spent_today(conn: &Connection, o: Option<i32>) -> AppResult<i64> {
    let (today_s, today_day, off) = today_string(conn, o)?;
    Ok(spent_by_day(conn, off, today_day)?
        .iter()
        .filter(|s| s.0 == today_s)
        .map(|s| s.2)
        .sum())
}

pub fn get_plan(
    conn: &Connection,
    date: Option<&str>,
    light: bool,
    o: Option<i32>,
) -> AppResult<Plan> {
    let (today_s, today_day, off) = today_string(conn, o)?;
    let date = date.unwrap_or(&today_s).to_string();
    let Some(day) = iso_day_number(&date) else {
        return Err(invalid("date", "Fecha no válida"));
    };
    if date < today_s {
        return Err(invalid(
            "date",
            "El plan solo se calcula para hoy o días futuros",
        ));
    }
    let completed: Option<String> = conn
        .query_row(
            "SELECT onboarding_completed_at FROM user_profile WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    if completed.is_none() {
        return Ok(no_profile(&date));
    }
    let (daily, weekly, share, max_new) = conn.query_row(
        "SELECT daily_minutes, weekly_minutes, review_share_pct, max_new_concepts FROM learning_budget WHERE id = 1",
        [],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, u32>(2)?, r.get::<_, u32>(3)?)),
    )?;
    let av = availability(conn)?;
    let info = day_info(conn, day, &av)?;
    let week_start = today_day - i64::from(cal::weekday_mon0(today_day));
    // Workshops are apart from the minutes of the profile.
    let mut spent = spent_by_day(conn, off, week_start)?;
    spent.retain(|s| !is_workshop(&s.1));
    let week_start_s = local_date_string(week_start);
    let spent_week: i64 = spent
        .iter()
        .filter(|s| s.0 >= week_start_s && s.0 <= today_s)
        .map(|s| s.2)
        .sum();
    let spent_today: i64 = if date == today_s {
        spent.iter().filter(|s| s.0 == today_s).map(|s| s.2).sum()
    } else {
        0
    };

    let launchable: BTreeSet<String> = cal_db::list_kinds(conn)?
        .into_iter()
        .filter(|k| k.launchable)
        .map(|k| k.key)
        .collect();
    let video_available: bool =
        conn.query_row("SELECT EXISTS (SELECT 1 FROM video_source)", [], |r| {
            r.get::<_, i64>(0)
        })? == 1;
    let rs = review_settings(conn)?;

    let mut domains = Vec::new();
    {
        let mut st = conn.prepare(
            "SELECT d.id, d.name, c.weekly_minutes, c.priority_rank, c.preferred_format
             FROM user_domain_config c JOIN learning_domain d ON d.id = c.domain_id
             WHERE c.is_selected = 1 AND d.archived_at IS NULL ORDER BY d.sort_order, d.id",
        )?;
        let rows = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, u32>(2)?,
                    r.get::<_, Option<u32>>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        for (id, name, weekly_minutes, priority_rank, preferred_format) in rows {
            let q = get_queue(conn, Some(&id), Some(off))?;
            let due = q.items.iter().filter(|i| !i.is_new).count() as u32;
            let review_minutes = if due == 0 {
                0
            } else {
                (due * rs.default_seconds_per_review)
                    .div_ceil(60)
                    .max(crate::domain::daily_plan::MIN_BLOCK)
            };
            let skills = skill_queue(conn, Some(&id), Some(off))?
                .today
                .into_iter()
                .filter_map(|s| {
                    s.plan_id.map(|p| SkillBrief {
                        plan_id: p,
                        label: s.skill_label.unwrap_or(s.title),
                    })
                })
                .collect();
            let goals = list_goals(conn, Some(&id), Some("active"), Some(off))?
                .into_iter()
                .map(|g| GoalBrief {
                    id: g.id,
                    title: g.title,
                    priority: g.priority.clamp(1, 3) as u8,
                    days_left: match g.deadline {
                        Deadline::Pace { days_left, .. } => Some(days_left),
                        _ => None,
                    },
                })
                .collect();
            let starter = super::starter_pack::plan_info(conn, &id)?;
            domains.push(DomainInput {
                starter_current: starter.as_ref().and_then(|s| s.current.clone()).map(
                    |(title, order, pending)| StarterBrief {
                        title,
                        order,
                        pending,
                    },
                ),
                starter_unimported: starter.and_then(|s| s.unimported),
                spent_week_minutes: spent
                    .iter()
                    .filter(|s| s.1 == id && s.0 >= week_start_s && s.0 <= today_s)
                    .map(|s| s.2)
                    .sum(),
                new_cards: count_new(conn, &id)?,
                id,
                name,
                weekly_minutes,
                priority_rank,
                preferred_format,
                due_reviews: due,
                review_minutes,
                skills_due: skills,
                goals,
                video_available,
            });
        }
    }
    let input = PlanInput {
        date,
        is_study_day: info.is_study_day,
        rest_reason: (!info.rest_reason.is_empty()).then(|| info.rest_reason.clone()),
        available_today: info.available_minutes,
        daily_minutes: daily,
        weekly_minutes: weekly,
        spent_today,
        spent_week,
        review_share_pct: share,
        max_new_concepts: max_new,
        session_max: session_max(conn)?,
        domains,
        launchable,
        light,
    };
    Ok(build_plan(&input))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptBlock {
    pub kind_key: String,
    pub domain_id: Option<String>,
    pub title: String,
    pub minutes: u32,
    pub linked_kind: Option<String>,
    pub linked_id: Option<i64>,
    #[serde(default)]
    pub notes: String,
}

/// Creates one planned calendar entry (origin `plan`) per accepted block. Nothing is started.
/// All blocks are validated first so a bad one does not leave the others half-created.
pub fn accept_blocks(
    conn: &mut Connection,
    date: &str,
    blocks: &[AcceptBlock],
) -> AppResult<Vec<i64>> {
    if blocks.is_empty() {
        return Err(invalid("blocks", "No hay bloques que aceptar"));
    }
    if blocks.len() > 20 {
        return Err(invalid("blocks", "Demasiados bloques"));
    }
    let max = session_max(conn)?;
    let inputs: Vec<EntryInput> = blocks
        .iter()
        .map(|b| EntryInput {
            kind_key: b.kind_key.clone(),
            domain_id: b.domain_id.clone(),
            title: b.title.clone(),
            planned_on: date.into(),
            start_time: None,
            planned_minutes: b.minutes,
            linked_kind: b.linked_kind.clone(),
            linked_id: b.linked_id,
            notes: b.notes.clone(),
        })
        .collect();
    let mut issues = Vec::new();
    for (n, i) in inputs.iter().enumerate() {
        for mut is in cal::validate_entry(i, max) {
            is.path = format!("blocks[{n}].{}", is.path);
            issues.push(is);
        }
    }
    if !issues.is_empty() {
        return Err(AppError::issues(issues));
    }
    inputs
        .iter()
        .map(|i| create_entry(conn, i, "plan"))
        .collect()
}

// ---------- recommendations ----------

fn days_since(iso: &str, today_day: i64, off: i32) -> Option<i64> {
    parse_iso_secs(iso).map(|s| (today_day - local_day(s, off)).max(0))
}

fn card_refs(conn: &Connection, sql: &str) -> AppResult<Vec<CardRef>> {
    let mut st = conn.prepare(sql)?;
    let v = st
        .query_map([], |r| {
            Ok(CardRef {
                id: r.get(0)?,
                title: r.get(1)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

fn snapshot(conn: &Connection, o: Option<i32>) -> AppResult<Snapshot> {
    let (today_s, today_day, off) = today_string(conn, o)?;
    let mut s = Snapshot {
        today: today_s.clone(),
        ..Default::default()
    };

    // overdue_review
    let mut count = 0u32;
    let mut oldest = 0i64;
    let mut st = conn.prepare(
        "SELECT s.due_at FROM review_schedule s JOIN retrieval_prompt p ON p.id = s.prompt_id JOIN knowledge_item i ON i.id = p.item_id
         WHERE p.archived_at IS NULL AND i.archived_at IS NULL AND s.due_at < ?1",
    )?;
    for r in st.query_map(
        [format!("{}T23:59:59Z", local_date_string(today_day))],
        |r| r.get::<_, String>(0),
    )? {
        if let Some(d) = days_since(&r?, today_day, off).filter(|d| *d > 0) {
            count += 1;
            oldest = oldest.max(d);
        }
    }
    if count > 0 {
        s.overdue = Some(Overdue {
            count,
            oldest_days: oldest,
        });
    }

    // receptive_only_vocabulary (English): receptive retrieval and no oral production at all.
    s.receptive = card_refs(
        conn,
        "SELECT i.id, i.title FROM knowledge_item i
         WHERE i.domain_id = 'english' AND i.archived_at IS NULL
           AND EXISTS (SELECT 1 FROM review_log l WHERE l.item_id = i.id AND l.knowledge_state IN ('recognition', 'meaning_recall'))
           AND NOT EXISTS (SELECT 1 FROM review_log l WHERE l.item_id = i.id AND l.knowledge_state = 'spoken_production')
           AND NOT EXISTS (SELECT 1 FROM skill_practice_log k JOIN retrieval_prompt p ON p.id = k.prompt_id
                           WHERE p.item_id = i.id AND p.knowledge_state = 'spoken_production')
           AND NOT EXISTS (SELECT 1 FROM practice_attempt a
                           WHERE a.method_key IN ('en_speaking', 'en_task_repetition', 'en_pronunciation')
                             AND (a.item_id = i.id OR EXISTS (SELECT 1 FROM json_each(a.item_ids_json) j WHERE j.value = i.id)))
         ORDER BY i.id LIMIT 50",
    )?;

    // timeline_reconstruction: dated events per topic, and per domain for events without topic.
    let mut groups: BTreeMap<(String, String, String), Vec<CardRef>> = BTreeMap::new();
    {
        let mut st = conn.prepare(
            "SELECT i.id, i.title, i.domain_id, t.id, t.name FROM knowledge_item i
             JOIN knowledge_card_type ct ON ct.id = i.card_type_id AND ct.key = 'event'
             LEFT JOIN knowledge_item_topic it ON it.item_id = i.id
             LEFT JOIN knowledge_topic t ON t.id = it.topic_id AND t.archived_at IS NULL
             WHERE i.archived_at IS NULL AND json_extract(i.type_fields_json, '$.date.start.year') IS NOT NULL
             ORDER BY i.id",
        )?;
        for r in st.query_map([], |r| {
            Ok((
                CardRef {
                    id: r.get(0)?,
                    title: r.get(1)?,
                },
                r.get::<_, String>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })? {
            let (card, dom, tid, tname) = r?;
            let key = match (tid, tname) {
                (Some(i), Some(n)) => ("topic".to_string(), i.to_string(), n),
                _ => ("domain".to_string(), dom.clone(), dom),
            };
            groups.entry(key).or_default().push(card);
        }
    }
    for ((kind, id, name), events) in groups {
        if events.len() < 5 {
            continue;
        }
        let list = events
            .iter()
            .map(|c| c.id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let last: Option<String> = conn.query_row(
            &format!(
                "SELECT max(t) FROM (
                   SELECT a.occurred_at AS t FROM practice_attempt a WHERE a.method_key = 'hi_timeline'
                     AND (a.item_id IN ({list}) OR EXISTS (SELECT 1 FROM json_each(a.item_ids_json) j WHERE j.value IN ({list})))
                   UNION ALL
                   SELECT l.reviewed_at FROM review_log l WHERE l.question_type = 'timeline_reconstruction' AND l.item_id IN ({list}))"
            ),
            [],
            |r| r.get(0),
        )?;
        let name = if kind == "domain" {
            conn.query_row(
                "SELECT name FROM learning_domain WHERE id = ?1",
                [&id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(name)
        } else {
            name
        };
        s.timelines.push(TimelineGroup {
            kind,
            id,
            name,
            events,
            days_since_attempt: last.and_then(|l| days_since(&l, today_day, off)),
        });
    }

    // skill_stale
    {
        let mut st = conn.prepare(
            "SELECT p.id, k.label, d.name, p.frequency_per_week,
                    ifnull((SELECT max(l.occurred_at) FROM skill_practice_log l WHERE l.plan_id = p.id), p.created_at)
             FROM skill_practice_plan p JOIN practice_skill k ON k.key = p.skill_key JOIN learning_domain d ON d.id = p.domain_id
             WHERE p.status = 'active' ORDER BY p.id",
        )?;
        for r in st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
            ))
        })? {
            let (plan_id, label, domain_name, freq, last) = r?;
            if let Some(days) = days_since(&last, today_day, off) {
                s.stale_skills.push(StaleSkill {
                    plan_id,
                    label,
                    domain_name,
                    interval_days: (7 + freq - 1) / freq.max(1),
                    days_since: days,
                });
            }
        }
    }

    // connect_concepts: two cards already recalled, same topic or simple relation, and no typed
    // link between them.
    {
        let mut st = conn.prepare(
            "WITH pairs AS (
               SELECT a.item_id AS lo, b.item_id AS hi, t.name AS topic FROM knowledge_item_topic a
                 JOIN knowledge_item_topic b ON b.topic_id = a.topic_id AND b.item_id > a.item_id
                 JOIN knowledge_topic t ON t.id = a.topic_id AND t.archived_at IS NULL
               UNION
               SELECT low_id, high_id, '' FROM knowledge_relation WHERE removed_at IS NULL)
             SELECT p.lo, x.title, p.hi, y.title, min(p.topic) FROM pairs p
               JOIN knowledge_item x ON x.id = p.lo AND x.archived_at IS NULL
               JOIN knowledge_item y ON y.id = p.hi AND y.archived_at IS NULL
             WHERE x.status IN ('retrieved', 'applied', 'consolidating', 'consolidated')
               AND y.status IN ('retrieved', 'applied', 'consolidating', 'consolidated')
               AND NOT EXISTS (SELECT 1 FROM graph_link g WHERE g.removed_at IS NULL AND g.from_kind = 'card' AND g.to_kind = 'card'
                               AND ((g.from_id = p.lo AND g.to_id = p.hi) OR (g.from_id = p.hi AND g.to_id = p.lo)))
             GROUP BY p.lo, p.hi ORDER BY p.lo, p.hi LIMIT 30",
        )?;
        for r in st.query_map([], |r| {
            Ok(Pair {
                a: CardRef {
                    id: r.get(0)?,
                    title: r.get(1)?,
                },
                b: CardRef {
                    id: r.get(2)?,
                    title: r.get(3)?,
                },
                topic: r.get(4)?,
            })
        })? {
            s.unconnected.push(r?);
        }
    }

    // revisit_source
    {
        let mut st = conn.prepare(
            "SELECT i.id, i.title, c.source_id, s.title, c.page, c.timestamp_seconds FROM knowledge_item i
             JOIN knowledge_item_source c ON c.id = (SELECT min(id) FROM knowledge_item_source WHERE item_id = i.id AND removed_at IS NULL)
             JOIN knowledge_source s ON s.id = c.source_id
             WHERE i.archived_at IS NULL AND (i.status = 'needs_organization' OR trim(i.own_explanation) = '')
             ORDER BY i.id LIMIT 30",
        )?;
        for r in st.query_map([], |r| {
            Ok((
                CardRef {
                    id: r.get(0)?,
                    title: r.get(1)?,
                },
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<i64>>(5)?,
            ))
        })? {
            let (card, source_id, source_title, page, ts) = r?;
            let locator = if !page.trim().is_empty() {
                format!("p. {}", page.trim())
            } else {
                ts.map_or(String::new(), |t| format!("{:02}:{:02}", t / 60, t % 60))
            };
            s.revisit.push(Revisit {
                card,
                source_id,
                source_title,
                locator,
            });
        }
    }

    // goal_pace: pace since the goal started (convention), only for goals with a deadline.
    for g in list_goals(conn, None, Some("active"), Some(off))? {
        if let Deadline::Pace {
            per_week,
            days_left,
        } = g.deadline
        {
            let start = iso_day_number(&g.started_on).unwrap_or(today_day);
            let days = (today_day - start).max(0);
            let weeks = (days.max(7) as f64) / 7.0;
            s.goals.push(GoalPace {
                id: g.id,
                title: g.title,
                unit: g.unit,
                deadline_on: g.deadline_on.unwrap_or_default(),
                days_left,
                current: g.progress.current,
                target: g.target_value,
                needed_per_week: per_week,
                observed_per_week: ((g.progress.current as f64 / weeks) * 10.0).round() / 10.0,
                days_since_start: days,
            });
        }
    }

    let mut st = conn.prepare("SELECT rule_key, subject_kind, subject_id, fingerprint, action, until_on FROM recommendation_feedback ORDER BY id")?;
    for r in st.query_map([], |r| {
        Ok(Feedback {
            rule_key: r.get(0)?,
            subject_kind: r.get(1)?,
            subject_id: r.get(2)?,
            fingerprint: r.get(3)?,
            action: r.get(4)?,
            until_on: r.get(5)?,
        })
    })? {
        s.feedback.push(r?);
    }
    Ok(s)
}

pub fn get_recommendations(
    conn: &Connection,
    show_all: bool,
    o: Option<i32>,
) -> AppResult<Recommendations> {
    Ok(recommend(
        &snapshot(conn, o)?,
        &Thresholds::default(),
        show_all,
    ))
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "RecommendationFeedback")]
pub struct FeedbackInput {
    pub rule_key: String,
    pub subject_kind: String,
    pub subject_id: String,
    pub fingerprint: String,
    pub until_on: Option<String>,
}

const RULES: [&str; 7] = [
    "overdue_review",
    "receptive_only_vocabulary",
    "timeline_reconstruction",
    "skill_stale",
    "connect_concepts",
    "revisit_source",
    "goal_pace",
];

fn record_feedback(
    conn: &Connection,
    i: &FeedbackInput,
    action: &str,
    until: Option<&str>,
) -> AppResult<()> {
    if !RULES.contains(&i.rule_key.as_str()) {
        return Err(invalid("ruleKey", "Regla desconocida"));
    }
    if i.subject_kind.trim().is_empty()
        || i.subject_id.trim().is_empty()
        || i.fingerprint.trim().is_empty()
        || [&i.subject_kind, &i.subject_id, &i.fingerprint]
            .iter()
            .any(|v| v.len() > 100)
    {
        return Err(invalid("subjectId", "Recomendación no válida"));
    }
    conn.execute(
        "INSERT INTO recommendation_feedback (rule_key, subject_kind, subject_id, fingerprint, action, until_on) VALUES (?1,?2,?3,?4,?5,?6)",
        params![i.rule_key, i.subject_kind, i.subject_id, i.fingerprint, action, until],
    )?;
    Ok(())
}

pub fn dismiss(conn: &Connection, i: &FeedbackInput) -> AppResult<()> {
    record_feedback(conn, i, "dismissed", None)
}

pub fn snooze(conn: &Connection, i: &FeedbackInput, o: Option<i32>) -> AppResult<()> {
    let (today_s, today_day, _) = today_string(conn, o)?;
    let until = i.until_on.as_deref().unwrap_or_default();
    match iso_day_number(until) {
        Some(d)
            if until > today_s.as_str() && d - today_day <= 90 && local_date_string(d) == until => {
        }
        _ => {
            return Err(invalid(
                "untilOn",
                "Elige una fecha futura (máximo 90 días)",
            ))
        }
    }
    record_feedback(conn, i, "snoozed", Some(until))
}

#[cfg(test)]
#[path = "planning_tests.rs"]
mod tests;
