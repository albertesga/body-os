use super::*;

fn stages() -> Vec<StageDef> {
    [
        ("warm_up", 2, true),
        ("input", 3, false),
        ("understanding", 2, true),
        ("retrieval", 3, true),
        ("application", 3, true),
        ("reflection", 1, false),
    ]
    .into_iter()
    .map(|(k, w, m)| StageDef {
        key: k.into(),
        label: k.into(),
        description: String::new(),
        weight: w,
        offers_methods: m,
    })
    .collect()
}

fn req(stage: &str) -> StageRequest {
    StageRequest {
        stage: stage.into(),
        method_key: None,
        minutes: None,
    }
}

fn offered(stage: &str) -> Vec<String> {
    match stage {
        "warm_up" | "retrieval" => vec!["en_meaning_recall".into(), "en_form_recall".into()],
        "understanding" => vec!["ge_self_explanation".into()],
        "application" => vec!["en_productive_vocab".into()],
        _ => vec![],
    }
}

#[test]
fn allocation_sums_and_follows_weights() {
    let m = allocate_minutes(25, &[2, 3, 1]).unwrap();
    assert_eq!(m.iter().sum::<u32>(), 25);
    assert!(m[1] > m[0] && m[0] > m[2]);
    assert_eq!(allocate_minutes(2, &[1, 1, 1]), None);
    assert_eq!(allocate_minutes(3, &[1, 50, 1]), Some(vec![1, 1, 1]));
    for total in 6..=240 {
        let m = allocate_minutes(total, &[2, 3, 2, 3, 3, 1]).unwrap();
        assert_eq!(m.iter().sum::<u32>(), total);
        assert!(m.iter().all(|x| *x >= 1));
    }
}

#[test]
fn only_retrieval_stage() {
    let p = plan_stages(15, &[req("retrieval")], &stages(), offered).unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].minutes, 15);
    assert_eq!(p[0].method_key.as_deref(), Some("en_meaning_recall"));
}

#[test]
fn default_split_warmup_retrieval_reflection() {
    let p = plan_stages(
        25,
        &[req("warm_up"), req("retrieval"), req("reflection")],
        &stages(),
        offered,
    )
    .unwrap();
    let m: Vec<u32> = p.iter().map(|s| s.minutes).collect();
    assert_eq!(m.iter().sum::<u32>(), 25);
    assert!(m[1] > m[0] && m[0] > m[2]);
    assert_eq!(p[2].method_key, None);
}

#[test]
fn stage_validation() {
    let err = |r: Vec<StageRequest>, total| plan_stages(total, &r, &stages(), offered).unwrap_err();
    assert_eq!(err(vec![], 25)[0].path, "stages");
    assert!(err(vec![req("retrieval"), req("warm_up")], 25)[0]
        .message
        .contains("orden"));
    assert!(err(vec![req("retrieval")], 300)[0]
        .message
        .contains("entre 5 y 240"));
    let mut bad = req("retrieval");
    bad.method_key = Some("en_productive_vocab".into());
    assert!(err(vec![bad], 25)[0].path.ends_with("methodKey"));
    let mut input = req("input");
    input.method_key = Some("en_meaning_recall".into());
    assert!(err(vec![input], 25)[0].message.contains("no usa métodos"));
}

#[test]
fn user_minutes_are_kept_and_rest_is_split() {
    let mut a = req("retrieval");
    a.minutes = Some(20);
    let p = plan_stages(
        30,
        &[a.clone(), req("application"), req("reflection")],
        &stages(),
        offered,
    )
    .unwrap();
    assert_eq!(p[0].minutes, 20);
    assert_eq!(p.iter().map(|s| s.minutes).sum::<u32>(), 30);
    let mut b = req("reflection");
    b.minutes = Some(5);
    let e = plan_stages(30, &[a, b], &stages(), offered).unwrap_err();
    assert!(e[0].message.contains("suman 25"));
}

fn ev(kind: EventKind, position: Option<u32>, minute: i64) -> Event {
    Event {
        kind,
        position,
        at: 1_000_000 + minute * 60,
    }
}

