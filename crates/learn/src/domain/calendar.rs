//! Learning calendar rules (Phase 9): entry validation, weekday maths, session splitting and the
//! deterministic "next study day" used to reschedule without penalty. Pure logic.
use serde::Deserialize;

use crate::error::Issue;

pub const MIN_MINUTES: u32 = 5;
pub const MAX_MINUTES: u32 = 240;
pub const SEARCH_DAYS: i64 = 60;

pub const LINK_KINDS: [&str; 5] = ["goal", "card", "source", "skill_plan", "session"];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryInput {
    pub kind_key: String,
    pub domain_id: Option<String>,
    pub title: String,
    pub planned_on: String,
    pub start_time: Option<String>,
    pub planned_minutes: u32,
    pub linked_kind: Option<String>,
    pub linked_id: Option<i64>,
    #[serde(default)]
    pub notes: String,
}

/// Monday = 0 … Sunday = 6, the convention of `weekly_availability.day_of_week`.
/// Day 0 (1970-01-01) was a Thursday.
pub fn weekday_mon0(day: i64) -> u8 {
    (day + 3).rem_euclid(7) as u8
}

pub fn valid_time(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && s[..2].parse::<u32>().is_ok_and(|h| h < 24)
        && s[3..].parse::<u32>().is_ok_and(|m| m < 60)
}

/// Splits a duration into the fewest sessions of at most `max` minutes, as even as possible and
/// never shorter than the minimum. `None` when the total cannot be split that way.
pub fn split_minutes(total: u32, max: u32) -> Option<Vec<u32>> {
    if total < MIN_MINUTES || max < MIN_MINUTES {
        return None;
    }
    let parts = total.div_ceil(max);
    let base = total / parts;
    if base < MIN_MINUTES {
        return None;
    }
    let extra = total % parts;
    Some((0..parts).map(|i| base + u32::from(i < extra)).collect())
}

pub fn validate_entry(i: &EntryInput, session_max: u32) -> Vec<Issue> {
    let mut v = Vec::new();
    if i.title.trim().is_empty() || i.title.chars().count() > 200 {
        v.push(Issue::new(
            "title",
            "El título es obligatorio (máx. 200 caracteres)",
        ));
    }
    if !super::goals::is_valid_date(&i.planned_on) {
        v.push(Issue::new("plannedOn", "Fecha no válida (AAAA-MM-DD)"));
    }
    if i.start_time.as_deref().is_some_and(|t| !valid_time(t)) {
        v.push(Issue::new("startTime", "Hora no válida (HH:MM)"));
    }
    if !(MIN_MINUTES..=MAX_MINUTES).contains(&i.planned_minutes) {
        v.push(Issue::new(
            "plannedMinutes",
            "La duración va de 5 a 240 minutos",
        ));
    } else if i.planned_minutes > session_max {
        let hint = split_minutes(i.planned_minutes, session_max)
            .map(|p| {
                format!(
                    " Puedes dividirlo en {} sesiones de {} min.",
                    p.len(),
                    p.iter().map(u32::to_string).collect::<Vec<_>>().join("+")
                )
            })
            .unwrap_or_default();
        v.push(Issue::new(
            "plannedMinutes",
            format!("La duración máxima de una sesión es {session_max} min.{hint}"),
        ));
    }
    if i.linked_kind.is_some() != i.linked_id.is_some() {
        v.push(Issue::new(
            "linkedKind",
            "El vínculo necesita tipo e identificador",
        ));
    }
    if let Some(k) = &i.linked_kind {
        if !LINK_KINDS.contains(&k.as_str()) {
            v.push(Issue::new("linkedKind", "Tipo de vínculo no válido"));
        }
    }
    v
}

/// What a day can take: whether it is a study day and how many minutes are still free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayCtx {
    pub is_study: bool,
    pub free_minutes: i64,
}

/// First day from `start` (inclusive) that is a study day with at least `needed` free minutes,
/// searching at most 60 days. Deterministic; it never measures or accumulates lateness.
pub fn next_study_day(start: i64, needed: i64, mut ctx: impl FnMut(i64) -> DayCtx) -> Option<i64> {
    (start..start + SEARCH_DAYS).find(|d| {
        let c = ctx(*d);
        c.is_study && c.free_minutes >= needed
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::historical_date::iso_day_number;

    fn input() -> EntryInput {
        EntryInput {
            kind_key: "focus".into(),
            domain_id: Some("english".into()),
            title: "Repaso de expresiones".into(),
            planned_on: "2026-12-11".into(),
            start_time: Some("18:30".into()),
            planned_minutes: 30,
            linked_kind: None,
            linked_id: None,
            notes: String::new(),
        }
    }

    #[test]
    fn weekday_uses_monday_as_zero() {
        assert_eq!(weekday_mon0(iso_day_number("2026-12-07").unwrap()), 0); // lunes
        assert_eq!(weekday_mon0(iso_day_number("2026-12-13").unwrap()), 6); // domingo
        assert_eq!(weekday_mon0(0), 3); // 1970-01-01 fue jueves
    }

    #[test]
    fn valid_entry_passes() {
        assert!(validate_entry(&input(), 45).is_empty());
    }

    #[test]
    fn over_the_max_session_is_rejected_with_a_split_offer() {
        let mut i = input();
        i.planned_minutes = 60;
        let v = validate_entry(&i, 45);
        assert_eq!(v.len(), 1);
        assert!(v[0].message.contains("45 min") && v[0].message.contains("30+30"));
    }

    #[test]
    fn bad_fields_are_reported() {
        let mut i = input();
        i.title = " ".into();
        i.planned_on = "2026-13-01".into();
        i.start_time = Some("25:00".into());
        i.planned_minutes = 2;
        i.linked_kind = Some("goal".into());
        let paths: Vec<_> = validate_entry(&i, 45).into_iter().map(|x| x.path).collect();
        for p in [
            "title",
            "plannedOn",
            "startTime",
            "plannedMinutes",
            "linkedKind",
        ] {
            assert!(paths.contains(&p.to_string()), "{p}");
        }
    }

    #[test]
    fn split_is_even_and_respects_limits() {
        assert_eq!(split_minutes(60, 45), Some(vec![30, 30]));
        assert_eq!(split_minutes(100, 45), Some(vec![34, 33, 33]));
        assert_eq!(split_minutes(40, 45), Some(vec![40]));
        assert_eq!(split_minutes(3, 45), None);
    }

    #[test]
    fn next_study_day_skips_rest_and_full_days() {
        // Days 0 and 1 are not study days; day 2 is full; day 3 has room.
        let ctx = |d: i64| match d {
            0 | 1 => DayCtx {
                is_study: false,
                free_minutes: 0,
            },
            2 => DayCtx {
                is_study: true,
                free_minutes: 10,
            },
            _ => DayCtx {
                is_study: true,
                free_minutes: 60,
            },
        };
        assert_eq!(next_study_day(0, 30, ctx), Some(3));
        assert_eq!(next_study_day(0, 5, ctx), Some(2));
    }

    #[test]
    fn next_study_day_gives_up_after_sixty_days() {
        let never = |_d: i64| DayCtx {
            is_study: false,
            free_minutes: 0,
        };
        assert_eq!(next_study_day(0, 5, never), None);
    }
}
