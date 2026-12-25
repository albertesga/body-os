use super::*;

fn card(id: i64) -> CardRef {
    CardRef {
        id,
        title: format!("c{id}"),
    }
}

fn snap() -> Snapshot {
    Snapshot {
        today: "2026-12-11".into(),
        ..Default::default()
    }
}

fn run(s: &Snapshot) -> Recommendations {
    recommend(s, &Thresholds::default(), false)
}

#[test]
fn nothing_when_no_condition_holds() {
    let r = run(&snap());
    assert!(r.items.is_empty());
    assert_eq!((r.more, r.total), (0, 0));
}

#[test]
fn receptive_needs_minimum_cards() {
    let mut s = snap();
    s.receptive = vec![card(1), card(2)];
    assert!(run(&s).items.is_empty());
    s.receptive = (1..=8).map(card).collect();
    let r = run(&s);
    assert_eq!(r.items.len(), 1);
    assert_eq!(r.items[0].rule_key, "receptive_only_vocabulary");
    assert_eq!(r.items[0].action.target_ids.len(), 8);
    assert!(r.items[0].title.contains("8 expresiones"));
    assert!(r.items[0].why[0].text.contains("c1, c2, c3, c4 y 4 más"));
}

#[test]
fn timeline_needs_events_and_old_attempt() {
    let mut s = snap();
    let mk = |n: i64, d: Option<i64>| TimelineGroup {
        kind: "topic".into(),
        id: "7".into(),
        name: "República romana".into(),
        events: (1..=n).map(card).collect(),
        days_since_attempt: d,
    };
    s.timelines = vec![mk(4, None)];
    assert!(run(&s).items.is_empty());
    s.timelines = vec![mk(6, Some(3))];
    assert!(run(&s).items.is_empty());
    s.timelines = vec![mk(6, Some(14))];
    assert_eq!(run(&s).items.len(), 1);
    s.timelines = vec![mk(5, None)];
    assert_eq!(run(&s).items[0].rule_key, "timeline_reconstruction");
}

#[test]
fn skill_stale_uses_interval_plus_extra() {
    let mut s = snap();
    let k = |d| StaleSkill {
        plan_id: 1,
        label: "Speaking".into(),
        domain_name: "Inglés".into(),
        interval_days: 3,
        days_since: d,
    };
    s.stale_skills = vec![k(10)];
    assert!(run(&s).items.is_empty());
    s.stale_skills = vec![k(11)];
    assert_eq!(run(&s).items.len(), 1);
}

#[test]
fn goal_pace_is_neutral_and_needs_a_week_of_data() {
    let mut s = snap();
    let g = |days, obs| GoalPace {
        id: 2,
        title: "100 expresiones".into(),
        unit: "expresiones".into(),
        deadline_on: "2027-02-01".into(),
        days_left: 50,
        current: 20,
        target: 100,
        needed_per_week: 10.0,
        observed_per_week: obs,
        days_since_start: days,
    };
    s.goals = vec![g(3, 1.0)];
    assert!(run(&s).items.is_empty());
    s.goals = vec![g(20, 12.0)];
    assert!(run(&s).items.is_empty());
    s.goals = vec![g(20, 4.0)];
    let r = run(&s);
    assert_eq!(r.items.len(), 1);
    let t = &r.items[0].why[0].text;
    assert!(
        t.contains("solo información")
            && !t.to_lowercase().contains("retraso")
            && !t.to_lowercase().contains("fallo")
    );
}

#[test]
fn connect_and_revisit_carry_context() {
    let mut s = snap();
    s.unconnected = vec![Pair {
        a: card(5),
        b: card(3),
        topic: "Roma".into(),
    }];
    s.revisit = vec![Revisit {
        card: card(9),
        source_id: 4,
        source_title: "Libro".into(),
        locator: "p. 12".into(),
    }];
    let r = run(&s);
    assert_eq!(r.items.len(), 2);
    let c = r
        .items
        .iter()
        .find(|x| x.rule_key == "connect_concepts")
        .unwrap();
    assert_eq!(c.subject_id, "3-5");
    let v = r
        .items
        .iter()
        .find(|x| x.rule_key == "revisit_source")
        .unwrap();
    assert!(v.title.contains("p. 12"));
}