#[test]
fn pauses_are_excluded() {
    // 10 min working, 5 paused, 3 more.
    let e = vec![
        ev(EventKind::Start, None, 0),
        ev(EventKind::Pause, None, 10),
        ev(EventKind::Resume, None, 15),
        ev(EventKind::Complete, None, 18),
    ];
    let t = timeline(&e, 0, 1_000_000 + 99 * 60);
    assert_eq!(t.active_seconds, 13 * 60);
    assert!(!t.running);
}

#[test]
fn running_clock_counts_until_now_and_by_stage() {
    let e = vec![
        ev(EventKind::Start, None, 0),
        ev(EventKind::StageStart, Some(0), 0),
        ev(EventKind::StageComplete, Some(0), 4),
        ev(EventKind::StageStart, Some(1), 4),
    ];
    let t = timeline(&e, 3, 1_000_000 + 10 * 60);
    assert!(t.running);
    assert_eq!(t.active_seconds, 600);
    assert_eq!(t.stage_seconds, vec![240, 360, 0]);
    assert_eq!(
        t.stage_states,
        vec![StageState::Done, StageState::Current, StageState::Pending]
    );
    assert_eq!(t.current, Some(1));
}

#[test]
fn closed_app_is_paused_without_the_night() {
    // 25-min session: 10 min of work, then the app was closed for the night.
    let e = vec![
        ev(EventKind::Start, None, 0),
        ev(EventKind::StageStart, Some(0), 10),
    ];
    let now = 1_000_000 + 14 * 3600;
    let at = recovery_pause_at(&e, 1, 25, None, now).unwrap();
    assert_eq!(at, 1_000_000 + 25 * 60);
    let mut e2 = e.clone();
    e2.push(Event {
        kind: EventKind::AutoPause,
        position: None,
        at,
    });
    let t = timeline(&e2, 1, now);
    assert_eq!(t.active_seconds, 25 * 60);
    assert!(!t.running);
    // Recent activity: nothing to recover.
    assert_eq!(
        recovery_pause_at(&e, 1, 25, None, 1_000_000 + 12 * 60),
        None
    );
    // A saved attempt counts as activity.
    assert_eq!(
        recovery_pause_at(&e, 1, 25, Some(1_000_000 + 20 * 60), 1_000_000 + 22 * 60),
        None
    );
    // Already paused: nothing to recover.
    let paused = vec![ev(EventKind::Start, None, 0), ev(EventKind::Pause, None, 3)];
    assert_eq!(recovery_pause_at(&paused, 0, 25, None, now), None);
}

#[test]
fn transitions() {
    let e = vec![ev(EventKind::Start, None, 0)];
    let t = timeline(&e, 2, 1_000_000);
    assert!(check_transition("active", &t, EventKind::Pause, None, 2).is_ok());
    assert!(check_transition("active", &t, EventKind::Resume, None, 2).is_err());
    assert!(check_transition("paused", &t, EventKind::StageStart, Some(0), 2).is_err());
    assert!(check_transition("active", &t, EventKind::StageStart, Some(0), 2).is_ok());
    assert!(check_transition("active", &t, EventKind::StageStart, Some(5), 2).is_err());
    assert!(check_transition("active", &t, EventKind::StageComplete, Some(0), 2).is_err());
    assert!(check_transition("active", &t, EventKind::StageSkip, Some(1), 2).is_ok());
    assert!(check_transition("paused", &t, EventKind::StageSkip, Some(1), 2).is_err());
    assert!(check_transition("completed", &t, EventKind::Pause, None, 2).is_err());
}

#[test]
fn iso_seconds_parses_db_timestamps() {
    let a = iso_seconds("2026-12-10T10:00:00.123Z").unwrap();
    let b = iso_seconds("2026-12-11T10:00:30Z").unwrap();
    assert_eq!(b - a, 86_430);
    assert_eq!(iso_seconds("1970-01-01T00:00:00Z"), Some(0));
}

fn plan_input() -> PlanInput {
    PlanInput {
        onboarding_completed: true,
        domains: vec![
            PlanDomain {
                id: "english".into(),
                name: "Inglés".into(),
                weekly_minutes: 120,
                priority_rank: Some(1),
                spent_week_seconds: 100 * 60,
                due_count: 0,
                new_count: 3,
            },
            PlanDomain {
                id: "history".into(),
                name: "Historia".into(),
                weekly_minutes: 90,
                priority_rank: Some(2),
                spent_week_seconds: 0,
                due_count: 0,
                new_count: 2,
            },
        ],
        focus_default_minutes: 25,
        today_is_study_day: true,
        today_available_minutes: 60,
        spent_today_seconds: 0,
    }
}

