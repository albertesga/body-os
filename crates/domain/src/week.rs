//! Week planner: themes, time islands and the proposal that finds an hour for the
//! sessions that have none.
//!
//! An island is a block of local civil time (`date` + minutes from midnight), so 18:00
//! stays 18:00 across a clock change. An island linked to a calendar entry takes its
//! title and status from it; every other island owns them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::calendar::{title_ok, validate_note, CalendarEntry, EntryKind, EntryStatus};
use crate::civil_date::CivilDate;
use crate::ValidationError;

pub const DAY_MIN: u32 = 24 * 60;
/// Grid step for dragging and for the proposal.
pub const STEP_MIN: u32 = 15;
pub const ISLAND_MIN: u32 = 15;
pub const ISLAND_MAX: u32 = 12 * 60;
/// Length of a session without a planned duration.
pub const DEFAULT_SESSION_MIN: u32 = 60;
pub const MAX_ISLANDS_PER_DAY: u32 = 40;
pub const THEME_NAME_MAX_CHARS: usize = 24;
pub const MAX_THEMES: usize = 24;
pub const GOAL_MIN: u32 = 15;
pub const GOAL_MAX: u32 = 6000;

/// Hours the proposal uses, and the one it stays closest to. Product defaults, not
/// training advice: the user sees the proposal and can change every hour.
pub const PROPOSE_FROM: u32 = 7 * 60;
const PROPOSE_TO: u32 = 22 * 60;
const PROPOSE_NEAR: u32 = 18 * 60;

vocabulary!(
    /// Themes the app brings. Their id is stable even if the user renames them.
    ThemeKey { Body => "body", Food => "food", Learn => "learn", Family => "family" }
);

