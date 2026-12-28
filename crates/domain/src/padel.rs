//! Padel matches: what an entry "Pádel" of the calendar knows as a match. The result is always
//! told from the user's side, and with sets the winner comes out of them.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::calendar::{validate_note, EntryKind, EntryStatus};
use crate::civil_date::CivilDate;
use crate::week::{validate_time, ISLAND_MIN};
use crate::ValidationError;

/// Title of the entries a match creates. It is all that reaches the calendar of the Mac.
pub const PADEL_TITLE: &str = "Pádel";
pub const OPPONENTS_MAX_CHARS: usize = 120;
pub const MAX_SETS: usize = 5;
/// Room for a super tie-break that goes long.
pub const MAX_GAMES: u32 = 30;
/// Ten hours, the longest entry of the calendar.
pub const DURATION_MAX_MIN: u32 = 600;

vocabulary!(MatchOutcome { Won => "won", Lost => "lost", Draw => "draw" });

vocabulary!(
    /// Where a match goes in its screen. One awaits its result once its day passes, or that day when
    /// it was marked as done, and nobody wrote how it went.
    MatchSection {
        Upcoming => "upcoming",
        AwaitingResult => "awaiting-result",
        Played => "played",
        Skipped => "skipped",
    }
);

/// Games of one set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetScore {
    pub own: u32,
    pub theirs: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct MatchResult {
    pub outcome: MatchOutcome,
    /// Empty when only the outcome is known.
    pub sets: Vec<SetScore>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PadelMatch {
    pub calendar_entry_id: u32,
    /// Local civil date `YYYY-MM-DD`.
    pub date: String,
    /// Minutes from local midnight; `null` without an hour.
    pub start_min: Option<u32>,
    pub duration_min: u32,
    pub opponents: Option<String>,
    pub description: Option<String>,
    pub result: Option<MatchResult>,
    pub status: EntryStatus,
    pub section: MatchSection,
    /// `false` for padel of the plan that nobody has filled in as a match yet.
    pub saved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct MatchResultInput {
    /// Only counts without sets.
    pub outcome: Option<MatchOutcome>,
    pub sets: Vec<SetScore>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct PadelMatchInput {
    /// `null` for a new one.
    pub calendar_entry_id: Option<u32>,
    pub date: String,
    pub start_min: Option<u32>,
    pub duration_min: u32,
    pub opponents: Option<String>,
    pub description: Option<String>,
    pub result: Option<MatchResultInput>,
}

/// A `PadelMatchInput` that passed every rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidMatch {
    pub date: CivilDate,
    pub start_min: Option<u32>,
    pub duration_min: u32,
    pub opponents: Option<String>,
    pub description: Option<String>,
    pub result: Option<MatchResult>,
}

/// Whether an entry of the calendar is padel, whoever wrote its title.
pub fn is_padel(kind: EntryKind, title: &str) -> bool {
    kind == EntryKind::Sport && title.to_lowercase().replace('á', "a").contains("padel")
}

/// Who won more sets. A set with the same games, left unfinished, counts for nobody.
fn outcome_of(sets: &[SetScore]) -> MatchOutcome {
    let won = sets.iter().filter(|s| s.own > s.theirs).count();
    let lost = sets.iter().filter(|s| s.own < s.theirs).count();
    match won.cmp(&lost) {
        Ordering::Greater => MatchOutcome::Won,
        Ordering::Less => MatchOutcome::Lost,
        Ordering::Equal => MatchOutcome::Draw,
    }
}

fn validate_result(input: MatchResultInput) -> Result<MatchResult, ValidationError> {
    if input.sets.is_empty() {
        let outcome = input.outcome.ok_or_else(|| {
            ValidationError::new("result", "Escribe los sets o elige cómo acabó.")
        })?;
        return Ok(MatchResult {
            outcome,
            sets: vec![],
        });
    }
    if input.sets.len() > MAX_SETS {
        return Err(ValidationError::new(
            "sets",
            format!("Un partido admite como máximo {MAX_SETS} sets."),
        ));
    }
    if input
        .sets
        .iter()
        .any(|s| s.own.max(s.theirs) > MAX_GAMES || s.own + s.theirs == 0)
    {
        return Err(ValidationError::new(
            "sets",
            format!("Cada set lleva de 0 a {MAX_GAMES} juegos, y no puede quedar 0-0."),
        ));
    }
    Ok(MatchResult {
        outcome: outcome_of(&input.sets),
        sets: input.sets,
    })
}

fn validate_opponents(text: Option<String>) -> Result<Option<String>, ValidationError> {
    let text = text.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let Some(t) = &text else { return Ok(None) };
    if t.chars().count() > OPPONENTS_MAX_CHARS {
        return Err(ValidationError::new(
            "opponents",
            format!("Los rivales admiten como máximo {OPPONENTS_MAX_CHARS} caracteres."),
        ));
    }
    if t.chars().any(char::is_control) {
        return Err(ValidationError::new(
            "opponents",
            "Los rivales tienen caracteres que no se pueden guardar.",
        ));
    }
    Ok(text)
}

pub fn validate_match(
    input: PadelMatchInput,
    today: CivilDate,
) -> Result<ValidMatch, ValidationError> {
    let date = CivilDate::parse_field(&input.date, "date")?;
    if !(ISLAND_MIN..=DURATION_MAX_MIN).contains(&input.duration_min) {
        return Err(ValidationError::new(
            "duration_min",
            "La duración debe estar entre 15 minutos y 10 horas.",
        ));
    }
    if let Some(start) = input.start_min {
        validate_time(start, input.duration_min).map_err(|e| match e.field.as_str() {
            "duration_min" => ValidationError::new(
                "duration_min",
                "El partido tiene que terminar antes de medianoche.",
            ),
            _ => e,
        })?;
    }
    if input.result.is_some() && date > today {
        return Err(ValidationError::new(
            "result",
            "Este partido aún no se ha jugado: el resultado se añade desde su día.",
        ));
    }
    Ok(ValidMatch {
        date,
        start_min: input.start_min,
        duration_min: input.duration_min,
        opponents: validate_opponents(input.opponents)?,
        description: validate_note(input.description).map_err(|_| {
            ValidationError::new(
                "description",
                "La descripción admite como máximo 500 caracteres.",
            )
        })?,
        result: input.result.map(validate_result).transpose()?,
    })
}

pub fn section_of(
    date: &str,
    status: EntryStatus,
    has_result: bool,
    today: CivilDate,
) -> MatchSection {
    if has_result {
        MatchSection::Played
    } else if status == EntryStatus::Skipped {
        MatchSection::Skipped
    } else {
        // Until its day it admits no result, even if it was marked as done.
        match date.cmp(today.to_string().as_str()) {
            Ordering::Less => MatchSection::AwaitingResult,
            Ordering::Equal if status == EntryStatus::Completed => MatchSection::AwaitingResult,
            _ => MatchSection::Upcoming,
        }
    }
}

/// Status of the entry once the match is saved: a result makes it done, taking it away leaves it
/// pending, and nothing is done before its day.
pub fn status_after(
    before: EntryStatus,
    had_result: bool,
    m: &ValidMatch,
    today: CivilDate,
) -> EntryStatus {
    if m.result.is_some() {
        EntryStatus::Completed
    } else if before == EntryStatus::Completed && (had_result || m.date > today) {
        EntryStatus::Pending
    } else {
        before
    }
}

/// "6-4 3-6 7-5", as it is stored.
pub fn sets_text(sets: &[SetScore]) -> Option<String> {
    let parts: Vec<String> = sets
        .iter()
        .map(|s| format!("{}-{}", s.own, s.theirs))
        .collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// `None` if it was not written by [`sets_text`].
pub fn parse_sets(text: &str) -> Option<Vec<SetScore>> {
    text.split(' ')
        .map(|s| {
            let (own, theirs) = s.split_once('-')?;
            Some(SetScore {
                own: own.parse().ok()?,
                theirs: theirs.parse().ok()?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> CivilDate {
        CivilDate::parse(s).unwrap()
    }
    const TODAY: &str = "2026-12-10";

    fn input(date: &str, result: Option<MatchResultInput>) -> PadelMatchInput {
        PadelMatchInput {
            calendar_entry_id: None,
            date: date.into(),
            start_min: Some(600),
            duration_min: 90,
            opponents: Some("  Ana y Luis ".into()),
            description: Some(" ".into()),
            result,
        }
    }
    fn sets(all: &[(u32, u32)]) -> Option<MatchResultInput> {
        Some(MatchResultInput {
            outcome: None,
            sets: all
                .iter()
                .map(|(own, theirs)| SetScore {
                    own: *own,
                    theirs: *theirs,
                })
                .collect(),
        })
    }
    fn check(i: PadelMatchInput) -> Result<ValidMatch, String> {
        validate_match(i, d(TODAY)).map_err(|e| e.field)
    }

    #[test]
    fn the_winner_comes_from_the_sets() {
        let outcome = |all: &[(u32, u32)]| {
            check(input(TODAY, sets(all)))
                .unwrap()
                .result
                .unwrap()
                .outcome
        };
        assert_eq!(outcome(&[(6, 4), (3, 6), (7, 5)]), MatchOutcome::Won);
        assert_eq!(outcome(&[(4, 6), (3, 6)]), MatchOutcome::Lost);
        assert_eq!(outcome(&[(6, 4), (3, 6)]), MatchOutcome::Draw);
        // Unfinished: 4-4 counts for nobody.
        assert_eq!(outcome(&[(6, 4), (4, 4)]), MatchOutcome::Won);
        // The sets win over what was picked.
        let mut both = sets(&[(6, 0)]).unwrap();
        both.outcome = Some(MatchOutcome::Lost);
        let m = check(input(TODAY, Some(both))).unwrap();
        assert_eq!(m.result.unwrap().outcome, MatchOutcome::Won);
    }

    #[test]
    fn a_result_needs_something_and_has_limits() {
        assert_eq!(check(input(TODAY, sets(&[]))), Err("result".into()));
        let only = MatchResultInput {
            outcome: Some(MatchOutcome::Lost),
            sets: vec![],
        };
        let m = check(input(TODAY, Some(only))).unwrap();
        assert_eq!(m.result.unwrap().outcome, MatchOutcome::Lost);
        for bad in [&[(31, 2)][..], &[(0, 0)], &[(6, 1); 6]] {
            assert_eq!(check(input(TODAY, sets(bad))), Err("sets".into()));
        }
        assert!(check(input(TODAY, sets(&[(6, 1); 5]))).is_ok());
        // Not from another planet either: no overflow.
        assert_eq!(
            check(input(TODAY, sets(&[(u32::MAX, u32::MAX)]))),
            Err("sets".into())
        );
    }

    #[test]
    fn no_result_before_its_day() {
        assert_eq!(
            check(input("2026-12-11", sets(&[(6, 1)]))),
            Err("result".into())
        );
        assert!(check(input("2026-12-11", None)).is_ok());
        assert!(check(input("2020-01-01", sets(&[(6, 1)]))).is_ok());
    }

    #[test]
    fn texts_are_trimmed_and_hours_checked() {
        let m = check(input(TODAY, None)).unwrap();
        assert_eq!(m.opponents.as_deref(), Some("Ana y Luis"));
        assert_eq!(m.description, None);
        let with = |f: &dyn Fn(&mut PadelMatchInput)| {
            let mut i = input(TODAY, None);
            f(&mut i);
            check(i)
        };
        assert_eq!(
            with(&|i| i.opponents = Some("x".repeat(121))),
            Err("opponents".into())
        );
        assert_eq!(
            with(&|i| i.opponents = Some("a\nb".into())),
            Err("opponents".into())
        );
        assert_eq!(
            with(&|i| i.description = Some("x".repeat(501))),
            Err("description".into())
        );
        assert_eq!(
            with(&|i| i.start_min = Some(1400)),
            Err("duration_min".into())
        );
        assert_eq!(with(&|i| i.start_min = Some(1440)), Err("start_min".into()));
        assert_eq!(with(&|i| i.duration_min = 10), Err("duration_min".into()));
        assert_eq!(with(&|i| i.date = "ayer".into()), Err("date".into()));
        assert!(with(&|i| i.start_min = None).is_ok());
    }

    #[test]
    fn sections_never_guess_the_result() {
        use EntryStatus::*;
        let s = |date, status, result| section_of(date, status, result, d(TODAY));
        assert_eq!(s("2026-12-11", Pending, false), MatchSection::Upcoming);
        assert_eq!(s("2026-12-11", Completed, false), MatchSection::Upcoming);
        assert_eq!(s(TODAY, Pending, false), MatchSection::Upcoming);
        assert_eq!(s(TODAY, Completed, false), MatchSection::AwaitingResult);
        assert_eq!(
            s("2026-12-09", Pending, false),
            MatchSection::AwaitingResult
        );
        assert_eq!(s("2026-12-09", Completed, true), MatchSection::Played);
        assert_eq!(s("2026-12-09", Skipped, false), MatchSection::Skipped);
    }

    #[test]
    fn the_status_follows_the_result() {
        use EntryStatus::*;
        let after = |before, had, i| status_after(before, had, &check(i).unwrap(), d(TODAY));
        assert_eq!(
            after(Pending, false, input(TODAY, sets(&[(6, 1)]))),
            Completed
        );
        assert_eq!(
            after(Skipped, false, input(TODAY, sets(&[(6, 1)]))),
            Completed
        );
        assert_eq!(after(Completed, true, input(TODAY, None)), Pending);
        // Marked as done by hand, without a result.
        assert_eq!(after(Completed, false, input(TODAY, None)), Completed);
        assert_eq!(after(Completed, false, input("2026-12-20", None)), Pending);
        assert_eq!(after(Skipped, false, input(TODAY, None)), Skipped);
    }

    #[test]
    fn sets_round_trip_and_padel_is_recognised() {
        let all = sets(&[(6, 4), (10, 8)]).unwrap().sets;
        assert_eq!(sets_text(&all).as_deref(), Some("6-4 10-8"));
        assert_eq!(parse_sets("6-4 10-8"), Some(all));
        assert_eq!(sets_text(&[]), None);
        assert_eq!(parse_sets("6-x"), None);
        assert!(is_padel(EntryKind::Sport, "Pádel"));
        assert!(is_padel(EntryKind::Sport, "Clase de PÁDEL"));
        assert!(!is_padel(EntryKind::Sport, "Tenis"));
        assert!(!is_padel(EntryKind::Cardio, "Pádel"));
    }
}
