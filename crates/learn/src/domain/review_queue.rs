//! The daily review queue: deterministic ordering, daily limits and an explanation of whatever is
//! left for later. Everything numeric comes from the user's settings (product conventions).
use serde::Serialize;
use ts_rs::TS;

use super::retrieval_prompt::KnowledgeState;
use super::review::{local_day, local_minutes, parse_hhmm, Settings, Window, SECS_PER_DAY};

/// A prompt that could be reviewed (already filtered: active card, FSRS scheduler).
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub prompt_id: i64,
    pub item_id: i64,
    pub domain_id: String,
    pub state: KnowledgeState,
    /// `None` = never reviewed (a new prompt) or a postponed new prompt with `due_secs`.
    pub reviewed_before: bool,
    pub due_secs: i64,
    pub interval_days: f64,
    /// Model estimate in [0, 1]; only for reviewed prompts.
    pub retrievability: Option<f32>,
    pub card_priority: u8,
    pub est_seconds: u32,
    /// UTC seconds of the first review of any prompt of the card.
    pub card_first_review_secs: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum DeferReason {
    /// Daily review-count limit.
    LimitReviews,
    /// Daily time limit.
    LimitMinutes,
    /// New prompts of a card start with recognition and meaning; the rest wait until the next day.
    NewCardFirstDay,
    /// Daily limit of new prompts.
    LimitNew,
    /// There are more overdue reviews than fit today: no new prompts.
    Backlog,
}

