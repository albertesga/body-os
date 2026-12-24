//! Review scheduling for declarative prompts, built on the official FSRS implementation
//! (`fsrs` crate by open-spaced-repetition, FSRS-6 default parameters) [FSRS]. FSRS is a technical
//! algorithm, not evidence of effectiveness; the principle it serves (retrieval spread over time)
//! is supported by [ROEDIGER-KARPICKE-2006], [CEPEDA-2006] and [DUNLOSKY-2013].
//!
//! Only prompts whose scheduler is `fsrs` reach this module. Everything numeric here that does not
//! come from the crate (daily limits, relearn step, interval cap) is a product convention that the
//! user can change. No randomness: the same history and settings always give the same schedule.
use std::collections::BTreeMap;
use std::sync::OnceLock;

use fsrs::{MemoryState, FSRS, FSRS6_DEFAULT_PARAMETERS};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::historical_date::days_from_civil;
use super::knowledge_status::RetrievalOutcome;
use crate::error::Issue;

pub const ALGORITHM: &str = "fsrs-6";
pub const SECS_PER_DAY: i64 = 86_400;

// ---------- time (UTC seconds <-> ISO-8601, local days from a fixed UTC offset) ----------

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    // Howard Hinnant's algorithm (inverse of `days_from_civil`).
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Parses `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM:SS[.fff][Z]` (UTC).
pub fn parse_iso_secs(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let num = |from: usize, len: usize| -> Option<i64> {
        let part = s.get(from..from + len)?;
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, d) = (num(0, 4)?, num(5, 2)? as u32, num(8, 2)? as u32);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let mut secs = days_from_civil(y, m, d) * SECS_PER_DAY;
    if b.len() > 10 {
        if b[10] != b'T' || b.len() < 19 || b[13] != b':' || b[16] != b':' {
            return None;
        }
        let (hh, mm, ss) = (num(11, 2)?, num(14, 2)?, num(17, 2)?);
        if hh > 23 || mm > 59 || ss > 60 {
            return None;
        }
        secs += hh * 3600 + mm * 60 + ss;
    }
    Some(secs)
}