vocabulary!(
    /// Closed palette. The UI owns the actual colours and their contrast.
    ThemeColor {
        Red => "red",
        Blue => "blue",
        Yellow => "yellow",
        Green => "green",
        Ink => "ink",
        Violet => "violet",
        Brown => "brown",
    }
);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlanTheme {
    pub id: u32,
    /// `null` for the user's own themes.
    pub key: Option<ThemeKey>,
    pub name: String,
    pub color: ThemeColor,
    pub weekly_goal_min: Option<u32>,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ThemeInput {
    /// `null` creates a theme.
    pub id: Option<u32>,
    pub name: String,
    pub color: ThemeColor,
    pub weekly_goal_min: Option<u32>,
}

/// The calendar entry an island stands for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IslandSession {
    pub calendar_entry_id: u32,
    pub kind: EntryKind,
    pub status: EntryStatus,
    /// Completed or recorded sessions stay where they happened.
    pub movable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlanIsland {
    pub id: u32,
    /// Local civil date `YYYY-MM-DD`.
    pub date: String,
    /// Minutes from local midnight.
    pub start_min: u32,
    pub duration_min: u32,
    pub theme_id: u32,
    pub title: String,
    pub note: Option<String>,
    pub done: bool,
    pub session: Option<IslandSession>,
}

impl PlanIsland {
    pub fn end_min(&self) -> u32 {
        self.start_min + self.duration_min
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IslandInput {
    /// `null` creates an island.
    pub id: Option<u32>,
    pub date: String,
    pub start_min: u32,
    pub duration_min: u32,
    pub theme_id: u32,
    /// Ignored when the island stands for a calendar entry, as is `done`.
    pub title: Option<String>,
    pub note: Option<String>,
    pub done: bool,
    pub calendar_entry_id: Option<u32>,
}

/// An `IslandInput` that passed every rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidIsland {
    pub date: CivilDate,
    pub start_min: u32,
    pub duration_min: u32,
    pub theme_id: u32,
    /// `None` only for linked islands.
    pub title: Option<String>,
    pub note: Option<String>,
    pub done: bool,
    pub calendar_entry_id: Option<u32>,
}

/// Start and length of an island inside one day.
pub fn validate_time(start_min: u32, duration_min: u32) -> Result<(), ValidationError> {
    if start_min >= DAY_MIN {
        return Err(ValidationError::new(
            "start_min",
            "La hora de inicio no es válida.",
        ));
    }
    if !(ISLAND_MIN..=ISLAND_MAX).contains(&duration_min) {
        return Err(ValidationError::new(
            "duration_min",
            "La duración debe estar entre 15 minutos y 12 horas.",
        ));
    }
    if start_min + duration_min > DAY_MIN {
        return Err(ValidationError::new(
            "duration_min",
            "La isla tiene que terminar antes de medianoche.",
        ));
    }
    Ok(())
}

pub fn validate_island(input: IslandInput) -> Result<ValidIsland, ValidationError> {
    let date = CivilDate::parse_field(&input.date, "date")?;
    validate_time(input.start_min, input.duration_min)?;
    let linked = input.calendar_entry_id.is_some();
    Ok(ValidIsland {
        date,
        start_min: input.start_min,
        duration_min: input.duration_min,
        theme_id: input.theme_id,
        title: if linked {
            None
        } else {
            Some(title_ok(input.title.as_deref().unwrap_or(""))?)
        },
        note: validate_note(input.note)?,
        done: !linked && input.done,
        calendar_entry_id: input.calendar_entry_id,
    })
}

/// Checks a theme against the existing ones and returns it with its name trimmed.
pub fn validate_theme(
    input: ThemeInput,
    existing: &[PlanTheme],
) -> Result<ThemeInput, ValidationError> {
    let name = input.name.trim().to_string();
    let n = name.chars().count();
    if n == 0 || n > THEME_NAME_MAX_CHARS {
        return Err(ValidationError::new(
            "name",
            format!("El nombre debe tener entre 1 y {THEME_NAME_MAX_CHARS} caracteres."),
        ));
    }
    if name.chars().any(char::is_control) {
        return Err(ValidationError::new(
            "name",
            "El nombre tiene caracteres que no se pueden guardar.",
        ));
    }
    let lower = name.to_lowercase();
    if existing
        .iter()
        .any(|t| Some(t.id) != input.id && t.name.to_lowercase() == lower)
    {
        return Err(ValidationError::new(
            "name",
            "Ya hay un tema con ese nombre.",
        ));
    }
    if input
        .weekly_goal_min
        .is_some_and(|g| !(GOAL_MIN..=GOAL_MAX).contains(&g))
    {
        return Err(ValidationError::new(
            "weekly_goal_min",
            "El objetivo semanal debe estar entre 15 minutos y 100 horas.",
        ));
    }
    match input.id {
        Some(id) if !existing.iter().any(|t| t.id == id) => {
            return Err(ValidationError::new("id", "El tema no existe."))
        }
        None if existing.len() >= MAX_THEMES => {
            return Err(ValidationError::new(
                "name",
                format!("La app admite como máximo {MAX_THEMES} temas."),
            ))
        }
        _ => {}
    }
    Ok(ThemeInput { name, ..input })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ThemeMinutes {
    pub theme_id: u32,
    pub minutes: u32,
}

/// Minutes placed per theme, by theme id. Skipped sessions do not count.
pub fn minutes_by_theme(islands: &[PlanIsland]) -> Vec<ThemeMinutes> {
    let mut sums: BTreeMap<u32, u32> = BTreeMap::new();
    for i in islands {
        let skipped = i
            .session
            .as_ref()
            .is_some_and(|s| s.status == EntryStatus::Skipped);
        if !skipped {
            *sums.entry(i.theme_id).or_default() += i.duration_min;
        }
    }
    sums.into_iter()
        .map(|(theme_id, minutes)| ThemeMinutes { theme_id, minutes })
        .collect()
}

/// Length of the island of a session: its planned duration rounded up to the step.
pub fn session_minutes(planned_duration_s: Option<u32>) -> u32 {
    planned_duration_s.map_or(DEFAULT_SESSION_MIN, |s| {
        s.div_ceil(STEP_MIN * 60)
            .saturating_mul(STEP_MIN)
            .clamp(ISLAND_MIN, ISLAND_MAX)
    })
}

/// `true` for sessions the planner offers to place.
pub fn is_placeable(entry: &CalendarEntry) -> bool {
    entry.status == EntryStatus::Pending && entry.kind != EntryKind::Rest
}

/// A pending session of the week without an hour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UnplacedSession {
    pub calendar_entry_id: u32,
    pub date: String,
    pub kind: EntryKind,
    pub title: String,
    pub duration_min: u32,
    /// `false` while its workout is open: it can get an hour, not another day.
    pub movable: bool,
}

/// One session with the hour the app suggests. The UI sends it back to accept it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProposedSession {
    pub calendar_entry_id: u32,
    pub title: String,
    pub date: String,
    pub start_min: u32,
    pub duration_min: u32,
    /// The session's own day had no room.
    pub changes_day: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WeekProposal {
    pub placed: Vec<ProposedSession>,
    /// Sessions without any free slot left this week.
    pub no_room: Vec<UnplacedSession>,
}

pub fn overlaps(a_start: u32, a_end: u32, b_start: u32, b_end: u32) -> bool {
    a_start < b_end && b_start < a_end
}

/// Time taken by something that is not an island, such as a planned meal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusyTime {
    pub date: String,
    pub start_min: u32,
    pub end_min: u32,
}

/// Everything the proposal looks at.
pub struct ProposalContext<'a> {
    pub week_start: CivilDate,
    /// Local "now": nothing is proposed before it.
    pub today: CivilDate,
    pub now_min: u32,
    pub islands: &'a [PlanIsland],
    pub busy: &'a [BusyTime],
    /// Calendar entries of the week, with or without an island.
    pub entries: &'a [CalendarEntry],
    pub max_entries_per_day: u32,
}