impl DeferReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::LimitReviews => "por el límite diario de repasos",
            Self::LimitMinutes => "por el límite diario de minutos",
            Self::NewCardFirstDay => {
                "porque una tarjeta nueva empieza por reconocimiento y significado"
            }
            Self::LimitNew => "por el límite diario de preguntas nuevas",
            Self::Backlog => "porque hay atraso de repasos vencidos",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueEntry {
    pub prompt_id: i64,
    pub is_new: bool,
    pub due_secs: i64,
    pub overdue_ratio: f64,
    pub retrievability: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deferred {
    pub prompt_id: i64,
    pub is_new: bool,
    pub reason: DeferReason,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DoneToday {
    pub reviews: u32,
    pub new_introduced: u32,
    pub seconds: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Queue {
    pub entries: Vec<QueueEntry>,
    pub deferred: Vec<Deferred>,
    pub due_total: u32,
    pub new_available: u32,
    pub new_paused: bool,
    pub remaining_reviews: u32,
    pub remaining_seconds: u32,
    /// Days (after today) needed to clear the overdue reviews at the current limits.
    pub catch_up_days: Option<u32>,
}

fn priority_score(c: &Candidate, s: &Settings) -> u8 {
    c.card_priority + s.domain_priority.get(&c.domain_id).copied().unwrap_or(1)
}

fn first_stage(state: KnowledgeState) -> bool {
    matches!(
        state,
        KnowledgeState::Recognition | KnowledgeState::MeaningRecall
    )
}

/// Builds today's queue. Overdue reviews first (priority, relative lateness, lowest estimated
/// retention); new prompts only when the overdue ones fit and within the new-per-day limit.
pub fn build_queue(
    candidates: &[Candidate],
    s: &Settings,
    done: DoneToday,
    now_secs: i64,
) -> Queue {
    let today = local_day(now_secs, s.utc_offset_minutes);
    let remaining_reviews = s.max_reviews_per_day.saturating_sub(done.reviews);
    let remaining_seconds = (s.max_minutes_per_day * 60).saturating_sub(done.seconds);

    let mut due: Vec<&Candidate> = candidates
        .iter()
        .filter(|c| c.reviewed_before && c.due_secs <= now_secs)
        .collect();
    let overdue = |c: &Candidate| {
        let span = (c.interval_days.max(1.0)) * SECS_PER_DAY as f64;
        (now_secs - c.due_secs).max(0) as f64 / span
    };
    due.sort_by(|a, b| {
        priority_score(b, s)
            .cmp(&priority_score(a, s))
            .then(overdue(b).total_cmp(&overdue(a)))
            .then(
                a.retrievability
                    .unwrap_or(1.0)
                    .total_cmp(&b.retrievability.unwrap_or(1.0)),
            )
            .then(a.prompt_id.cmp(&b.prompt_id))
    });

    let mut entries = vec![];
    let mut deferred = vec![];
    let (mut used_reviews, mut used_seconds) = (0u32, 0u32);
    let mut blocked: Option<DeferReason> = None;
    for c in &due {
        if blocked.is_none() {
            if used_reviews >= remaining_reviews {
                blocked = Some(DeferReason::LimitReviews);
            } else if remaining_seconds == 0
                || (used_seconds + c.est_seconds > remaining_seconds && used_reviews > 0)
            {
                blocked = Some(DeferReason::LimitMinutes);
            }
        }
        match blocked {
            None => {
                used_reviews += 1;
                used_seconds += c.est_seconds;
                entries.push(QueueEntry {
                    prompt_id: c.prompt_id,
                    is_new: false,
                    due_secs: c.due_secs,
                    overdue_ratio: overdue(c),
                    retrievability: c.retrievability,
                });
            }
            Some(reason) => deferred.push(Deferred {
                prompt_id: c.prompt_id,
                is_new: false,
                reason,
            }),
        }
    }
    let overdue_deferred = deferred.len() as u32;

    // New prompts.
    let mut new: Vec<&Candidate> = candidates
        .iter()
        .filter(|c| !c.reviewed_before && c.due_secs <= now_secs)
        .collect();
    new.sort_by(|a, b| {
        priority_score(b, s)
            .cmp(&priority_score(a, s))
            .then(a.item_id.cmp(&b.item_id))
            .then(a.prompt_id.cmp(&b.prompt_id))
    });
    let new_paused = overdue_deferred > 0;
    let mut new_room = s.new_per_day.saturating_sub(done.new_introduced);
    let mut new_available = 0u32;
    for c in &new {
        if new_paused {
            deferred.push(Deferred {
                prompt_id: c.prompt_id,
                is_new: true,
                reason: DeferReason::Backlog,
            });
            continue;
        }
        let first_day_over = c
            .card_first_review_secs
            .is_some_and(|t| local_day(t, s.utc_offset_minutes) < today);
        if !first_stage(c.state) && !first_day_over {
            deferred.push(Deferred {
                prompt_id: c.prompt_id,
                is_new: true,
                reason: DeferReason::NewCardFirstDay,
            });
            continue;
        }
        new_available += 1;
        if new_room == 0 {
            deferred.push(Deferred {
                prompt_id: c.prompt_id,
                is_new: true,
                reason: DeferReason::LimitNew,
            });
            continue;
        }
        if used_reviews >= remaining_reviews {
            deferred.push(Deferred {
                prompt_id: c.prompt_id,
                is_new: true,
                reason: DeferReason::LimitReviews,
            });
            continue;
        }
        if used_seconds + c.est_seconds > remaining_seconds && used_reviews > 0 {
            deferred.push(Deferred {
                prompt_id: c.prompt_id,
                is_new: true,
                reason: DeferReason::LimitMinutes,
            });
            continue;
        }
        new_room -= 1;
        used_reviews += 1;
        used_seconds += c.est_seconds;
        entries.push(QueueEntry {
            prompt_id: c.prompt_id,
            is_new: true,
            due_secs: c.due_secs,
            overdue_ratio: 0.0,
            retrievability: None,
        });
    }

    let catch_up_days = (overdue_deferred > 0).then(|| {
        let avg = u64::from(s.default_seconds_per_review.max(1));
        let by_time = u64::from(s.max_minutes_per_day) * 60 / avg;
        let per_day = u64::from(s.max_reviews_per_day).min(by_time).max(1);
        u64::from(overdue_deferred).div_ceil(per_day) as u32
    });

    Queue {
        entries,
        deferred,
        due_total: due.len() as u32,
        new_available,
        new_paused,
        remaining_reviews: remaining_reviews.saturating_sub(used_reviews),
        remaining_seconds: remaining_seconds.saturating_sub(used_seconds),
        catch_up_days,
    }
}

// ---------- preferred windows ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct WindowStatus {
    /// `false` when windows exist and now is outside all of them.
    pub inside: bool,
    pub has_windows: bool,
    /// Next window start as (days from today, HH:MM) when outside.
    pub next_start: Option<(u32, String)>,
}

pub fn window_status(windows: &[Window], now_secs: i64, offset_minutes: i32) -> WindowStatus {
    if windows.is_empty() {
        return WindowStatus {
            inside: true,
            has_windows: false,
            next_start: None,
        };
    }
    let now = local_minutes(now_secs, offset_minutes) as u32;
    let spans: Vec<(u32, u32, &str)> = windows
        .iter()
        .filter_map(|w| Some((parse_hhmm(&w.start)?, parse_hhmm(&w.end)?, w.start.as_str())))
        .collect();
    if spans.iter().any(|(a, b, _)| (*a..*b).contains(&now)) {
        return WindowStatus {
            inside: true,
            has_windows: true,
            next_start: None,
        };
    }
    let today = spans
        .iter()
        .filter(|(a, _, _)| *a > now)
        .min_by_key(|(a, _, _)| *a);
    let next = match today {
        Some((_, _, label)) => (0, (*label).to_string()),
        None => match spans.iter().min_by_key(|(a, _, _)| *a) {
            Some((_, _, label)) => (1, (*label).to_string()),
            None => {
                return WindowStatus {
                    inside: true,
                    has_windows: false,
                    next_start: None,
                }
            }
        },
    };
    WindowStatus {
        inside: false,
        has_windows: true,
        next_start: Some(next),
    }
}

#[cfg(test)]
#[path = "review_queue_tests.rs"]
mod tests;
