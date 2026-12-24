use super::*;
use crate::domain::review::Window;

const NOW: i64 = 1_796_000_000;

fn due(id: i64, days_overdue: f64, interval: f64) -> Candidate {
    Candidate {
        prompt_id: id,
        item_id: id,
        domain_id: "english".into(),
        state: KnowledgeState::MeaningRecall,
        reviewed_before: true,
        due_secs: NOW - (days_overdue * 86_400.0) as i64,
        interval_days: interval,
        retrievability: Some(0.8),
        card_priority: 1,
        est_seconds: 20,
        card_first_review_secs: Some(NOW - 30 * 86_400),
    }
}

fn new(id: i64, state: KnowledgeState) -> Candidate {
    Candidate {
        reviewed_before: false,
        due_secs: 0,
        interval_days: 0.0,
        retrievability: None,
        state,
        card_first_review_secs: None,
        ..due(id, 0.0, 0.0)
    }
}

fn ids(q: &Queue) -> Vec<i64> {
    q.entries.iter().map(|e| e.prompt_id).collect()
}

#[test]
fn overdue_first_by_priority_then_relative_lateness_then_retention() {
    let mut high = due(1, 1.0, 10.0);
    high.card_priority = 2;
    let late = due(2, 9.0, 3.0); // ratio 3
    let slightly = due(3, 2.0, 10.0); // ratio 0.2
    let mut weak = due(4, 2.0, 10.0);
    weak.retrievability = Some(0.5);
    let q = build_queue(
        &[slightly.clone(), late.clone(), high.clone(), weak.clone()],
        &Settings::default(),
        DoneToday::default(),
        NOW,
    );
    assert_eq!(ids(&q), vec![1, 2, 4, 3]);
    // Más atrasado en proporción va antes que más atrasado en días.
    assert!(q.entries[1].overdue_ratio > q.entries[3].overdue_ratio);
}

#[test]
fn domain_priority_orders_the_queue() {
    let mut s = Settings::default();
    s.domain_priority.insert("history".into(), 2);
    let a = due(1, 5.0, 5.0);
    let mut b = due(2, 1.0, 5.0);
    b.domain_id = "history".into();
    let q = build_queue(&[a, b], &s, DoneToday::default(), NOW);
    assert_eq!(ids(&q), vec![2, 1]);
}

#[test]
fn not_yet_due_prompts_are_not_queued() {
    let mut future = due(1, 0.0, 5.0);
    future.due_secs = NOW + 3600;
    let q = build_queue(&[future], &Settings::default(), DoneToday::default(), NOW);
    assert!(q.entries.is_empty() && q.due_total == 0);
}

#[test]
fn review_limit_defers_the_rest_with_a_reason_and_pauses_new() {
    let s = Settings {
        max_reviews_per_day: 100,
        max_minutes_per_day: 60,
        ..Default::default()
    };
    let mut cands: Vec<Candidate> = (1..=150)
        .map(|i| due(i, 1.0 + (i as f64) / 100.0, 5.0))
        .collect();
    cands.push(new(500, KnowledgeState::MeaningRecall));
    let q = build_queue(&cands, &s, DoneToday::default(), NOW);
    assert_eq!(q.entries.len(), 100);
    assert!(q.entries.iter().all(|e| !e.is_new));
    let deferred_due: Vec<_> = q.deferred.iter().filter(|d| !d.is_new).collect();
    assert_eq!(deferred_due.len(), 50);
    assert!(deferred_due
        .iter()
        .all(|d| d.reason == DeferReason::LimitReviews));
    assert!(q.new_paused);
    assert!(q
        .deferred
        .iter()
        .any(|d| d.is_new && d.reason == DeferReason::Backlog));
    // 50 atrasadas con 100 al día (60 min / 20 s = 180 por tiempo): 1 día.
    assert_eq!(q.catch_up_days, Some(1));
}

#[test]
fn time_limit_applies_with_estimated_durations() {
    let s = Settings {
        max_minutes_per_day: 1,
        ..Default::default()
    };
    let mut cands: Vec<Candidate> = (1..=10).map(|i| due(i, 1.0, 5.0)).collect();
    for c in &mut cands {
        c.est_seconds = 30;
    }
    let q = build_queue(&cands, &s, DoneToday::default(), NOW);
    assert_eq!(q.entries.len(), 2);
    assert!(q
        .deferred
        .iter()
        .all(|d| d.reason == DeferReason::LimitMinutes));
}