/// Free slot of `dur` minutes closest to `near`, from `from` on and before the end of the day.
pub fn free_start(busy: &[(u32, u32)], from: u32, dur: u32, near: u32) -> Option<u32> {
    let last = PROPOSE_TO.checked_sub(dur)?;
    (from.div_ceil(STEP_MIN) * STEP_MIN..=last)
        .step_by(STEP_MIN as usize)
        .filter(|s| !busy.iter().any(|(a, b)| overlaps(*s, s + dur, *a, *b)))
        .min_by_key(|s| (s.abs_diff(near), *s))
}

/// Finds an hour for each session without moving anything already placed. A session
/// keeps its own day; only when it has no room there it goes to the nearest day of the
/// same week (the later one on a tie) that is not a day off, has room in the calendar
/// and, for strength, holds no other strength session. Pure and deterministic.
pub fn propose_week(ctx: &ProposalContext<'_>, sessions: &[UnplacedSession]) -> WeekProposal {
    // Busy minutes and calendar entries per day of the week, updated as we place.
    let day_index = |date: &str| {
        CivilDate::parse(date)
            .map(|d| ctx.week_start.days_until(d))
            .filter(|d| (0..7).contains(d))
            .map(|d| d as usize)
    };
    let mut busy: [Vec<(u32, u32)>; 7] = Default::default();
    for i in ctx.islands {
        if let Some(d) = day_index(&i.date) {
            busy[d].push((i.start_min, i.end_min()));
        }
    }
    for b in ctx.busy {
        if let Some(d) = day_index(&b.date) {
            busy[d].push((b.start_min, b.end_min));
        }
    }
    let mut kinds: [Vec<(u32, EntryKind)>; 7] = Default::default();
    for e in ctx.entries {
        if let Some(d) = day_index(&e.date) {
            if e.status != EntryStatus::Skipped {
                kinds[d].push((e.id, e.kind));
            }
        }
    }
    let mut count = [0u32; 7];
    for e in ctx.entries {
        if let Some(d) = day_index(&e.date) {
            count[d] += 1;
        }
    }
    let free_start = |busy: &[(u32, u32)], day: usize, dur: u32| -> Option<u32> {
        let date = ctx.week_start.add_days(day as i64);
        let from = match ctx.today.days_until(date) {
            d if d < 0 => return None,
            0 => PROPOSE_FROM.max(ctx.now_min),
            _ => PROPOSE_FROM,
        };
        free_start(busy, from, dur, PROPOSE_NEAR)
    };

    let mut order: Vec<&UnplacedSession> = sessions.iter().collect();
    order.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then(a.calendar_entry_id.cmp(&b.calendar_entry_id))
    });
    // First every session on its own day, then the ones that need another day, so that
    // a displaced session never takes the slot of one that belongs there.
    let mut placed = Vec::new();
    let mut displaced = Vec::new();
    for s in order {
        let Some(own) = day_index(&s.date) else {
            displaced.push((s, None));
            continue;
        };
        match free_start(&busy[own], own, s.duration_min) {
            Some(start) => {
                busy[own].push((start, start + s.duration_min));
                placed.push((s, own, start, false));
            }
            None => displaced.push((s, Some(own))),
        }
    }
    let mut no_room = Vec::new();
    for (s, own) in displaced {
        let found = own.filter(|_| s.movable).and_then(|own| {
            let mut days: Vec<usize> = (0..7).filter(|d| *d != own).collect();
            days.sort_by_key(|d| (d.abs_diff(own), *d < own));
            days.into_iter()
                .filter(|d| {
                    count[*d] < ctx.max_entries_per_day
                        && !kinds[*d].iter().any(|(id, k)| {
                            *id != s.calendar_entry_id
                                && (*k == EntryKind::Rest
                                    || (*k == EntryKind::Strength && s.kind == EntryKind::Strength))
                        })
                })
                .find_map(|d| free_start(&busy[d], d, s.duration_min).map(|start| (own, d, start)))
        });
        match found {
            Some((own, d, start)) => {
                busy[d].push((start, start + s.duration_min));
                kinds[own].retain(|(id, _)| *id != s.calendar_entry_id);
                kinds[d].push((s.calendar_entry_id, s.kind));
                count[own] = count[own].saturating_sub(1);
                count[d] += 1;
                placed.push((s, d, start, true));
            }
            None => no_room.push(s.clone()),
        }
    }
    placed.sort_by_key(|(s, d, start, _)| (*d, *start, s.calendar_entry_id));
    WeekProposal {
        placed: placed
            .into_iter()
            .map(|(s, d, start_min, changes_day)| ProposedSession {
                calendar_entry_id: s.calendar_entry_id,
                title: s.title.clone(),
                date: ctx.week_start.add_days(d as i64).to_string(),
                start_min,
                duration_min: s.duration_min,
                changes_day,
            })
            .collect(),
        no_room,
    }
}