/// `YYYY-MM-DDTHH:MM:SS.000Z`, the same shape SQLite's `strftime('%Y-%m-%dT%H:%M:%fZ')` writes,
/// so stored timestamps compare correctly as text.
pub fn iso_from_secs(secs: i64) -> String {
    let days = secs.div_euclid(SECS_PER_DAY);
    let rem = secs.rem_euclid(SECS_PER_DAY);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Days since 1970-01-01 of the local calendar day containing `secs`.
pub fn local_day(secs: i64, offset_minutes: i32) -> i64 {
    (secs + i64::from(offset_minutes) * 60).div_euclid(SECS_PER_DAY)
}

/// UTC seconds of 00:00 local time of the given local day.
pub fn local_midnight(day: i64, offset_minutes: i32) -> i64 {
    day * SECS_PER_DAY - i64::from(offset_minutes) * 60
}

pub fn local_date_string(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Minutes since local midnight.
pub fn local_minutes(secs: i64, offset_minutes: i32) -> i64 {
    (secs + i64::from(offset_minutes) * 60).rem_euclid(SECS_PER_DAY) / 60
}

// ---------- ratings and memory state ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rating {
    Again,
    Hard,
    Good,
    Easy,
}

impl Rating {
    pub const ALL: [Self; 4] = [Self::Again, Self::Hard, Self::Good, Self::Easy];

    pub fn from_number(n: i64) -> Option<Self> {
        match n {
            1 => Some(Self::Again),
            2 => Some(Self::Hard),
            3 => Some(Self::Good),
            4 => Some(Self::Easy),
            _ => None,
        }
    }

    pub fn number(self) -> i64 {
        match self {
            Self::Again => 1,
            Self::Hard => 2,
            Self::Good => 3,
            Self::Easy => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Again => "Otra vez",
            Self::Hard => "Difícil",
            Self::Good => "Bien",
            Self::Easy => "Fácil",
        }
    }

    /// Evidence recorded on the card. Product convention: «Difícil» is a partial retrieval, so it
    /// never counts as a success for consolidation.
    pub fn outcome(self) -> RetrievalOutcome {
        match self {
            Self::Again => RetrievalOutcome::Fail,
            Self::Hard => RetrievalOutcome::Partial,
            Self::Good | Self::Easy => RetrievalOutcome::Success,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    New,
    Learning,
    Review,
    Relearning,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Learning => "learning",
            Self::Review => "review",
            Self::Relearning => "relearning",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        [Self::New, Self::Learning, Self::Review, Self::Relearning]
            .into_iter()
            .find(|p| p.as_str() == s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemState {
    pub stability: f32,
    pub difficulty: f32,
    pub stability_fast: f32,
}

impl From<MemoryState> for MemState {
    fn from(m: MemoryState) -> Self {
        Self {
            stability: m.stability,
            difficulty: m.difficulty,
            stability_fast: m.stability_fast,
        }
    }
}

impl From<MemState> for MemoryState {
    fn from(m: MemState) -> Self {
        Self {
            stability: m.stability,
            difficulty: m.difficulty,
            stability_fast: m.stability_fast,
        }
    }
}

// ---------- settings ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "learn/")]
pub struct Window {
    pub start: String,
    pub end: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Settings {
    pub max_reviews_per_day: u32,
    pub max_minutes_per_day: u32,
    pub new_per_day: u32,
    pub windows: Vec<Window>,
    pub desired_retention: f32,
    pub max_interval_days: u32,
    pub relearn_minutes: u32,
    pub default_seconds_per_review: u32,
    /// 0 low, 1 normal, 2 high; missing = normal.
    pub domain_priority: BTreeMap<String, u8>,
    pub utc_offset_minutes: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            max_reviews_per_day: 100,
            max_minutes_per_day: 30,
            new_per_day: 10,
            windows: vec![],
            desired_retention: 0.90,
            max_interval_days: 365,
            relearn_minutes: 10,
            default_seconds_per_review: 20,
            domain_priority: BTreeMap::new(),
            utc_offset_minutes: 0,
        }
    }
}

/// Minutes since midnight of an `HH:MM` text.
pub fn parse_hhmm(s: &str) -> Option<u32> {
    let (h, m) = s.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

pub fn validate_settings(s: &Settings) -> Vec<Issue> {
    let mut out = vec![];
    let mut range = |path: &str, v: u32, lo: u32, hi: u32, label: &str| {
        if !(lo..=hi).contains(&v) {
            out.push(Issue::new(path, format!("{label}: entre {lo} y {hi}")));
        }
    };
    range(
        "maxReviewsPerDay",
        s.max_reviews_per_day,
        1,
        1000,
        "Repasos al día",
    );
    range(
        "maxMinutesPerDay",
        s.max_minutes_per_day,
        1,
        480,
        "Minutos al día",
    );
    range(
        "newPerDay",
        s.new_per_day,
        0,
        200,
        "Preguntas nuevas al día",
    );
    range(
        "maxIntervalDays",
        s.max_interval_days,
        30,
        36_500,
        "Intervalo máximo",
    );
    range(
        "relearnMinutes",
        s.relearn_minutes,
        1,
        1440,
        "Paso de reaprendizaje",
    );
    range(
        "defaultSecondsPerReview",
        s.default_seconds_per_review,
        5,
        300,
        "Segundos por repaso",
    );
    if !(0.70..=0.97).contains(&s.desired_retention) {
        out.push(Issue::new(
            "desiredRetention",
            "Retención deseada: entre 0,70 y 0,97",
        ));
    }
    if !(-840..=840).contains(&s.utc_offset_minutes) {
        out.push(Issue::new("utcOffsetMinutes", "Desfase horario no válido"));
    }
    if s.windows.len() > 6 {
        out.push(Issue::new("windows", "Como máximo 6 ventanas"));
    }
    for (i, w) in s.windows.iter().enumerate() {
        match (parse_hhmm(&w.start), parse_hhmm(&w.end)) {
            (Some(a), Some(b)) if a < b => {}
            _ => out.push(Issue::new(
                format!("windows.{i}"),
                "Ventana no válida: usa HH:MM y que el inicio sea anterior al final",
            )),
        }
    }
    if s.domain_priority.len() > 200 {
        out.push(Issue::new("domainPriority", "Demasiados dominios"));
    }
    for (k, v) in &s.domain_priority {
        if k.trim().is_empty() || k.len() > 64 || *v > 2 {
            out.push(Issue::new(
                "domainPriority",
                "Prioridad de dominio no válida (0, 1 o 2)",
            ));
            break;
        }
    }
    out
}

// ---------- scheduling ----------

fn engine() -> Result<&'static FSRS, String> {
    static ENGINE: OnceLock<Result<FSRS, String>> = OnceLock::new();
    ENGINE
        .get_or_init(|| FSRS::new(&FSRS6_DEFAULT_PARAMETERS).map_err(|e| e.to_string()))
        .as_ref()
        .map_err(Clone::clone)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub before: Option<MemState>,
    pub after: MemState,
    pub phase: Phase,
    pub due_secs: i64,
    pub interval_days: f64,
    pub elapsed_days: Option<f64>,
}

/// The next state after a review. `prev`/`last_secs` describe the previous review of the prompt.
pub fn schedule(
    prev: Option<&MemState>,
    last_secs: Option<i64>,
    rating: Rating,
    now_secs: i64,
    s: &Settings,
) -> Result<Step, String> {
    Ok(schedule_all(prev, last_secs, now_secs, s)?[rating_index(rating)])
}

fn rating_index(r: Rating) -> usize {
    (r.number() - 1) as usize
}

/// The four possible next states (for the interval shown on each rating button).
pub fn schedule_all(
    prev: Option<&MemState>,
    last_secs: Option<i64>,
    now_secs: i64,
    s: &Settings,
) -> Result<[Step; 4], String> {
    let elapsed = prev.map(|_| match last_secs {
        Some(l) => (now_secs - l).max(0) as f32 / SECS_PER_DAY as f32,
        None => 0.0,
    });
    let next = engine()?
        .next_states_with_elapsed_days(
            prev.map(|m| (*m).into()),
            s.desired_retention,
            elapsed.unwrap_or(0.0),
        )
        .map_err(|e| e.to_string())?;
    let make = |rating: Rating, item: &fsrs::ItemState| -> Step {
        let after = MemState::from(item.memory);
        let (phase, due_secs, interval_days) = if rating == Rating::Again {
            (
                if prev.is_none() {
                    Phase::Learning
                } else {
                    Phase::Relearning
                },
                now_secs + i64::from(s.relearn_minutes) * 60,
                0.0,
            )
        } else {
            let days = f64::from(item.interval)
                .round()
                .clamp(1.0, f64::from(s.max_interval_days));
            let day = local_day(now_secs, s.utc_offset_minutes) + days as i64;
            (
                Phase::Review,
                local_midnight(day, s.utc_offset_minutes),
                days,
            )
        };
        Step {
            before: prev.copied(),
            after,
            phase,
            due_secs,
            interval_days,
            elapsed_days: elapsed.map(f64::from),
        }
    };
    Ok([
        make(Rating::Again, &next.again),
        make(Rating::Hard, &next.hard),
        make(Rating::Good, &next.good),
        make(Rating::Easy, &next.easy),
    ])
}

/// Model estimate of the probability of recall now (FSRS forgetting curve). An estimate of the
/// model, not a measure of what the user knows.
pub fn retrievability(mem: &MemState, last_secs: i64, now_secs: i64) -> Result<f32, String> {
    let elapsed = (now_secs - last_secs).max(0) as f32 / SECS_PER_DAY as f32;
    Ok(engine()?.current_retrievability((*mem).into(), elapsed))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogEntry {
    pub rating: Rating,
    pub reviewed_secs: i64,
}

/// Rebuilds the state step by step from the valid history (ordered by time).
pub fn replay(entries: &[LogEntry], s: &Settings) -> Result<Vec<Step>, String> {
    let mut steps: Vec<Step> = Vec::with_capacity(entries.len());
    for (i, e) in entries.iter().enumerate() {
        let prev = steps.last().map(|p| p.after);
        let last = i.checked_sub(1).map(|j| entries[j].reviewed_secs);
        steps.push(schedule(prev.as_ref(), last, e.rating, e.reviewed_secs, s)?);
    }
    Ok(steps)
}

/// Number of lapses: «Otra vez» after the first review.
pub fn lapses(entries: &[LogEntry]) -> u32 {
    entries
        .iter()
        .skip(1)
        .filter(|e| e.rating == Rating::Again)
        .count() as u32
}

#[cfg(test)]
#[path = "review_tests.rs"]
mod tests;
