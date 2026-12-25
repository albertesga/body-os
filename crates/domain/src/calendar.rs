//! Training calendar rules: weekly pattern, its expansion into dated entries, the
//! strength-session count per week and the "below two sessions" confirmation.
//!
//! ACSM 2026 (Currier et al., Med Sci Sports Exerc 58(4):851–872) recommends
//! training at least twice a week engaging all major muscle groups: the app keeps
//! two strength sessions visible as a minimum but never blocks the user's choice.
//! Spacing A and B at least one day apart is a heuristic.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::civil_date::CivilDate;
use crate::exercise::PrescriptionKind;
use crate::profile::Weekday;
use crate::ValidationError;

pub const MIN_STRENGTH_SESSIONS: u32 = 2;
/// Weeks of the pattern materialized ahead of the current week.
pub const HORIZON_WEEKS: i64 = 12;
pub const TITLE_MAX_CHARS: usize = 80;
pub const NOTE_MAX_CHARS: usize = 500;
pub const DURATION_MIN_S: u32 = 60;
pub const DURATION_MAX_S: u32 = 10 * 3600;
pub const MAX_PATTERN_SLOTS: usize = 21;

vocabulary!(
    /// Kind of calendar entry. `rest` marks a planned day off.
    EntryKind {
        Strength => "strength",
        Sport => "sport",
        Cardio => "cardio",
        Mobility => "mobility",
        Test => "test",
        Rest => "rest",
    }
);

vocabulary!(EntryStatus { Pending => "pending", Completed => "completed", Skipped => "skipped" });

/// One activity of the weekly pattern.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PatternSlot {
    pub weekday: Weekday,
    pub kind: EntryKind,
    /// Strength only.
    pub routine_id: Option<u32>,
    /// Required for non-strength kinds (e.g. "Pádel").
    pub title: Option<String>,
    pub duration_s: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CalendarEntry {
    pub id: u32,
    /// Local civil date `YYYY-MM-DD`.
    pub date: String,
    pub kind: EntryKind,
    pub routine_id: Option<u32>,
    /// Fixed when a strength session is completed.
    pub routine_version_id: Option<u32>,
    pub title: String,
    pub planned_duration_s: Option<u32>,
    pub status: EntryStatus,
    pub from_pattern: bool,
    pub moved_manually: bool,
    /// Date the weekly pattern put it on (pattern entries only).
    pub pattern_date: Option<String>,
    pub note: Option<String>,
    pub completed_at: Option<String>,
}

/// New entry added by hand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NewCalendarEntry {
    pub date: String,
    pub kind: EntryKind,
    pub routine_id: Option<u32>,
    pub title: Option<String>,
    pub planned_duration_s: Option<u32>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WeekSummary {
    pub week_start: String,
    /// Strength sessions not skipped (pending or completed).
    pub strength_planned: u32,
    pub strength_completed: u32,
    pub minimum: u32,
    pub below_minimum: bool,
}

pub(crate) fn title_ok(t: &str) -> Result<String, ValidationError> {
    let t = t.trim();
    let n = t.chars().count();
    if n == 0 || n > TITLE_MAX_CHARS {
        return Err(ValidationError::new(
            "title",
            format!("El título debe tener entre 1 y {TITLE_MAX_CHARS} caracteres."),
        ));
    }
    if t.chars().any(char::is_control) {
        return Err(ValidationError::new(
            "title",
            "El título tiene caracteres que no se pueden guardar.",
        ));
    }
    Ok(t.to_string())
}

pub fn validate_duration(d: Option<u32>) -> Result<Option<u32>, ValidationError> {
    match d {
        Some(s) if !(DURATION_MIN_S..=DURATION_MAX_S).contains(&s) => Err(ValidationError::new(
            "planned_duration_s",
            "La duración debe estar entre 1 minuto y 10 horas.",
        )),
        other => Ok(other),
    }
}

pub fn validate_note(note: Option<String>) -> Result<Option<String>, ValidationError> {
    let note = note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    if note
        .as_ref()
        .is_some_and(|n| n.chars().count() > NOTE_MAX_CHARS)
    {
        return Err(ValidationError::new(
            "note",
            "La nota admite como máximo 500 caracteres.",
        ));
    }
    Ok(note)
}

