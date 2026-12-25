//! Scheduler of productive skills and production prompts. Deterministic rules on the last
//! performance; it deliberately does NOT use FSRS or any recall probability (no verified evidence
//! backs such probabilities for oral fluency, argument building or humor generation). Every factor,
//! the ladder and the limits are product conventions, configurable by the user.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::knowledge_status::RetrievalOutcome;
use super::review::{local_day, local_midnight, SECS_PER_DAY};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SkillSettings {
    pub max_per_day: u32,
    pub fail_factor: f64,
    pub partial_factor: f64,
    pub ladder: Vec<u32>,
    pub suggest_after: u32,
    pub suggest_ratio: f64,
}

impl Default for SkillSettings {
    fn default() -> Self {
        Self {
            max_per_day: 3,
            fail_factor: 0.5,
            partial_factor: 0.75,
            ladder: vec![1, 3, 7, 14, 30],
            suggest_after: 2,
            suggest_ratio: 0.8,
        }
    }
}

pub fn validate_settings(s: &SkillSettings) -> Vec<crate::error::Issue> {
    use crate::error::Issue;
    let mut out = vec![];
    if !(1..=50).contains(&s.max_per_day) {
        out.push(Issue::new("maxPerDay", "El máximo diario va de 1 a 50"));
    }
    for (path, v) in [
        ("failFactor", s.fail_factor),
        ("partialFactor", s.partial_factor),
    ] {
        if !(v > 0.0 && v <= 1.0) {
            out.push(Issue::new(
                path,
                "El factor debe ser mayor que 0 y como máximo 1",
            ));
        }
    }
    if s.ladder.len() < 2
        || s.ladder.len() > 12
        || s.ladder.windows(2).any(|w| w[0] >= w[1])
        || s.ladder.first() == Some(&0)
    {
        out.push(Issue::new(
            "ladder",
            "La escalera necesita entre 2 y 12 intervalos de días, crecientes y mayores que 0",
        ));
    }
    if !(2..=10).contains(&s.suggest_after) {
        out.push(Issue::new(
            "suggestAfter",
            "Las prácticas seguidas van de 2 a 10",
        ));
    }
    if !(s.suggest_ratio > 0.0 && s.suggest_ratio <= 1.0) {
        out.push(Issue::new(
            "suggestRatio",
            "La proporción de rúbrica va de 0 a 1",
        ));
    }
    out
}

/// Result of one practice, as read from the Phase 3 attempt.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Perf {
    pub outcome: RetrievalOutcome,
    /// Share of rubric criteria met, when the attempt had a rubric.
    pub rubric_ratio: Option<f64>,
    pub difficulty: i64,
    pub at_secs: i64,
}

/// Why a plan is due when it is: the numbers that produced the date.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "SkillReason")]
pub struct Reason {
    pub base_days: f64,
    pub factor: f64,
    pub interval_days: i64,
    pub last_outcome: Option<RetrievalOutcome>,
}

/// Base interval = 7 / frequency; failure ×fail_factor, partial ×partial_factor, success ×1;
/// rounded up to whole days, at least 1. A plan without practices is due now.
pub fn next_plan_due(
    frequency_per_week: u32,
    last: Option<&Perf>,
    now: i64,
    offset: i32,
    s: &SkillSettings,
) -> (i64, Reason) {
    let base = 7.0 / f64::from(frequency_per_week.clamp(1, 7));
    let Some(last) = last else {
        return (
            now,
            Reason {
                base_days: base,
                factor: 1.0,
                interval_days: 0,
                last_outcome: None,
            },
        );
    };
    let factor = match last.outcome {
        RetrievalOutcome::Fail => s.fail_factor,
        RetrievalOutcome::Partial => s.partial_factor,
        RetrievalOutcome::Success => 1.0,
    };
    // 1e-9 absorbs binary rounding (7/2*0.5 must be 1.75, not 1.7500000001)
    let interval = ((base * factor - 1e-9).ceil() as i64).max(1);
    let due = local_midnight(local_day(last.at_secs, offset) + interval, offset);
    (
        due,
        Reason {
            base_days: base,
            factor,
            interval_days: interval,
            last_outcome: Some(last.outcome),
        },
    )
}

/// Ladder of a production prompt: success climbs one step, partial stays, failure drops one.
/// Returns the new step and the interval in days. A prompt never practiced starts at step 0.
pub fn next_prompt_step(step: usize, outcome: RetrievalOutcome, ladder: &[u32]) -> (usize, u32) {
    let top = ladder.len().saturating_sub(1);
    let new = match outcome {
        RetrievalOutcome::Success => (step + 1).min(top),
        RetrievalOutcome::Partial => step.min(top),
        RetrievalOutcome::Fail => step.saturating_sub(1),
    };
    (new, ladder.get(new).copied().unwrap_or(1))
}

pub fn next_prompt_due(at_secs: i64, days: u32, offset: i32) -> i64 {
    local_midnight(local_day(at_secs, offset) + i64::from(days), offset)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "SkillDirection")]
pub enum Direction {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "SkillSuggestion")]
pub struct Suggestion {
    pub direction: Direction,
    pub from: i64,
    pub to: i64,
}

/// Looks at the latest practices done AT THE CURRENT difficulty (newest last). Never changes the
/// difficulty by itself: the user confirms.
pub fn difficulty_suggestion(
    recent: &[Perf],
    current: i64,
    s: &SkillSettings,
) -> Option<Suggestion> {
    let n = s.suggest_after as usize;
    let at_level: Vec<&Perf> = recent.iter().filter(|p| p.difficulty == current).collect();
    if at_level.len() < n {
        return None;
    }
    let last = &at_level[at_level.len() - n..];
    let good = |p: &&Perf| {
        p.outcome == RetrievalOutcome::Success && p.rubric_ratio.unwrap_or(1.0) >= s.suggest_ratio
    };
    if current < 5 && last.iter().all(good) {
        return Some(Suggestion {
            direction: Direction::Up,
            from: current,
            to: current + 1,
        });
    }
    if current > 1 && last.iter().all(|p| p.outcome == RetrievalOutcome::Fail) {
        return Some(Suggestion {
            direction: Direction::Down,
            from: current,
            to: current - 1,
        });
    }
    None
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    pub id: i64,
    /// days since the last practice / interval (more = more overdue)
    pub overdue_ratio: f64,
}

/// Most overdue first; what does not fit in `room` is deferred (caller explains: daily limit).
pub fn pick_today(pending: &[Pending], room: usize) -> (Vec<i64>, Vec<i64>) {
    let mut sorted: Vec<&Pending> = pending.iter().collect();
    sorted.sort_by(|a, b| {
        b.overdue_ratio
            .total_cmp(&a.overdue_ratio)
            .then(a.id.cmp(&b.id))
    });
    let ids: Vec<i64> = sorted.iter().map(|p| p.id).collect();
    let today = ids.iter().copied().take(room).collect();
    let deferred = ids.into_iter().skip(room).collect();
    (today, deferred)
}

pub fn overdue_ratio(last_secs: i64, interval_days: f64, now: i64) -> f64 {
    let days = (now - last_secs).max(0) as f64 / SECS_PER_DAY as f64;
    days / interval_days.max(1.0)
}

#[cfg(test)]
#[path = "skill_schedule_tests.rs"]
mod tests;
