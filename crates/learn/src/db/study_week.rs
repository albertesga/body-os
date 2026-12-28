//! Study sessions of the only week of Plan OS: entries of the learning calendar with, or still
//! without, an hour.
use rusqlite::{params, Connection, OptionalExtension};

use super::calendar::{self as cal, availability, today_string};
use super::planning::spent_by_day;
use super::workshop::module_of;
use crate::domain::calendar::EntryInput;
use crate::domain::historical_date::iso_day_number;
use crate::domain::review::local_date_string;
use crate::domain::starter_pack::is_workshop;
use crate::domain::study_week::{DomainShare, StudyDay};
use crate::error::{AppError, AppResult, Issue};

/// Kind of the entries created here: a guided session.
const STUDY: &str = "focus";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockStatus {
    Pending,
    Done,
    Skipped,
    /// Taken off the week. It stays in the history and can come back.
    Removed,
}

impl BlockStatus {
    fn of(s: &str) -> Self {
        match s {
            "done" => Self::Done,
            "skipped" => Self::Skipped,
            "discarded" => Self::Removed,
            // Learn OS also had "deferred": it is still to be done.
            _ => Self::Pending,
        }
    }
    fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "planned",
            Self::Done => "done",
            Self::Skipped => "skipped",
            Self::Removed => "discarded",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub id: i64,
    pub kind: String,
    pub domain_id: Option<String>,
    pub domain_name: Option<String>,
    pub title: String,
    pub date: String,
    /// `HH:MM`, local time.
    pub start_time: Option<String>,
    pub minutes: u32,
    pub status: BlockStatus,
}

#[derive(Debug, Clone)]
pub struct BlockInput {
    pub id: Option<i64>,
    pub domain_id: Option<String>,
    pub date: String,
    pub start_time: Option<String>,
    pub minutes: u32,
}

fn invalid(path: &str, msg: &str) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

const SELECT: &str =
    "SELECT e.id, e.kind_key, e.domain_id, d.name, e.title, e.planned_on, e.start_time, e.planned_minutes, e.status
     FROM calendar_entry e LEFT JOIN learning_domain d ON d.id = e.domain_id";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Block> {
    Ok(Block {
        id: r.get(0)?,
        kind: r.get(1)?,
        domain_id: r.get(2)?,
        domain_name: r.get(3)?,
        title: r.get(4)?,
        date: r.get(5)?,
        start_time: r.get(6)?,
        minutes: r.get(7)?,
        status: BlockStatus::of(&r.get::<_, String>(8)?),
    })
}

/// Sessions between two dates, both included, by day and hour. Without the ones taken off.
pub fn blocks(conn: &Connection, from: &str, to: &str) -> AppResult<Vec<Block>> {
    Ok(conn
        .prepare(&format!(
            "{SELECT} WHERE e.planned_on BETWEEN ?1 AND ?2 AND e.status <> 'discarded'
             ORDER BY e.planned_on, e.start_time IS NULL, e.start_time, e.id"
        ))?
        .query_map([from, to], row)?
        .collect::<Result<_, _>>()?)
}

pub fn block(conn: &Connection, id: i64) -> AppResult<Block> {
    conn.query_row(&format!("{SELECT} WHERE e.id = ?1"), [id], row)
        .optional()?
        .ok_or_else(|| AppError::NotFound("Esta sesión de estudio ya no existe.".into()))
}