#[test]
fn what_was_already_done_today_counts_against_the_limits() {
    let s = Settings {
        max_reviews_per_day: 5,
        ..Default::default()
    };
    let cands: Vec<Candidate> = (1..=8).map(|i| due(i, 1.0, 5.0)).collect();
    let q = build_queue(
        &cands,
        &s,
        DoneToday {
            reviews: 3,
            new_introduced: 0,
            seconds: 60,
        },
        NOW,
    );
    assert_eq!(q.entries.len(), 2);
    assert_eq!(q.remaining_reviews, 0);
}

#[test]
fn new_prompts_respect_the_daily_limit_and_the_first_day_rule() {
    let s = Settings {
        new_per_day: 2,
        ..Default::default()
    };
    let cands = vec![
        new(1, KnowledgeState::MeaningRecall),
        new(2, KnowledgeState::Recognition),
        new(3, KnowledgeState::MeaningRecall),
        new(4, KnowledgeState::FormRecall),
    ];
    let q = build_queue(&cands, &s, DoneToday::default(), NOW);
    assert_eq!(ids(&q), vec![1, 2]);
    assert!(q
        .deferred
        .iter()
        .any(|d| d.prompt_id == 3 && d.reason == DeferReason::LimitNew));
    assert!(q
        .deferred
        .iter()
        .any(|d| d.prompt_id == 4 && d.reason == DeferReason::NewCardFirstDay));
    // Si ya introdujo 2 hoy, no entra ninguna.
    let q = build_queue(
        &cands,
        &s,
        DoneToday {
            new_introduced: 2,
            ..Default::default()
        },
        NOW,
    );
    assert!(q.entries.is_empty());
}

#[test]
fn form_recall_enters_from_the_next_day_of_the_card() {
    let mut form = new(4, KnowledgeState::FormRecall);
    form.card_first_review_secs = Some(NOW - 2 * 86_400);
    let q = build_queue(
        &[form.clone()],
        &Settings::default(),
        DoneToday::default(),
        NOW,
    );
    assert_eq!(ids(&q), vec![4]);
    form.card_first_review_secs = Some(NOW - 60);
    let q = build_queue(&[form], &Settings::default(), DoneToday::default(), NOW);
    assert!(q.entries.is_empty());
}

#[test]
fn backlog_pauses_new_prompts() {
    let s = Settings {
        max_reviews_per_day: 3,
        ..Default::default()
    };
    let mut cands: Vec<Candidate> = (1..=4).map(|i| due(i, 1.0, 5.0)).collect();
    cands.push(new(9, KnowledgeState::MeaningRecall));
    let q = build_queue(&cands, &s, DoneToday::default(), NOW);
    assert!(q.new_paused);
    assert_eq!(q.entries.len(), 3);
    // Sin atraso sí entran.
    let q = build_queue(
        &cands[..3]
            .iter()
            .cloned()
            .chain([new(9, KnowledgeState::MeaningRecall)])
            .collect::<Vec<_>>(),
        &Settings::default(),
        DoneToday::default(),
        NOW,
    );
    assert!(!q.new_paused && q.entries.iter().any(|e| e.is_new));
}

#[test]
fn queue_is_deterministic() {
    let cands: Vec<Candidate> = (1..=30).map(|i| due(i, (i % 5) as f64, 3.0)).collect();
    let a = build_queue(&cands, &Settings::default(), DoneToday::default(), NOW);
    let mut rev = cands.clone();
    rev.reverse();
    let b = build_queue(&rev, &Settings::default(), DoneToday::default(), NOW);
    assert_eq!(a, b);
}

#[test]
fn preferred_windows() {
    let w = vec![Window {
        start: "08:00".into(),
        end: "09:00".into(),
    }];
    let at = |h: i64, m: i64| 1_796_000_000 - (1_796_000_000 % 86_400) + h * 3600 + m * 60;
    assert!(window_status(&[], at(12, 0), 0).inside);
    assert!(!window_status(&[], at(12, 0), 0).has_windows);
    assert!(window_status(&w, at(8, 30), 0).inside);
    let out = window_status(&w, at(12, 0), 0);
    assert!(!out.inside);
    assert_eq!(out.next_start, Some((1, "08:00".into())));
    let early = window_status(&w, at(6, 0), 0);
    assert_eq!(early.next_start, Some((0, "08:00".into())));
    // Con UTC+2, las 06:30 UTC son las 08:30 locales: dentro.
    assert!(window_status(&w, at(6, 30), 120).inside);
}