#[test]
fn fixed_order_and_limit() {
    let mut s = snap();
    s.overdue = Some(Overdue {
        count: 30,
        oldest_days: 9,
    });
    s.stale_skills = vec![StaleSkill {
        plan_id: 1,
        label: "S".into(),
        domain_name: "D".into(),
        interval_days: 1,
        days_since: 30,
    }];
    s.goals = vec![GoalPace {
        id: 1,
        title: "G".into(),
        unit: "u".into(),
        deadline_on: "2027-01-01".into(),
        days_left: 20,
        current: 1,
        target: 50,
        needed_per_week: 17.0,
        observed_per_week: 1.0,
        days_since_start: 30,
    }];
    s.unconnected = (1..=10)
        .map(|i| Pair {
            a: card(i),
            b: card(i + 100),
            topic: "t".into(),
        })
        .collect();
    let r = run(&s);
    let keys: Vec<&str> = r.items.iter().map(|x| x.rule_key.as_str()).collect();
    assert_eq!(&keys[..3], ["overdue_review", "skill_stale", "goal_pace"]);
    assert_eq!(r.items.len(), 3);
    assert_eq!((r.total, r.more), (13, 10));
    let all = recommend(&s, &Thresholds::default(), true);
    assert_eq!(all.items.len(), 13);
    assert_eq!(all.more, 0);
    // Same order in the full list.
    assert_eq!(all.items[..3], r.items[..]);
    // Of the pairs to connect, only the first one. When it is dismissed, the next one comes.
    s.overdue = None;
    s.stale_skills.clear();
    s.goals.clear();
    let r = run(&s);
    assert_eq!(r.items.len(), 1);
    assert_eq!(r.items[0].subject_id, "1-101");
    s.feedback = vec![fb(&r.items[0], "dismissed", None, &r.items[0].fingerprint)];
    let next = run(&s);
    assert_eq!(next.items.len(), 1);
    assert_ne!(next.items[0].subject_id, "1-101");
}

#[test]
fn order_is_deterministic() {
    let mut s = snap();
    s.unconnected = (1..=4)
        .rev()
        .map(|i| Pair {
            a: card(i),
            b: card(i + 50),
            topic: "t".into(),
        })
        .collect();
    let all = |s: &Snapshot| recommend(s, &Thresholds::default(), true);
    assert_eq!(all(&s), all(&s));
    let ids: Vec<String> = all(&s).items.iter().map(|x| x.subject_id.clone()).collect();
    assert_eq!(ids, ["1-51", "2-52", "3-53", "4-54"]);
}

fn fb(r: &Recommendation, action: &str, until: Option<&str>, fp: &str) -> Feedback {
    Feedback {
        rule_key: r.rule_key.clone(),
        subject_kind: r.subject_kind.clone(),
        subject_id: r.subject_id.clone(),
        fingerprint: fp.into(),
        action: action.into(),
        until_on: until.map(Into::into),
    }
}

#[test]
fn dismissal_holds_until_data_changes() {
    let mut s = snap();
    s.overdue = Some(Overdue {
        count: 30,
        oldest_days: 9,
    });
    let first = run(&s).items[0].clone();
    s.feedback = vec![fb(&first, "dismissed", None, &first.fingerprint)];
    assert!(run(&s).items.is_empty());
    s.overdue = Some(Overdue {
        count: 31,
        oldest_days: 9,
    });
    assert_eq!(run(&s).items.len(), 1);
}

#[test]
fn snooze_holds_until_its_date_then_reappears() {
    let mut s = snap();
    s.overdue = Some(Overdue {
        count: 5,
        oldest_days: 2,
    });
    let first = run(&s).items[0].clone();
    s.feedback = vec![fb(
        &first,
        "snoozed",
        Some("2026-12-18"),
        &first.fingerprint,
    )];
    assert!(run(&s).items.is_empty());
    s.today = "2026-12-18".into();
    assert_eq!(run(&s).items.len(), 1);
}

#[test]
fn latest_feedback_wins() {
    let mut s = snap();
    s.overdue = Some(Overdue {
        count: 5,
        oldest_days: 2,
    });
    let first = run(&s).items[0].clone();
    s.feedback = vec![
        fb(&first, "dismissed", None, &first.fingerprint),
        fb(&first, "snoozed", Some("2026-12-01"), &first.fingerprint),
    ];
    assert_eq!(run(&s).items.len(), 1);
}

#[test]
fn every_item_has_rule_condition_data_and_action() {
    let mut s = snap();
    s.overdue = Some(Overdue {
        count: 3,
        oldest_days: 1,
    });
    s.receptive = (1..=4).map(card).collect();
    for r in run(&s).items {
        assert!(
            !r.rule_name.is_empty()
                && !r.condition.is_empty()
                && !r.why.is_empty()
                && !r.action.screen.is_empty()
        );
    }
}

#[test]
fn fingerprint_is_stable() {
    assert_eq!(fingerprint(&["a", "b"]), fingerprint(&["a", "b"]));
    assert_ne!(fingerprint(&["ab", ""]), fingerprint(&["a", "b"]));
}