fn domain_name(conn: &Connection, id: &str) -> AppResult<String> {
    conn.query_row(
        "SELECT name FROM learning_domain WHERE id = ?1 AND archived_at IS NULL",
        [id],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(|| invalid("domainId", "El tema no existe."))
}

/// Creates a session or changes its day, hour, length or domain. A done one does not change.
pub fn save_block(conn: &mut Connection, input: &BlockInput) -> AppResult<Block> {
    let name = input
        .domain_id
        .as_deref()
        .map(|d| domain_name(conn, d))
        .transpose()?;
    let entry = |kind: String, title: String| EntryInput {
        kind_key: kind,
        domain_id: input.domain_id.clone(),
        title,
        planned_on: input.date.clone(),
        start_time: input.start_time.clone(),
        planned_minutes: input.minutes,
        linked_kind: None,
        linked_id: None,
        notes: String::new(),
    };
    let Some(id) = input.id else {
        let name = name.ok_or_else(|| invalid("domainId", "Elige qué vas a estudiar."))?;
        let id = cal::create_entry(conn, &entry(STUDY.into(), name), "manual")?;
        return block(conn, id);
    };
    let before = block(conn, id)?;
    if before.status == BlockStatus::Done {
        return Err(invalid(
            "date",
            "Esta sesión ya está hecha: no se puede mover.",
        ));
    }
    // The name of the domain is the title until the user (or Learn OS) gave it another.
    let title = match name {
        Some(n) if before.domain_name.as_ref() == Some(&before.title) => n,
        _ => before.title.clone(),
    };
    let (linked_kind, linked_id, notes) = conn.query_row(
        "SELECT linked_kind, linked_id, notes FROM calendar_entry WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    cal::update_entry(
        conn,
        id,
        &EntryInput {
            linked_kind,
            linked_id,
            notes,
            ..entry(before.kind, title)
        },
    )?;
    if before.status != BlockStatus::Pending {
        cal::set_entry_status(conn, id, BlockStatus::Pending.as_str(), "")?;
    }
    block(conn, id)
}

pub fn set_status(conn: &mut Connection, id: i64, status: BlockStatus) -> AppResult<Block> {
    if block(conn, id)?.status != status {
        cal::set_entry_status(conn, id, status.as_str(), "")?;
    }
    block(conn, id)
}

/// A guided session has just been finished: its entry, or the first pending one of that domain
/// and day, is done. Returns which one.
pub fn close_block(
    conn: &mut Connection,
    started_from: Option<i64>,
    session_id: i64,
    offset: Option<i32>,
) -> AppResult<Option<i64>> {
    let (domain, objective): (String, String) = conn.query_row(
        "SELECT domain_id, objective FROM focus_session WHERE id = ?1",
        [session_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    // Going over its cards is not the hour of practice that was planned.
    if is_workshop(&domain) && module_of(&domain, &objective).is_none() {
        return Ok(None);
    }
    let (today, ..) = today_string(conn, offset)?;
    let pending: Vec<Block> = match started_from {
        Some(id) => vec![block(conn, id)?],
        None => blocks(conn, &today, &today)?,
    };
    let own = |b: &&Block| {
        b.status == BlockStatus::Pending
            && b.domain_id.as_deref() == Some(domain.as_str())
            && (started_from.is_some() || b.kind == STUDY)
    };
    let Some(id) = pending.iter().find(own).map(|b| b.id) else {
        return Ok(None);
    };
    set_status(conn, id, BlockStatus::Done)?;
    Ok(Some(id))
}

/// What the study of a week lacks, from `monday` on and never before today.
pub struct WeekNeeds {
    /// Study days that are left, with the time still to be planned in each one.
    pub days: Vec<StudyDay>,
    /// Domains of the profile, the preferred one first.
    pub domains: Vec<DomainShare>,
    pub session_max: u32,
    /// First part of the day the user said they study in, if any.
    pub time_slot: Option<String>,
}

pub fn week_needs(conn: &Connection, monday: &str, offset: Option<i32>) -> AppResult<WeekNeeds> {
    let first = iso_day_number(monday).ok_or_else(|| invalid("date", "Fecha no válida."))?;
    let (_, today, off) = today_string(conn, offset)?;
    let sunday = local_date_string(first + 6);
    // Workshops are planned one by one, apart from the short study shared out here.
    let mut planned = blocks(conn, monday, &sunday)?;
    planned.retain(|b| !b.domain_id.as_deref().is_some_and(is_workshop));
    let studied: Vec<_> = spent_by_day(conn, off, first)?
        .into_iter()
        .filter(|(d, domain, _)| d.as_str() >= monday && *d <= sunday && !is_workshop(domain))
        .collect();
    // A session done here leaves both its entry and its real time: the longest of them counts.
    let minutes = |day: Option<&str>, domain: Option<&str>| -> u32 {
        let of = |b: &&Block| {
            day.is_none_or(|d| b.date == d)
                && domain.is_none_or(|d| b.domain_id.as_deref() == Some(d))
        };
        let sum = |s: BlockStatus| -> u32 {
            planned
                .iter()
                .filter(of)
                .filter(|b| b.status == s)
                .map(|b| b.minutes)
                .sum()
        };
        let real: i64 = studied
            .iter()
            .filter(|(d, dom, _)| day.is_none_or(|x| x == d) && domain.is_none_or(|x| x == dom))
            .map(|s| s.2)
            .sum();
        // One the user skipped is not proposed again that day.
        let skipped = if day.is_some() {
            sum(BlockStatus::Skipped)
        } else {
            0
        };
        sum(BlockStatus::Pending) + sum(BlockStatus::Done).max(real as u32) + skipped
    };
    let week = availability(conn)?;
    let daily: i64 = conn.query_row(
        "SELECT daily_minutes FROM learning_budget WHERE id = 1",
        [],
        |r| r.get(0),
    )?;
    let rests: Vec<String> = conn
        .prepare("SELECT date FROM rest_day WHERE date BETWEEN ?1 AND ?2")?
        .query_map([monday, sunday.as_str()], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let days = (0..7usize)
        .filter(|i| first + *i as i64 >= today && week[*i].0)
        .map(|i| (local_date_string(first + i as i64), week[i].1.min(daily)))
        .filter(|(date, _)| !rests.contains(date))
        .map(|(date, budget)| StudyDay {
            free_minutes: (budget.max(0) as u32).saturating_sub(minutes(Some(&date), None)),
            has: planned
                .iter()
                .filter(|b| b.date == date)
                .filter_map(|b| b.domain_id.clone())
                .collect(),
            date,
        })
        .collect();
    let domains = conn
        .prepare(
            "SELECT c.domain_id, c.weekly_minutes FROM user_domain_config c
             JOIN learning_domain d ON d.id = c.domain_id
             WHERE c.is_selected = 1 AND d.archived_at IS NULL
             ORDER BY c.priority_rank IS NULL, c.priority_rank, d.sort_order, d.id",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)))?
        .map(|r| {
            r.map(|(domain_id, weekly_minutes)| DomainShare {
                has_minutes: minutes(None, Some(&domain_id)),
                domain_id,
                weekly_minutes,
            })
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|d| !is_workshop(&d.domain_id))
        .collect();
    let slots: Option<String> = conn
        .query_row(
            "SELECT json_extract(value_json, '$[0]') FROM learning_preference WHERE key = 'preferred_time_slots'",
            params![],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(WeekNeeds {
        days,
        domains,
        session_max: cal::session_max(conn)?,
        time_slot: slots,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::db::review::db_now;
    use crate::domain::review::local_day;
    use crate::domain::study_week::share_week;

    fn db() -> Connection {
        let c = open_in_memory().unwrap();
        c.execute_batch(
            "UPDATE learning_budget SET daily_minutes = 15, weekly_minutes = 75;
             UPDATE weekly_availability SET is_study_day = day_of_week < 5, available_minutes = 15;
             INSERT OR REPLACE INTO user_domain_config (domain_id, is_selected, weekly_minutes, preferred_format, priority_rank)
             VALUES ('english', 1, 40, 'focus', 1), ('history', 1, 35, 'focus', 2);",
        )
        .unwrap();
        c
    }

    /// Monday of the week after this one: its days are all still to come.
    fn next_monday(c: &Connection) -> i64 {
        let today = local_day(db_now(c).unwrap(), 0);
        // 1970-01-01 was a Thursday.
        today + 7 - (today + 3).rem_euclid(7)
    }

    fn at(day: i64, domain: &str, time: Option<&str>) -> BlockInput {
        BlockInput {
            id: None,
            domain_id: Some(domain.into()),
            date: local_date_string(day),
            start_time: time.map(Into::into),
            minutes: 15,
        }
    }

    #[test]
    fn a_session_is_planned_moved_and_taken_off_with_its_history() {
        let mut c = db();
        let monday = next_monday(&c);
        let b = save_block(&mut c, &at(monday, "english", None)).unwrap();
        assert_eq!(
            (b.title.as_str(), b.start_time.as_deref()),
            ("Inglés", None)
        );
        let moved = save_block(
            &mut c,
            &BlockInput {
                id: Some(b.id),
                minutes: 20,
                ..at(monday + 1, "history", Some("19:00"))
            },
        )
        .unwrap();
        assert_eq!(moved.title, "Historia");
        assert_eq!(
            (moved.minutes, moved.start_time.as_deref()),
            (20, Some("19:00"))
        );
        let week = |c: &Connection| {
            blocks(
                c,
                &local_date_string(monday),
                &local_date_string(monday + 6),
            )
            .unwrap()
        };
        assert_eq!(week(&c), std::slice::from_ref(&moved));
        set_status(&mut c, b.id, BlockStatus::Removed).unwrap();
        assert!(week(&c).is_empty());
        set_status(&mut c, b.id, BlockStatus::Pending).unwrap();
        assert_eq!(week(&c), [moved]);
        let kinds: Vec<String> = cal::entry_events(&c, b.id)
            .unwrap()
            .into_iter()
            .map(|e| e.kind)
            .collect();
        assert_eq!(kinds, ["reopen", "discard", "move", "create"]);
    }

    #[test]
    fn a_done_session_does_not_move_and_a_skipped_one_comes_back() {
        let mut c = db();
        let monday = next_monday(&c);
        let b = save_block(&mut c, &at(monday, "english", Some("19:00"))).unwrap();
        let again = BlockInput {
            id: Some(b.id),
            ..at(monday + 2, "english", Some("08:00"))
        };
        set_status(&mut c, b.id, BlockStatus::Done).unwrap();
        assert!(save_block(&mut c, &again).is_err());
        set_status(&mut c, b.id, BlockStatus::Skipped).unwrap();
        assert_eq!(
            save_block(&mut c, &again).unwrap().status,
            BlockStatus::Pending
        );
    }

    #[test]
    fn what_cannot_be_planned_says_why() {
        let mut c = db();
        let monday = next_monday(&c);
        for bad in [
            BlockInput {
                domain_id: None,
                ..at(monday, "english", None)
            },
            at(monday, "nada", None),
            at(monday, "english", Some("25:00")),
            BlockInput {
                minutes: 4,
                ..at(monday, "english", None)
            },
            BlockInput {
                date: "ayer".into(),
                ..at(monday, "english", None)
            },
            BlockInput {
                id: Some(99),
                ..at(monday, "english", None)
            },
        ] {
            assert!(save_block(&mut c, &bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_week_lacks_what_is_not_planned_yet() {
        let mut c = db();
        let monday = next_monday(&c);
        let ids = |c: &Connection| -> Vec<String> {
            let n = week_needs(c, &local_date_string(monday), Some(0)).unwrap();
            share_week(&n.days, &n.domains, 5, n.session_max)
                .into_iter()
                .map(|s| {
                    format!(
                        "{} {}",
                        iso_day_number(&s.date).unwrap() - monday,
                        s.domain_id
                    )
                })
                .collect()
        };
        assert_eq!(
            ids(&c),
            [
                "0 english",
                "1 history",
                "2 english",
                "3 history",
                "4 english"
            ]
        );
        // Tuesday is planned, Wednesday was skipped and Thursday is a rest day.
        save_block(&mut c, &at(monday + 1, "english", None)).unwrap();
        let w = save_block(&mut c, &at(monday + 2, "english", None)).unwrap();
        set_status(&mut c, w.id, BlockStatus::Skipped).unwrap();
        cal::add_rest_day(&c, &local_date_string(monday + 3), "").unwrap();
        assert_eq!(ids(&c), ["0 history", "4 history"]);
    }

    #[test]
    fn nothing_is_proposed_for_past_days() {
        let c = db();
        let last_week = next_monday(&c) - 14;
        let n = week_needs(&c, &local_date_string(last_week), Some(0)).unwrap();
        assert!(n.days.is_empty());
    }
}