/// Own islands of a week as they would be copied to the next one: pending, seven days
/// later, without the ones already there. Linked islands are left out because the
/// training plan creates its own sessions every week; so are islands of archived themes,
/// which are not offered in new islands.
pub fn copies_for_next_week(
    islands: &[PlanIsland],
    next_week: &[PlanIsland],
    themes: &[PlanTheme],
) -> Vec<ValidIsland> {
    let active = |id: u32| themes.iter().any(|t| t.id == id && !t.archived);
    let mut out: Vec<ValidIsland> = Vec::new();
    for i in islands {
        let Some(date) = CivilDate::parse(&i.date).map(|d| d.add_days(7)) else {
            continue;
        };
        if i.session.is_some() || !active(i.theme_id) {
            continue;
        }
        let day = date.to_string();
        let exists = next_week.iter().any(|n| {
            n.session.is_none()
                && n.date == day
                && n.start_min == i.start_min
                && n.duration_min == i.duration_min
                && n.theme_id == i.theme_id
                && n.title == i.title
        });
        let copy = ValidIsland {
            date,
            start_min: i.start_min,
            duration_min: i.duration_min,
            theme_id: i.theme_id,
            title: Some(i.title.clone()),
            note: i.note.clone(),
            done: false,
            calendar_entry_id: None,
        };
        if !exists && !out.contains(&copy) {
            out.push(copy);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONDAY: &str = "2026-12-07";

    fn d(s: &str) -> CivilDate {
        CivilDate::parse(s).unwrap()
    }

    fn input(date: &str, start_min: u32, duration_min: u32) -> IslandInput {
        IslandInput {
            id: None,
            date: date.into(),
            start_min,
            duration_min,
            theme_id: 1,
            title: Some("  Leer ".into()),
            note: None,
            done: true,
            calendar_entry_id: None,
        }
    }

    fn island(id: u32, date: &str, start_min: u32, duration_min: u32) -> PlanIsland {
        PlanIsland {
            id,
            date: date.into(),
            start_min,
            duration_min,
            theme_id: 1,
            title: "Leer".into(),
            note: None,
            done: true,
            session: None,
        }
    }

    fn theme(id: u32, name: &str) -> PlanTheme {
        PlanTheme {
            id,
            key: None,
            name: name.into(),
            color: ThemeColor::Red,
            weekly_goal_min: None,
            archived: false,
        }
    }

    fn entry(id: u32, date: &str, kind: EntryKind) -> CalendarEntry {
        CalendarEntry {
            id,
            date: date.into(),
            kind,
            routine_id: (kind == EntryKind::Strength).then_some(id),
            routine_version_id: None,
            title: format!("S{id}"),
            planned_duration_s: Some(3600),
            status: EntryStatus::Pending,
            from_pattern: false,
            moved_manually: false,
            pattern_date: None,
            note: None,
            completed_at: None,
        }
    }

    fn session(e: &CalendarEntry) -> UnplacedSession {
        UnplacedSession {
            calendar_entry_id: e.id,
            date: e.date.clone(),
            kind: e.kind,
            title: e.title.clone(),
            duration_min: session_minutes(e.planned_duration_s),
            movable: true,
        }
    }

    fn propose(
        today: &str,
        now_min: u32,
        islands: &[PlanIsland],
        entries: &[CalendarEntry],
    ) -> WeekProposal {
        let sessions: Vec<_> = entries
            .iter()
            .filter(|e| is_placeable(e))
            .map(session)
            .collect();
        propose_week(
            &ProposalContext {
                week_start: d(MONDAY),
                today: d(today),
                now_min,
                islands,
                busy: &[],
                entries,
                max_entries_per_day: 10,
            },
            &sessions,
        )
    }

    fn slots(p: &WeekProposal) -> Vec<(u32, &str, u32, bool)> {
        p.placed
            .iter()
            .map(|x| {
                (
                    x.calendar_entry_id,
                    x.date.as_str(),
                    x.start_min,
                    x.changes_day,
                )
            })
            .collect()
    }

    #[test]
    fn island_rules() {
        let ok = validate_island(input(MONDAY, 1080, 90)).unwrap();
        assert_eq!((ok.title.as_deref(), ok.done), (Some("Leer"), true));
        let field = |i: IslandInput| validate_island(i).unwrap_err().field;
        assert_eq!(field(input("07/12/2026", 0, 60)), "date");
        assert_eq!(field(input(MONDAY, 1440, 15)), "start_min");
        assert_eq!(field(input(MONDAY, 600, 14)), "duration_min");
        assert_eq!(field(input(MONDAY, 600, 721)), "duration_min");
        assert_eq!(field(input(MONDAY, 23 * 60 + 30, 60)), "duration_min");
        assert_eq!(field(input(MONDAY, u32::MAX, 60)), "start_min");
        assert!(validate_island(input(MONDAY, 23 * 60, 60)).is_ok());
        assert!(validate_island(input(MONDAY, 0, 720)).is_ok());
        let mut empty = input(MONDAY, 600, 60);
        empty.title = Some("  ".into());
        assert_eq!(field(empty.clone()), "title");
        empty.title = Some("a\0b".into());
        assert_eq!(field(empty), "title");
    }

    #[test]
    fn linked_islands_do_not_carry_title_or_done() {
        let mut i = input(MONDAY, 600, 60);
        i.calendar_entry_id = Some(3);
        let v = validate_island(i).unwrap();
        assert_eq!((v.title, v.done), (None, false));
    }

    #[test]
    fn theme_rules() {
        let have = vec![theme(1, "Cuerpo"), theme(2, "Lectura")];
        let t = |id: Option<u32>, name: &str, goal: Option<u32>| {
            validate_theme(
                ThemeInput {
                    id,
                    name: name.into(),
                    color: ThemeColor::Violet,
                    weekly_goal_min: goal,
                },
                &have,
            )
        };
        assert_eq!(t(None, " Casa ", Some(90)).unwrap().name, "Casa");
        assert_eq!(t(None, "LECTURA", None).unwrap_err().field, "name");
        assert!(t(Some(2), "Lectura", None).is_ok());
        assert_eq!(t(None, "", None).unwrap_err().field, "name");
        assert_eq!(t(None, "a\0b", None).unwrap_err().field, "name");
        assert_eq!(t(None, &"x".repeat(25), None).unwrap_err().field, "name");
        assert_eq!(
            t(None, "Casa", Some(14)).unwrap_err().field,
            "weekly_goal_min"
        );
        assert_eq!(
            t(None, "Casa", Some(6001)).unwrap_err().field,
            "weekly_goal_min"
        );
        assert_eq!(t(Some(9), "Casa", None).unwrap_err().field, "id");
        let many: Vec<_> = (0..MAX_THEMES as u32)
            .map(|i| theme(i, &format!("T{i}")))
            .collect();
        assert!(validate_theme(
            ThemeInput {
                id: None,
                name: "Uno más".into(),
                color: ThemeColor::Red,
                weekly_goal_min: None
            },
            &many
        )
        .is_err());
    }

    #[test]
    fn minutes_skip_skipped_sessions() {
        let mut a = island(1, MONDAY, 600, 30);
        let b = island(2, MONDAY, 700, 45);
        let mut c = island(3, MONDAY, 800, 60);
        c.theme_id = 2;
        assert_eq!(
            minutes_by_theme(&[a.clone(), b.clone(), c]),
            vec![
                ThemeMinutes {
                    theme_id: 1,
                    minutes: 75
                },
                ThemeMinutes {
                    theme_id: 2,
                    minutes: 60
                }
            ]
        );
        a.session = Some(IslandSession {
            calendar_entry_id: 1,
            kind: EntryKind::Sport,
            status: EntryStatus::Skipped,
            movable: true,
        });
        assert_eq!(minutes_by_theme(&[a, b])[0].minutes, 45);
    }

    #[test]
    fn session_length_rounds_up_to_the_step() {
        assert_eq!(session_minutes(None), 60);
        assert_eq!(session_minutes(Some(60)), 15);
        assert_eq!(session_minutes(Some(50 * 60)), 60);
        assert_eq!(session_minutes(Some(90 * 60)), 90);
        assert_eq!(session_minutes(Some(36_000)), 600);
        assert_eq!(session_minutes(Some(u32::MAX)), ISLAND_MAX);
    }

    #[test]
    fn proposal_avoids_what_is_taken() {
        let e = [entry(1, "2026-12-09", EntryKind::Strength)];
        assert_eq!(
            slots(&propose(MONDAY, 0, &[], &e)),
            vec![(1, "2026-12-09", 1080, false)]
        );
        let busy = [island(9, "2026-12-09", 1080, 60)];
        let p = propose(MONDAY, 0, &busy, &e);
        // 17:00 and 19:00 are equally near: the earlier one.
        assert_eq!(slots(&p), vec![(1, "2026-12-09", 1020, false)]);
        assert_eq!(p, propose(MONDAY, 0, &busy, &e));
    }

    #[test]
    fn two_sessions_of_the_same_day_do_not_collide() {
        let e = [
            entry(1, MONDAY, EntryKind::Strength),
            entry(2, MONDAY, EntryKind::Sport),
        ];
        assert_eq!(
            slots(&propose(MONDAY, 0, &[], &e)),
            vec![(2, MONDAY, 1020, false), (1, MONDAY, 1080, false)]
        );
    }

    #[test]
    fn proposal_never_uses_the_past() {
        let e = [entry(1, "2026-12-08", EntryKind::Strength)];
        // Today at 18:20: the next step is 18:30.
        assert_eq!(
            slots(&propose("2026-12-08", 1100, &[], &e)),
            vec![(1, "2026-12-08", 1110, false)]
        );
        // Today at 21:30 there is no hour left: tomorrow.
        assert_eq!(
            slots(&propose("2026-12-08", 1290, &[], &e)),
            vec![(1, "2026-12-09", 1080, true)]
        );
        // A week that is over takes nothing.
        let p = propose("2026-12-14", 0, &[], &e);
        assert!(p.placed.is_empty());
        assert_eq!(p.no_room.len(), 1);
    }

    #[test]
    fn another_day_only_when_its_own_is_full() {
        let full = |id, date| island(id, date, 420, 720);
        let late = |id, date| island(id, date, 1140, 180);
        let e = [
            entry(1, "2026-12-09", EntryKind::Strength),
            entry(2, "2026-12-10", EntryKind::Strength),
            entry(3, "2026-12-08", EntryKind::Rest),
        ];
        let busy = [full(8, "2026-12-09"), late(9, "2026-12-09")];
        // Thursday holds strength and Tuesday is a day off: Friday is next.
        assert_eq!(
            slots(&propose(MONDAY, 0, &busy, &e)),
            vec![
                (2, "2026-12-10", 1080, false),
                (1, "2026-12-11", 1080, true)
            ]
        );
        // A session whose workout is open cannot change day.
        let mut fixed = session(&e[0]);
        fixed.movable = false;
        let p = propose_week(
            &ProposalContext {
                week_start: d(MONDAY),
                today: d(MONDAY),
                now_min: 0,
                islands: &busy,
                busy: &[],
                entries: &e,
                max_entries_per_day: 10,
            },
            &[fixed.clone()],
        );
        assert_eq!((p.placed.len(), p.no_room), (0, vec![fixed]));
    }

    /// Time taken by another module (a meal) is as good as an island.
    #[test]
    fn proposal_goes_around_the_time_of_other_modules() {
        let e = [entry(1, MONDAY, EntryKind::Strength)];
        let at = |date: &str, start_min, end_min| BusyTime {
            date: date.into(),
            start_min,
            end_min,
        };
        let start = |busy: &[BusyTime]| {
            let p = propose_week(
                &ProposalContext {
                    week_start: d(MONDAY),
                    today: d(MONDAY),
                    now_min: 0,
                    islands: &[],
                    busy,
                    entries: &e,
                    max_entries_per_day: 10,
                },
                &[session(&e[0])],
            );
            (p.placed[0].date.to_string(), p.placed[0].start_min)
        };
        let free = start(&[]);
        let same_day = start(&[at(MONDAY, free.1 + 15, free.1 + 45)]);
        assert_eq!(same_day.0, free.0);
        assert_ne!(same_day.1, free.1);
        // Another day or another week does not matter.
        assert_eq!(start(&[at("2026-12-08", free.1, free.1 + 30)]), free);
        assert_eq!(start(&[at("2026-12-21", free.1, free.1 + 30)]), free);
    }

    #[test]
    fn full_days_take_no_more_sessions() {
        let mut e = vec![entry(1, "2026-12-13", EntryKind::Sport)];
        e.push(entry(2, "2026-12-12", EntryKind::Mobility));
        e[1].status = EntryStatus::Completed;
        let busy = [
            island(8, "2026-12-13", 420, 720),
            island(9, "2026-12-13", 1140, 180),
        ];
        let p = propose_week(
            &ProposalContext {
                week_start: d(MONDAY),
                today: d("2026-12-12"),
                now_min: 0,
                islands: &busy,
                busy: &[],
                entries: &e,
                max_entries_per_day: 1,
            },
            &[session(&e[0])],
        );
        assert_eq!(p.no_room.len(), 1);
    }

    #[test]
    fn copies_leave_out_linked_archived_and_repeated_islands() {
        let mut linked = island(2, MONDAY, 700, 60);
        linked.session = Some(IslandSession {
            calendar_entry_id: 1,
            kind: EntryKind::Strength,
            status: EntryStatus::Pending,
            movable: true,
        });
        let mut old = island(3, MONDAY, 800, 60);
        old.theme_id = 2;
        let mut archived = theme(2, "Viejo");
        archived.archived = true;
        let themes = [theme(1, "Lectura"), archived];
        let week = [island(1, MONDAY, 600, 60), linked, old];
        let c = copies_for_next_week(&week, &[], &themes);
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].date, c[0].done), (d("2026-12-14"), false));
        let next = [island(7, "2026-12-14", 600, 60)];
        assert!(copies_for_next_week(&week, &next, &themes).is_empty());
    }
}