/// Checks kind/routine/title consistency. `routine_title` resolves an active
/// routine's name, `None` if it does not exist or is archived.
pub fn validate_activity(
    kind: EntryKind,
    routine_id: Option<u32>,
    title: Option<&str>,
    routine_title: &dyn Fn(u32) -> Option<String>,
) -> Result<(Option<u32>, String), ValidationError> {
    match (kind, routine_id) {
        (EntryKind::Strength, Some(id)) => {
            let name = routine_title(id).ok_or_else(|| {
                ValidationError::new("routine_id", "La rutina no existe o está archivada.")
            })?;
            Ok((Some(id), name))
        }
        (EntryKind::Strength, None) => Err(ValidationError::new("routine_id", "Elige una rutina.")),
        (_, Some(_)) => Err(ValidationError::new(
            "routine_id",
            "Ese tipo de actividad no lleva rutina.",
        )),
        (EntryKind::Rest, None) => Ok((
            None,
            title
                .map(title_ok)
                .transpose()?
                .unwrap_or_else(|| "Día libre".into()),
        )),
        (_, None) => Ok((None, title_ok(title.unwrap_or(""))?)),
    }
}

pub fn validate_pattern(
    slots: Vec<PatternSlot>,
    routine_title: &dyn Fn(u32) -> Option<String>,
) -> Result<Vec<PatternSlot>, ValidationError> {
    if slots.len() > MAX_PATTERN_SLOTS {
        return Err(ValidationError::new(
            "slots",
            "Demasiadas actividades en la semana.",
        ));
    }
    slots
        .into_iter()
        .map(|s| {
            let (routine_id, title) =
                validate_activity(s.kind, s.routine_id, s.title.as_deref(), routine_title)?;
            Ok(PatternSlot {
                weekday: s.weekday,
                kind: s.kind,
                routine_id,
                title: (s.kind != EntryKind::Strength).then_some(title),
                duration_s: validate_duration(s.duration_s)?,
            })
        })
        .collect()
}

fn iso(w: Weekday) -> u32 {
    Weekday::ALL.iter().position(|x| *x == w).unwrap() as u32 + 1
}

/// Training days from the available ones: three when three of them leave a free day
/// in between (circular week), else two, always as far apart as possible and earliest
/// first on ties. Fewer than two available days: Monday and Thursday fill the gap.
/// Heuristic: the only requirement is the minimum of two sessions a week.
pub fn propose_strength_days(available: &[Weekday]) -> Vec<Weekday> {
    let mut days: Vec<u32> = available.iter().map(|w| iso(*w)).collect();
    days.sort_unstable();
    days.dedup();
    for fill in [1, 4, 3, 6] {
        if days.len() >= 2 {
            break;
        }
        if !days.contains(&fill) {
            days.push(fill);
            days.sort_unstable();
        }
    }
    // Shortest gap between consecutive chosen days, Sunday to Monday included.
    let shortest_gap = |chosen: &[u32]| {
        let wrap = 7 - chosen[chosen.len() - 1] + chosen[0];
        chosen
            .windows(2)
            .map(|w| w[1] - w[0])
            .chain([wrap])
            .min()
            .unwrap_or(0)
    };
    // The first of the most spaced ones: candidates come earliest first.
    let most_spaced = |candidates: Vec<Vec<u32>>, min_gap: u32| {
        candidates
            .into_iter()
            .map(|c| (shortest_gap(&c), c))
            .filter(|(gap, _)| *gap >= min_gap)
            .fold(None, |best: Option<(u32, Vec<u32>)>, x| match best {
                Some(b) if b.0 >= x.0 => Some(b),
                _ => Some(x),
            })
            .map(|(_, c)| c)
    };
    let (mut pairs, mut triples) = (Vec::new(), Vec::new());
    for (i, a) in days.iter().enumerate() {
        for (j, b) in days.iter().enumerate().skip(i + 1) {
            pairs.push(vec![*a, *b]);
            for c in &days[j + 1..] {
                triples.push(vec![*a, *b, *c]);
            }
        }
    }
    most_spaced(triples, 2)
        .or_else(|| most_spaced(pairs, 1))
        .unwrap_or_default()
        .into_iter()
        .map(|n| Weekday::ALL[(n - 1) as usize])
        .collect()
}

/// Dated occurrences of the pattern from `from` (inclusive) to the end of the
/// horizon (HORIZON_WEEKS full weeks after `from`'s week).
pub fn expand_pattern(pattern: &[PatternSlot], from: CivilDate) -> Vec<(CivilDate, PatternSlot)> {
    let end = from.week_start().add_days(7 * (HORIZON_WEEKS + 1));
    let mut out = Vec::new();
    let mut day = from;
    while day < end {
        for s in pattern.iter().filter(|s| s.weekday == day.weekday()) {
            out.push((day, s.clone()));
        }
        day = day.add_days(1);
    }
    out
}

/// Whether a routine counts as a strength session of the week: at least half of its
/// exercises are neither mobility nor plyometrics. An exercise that is no longer in the
/// library (`None`) counts as strength. Product criterion, not a scientific threshold.
pub fn counts_as_strength(kinds: impl IntoIterator<Item = Option<PrescriptionKind>>) -> bool {
    let (mut strength, mut other) = (0, 0);
    for k in kinds {
        match k {
            Some(PrescriptionKind::Mobility | PrescriptionKind::Plyometric) => other += 1,
            _ => strength += 1,
        }
    }
    strength >= other
}

