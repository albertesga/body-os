//! Repository of the learning calendar. Planned entries and rest days are stored here; Focus and
//! video sessions, reviews, skill practices, follow-ups, goal deadlines and deferrals are READ from
//! their own tables (never copied). Overdue work is not listed day by day: it appears once, today.
use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;

use super::goals::active_deadlines;
use super::review::{db_now, get_settings as review_settings, remember_offset};
use crate::domain::calendar::{self as cal, DayCtx, EntryInput};
use crate::domain::historical_date::iso_day_number;
use crate::domain::review::{local_date_string, local_day, parse_iso_secs};
use crate::error::{AppError, AppResult, Issue};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryKind {
    pub key: String,
    pub label: String,
    pub launch_screen: String,
    pub launchable: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalItem {
    pub id: String,
    /// planned | done | derived
    pub source: String,
    pub kind: String,
    pub kind_label: String,
    pub domain_id: Option<String>,
    pub date: String,
    pub minutes: Option<i64>,
    pub title: String,
    pub count: Option<i64>,
    /// planned | done | skipped | deferred | discarded | due | overdue
    pub status: String,
    pub entry_id: Option<i64>,
    pub start_time: Option<String>,
    pub launchable: bool,
    pub launch_screen: Option<String>,
    pub linked_kind: Option<String>,
    pub linked_id: Option<i64>,
    /// The planned entry sits in the past and was not done: shown neutrally ("no realizada").
    pub not_done: bool,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayInfo {
    pub date: String,
    pub is_study_day: bool,
    pub is_rest_day: bool,
    pub rest_reason: String,
    pub available_minutes: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Calendar {
    pub from: String,
    pub to: String,
    pub today: String,
    pub items: Vec<CalItem>,
    pub days: Vec<DayInfo>,
    pub session_max_minutes: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryEvent {
    pub id: i64,
    pub kind: String,
    pub from_on: Option<String>,
    pub to_on: Option<String>,
    pub note: String,
    pub at: String,
}

fn invalid(path: &str, msg: impl Into<String>) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

fn offset(conn: &Connection, o: Option<i32>) -> AppResult<i32> {
    remember_offset(conn, o)?;
    Ok(review_settings(conn)?.utc_offset_minutes)
}

pub(crate) fn local_date_of(iso: &str, off: i32) -> Option<String> {
    parse_iso_secs(iso).map(|s| local_date_string(local_day(s, off)))
}

pub fn today_string(conn: &Connection, o: Option<i32>) -> AppResult<(String, i64, i32)> {
    let off = offset(conn, o)?;
    let day = local_day(db_now(conn)?, off);
    Ok((local_date_string(day), day, off))
}

// ---------- settings, kinds, rest days ----------

pub fn session_max(conn: &Connection) -> AppResult<u32> {
    Ok(conn.query_row(
        "SELECT session_max_minutes FROM calendar_settings WHERE id = 1",
        [],
        |r| r.get(0),
    )?)
}

/// Longest session an entry can have: a workshop always fits whole.
pub(crate) fn longest(conn: &Connection, i: &EntryInput) -> AppResult<u32> {
    let max = session_max(conn)?;
    let whole = i
        .domain_id
        .as_deref()
        .is_some_and(crate::domain::starter_pack::is_workshop);
    Ok(if whole {
        max.max(crate::domain::starter_pack::WORKSHOP_MINUTES)
    } else {
        max
    })
}

pub fn set_session_max(conn: &Connection, minutes: u32) -> AppResult<u32> {
    if !(cal::MIN_MINUTES..=cal::MAX_MINUTES).contains(&minutes) {
        return Err(invalid(
            "sessionMaxMinutes",
            "La duración máxima va de 5 a 240 minutos",
        ));
    }
    conn.execute(
        "UPDATE calendar_settings SET session_max_minutes = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = 1",
        [minutes],
    )?;
    Ok(minutes)
}

/// Name of the study session, wherever it is listed.
pub(crate) const STUDY_SESSION: &str = "Sesión de estudio";

/// Label of an entry kind. The registry calls the study session "Sesión Focus", a name the screens no
/// longer use; the stored row is left alone.
pub(crate) fn kind_label(key: &str, stored: String) -> String {
    if key == "focus" {
        STUDY_SESSION.into()
    } else {
        stored
    }
}

pub fn list_kinds(conn: &Connection) -> AppResult<Vec<EntryKind>> {
    let mut st = conn.prepare("SELECT key, label, launch_screen, launchable FROM calendar_entry_kind ORDER BY sort_order, key")?;
    let v = st
        .query_map([], |r| {
            let key: String = r.get(0)?;
            Ok(EntryKind {
                label: kind_label(&key, r.get(1)?),
                key,
                launch_screen: r.get(2)?,
                launchable: r.get::<_, i64>(3)? == 1,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

pub fn add_rest_day(conn: &Connection, date: &str, reason: &str) -> AppResult<()> {
    if !crate::domain::goals::is_valid_date(date) {
        return Err(invalid("date", "Fecha no válida (AAAA-MM-DD)"));
    }
    conn.execute(
        "INSERT OR REPLACE INTO rest_day (date, reason) VALUES (?1, ?2)",
        params![date, reason.trim()],
    )?;
    Ok(())
}

pub fn remove_rest_day(conn: &Connection, date: &str) -> AppResult<()> {
    conn.execute("DELETE FROM rest_day WHERE date = ?1", [date])?;
    Ok(())
}

// ---------- day capacity ----------

pub(crate) fn availability(conn: &Connection) -> AppResult<[(bool, i64); 7]> {
    let mut out = [(false, 0i64); 7];
    let mut st = conn
        .prepare("SELECT day_of_week, is_study_day, available_minutes FROM weekly_availability")?;
    for r in st.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)? == 1,
            r.get::<_, i64>(2)?,
        ))
    })? {
        let (d, s, m) = r?;
        if (0..7).contains(&d) {
            out[d as usize] = (s, m);
        }
    }
    Ok(out)
}

fn daily_budget(conn: &Connection) -> AppResult<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT daily_minutes FROM learning_budget WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()?)
}

pub(crate) fn day_info(conn: &Connection, day: i64, av: &[(bool, i64); 7]) -> AppResult<DayInfo> {
    let date = local_date_string(day);
    let rest: Option<String> = conn
        .query_row(
            "SELECT reason FROM rest_day WHERE date = ?1",
            [&date],
            |r| r.get(0),
        )
        .optional()?;
    let (study, mins) = av[cal::weekday_mon0(day) as usize];
    Ok(DayInfo {
        date,
        is_study_day: study && rest.is_none(),
        is_rest_day: rest.is_some(),
        rest_reason: rest.unwrap_or_default(),
        available_minutes: mins,
    })
}

/// Free minutes of a day: min(daily budget, availability) minus the minutes already planned.
fn day_ctx(
    conn: &Connection,
    day: i64,
    av: &[(bool, i64); 7],
    budget: Option<i64>,
    except: Option<i64>,
) -> AppResult<DayCtx> {
    let info = day_info(conn, day, av)?;
    let cap = budget.map_or(info.available_minutes, |b| b.min(info.available_minutes));
    let planned: i64 = conn.query_row(
        "SELECT ifnull(sum(planned_minutes), 0) FROM calendar_entry WHERE planned_on = ?1 AND status = 'planned' AND id IS NOT ?2",
        params![info.date, except],
        |r| r.get(0),
    )?;
    Ok(DayCtx {
        is_study: info.is_study_day,
        free_minutes: cap - planned,
    })
}

// ---------- entries ----------

fn log(
    tx: &Connection,
    entry: i64,
    kind: &str,
    from: Option<&str>,
    to: Option<&str>,
    note: &str,
) -> AppResult<()> {
    tx.execute(
        "INSERT INTO calendar_entry_event (entry_id, kind, from_on, to_on, note) VALUES (?1,?2,?3,?4,?5)",
        params![entry, kind, from, to, note],
    )?;
    Ok(())
}

fn check_refs(tx: &Transaction, i: &EntryInput) -> AppResult<()> {
    let k: i64 = tx.query_row(
        "SELECT count(*) FROM calendar_entry_kind WHERE key = ?1",
        [&i.kind_key],
        |r| r.get(0),
    )?;
    if k == 0 {
        return Err(invalid("kindKey", "Tipo de entrada desconocido"));
    }
    if let Some(d) = &i.domain_id {
        let n: i64 = tx.query_row(
            "SELECT count(*) FROM learning_domain WHERE id = ?1",
            [d],
            |r| r.get(0),
        )?;
        if n == 0 {
            return Err(invalid("domainId", "El dominio no existe"));
        }
    }
    Ok(())
}

pub fn create_entry(conn: &mut Connection, i: &EntryInput, origin: &str) -> AppResult<i64> {
    let max = longest(conn, i)?;
    let issues = cal::validate_entry(i, max);
    if !issues.is_empty() {
        return Err(AppError::issues(issues));
    }
    let tx = conn.transaction()?;
    check_refs(&tx, i)?;
    tx.execute(
        "INSERT INTO calendar_entry (kind_key, domain_id, title, planned_on, start_time, planned_minutes, linked_kind, linked_id, notes, origin)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![i.kind_key, i.domain_id, i.title.trim(), i.planned_on, i.start_time, i.planned_minutes, i.linked_kind, i.linked_id, i.notes, origin],
    )?;
    let id = tx.last_insert_rowid();
    log(&tx, id, "create", None, Some(&i.planned_on), "")?;
    tx.commit()?;
    Ok(id)
}

pub fn update_entry(conn: &mut Connection, id: i64, i: &EntryInput) -> AppResult<()> {
    let max = longest(conn, i)?;
    let issues = cal::validate_entry(i, max);
    if !issues.is_empty() {
        return Err(AppError::issues(issues));
    }
    let tx = conn.transaction()?;
    check_refs(&tx, i)?;
    let old: String = tx
        .query_row(
            "SELECT planned_on FROM calendar_entry WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("La entrada no existe".into()))?;
    tx.execute(
        "UPDATE calendar_entry SET kind_key=?2, domain_id=?3, title=?4, planned_on=?5, start_time=?6, planned_minutes=?7,
                linked_kind=?8, linked_id=?9, notes=?10, updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?1",
        params![id, i.kind_key, i.domain_id, i.title.trim(), i.planned_on, i.start_time, i.planned_minutes, i.linked_kind, i.linked_id, i.notes],
    )?;
    if old != i.planned_on {
        log(&tx, id, "move", Some(&old), Some(&i.planned_on), "")?;
    } else {
        log(&tx, id, "edit", None, None, "")?;
    }
    tx.commit()?;
    Ok(())
}

pub fn set_entry_status(conn: &mut Connection, id: i64, status: &str, note: &str) -> AppResult<()> {
    let ev = match status {
        "done" => "done",
        "skipped" => "skip",
        "deferred" => "defer",
        "discarded" => "discard",
        "planned" => "reopen",
        _ => return Err(invalid("status", "Estado no válido")),
    };
    let tx = conn.transaction()?;
    let n = tx.execute(
        "UPDATE calendar_entry SET status = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1",
        params![id, status],
    )?;
    if n == 0 {
        return Err(AppError::NotFound("La entrada no existe".into()));
    }
    log(&tx, id, ev, None, None, note)?;
    tx.commit()?;
    Ok(())
}

/// Moves an entry to `to_on`, or (None) to the next study day with room. A moved entry is planned again.
pub fn move_entry(
    conn: &mut Connection,
    id: i64,
    to_on: Option<&str>,
    o: Option<i32>,
) -> AppResult<String> {
    let (today_s, today, _) = today_string(conn, o)?;
    let _ = today_s;
    let (from, minutes): (String, i64) = conn
        .query_row(
            "SELECT planned_on, planned_minutes FROM calendar_entry WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("La entrada no existe".into()))?;
    let target = match to_on {
        Some(d) => {
            if !crate::domain::goals::is_valid_date(d) {
                return Err(invalid("toOn", "Fecha no válida (AAAA-MM-DD)"));
            }
            d.to_string()
        }
        None => {
            let from_day = iso_day_number(&from).unwrap_or(today);
            let start = if from_day < today {
                today
            } else {
                from_day + 1
            };
            let av = availability(conn)?;
            let budget = daily_budget(conn)?;
            let found = {
                let mut err = None;
                let r = cal::next_study_day(start, minutes, |d| {
                    match day_ctx(conn, d, &av, budget, Some(id)) {
                        Ok(c) => c,
                        Err(e) => {
                            err = Some(e);
                            DayCtx {
                                is_study: false,
                                free_minutes: 0,
                            }
                        }
                    }
                });
                if let Some(e) = err {
                    return Err(e);
                }
                r
            };
            local_date_string(found.ok_or_else(|| {
                invalid(
                    "toOn",
                    "No hay un día de estudio con tiempo libre en los próximos 60 días",
                )
            })?)
        }
    };
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE calendar_entry SET planned_on = ?2, status = 'planned', updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1",
        params![id, target],
    )?;
    log(&tx, id, "move", Some(&from), Some(&target), "")?;
    tx.commit()?;
    Ok(target)
}

pub fn entry_events(conn: &Connection, id: i64) -> AppResult<Vec<EntryEvent>> {
    let mut st = conn.prepare("SELECT id, kind, from_on, to_on, note, at FROM calendar_entry_event WHERE entry_id = ?1 ORDER BY id DESC")?;
    let v = st
        .query_map([id], |r| {
            Ok(EntryEvent {
                id: r.get(0)?,
                kind: r.get(1)?,
                from_on: r.get(2)?,
                to_on: r.get(3)?,
                note: r.get(4)?,
                at: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

// ---------- the calendar ----------

fn item(
    id: String,
    source: &str,
    kind: &str,
    label: &str,
    date: &str,
    title: String,
    status: &str,
) -> CalItem {
    CalItem {
        id,
        source: source.into(),
        kind: kind.into(),
        kind_label: label.into(),
        domain_id: None,
        date: date.into(),
        minutes: None,
        title,
        count: None,
        status: status.into(),
        entry_id: None,
        start_time: None,
        launchable: false,
        launch_screen: None,
        linked_kind: None,
        linked_id: None,
        not_done: false,
        notes: String::new(),
    }
}

pub fn get_calendar(
    conn: &Connection,
    from: &str,
    to: &str,
    o: Option<i32>,
) -> AppResult<Calendar> {
    let (f, t) = match (iso_day_number(from), iso_day_number(to)) {
        (Some(f), Some(t)) if f <= t && t - f <= 62 => (f, t),
        _ => return Err(invalid("from", "Rango de fechas no válido (máx. 62 días)")),
    };
    let (today_s, _today, off) = today_string(conn, o)?;
    let in_range = |d: &str| d >= from && d <= to;
    let kinds: BTreeMap<String, EntryKind> = list_kinds(conn)?
        .into_iter()
        .map(|k| (k.key.clone(), k))
        .collect();
    let mut items: Vec<CalItem> = Vec::new();

    // Planned entries.
    let mut st = conn.prepare(
        "SELECT id, kind_key, domain_id, title, planned_on, start_time, planned_minutes, status, linked_kind, linked_id, notes
         FROM calendar_entry WHERE planned_on BETWEEN ?1 AND ?2 AND status <> 'discarded' ORDER BY planned_on, start_time, id",
    )?;
    for r in st.query_map(params![from, to], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, i64>(6)?,
            r.get::<_, String>(7)?,
            r.get::<_, Option<String>>(8)?,
            r.get::<_, Option<i64>>(9)?,
            r.get::<_, String>(10)?,
        ))
    })? {
        let (id, kind, dom, title, on, time, mins, status, lk, li, notes) = r?;
        let k = kinds.get(&kind);
        let mut it = item(
            format!("e{id}"),
            "planned",
            &kind,
            k.map_or(&kind, |k| &k.label),
            &on,
            title,
            &status,
        );
        it.domain_id = dom;
        it.minutes = Some(mins);
        it.entry_id = Some(id);
        it.start_time = time;
        it.launchable = k.is_some_and(|k| k.launchable);
        it.launch_screen = k.map(|k| k.launch_screen.clone()).filter(|s| !s.is_empty());
        it.linked_kind = lk;
        it.linked_id = li;
        it.notes = notes;
        it.not_done = status == "planned" && on < today_s;
        if status == "deferred" {
            it.kind_label = format!("{} (aplazada)", it.kind_label);
        }
        items.push(it);
    }

    // Completed Focus and video sessions (read from their tables, never duplicated).
    let lo = format!("{}T00:00:00Z", local_date_string(f - 1));
    let hi = format!("{}T23:59:59Z", local_date_string(t + 1));
    let mut st = conn.prepare(
        "SELECT id, domain_id, objective, ended_at, active_seconds, planned_minutes FROM focus_session
         WHERE status = 'completed' AND ended_at BETWEEN ?1 AND ?2 ORDER BY ended_at",
    )?;
    for r in st.query_map(params![lo, hi], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, Option<i64>>(4)?,
            r.get::<_, i64>(5)?,
        ))
    })? {
        let (id, dom, obj, ended, secs, planned) = r?;
        let Some(date) = local_date_of(&ended, off).filter(|d| in_range(d)) else {
            continue;
        };
        let mut it = item(
            format!("f{id}"),
            "done",
            "focus",
            STUDY_SESSION,
            &date,
            if obj.trim().is_empty() {
                STUDY_SESSION.into()
            } else {
                obj
            },
            "done",
        );
        it.domain_id = Some(dom);
        it.minutes = Some(secs.map_or(planned, |s| (s + 30) / 60));
        it.launch_screen = Some("focus".into());
        items.push(it);
    }
    let mut st = conn.prepare(
        "SELECT v.id, v.domain_id, s.title, v.ended_at, v.active_seconds FROM video_session v
         JOIN knowledge_source s ON s.id = v.source_id
         WHERE v.status = 'completed' AND v.ended_at BETWEEN ?1 AND ?2 ORDER BY v.ended_at",
    )?;
    for r in st.query_map(params![lo, hi], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, Option<i64>>(4)?,
        ))
    })? {
        let (id, dom, title, ended, secs) = r?;
        let Some(date) = local_date_of(&ended, off).filter(|d| in_range(d)) else {
            continue;
        };
        let mut it = item(
            format!("v{id}"),
            "done",
            "video",
            "Sesión de vídeo",
            &date,
            title,
            "done",
        );
        it.domain_id = Some(dom);
        it.minutes = secs.map(|s| (s + 30) / 60);
        it.launch_screen = Some("video".into());
        items.push(it);
    }

    // Reviews due: counted per day and domain. Overdue ones appear once, on today (no per-day backlog).
    let mut counts: BTreeMap<(String, String, bool), i64> = BTreeMap::new();
    let mut st = conn.prepare(
        "SELECT s.due_at, i.domain_id FROM review_schedule s
         JOIN retrieval_prompt p ON p.id = s.prompt_id JOIN knowledge_item i ON i.id = p.item_id
         WHERE p.archived_at IS NULL AND i.archived_at IS NULL AND s.due_at <= ?1",
    )?;
    let end_iso = format!("{}T23:59:59Z", local_date_string(t + 1));
    for r in st.query_map([&end_iso], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })? {
        let (due, dom) = r?;
        let Some(d) = local_date_of(&due, off) else {
            continue;
        };
        let (d, overdue) = if d < today_s {
            (today_s.clone(), true)
        } else {
            (d, false)
        };
        if in_range(&d) {
            *counts.entry((d, dom, overdue)).or_default() += 1;
        }
    }
    for ((date, dom, overdue), n) in counts {
        let mut it = item(
            format!("r:{date}:{dom}:{overdue}"),
            "derived",
            "review",
            "Repasos",
            &date,
            match (overdue, n) {
                (true, 1) => "1 repaso pendiente de días anteriores".into(),
                (true, _) => format!("{n} repasos pendientes de días anteriores"),
                (false, 1) => "1 repaso programado".into(),
                (false, _) => format!("{n} repasos programados"),
            },
            if overdue { "overdue" } else { "due" },
        );
        it.domain_id = Some(dom);
        it.count = Some(n);
        it.launch_screen = Some("review".into());
        items.push(it);
    }

    // Skill practices: next due of each active plan.
    let mut st = conn.prepare(
        "SELECT p.id, p.domain_id, k.label,
                (SELECT l.next_due_at FROM skill_practice_log l WHERE l.plan_id = p.id ORDER BY l.id DESC LIMIT 1)
         FROM skill_practice_plan p JOIN practice_skill k ON k.key = p.skill_key WHERE p.status = 'active'",
    )?;
    for r in st.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
        ))
    })? {
        let (id, dom, label, next) = r?;
        let d = next
            .and_then(|n| local_date_of(&n, off))
            .map_or(today_s.clone(), |d| {
                if d < today_s {
                    today_s.clone()
                } else {
                    d
                }
            });
        if in_range(&d) {
            let mut it = item(
                format!("s{id}"),
                "derived",
                "skill",
                "Práctica de habilidad",
                &d,
                label,
                "due",
            );
            it.domain_id = Some(dom);
            it.launch_screen = Some("review".into());
            it.linked_kind = Some("skill_plan".into());
            it.linked_id = Some(id);
            items.push(it);
        }
    }

    // Video follow-ups.
    let mut st = conn.prepare(
        "SELECT f.id, v.domain_id, s.title, f.due_on FROM video_follow_up f JOIN video_session v ON v.id = f.session_id
         JOIN knowledge_source s ON s.id = v.source_id WHERE f.done_at IS NULL AND f.due_on BETWEEN ?1 AND ?2",
    )?;
    for r in st.query_map(params![from, to], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
        ))
    })? {
        let (id, dom, title, due) = r?;
        let mut it = item(
            format!("u{id}"),
            "derived",
            "follow_up",
            "Seguimiento de vídeo",
            &due,
            title,
            if due < today_s { "overdue" } else { "due" },
        );
        it.domain_id = Some(dom);
        it.launch_screen = Some("video".into());
        items.push(it);
    }

    // Goal deadlines.
    for (id, dom, title, due) in active_deadlines(conn, from, to)? {
        let mut it = item(
            format!("g{id}"),
            "derived",
            "goal_deadline",
            "Fecha de objetivo",
            &due,
            title,
            "due",
        );
        it.domain_id = Some(dom);
        it.launch_screen = Some("goals".into());
        it.linked_kind = Some("goal".into());
        it.linked_id = Some(id);
        items.push(it);
    }

    // Deferred: reviews postponed by the review engine and captures put off.
    let mut st = conn.prepare(
        "SELECT d.prompt_id, i.domain_id, d.from_due, d.to_due FROM review_deferral d
         JOIN review_schedule s ON s.prompt_id = d.prompt_id AND s.due_at = d.to_due
         JOIN retrieval_prompt p ON p.id = d.prompt_id JOIN knowledge_item i ON i.id = p.item_id
         WHERE d.id = (SELECT max(id) FROM review_deferral WHERE prompt_id = d.prompt_id) AND d.to_due <= ?1",
    )?;
    let mut deferred: BTreeMap<(String, String), i64> = BTreeMap::new();
    for r in st.query_map([&end_iso], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, String>(3)?,
        ))
    })? {
        let (_p, dom, _from, to_due) = r?;
        if let Some(d) = local_date_of(&to_due, off).filter(|d| in_range(d)) {
            *deferred.entry((d, dom)).or_default() += 1;
        }
    }
    for ((date, dom), n) in deferred {
        let mut it = item(
            format!("dr:{date}:{dom}"),
            "derived",
            "deferred_review",
            "Repaso aplazado",
            &date,
            if n == 1 {
                "1 repaso aplazado a este día".into()
            } else {
                format!("{n} repasos aplazados a este día")
            },
            "deferred",
        );
        it.domain_id = Some(dom);
        it.count = Some(n);
        it.launch_screen = Some("review".into());
        items.push(it);
    }
    let mut st = conn.prepare("SELECT id, domain_id, title, content, postponed_until FROM capture_record WHERE status = 'postponed' AND postponed_until IS NOT NULL")?;
    for r in st.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
        ))
    })? {
        let (id, dom, title, content, until) = r?;
        let Some(d) = local_date_of(&until, off)
            .or_else(|| until.get(0..10).map(str::to_string))
            .filter(|d| in_range(d))
        else {
            continue;
        };
        let label = if title.trim().is_empty() {
            content.chars().take(60).collect()
        } else {
            title
        };
        let mut it = item(
            format!("c{id}"),
            "derived",
            "deferred_capture",
            "Captura pospuesta",
            &d,
            label,
            "deferred",
        );
        it.domain_id = dom;
        it.launch_screen = Some("inbox".into());
        items.push(it);
    }

    items.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then(a.start_time.cmp(&b.start_time))
            .then(a.id.cmp(&b.id))
    });

    let av = availability(conn)?;
    let days = (f..=t)
        .map(|d| day_info(conn, d, &av))
        .collect::<AppResult<Vec<_>>>()?;
    Ok(Calendar {
        from: from.into(),
        to: to.into(),
        today: today_s,
        items,
        days,
        session_max_minutes: session_max(conn)?,
    })
}

#[cfg(test)]
#[path = "calendar_tests.rs"]
mod tests;
