//! What Plan OS asks about studying: what, how much and when. It is a view of the learning
//! profile; what it does not ask keeps the value it had.
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::profile::*;
use super::starter_pack::is_workshop;
use crate::error::Issue;

pub const DAILY_MINUTES: std::ops::RangeInclusive<u32> = 5..=720;
pub const SESSION_MAX: std::ops::RangeInclusive<u32> =
    super::calendar::MIN_MINUTES..=super::calendar::MAX_MINUTES;
const ENGLISH: &str = "english";
/// Weekly time is shared among the domains in blocks of this size.
const BLOCK: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct StudySettings {
    /// Chosen domains, the preferred one first.
    pub domains: Vec<String>,
    /// Declared CEFR level of English. Not a diagnosis: it says where the path starts.
    pub english_level: Option<String>,
    pub daily_minutes: u32,
    /// 0 = Monday.
    pub study_days: Vec<u8>,
    /// Longest study session of the week, in minutes.
    pub session_max: u32,
    /// Part of the day where the week looks first for room; one of `TIME_SLOTS`.
    pub time_slot: Option<String>,
}

fn ranked(data: &ProfileData) -> Vec<&DomainConfig> {
    let mut v: Vec<_> = data
        .domain_configs
        .iter()
        .filter(|c| c.is_selected)
        .collect();
    v.sort_by_key(|c| c.priority_rank.unwrap_or(u32::MAX));
    v
}

pub fn settings_of(data: &ProfileData, session_max: u32) -> StudySettings {
    let mut study_days: Vec<u8> = data
        .availability
        .iter()
        .filter(|d| d.is_study_day)
        .map(|d| d.day_of_week)
        .collect();
    study_days.sort_unstable();
    StudySettings {
        domains: ranked(data).iter().map(|c| c.domain_id.clone()).collect(),
        english_level: data
            .goals
            .iter()
            .find(|g| g.domain_id == ENGLISH && g.skill_key.is_none())
            .and_then(|g| g.current_level.clone()),
        daily_minutes: data.budget.daily_minutes,
        study_days,
        session_max,
        time_slot: data.profile.preferred_time_slots.first().cloned(),
    }
}

fn check(data: &ProfileData, s: &StudySettings) -> Vec<Issue> {
    let mut out = vec![];
    if s.domains.is_empty() {
        out.push(Issue::new(
            "domains",
            "Elige al menos un tema para aprender",
        ));
    }
    let mut seen = HashSet::new();
    if s.domains
        .iter()
        .any(|d| !seen.insert(d) || !data.domain_configs.iter().any(|c| c.domain_id == *d))
    {
        out.push(Issue::new("domains", "Tema desconocido o repetido"));
    }
    if s.english_level
        .as_deref()
        .is_some_and(|l| cefr_index(l).is_none())
    {
        out.push(Issue::new("englishLevel", "Nivel no válido (A1–C2)"));
    }
    if !DAILY_MINUTES.contains(&s.daily_minutes) {
        out.push(Issue::new("dailyMinutes", "Entre 5 y 720 minutos al día"));
    }
    let mut seen = HashSet::new();
    if s.study_days.is_empty() {
        out.push(Issue::new("studyDays", "Elige al menos un día de estudio"));
    } else if s.study_days.iter().any(|d| *d > 6 || !seen.insert(d)) {
        out.push(Issue::new("studyDays", "Días no válidos"));
    }
    if !SESSION_MAX.contains(&s.session_max) {
        out.push(Issue::new(
            "sessionMax",
            "La sesión más larga va de 5 a 240 minutos",
        ));
    }
    if s.time_slot
        .as_deref()
        .is_some_and(|t| !TIME_SLOTS.contains(&t))
    {
        out.push(Issue::new("timeSlot", "Franja horaria no válida"));
    }
    out
}

/// Splits `weekly` minutes evenly, in blocks; what is left over goes to the first ones.
fn shares(weekly: u32, n: usize) -> Vec<u32> {
    let n = n as u32;
    let blocks = weekly / BLOCK;
    (0..n)
        .map(|i| (blocks / n + u32::from(i < blocks % n)) * BLOCK)
        .collect()
}