#[test]
fn daily_plan_picks_most_pending_domain() {
    match daily_plan(&plan_input()) {
        DailyPlan::Ready {
            domain_id,
            minutes,
            stages,
            reasons,
            ..
        } => {
            assert_eq!(domain_id, "history");
            assert_eq!(minutes, 25);
            assert!(reasons[0].contains("te quedan 90 min"));
            assert_eq!(
                stages,
                vec!["input", "retrieval", "application", "reflection"]
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn daily_plan_ties_use_priority_and_warmup_needs_due_reviews() {
    let mut i = plan_input();
    i.domains[0].spent_week_seconds = 30 * 60; // 90 left, same as history
    i.domains[0].due_count = 4;
    i.domains[0].new_count = 0;
    match daily_plan(&i) {
        DailyPlan::Ready {
            domain_id, stages, ..
        } => {
            assert_eq!(domain_id, "english");
            assert_eq!(
                stages,
                vec!["warm_up", "retrieval", "application", "reflection"]
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn daily_plan_duration_respects_availability() {
    let mut i = plan_input();
    i.spent_today_seconds = 45 * 60;
    assert!(matches!(
        daily_plan(&i),
        DailyPlan::Ready { minutes: 15, .. }
    ));
    i.spent_today_seconds = 58 * 60;
    assert!(matches!(
        daily_plan(&i),
        DailyPlan::Ready { minutes: 5, .. }
    ));
    i.today_is_study_day = false;
    assert!(matches!(
        daily_plan(&i),
        DailyPlan::Ready { minutes: 25, .. }
    ));
}

#[test]
fn daily_plan_needs_profile() {
    let mut i = plan_input();
    i.onboarding_completed = false;
    assert!(matches!(daily_plan(&i), DailyPlan::Unavailable { .. }));
    i.onboarding_completed = true;
    i.domains.clear();
    assert!(matches!(daily_plan(&i), DailyPlan::Unavailable { .. }));
}

fn brief(i: Interaction, outcome: &str, delayed: Option<bool>, dim: &str) -> AttemptBrief {
    AttemptBrief {
        interaction: i,
        outcome: Some(outcome.into()),
        is_delayed: delayed,
        dimension_key: dim.into(),
        dimension_label: dim.into(),
        item_ids: vec![1],
        rubric: i == Interaction::Structured,
    }
}

#[test]
fn summary_separates_reviews_tasks_and_dimensions() {
    let mut a = vec![];
    for i in 0..8 {
        let o = if i < 3 { "success" } else { "fail" };
        a.push(brief(Interaction::Recall, o, Some(i == 0), "en_receptive"));
    }
    a.push(brief(
        Interaction::Structured,
        "success",
        None,
        "en_written",
    ));
    a.push(brief(
        Interaction::Structured,
        "partial",
        None,
        "en_written",
    ));
    let r = summarize(&a);
    assert_eq!(r.reviews_completed, 8);
    assert_eq!(r.reviews_success, 3);
    assert_eq!(r.reviews_fail, 5);
    assert_eq!(r.delayed_reviews_success, 1);
    assert_eq!(r.tasks_completed, 2);
    assert_eq!(r.productions_success, 1);
    assert_eq!(r.by_dimension.len(), 2);
    assert_eq!(r.by_dimension[0].success, 3);
    assert_eq!(r.by_dimension[1].partial, 1);
}

#[test]
fn stage_map_rejects_non_retrieval_in_retrieval() {
    let map = vec![
        ("retrieval".to_string(), "en_productive_vocab".to_string()),
        ("input".to_string(), "en_meaning_recall".to_string()),
        ("retrieval".to_string(), "en_meaning_recall".to_string()),
    ];
    let p = stage_map_problems(&stages(), &map, |m| match m {
        "en_productive_vocab" => Some(Interaction::Structured),
        "en_meaning_recall" => Some(Interaction::Recall),
        _ => None,
    });
    assert_eq!(p.len(), 2, "{p:?}");
}

#[test]
fn touched_items_are_unique_in_order() {
    let a = vec![brief(Interaction::Recall, "success", None, "x")];
    assert_eq!(touched_items(&a, &[2, 1], &[3]), vec![1, 2, 3]);
}