/// `is_strength` says which entries with a routine count (see [`counts_as_strength`]).
pub fn week_summary(
    week_start: CivilDate,
    entries: &[CalendarEntry],
    is_strength: &dyn Fn(&CalendarEntry) -> bool,
) -> WeekSummary {
    let end = week_start.add_days(7);
    let in_week = entries.iter().filter(|e| {
        e.kind == EntryKind::Strength
            && is_strength(e)
            && e.status != EntryStatus::Skipped
            && CivilDate::parse(&e.date).is_some_and(|d| d >= week_start && d < end)
    });
    let (mut planned, mut completed) = (0, 0);
    for e in in_week {
        planned += 1;
        if e.status == EntryStatus::Completed {
            completed += 1;
        }
    }
    WeekSummary {
        week_start: week_start.to_string(),
        strength_planned: planned,
        strength_completed: completed,
        minimum: MIN_STRENGTH_SESSIONS,
        below_minimum: planned < MIN_STRENGTH_SESSIONS,
    }
}

/// Next pending session with a routine on or after `today`.
pub fn next_session(entries: &[CalendarEntry], today: CivilDate) -> Option<&CalendarEntry> {
    entries
        .iter()
        .filter(|e| e.kind == EntryKind::Strength && e.status == EntryStatus::Pending)
        .filter(|e| CivilDate::parse(&e.date).is_some_and(|d| d >= today))
        .min_by(|a, b| a.date.cmp(&b.date).then(a.id.cmp(&b.id)))
}

/// What a change does to an entry, to decide whether it needs confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryChange {
    Move(CivilDate),
    Skip,
    Delete,
}

/// `true` when the change leaves the entry's week with fewer than two strength
/// sessions. The app asks, it never forbids.
pub fn needs_confirmation(
    entries: &[CalendarEntry],
    entry: &CalendarEntry,
    change: EntryChange,
    is_strength: &dyn Fn(&CalendarEntry) -> bool,
) -> bool {
    if entry.kind != EntryKind::Strength
        || entry.status == EntryStatus::Skipped
        || !is_strength(entry)
    {
        return false;
    }
    let Some(date) = CivilDate::parse(&entry.date) else {
        return false;
    };
    let week = date.week_start();
    if let EntryChange::Move(to) = change {
        if to.week_start() == week {
            return false;
        }
    }
    let after: Vec<CalendarEntry> = entries
        .iter()
        .filter(|e| e.id != entry.id)
        .cloned()
        .collect();
    week_summary(week, &after, is_strength).below_minimum
}