/// The profile with these answers. `session_max` is not part of it: whoever saves the profile
/// saves it too. The time of the week is shared again only when the domains,
/// the minutes or the days change, so changing the order or the level keeps a finer split.
pub fn apply(
    mut data: ProfileData,
    s: &StudySettings,
    first: bool,
) -> Result<ProfileData, Vec<Issue>> {
    let issues = check(&data, s);
    if !issues.is_empty() {
        return Err(issues);
    }
    let before = settings_of(&data, s.session_max);
    let same = |a: &[String], b: &[String]| {
        a.iter().collect::<HashSet<_>>() == b.iter().collect::<HashSet<_>>()
    };
    let new_minutes = first || before.daily_minutes != s.daily_minutes;
    let mut days = s.study_days.clone();
    days.sort_unstable();
    let share_again =
        new_minutes || before.study_days != days || !same(&before.domains, &s.domains);

    for c in &mut data.domain_configs {
        let rank = s.domains.iter().position(|d| *d == c.domain_id);
        c.is_selected = rank.is_some();
        c.priority_rank = rank.map(|r| r as u32 + 1);
    }
    for d in &mut data.availability {
        let studies = days.contains(&d.day_of_week);
        if studies && (new_minutes || !d.is_study_day) {
            d.available_minutes = s.daily_minutes;
        }
        d.is_study_day = studies;
    }
    if share_again {
        let weekly = s.daily_minutes * days.len() as u32;
        data.budget.daily_minutes = s.daily_minutes;
        data.budget.weekly_minutes = weekly;
        data.budget.sessions_per_week = days.len() as u32;
        // A workshop is planned by the hour, apart from these minutes.
        let short: Vec<_> = s.domains.iter().filter(|d| !is_workshop(d)).collect();
        let split = shares(weekly, short.len());
        for c in &mut data.domain_configs {
            let at = short.iter().position(|d| **d == c.domain_id);
            c.weekly_minutes = at.map_or(0, |i| split[i]);
        }
    }
    if before.time_slot != s.time_slot {
        data.profile.preferred_time_slots = s.time_slot.iter().cloned().collect();
    }
    if before.english_level != s.english_level {
        let own = |g: &LevelGoal| g.domain_id == ENGLISH && g.skill_key.is_none();
        let target_level = data
            .goals
            .iter()
            .find(|g| own(g))
            .and_then(|g| g.target_level.clone());
        data.goals.retain(|g| !own(g));
        if s.english_level.is_some() || target_level.is_some() {
            data.goals.push(LevelGoal {
                domain_id: ENGLISH.into(),
                skill_key: None,
                framework: Some("cefr".into()),
                current_level: s.english_level.clone(),
                target_level,
            });
        }
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::profile_rules::tests::valid;

    fn answers() -> StudySettings {
        StudySettings {
            domains: vec!["history".into(), "english".into()],
            english_level: Some("B1".into()),
            daily_minutes: 15,
            study_days: vec![0, 1, 2, 3, 4],
            session_max: 45,
            time_slot: None,
        }
    }

    fn weekly(d: &ProfileData, id: &str) -> u32 {
        d.domain_configs
            .iter()
            .find(|c| c.domain_id == id)
            .unwrap()
            .weekly_minutes
    }

    #[test]
    fn the_answers_share_the_week_and_come_back_as_they_were() {
        let d = apply(valid(), &answers(), true).unwrap();
        assert_eq!(settings_of(&d, 45), answers());
        assert_eq!((weekly(&d, "history"), weekly(&d, "english")), (40, 35));
        assert_eq!(d.budget.weekly_minutes, 75);
        assert!(d
            .availability
            .iter()
            .all(|a| !a.is_study_day || a.available_minutes == 15));
    }

    #[test]
    fn a_workshop_domain_has_no_share_of_the_daily_minutes() {
        let mut data = valid();
        let mut music = data.domain_configs[0].clone();
        music.domain_id = "core-music-production".into();
        data.domain_configs.push(music);
        let with = StudySettings {
            domains: ["history", "core-music-production", "english"]
                .map(String::from)
                .to_vec(),
            ..answers()
        };
        let d = apply(data, &with, true).unwrap();
        assert_eq!((weekly(&d, "history"), weekly(&d, "english")), (40, 35));
        assert_eq!(weekly(&d, "core-music-production"), 0);
        assert_eq!(settings_of(&d, 45), with);
    }

    #[test]
    fn a_finer_split_survives_a_change_of_order_or_level() {
        let mut data = apply(valid(), &answers(), true).unwrap();
        for c in &mut data.domain_configs {
            c.weekly_minutes = if c.domain_id == "english" { 60 } else { 15 };
        }
        let changed = StudySettings {
            domains: vec!["english".into(), "history".into()],
            english_level: Some("B2".into()),
            ..answers()
        };
        let d = apply(data.clone(), &changed, false).unwrap();
        assert_eq!((weekly(&d, "english"), weekly(&d, "history")), (60, 15));
        assert_eq!(settings_of(&d, 45), changed);
        // Another day, another split.
        let d = apply(
            data,
            &StudySettings {
                study_days: vec![6, 0],
                ..answers()
            },
            false,
        )
        .unwrap();
        assert_eq!((weekly(&d, "history"), weekly(&d, "english")), (15, 15));
        assert_eq!(settings_of(&d, 45).study_days, [0, 6]);
    }

    #[test]
    fn answers_that_make_no_sense_say_which_one() {
        let bad = |f: &dyn Fn(&mut StudySettings)| {
            let mut s = answers();
            f(&mut s);
            apply(valid(), &s, true).unwrap_err()[0].path.clone()
        };
        assert_eq!(bad(&|s| s.domains.clear()), "domains");
        assert_eq!(bad(&|s| s.domains.push("history".into())), "domains");
        assert_eq!(bad(&|s| s.domains.push("nada".into())), "domains");
        assert_eq!(
            bad(&|s| s.english_level = Some("Z9".into())),
            "englishLevel"
        );
        assert_eq!(bad(&|s| s.daily_minutes = 4), "dailyMinutes");
        assert_eq!(bad(&|s| s.study_days.clear()), "studyDays");
        assert_eq!(bad(&|s| s.study_days = vec![7]), "studyDays");
    }

    /// The level can be taken back without losing the goal the user had.
    #[test]
    fn the_target_level_stays() {
        let mut data = apply(valid(), &answers(), true).unwrap();
        data.goals[0].target_level = Some("C1".into());
        let d = apply(
            data,
            &StudySettings {
                english_level: None,
                ..answers()
            },
            false,
        )
        .unwrap();
        assert_eq!(d.goals.len(), 1);
        assert_eq!(d.goals[0].target_level.as_deref(), Some("C1"));
        assert_eq!(d.goals[0].current_level, None);
    }
}