/// Completed sessions stay where they happened.
pub fn check_movable(entry: &CalendarEntry) -> Result<(), ValidationError> {
    if entry.status == EntryStatus::Completed {
        return Err(ValidationError::new(
            "date",
            "Una sesión completada no se puede mover.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Weekday::*;

    fn d(s: &str) -> CivilDate {
        CivilDate::parse(s).unwrap()
    }

    fn entry(id: u32, date: &str, kind: EntryKind, status: EntryStatus) -> CalendarEntry {
        CalendarEntry {
            id,
            date: date.into(),
            kind,
            routine_id: (kind == EntryKind::Strength).then_some(1),
            routine_version_id: None,
            title: "x".into(),
            planned_duration_s: None,
            status,
            from_pattern: true,
            moved_manually: false,
            pattern_date: Some(date.into()),
            note: None,
            completed_at: None,
        }
    }

    #[test]
    fn proposes_spaced_days() {
        // Wednesday and Thursday are back to back: two days are enough.
        assert_eq!(
            propose_strength_days(&[Monday, Wednesday, Thursday]),
            [Monday, Thursday]
        );
        assert_eq!(
            propose_strength_days(&[Tuesday, Wednesday]),
            [Tuesday, Wednesday]
        );
        assert_eq!(propose_strength_days(&[]), [Monday, Thursday]);
        assert_eq!(propose_strength_days(&[Saturday]), [Monday, Saturday]);
    }

    #[test]
    fn proposes_three_days_when_each_leaves_a_free_day() {
        assert_eq!(
            propose_strength_days(&[Friday, Monday, Wednesday]),
            [Monday, Wednesday, Friday]
        );
        assert_eq!(
            propose_strength_days(Weekday::ALL),
            [Monday, Wednesday, Friday]
        );
        // Sunday and Monday are back to back too.
        assert_eq!(
            propose_strength_days(&[Monday, Wednesday, Sunday]),
            [Wednesday, Sunday]
        );
    }

    #[test]
    fn expands_twelve_weeks_ahead() {
        let p = vec![PatternSlot {
            weekday: Monday,
            kind: EntryKind::Strength,
            routine_id: Some(1),
            title: None,
            duration_s: None,
        }];
        // Thursday: this week's Monday is past, so 12 more Mondays.
        let out = expand_pattern(&p, d("2026-12-10"));
        assert_eq!(out.len(), 12);
        assert_eq!(out[0].0.to_string(), "2026-12-14");
        assert_eq!(expand_pattern(&p, d("2026-12-07")).len(), 13);
    }

    #[test]
    fn week_counter_and_next_session() {
        let es = vec![
            entry(1, "2026-12-07", EntryKind::Strength, EntryStatus::Completed),
            entry(2, "2026-12-10", EntryKind::Strength, EntryStatus::Pending),
            entry(3, "2026-12-08", EntryKind::Sport, EntryStatus::Pending),
        ];
        let w = week_summary(d("2026-12-07"), &es, &|_| true);
        assert_eq!(
            (w.strength_planned, w.strength_completed, w.below_minimum),
            (2, 1, false)
        );
        assert_eq!(next_session(&es, d("2026-12-08")).unwrap().id, 2);
        assert!(next_session(&es, d("2026-12-11")).is_none());
    }

    #[test]
    fn confirmation_when_week_drops_below_two() {
        let es = vec![
            entry(1, "2026-12-07", EntryKind::Strength, EntryStatus::Pending),
            entry(2, "2026-12-09", EntryKind::Strength, EntryStatus::Pending),
        ];
        assert!(needs_confirmation(&es, &es[0], EntryChange::Skip, &|_| {
            true
        }));
        assert!(needs_confirmation(
            &es,
            &es[0],
            EntryChange::Delete,
            &|_| true
        ));
        assert!(needs_confirmation(
            &es,
            &es[0],
            EntryChange::Move(d("2026-12-14")),
            &|_| true
        ));
        assert!(!needs_confirmation(
            &es,
            &es[0],
            EntryChange::Move(d("2026-12-11")),
            &|_| true
        ));
        let sport = entry(3, "2026-12-08", EntryKind::Sport, EntryStatus::Pending);
        assert!(!needs_confirmation(
            &es,
            &sport,
            EntryChange::Delete,
            &|_| true
        ));
    }

    #[test]
    fn a_mobility_routine_is_not_a_strength_session() {
        use PrescriptionKind::*;
        assert!(counts_as_strength([Some(CompoundFree), Some(Isolation)]));
        // Half and half still counts; more jumps and stretches than lifts does not.
        assert!(counts_as_strength([Some(Isometric), Some(Mobility)]));
        assert!(!counts_as_strength([
            Some(Compound),
            Some(Mobility),
            Some(Plyometric)
        ]));
        assert!(counts_as_strength([None]));
        let es = vec![
            entry(1, "2026-12-07", EntryKind::Strength, EntryStatus::Pending),
            entry(2, "2026-12-09", EntryKind::Strength, EntryStatus::Pending),
        ];
        let only_first = |e: &CalendarEntry| e.id == 1;
        let w = week_summary(d("2026-12-07"), &es, &only_first);
        assert_eq!((w.strength_planned, w.below_minimum), (1, true));
        assert!(!needs_confirmation(
            &es,
            &es[1],
            EntryChange::Delete,
            &only_first
        ));
        assert!(needs_confirmation(
            &es,
            &es[0],
            EntryChange::Delete,
            &only_first
        ));
    }

    #[test]
    fn completed_cannot_move_and_activity_validation() {
        assert!(check_movable(&entry(
            1,
            "2026-12-07",
            EntryKind::Strength,
            EntryStatus::Completed
        ))
        .is_err());
        let names = |id: u32| (id == 1).then(|| "Workout A".to_string());
        assert_eq!(
            validate_activity(EntryKind::Strength, Some(1), None, &names)
                .unwrap()
                .1,
            "Workout A"
        );
        assert!(validate_activity(EntryKind::Strength, Some(9), None, &names).is_err());
        assert!(validate_activity(EntryKind::Sport, None, Some(" "), &names).is_err());
        assert_eq!(
            validate_activity(EntryKind::Sport, None, Some("Pádel"), &names)
                .unwrap()
                .1,
            "Pádel"
        );
        assert!(validate_activity(EntryKind::Sport, Some(1), Some("Pádel"), &names).is_err());
        assert_eq!(
            validate_activity(EntryKind::Rest, None, None, &names)
                .unwrap()
                .1,
            "Día libre"
        );
        assert!(validate_duration(Some(30)).is_err());
        assert_eq!(validate_duration(Some(5400)).unwrap(), Some(5400));
    }
}
