use super::*;
use crate::db::{self, knowledge as kn};
use crate::domain::goals::MilestoneInput;
use crate::domain::knowledge::ItemInput;

fn fresh() -> Connection {
    db::open_in_memory().unwrap()
}

fn type_id(conn: &Connection, domain: &str, key: &str) -> i64 {
    conn.query_row(
        "SELECT id FROM knowledge_card_type WHERE domain_id = ?1 AND key = ?2",
        params![domain, key],
        |r| r.get(0),
    )
    .unwrap()
}

fn card(conn: &mut Connection, domain: &str, key: &str, title: &str) -> i64 {
    let card_type_id = type_id(conn, domain, key);
    kn::create_item(
        conn,
        &ItemInput {
            title: title.into(),
            domain_id: domain.into(),
            card_type_id,
            ..Default::default()
        },
    )
    .unwrap()
    .id
}

fn set_status_sql(conn: &Connection, id: i64, st: &str) {
    conn.execute(
        "UPDATE knowledge_item SET status = ?2 WHERE id = ?1",
        params![id, st],
    )
    .unwrap();
}

fn base(kind: MeasureKind) -> GoalInput {
    GoalInput {
        domain_id: "english".into(),
        title: "Aprender expresiones".into(),
        start_level: String::new(),
        target_value: 100,
        unit: "expresiones".into(),
        deadline_on: None,
        priority: 2,
        measure_kind: kind,
        measure: Measure::default(),
        started_on: Some("2020-01-01".into()),
        milestones: vec![],
        card_ids: vec![],
        skill_keys: vec![],
    }
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn new_goal_starts_active_at_zero() {
    let mut c = fresh();
    let mut i = base(MeasureKind::CardsStatus);
    i.measure = Measure {
        card_type_key: Some("expression".into()),
        min_status: Some("consolidated".into()),
        ..Default::default()
    };
    let goal = save_goal(&mut c, None, &i, None).unwrap();
    assert_eq!(goal.status, "active");
    assert_eq!((goal.progress.current, goal.progress.target), (0, 100));
    assert_eq!(goal.deadline, Deadline::None); // no deadline: never late
}

#[test]
fn cards_status_counts_only_scope_and_status() {
    let mut c = fresh();
    let a = card(&mut c, "english", "expression", "break the ice");
    let b = card(&mut c, "english", "expression", "piece of cake");
    let _w = card(&mut c, "english", "word", "serendipity");
    set_status_sql(&c, a, "consolidated");
    set_status_sql(&c, b, "practiced");
    let mut i = base(MeasureKind::CardsStatus);
    i.measure = Measure {
        card_type_key: Some("expression".into()),
        min_status: Some("consolidated".into()),
        ..Default::default()
    };
    assert_eq!(
        save_goal(&mut c, None, &i, None).unwrap().progress.current,
        1
    );
    i.measure.min_status = Some("practiced".into());
    assert_eq!(
        save_goal(&mut c, None, &i, None).unwrap().progress.current,
        2
    );
}

#[test]
fn linked_cards_define_the_scope() {
    let mut c = fresh();
    let ids: Vec<i64> = (0..3)
        .map(|n| card(&mut c, "english", "expression", &format!("e{n}")))
        .collect();
    let other = card(&mut c, "english", "expression", "otra");
    for id in ids.iter().chain([&other]) {
        set_status_sql(&c, *id, "consolidated");
    }
    let mut i = base(MeasureKind::CardsStatus);
    i.measure = Measure {
        min_status: Some("consolidated".into()),
        linked_cards: true,
        ..Default::default()
    };
    i.card_ids = ids.clone();
    let g = save_goal(&mut c, None, &i, None).unwrap();
    assert_eq!(g.progress.current, 3);
    assert!(g.progress.explanation.contains("de las 3 que has elegido"));
}

#[test]
fn cards_created_respects_start_date_and_type() {
    let mut c = fresh();
    card(&mut c, "humor", "observation", "o1");
    card(&mut c, "humor", "observation", "o2");
    card(&mut c, "humor", "premise", "p1");
    let mut i = base(MeasureKind::CardsCreated);
    i.domain_id = "humor".into();
    i.measure.card_type_key = Some("observation".into());
    assert_eq!(
        save_goal(&mut c, None, &i, None).unwrap().progress.current,
        2
    );
    i.started_on = Some("2999-01-01".into());
    assert_eq!(
        save_goal(&mut c, None, &i, None).unwrap().progress.current,
        0
    );
}

#[test]
fn manual_checks_are_immutable_and_corrections_void() {
    let mut c = fresh();
    let mut i = base(MeasureKind::ManualChecks);
    i.target_value = 1;
    let g = save_goal(&mut c, None, &i, None).unwrap();
    let g = add_check(
        &mut c,
        g.id,
        None,
        "Expliqué la caída de Roma, 5 min",
        None,
        None,
    )
    .unwrap();
    assert_eq!(g.progress.current, 1);
    let long = "a".repeat(TEXT_MAX + 1);
    assert!(add_check(&mut c, g.id, None, &long, None, None).is_err());
    let check = g.checks[0].id;
    assert!(c
        .execute("UPDATE study_goal_check SET note = 'x'", [])
        .is_err());
    assert!(c.execute("DELETE FROM study_goal_check", []).is_err());
    let g = void_check(&mut c, check, None).unwrap();
    assert_eq!(g.progress.current, 0);
    assert!(void_check(&mut c, check, None).is_err());
    assert_eq!(count(&c, "SELECT count(*) FROM study_goal_check"), 2);
}

#[test]
fn checks_only_on_manual_goals() {
    let mut c = fresh();
    let mut i = base(MeasureKind::CardsCreated);
    i.measure.card_type_key = None;
    let g = save_goal(&mut c, None, &i, None).unwrap();
    assert!(add_check(&mut c, g.id, None, "x", None, None).is_err());
}

#[test]
fn practice_successes_use_skill_methods() {
    let mut c = fresh();
    let mut i = base(MeasureKind::PracticeSuccesses);
    i.skill_keys = vec!["speaking".into()];
    let g = save_goal(&mut c, None, &i, None).unwrap();
    assert_eq!(g.progress.current, 0);
    assert_eq!(g.skill_keys, vec!["speaking".to_string()]);
    assert!(g.progress.explanation.contains("práctica"));
}

#[test]
fn milestones_reach_automatically_and_keep_manual_mark_on_edit() {
    let mut c = fresh();
    let ids: Vec<i64> = (0..2)
        .map(|n| card(&mut c, "english", "expression", &format!("e{n}")))
        .collect();
    for id in &ids {
        set_status_sql(&c, *id, "consolidated");
    }
    let mut i = base(MeasureKind::CardsStatus);
    i.measure = Measure {
        min_status: Some("consolidated".into()),
        card_type_key: Some("expression".into()),
        ..Default::default()
    };
    i.milestones = vec![
        MilestoneInput {
            id: None,
            title: "2 expresiones".into(),
            target_value: Some(2),
        },
        MilestoneInput {
            id: None,
            title: "Hito libre".into(),
            target_value: None,
        },
    ];
    let g = save_goal(&mut c, None, &i, None).unwrap();
    assert!(g.milestones[0].reached && g.milestones[0].done_at.is_none());
    assert!(!g.milestones[1].reached);
    let g = set_milestone_done(&mut c, g.milestones[1].id, true, None).unwrap();
    assert!(g.milestones[1].reached);
    // Editing the goal keeps the manual mark of a kept milestone.
    i.milestones = g
        .milestones
        .iter()
        .map(|m| MilestoneInput {
            id: Some(m.id),
            title: m.title.clone(),
            target_value: m.target_value,
        })
        .collect();
    i.title = "Otro título".into();
    let g = save_goal(&mut c, Some(g.id), &i, None).unwrap();
    assert!(g.milestones[1].done_at.is_some());
    let g = set_milestone_done(&mut c, g.milestones[1].id, false, None).unwrap();
    assert!(!g.milestones[1].reached);
}

#[test]
fn edits_keep_immutable_history_and_goals_are_never_deleted() {
    let mut c = fresh();
    let mut i = base(MeasureKind::CardsCreated);
    let g = save_goal(&mut c, None, &i, None).unwrap();
    i.target_value = 150;
    let g = save_goal(&mut c, Some(g.id), &i, None).unwrap();
    let h = history(&c, g.id).unwrap();
    assert_eq!(h.len(), 2);
    assert_eq!(h[1].snapshot["targetValue"], 100);
    assert_eq!(h[0].snapshot["targetValue"], 150);
    assert!(c
        .execute("UPDATE study_goal_history SET snapshot_json = '{}'", [])
        .is_err());
    assert!(c.execute("DELETE FROM study_goal_history", []).is_err());
    assert!(c.execute("DELETE FROM study_goal", []).is_err());
}

#[test]
fn status_changes_are_validated_and_recorded() {
    let mut c = fresh();
    let g = save_goal(&mut c, None, &base(MeasureKind::CardsCreated), None).unwrap();
    assert!(set_status(&mut c, g.id, "bogus", None).is_err());
    let g = set_status(&mut c, g.id, "achieved", None).unwrap();
    assert_eq!(g.deadline, Deadline::Achieved);
    assert_eq!(history(&c, g.id).unwrap().len(), 2);
    assert!(set_status(&mut c, 999, "paused", None).is_err());
}

#[test]
fn passed_deadline_is_neutral_and_listing_orders_active_first() {
    let mut c = fresh();
    let mut i = base(MeasureKind::CardsCreated);
    i.deadline_on = Some("2021-01-01".into());
    let late = save_goal(&mut c, None, &i, None).unwrap();
    assert_eq!(late.deadline, Deadline::Passed);
    let mut j = base(MeasureKind::CardsCreated);
    j.title = "Otra".into();
    let other = save_goal(&mut c, None, &j, None).unwrap();
    set_status(&mut c, late.id, "paused", None).unwrap();
    let list = list_goals(&c, None, None, None).unwrap();
    assert_eq!(list[0].id, other.id);
    assert_eq!(list_goals(&c, Some("humor"), None, None).unwrap().len(), 0);
}

#[test]
fn invalid_input_writes_nothing() {
    let mut c = fresh();
    let mut i = base(MeasureKind::CardsCreated);
    i.domain_id = "nope".into();
    assert!(save_goal(&mut c, None, &i, None).is_err());
    i.domain_id = "english".into();
    i.card_ids = vec![9999];
    assert!(save_goal(&mut c, None, &i, None).is_err());
    i.card_ids = vec![];
    i.skill_keys = vec!["nope".into()];
    assert!(save_goal(&mut c, None, &i, None).is_err());
    assert_eq!(count(&c, "SELECT count(*) FROM study_goal"), 0);
}

#[test]
fn every_template_uses_types_skills_and_methods_that_exist() {
    let conn = fresh();
    let all = templates(&conn, None).unwrap();
    assert_eq!(
        all.len(),
        37,
        "no topic templates without cards of the path"
    );
    for t in all {
        if let Some(k) = &t.card_type_key {
            type_id(&conn, &t.domain_id, k);
        }
        for (table, key) in [
            ("practice_skill", &t.skill_key),
            ("practice_method", &t.method_key),
        ] {
            if let Some(k) = key {
                let n: i64 = conn
                    .query_row(
                        &format!("SELECT count(*) FROM {table} WHERE key = ?1"),
                        [k],
                        |r| r.get(0),
                    )
                    .unwrap();
                assert_eq!(n, 1, "{} {k}", t.key);
            }
        }
    }
}

#[test]
fn topic_templates_count_the_whole_period_once() {
    let mut conn = fresh();
    for m in ["hi-03-07", "hi-03-08"] {
        crate::db::lesson::add_module(&mut conn, "history", m).unwrap();
    }
    let all = templates(&conn, Some("history")).unwrap();
    let find = |title: &str| {
        all.iter()
            .find(|t| t.title == title)
            .unwrap_or_else(|| panic!("{all:#?}"))
    };
    let era = find("Recordar toda la época «Roma»");
    let stage = find("Recordar todo el tema «Crisis de la República»");
    assert_eq!((era.target_value, stage.target_value), (8, 4));
    let goal = |t: &Template| GoalInput {
        domain_id: "history".into(),
        title: t.title.clone(),
        target_value: t.target_value,
        measure: Measure {
            topic_id: t.topic_id,
            min_status: t.min_status.clone(),
            ..Default::default()
        },
        ..base(MeasureKind::CardsStatus)
    };
    let g = save_goal(&mut conn, None, &goal(era), None).unwrap();
    assert_eq!(g.progress.current, 0);
    let ids: Vec<i64> = conn
        .prepare("SELECT item_id FROM starter_pack_item WHERE module_key = 'hi-03-08'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    set_status_sql(&conn, ids[0], "retrieved");
    set_status_sql(&conn, ids[1], "applied");
    assert_eq!(get_goal(&conn, g.id, None).unwrap().progress.current, 2);
    let again = templates(&conn, Some("history")).unwrap();
    assert_eq!(
        again
            .iter()
            .find(|t| t.key == era.key)
            .unwrap()
            .active_goal_id,
        Some(g.id)
    );
}

#[test]
fn goals_about_using_count_real_uses_not_a_higher_status() {
    let mut conn = fresh();
    let a = card(&mut conn, "english", "idiom", "break the ice");
    let b = card(&mut conn, "english", "idiom", "piece of cake");
    let mut g = base(MeasureKind::CardsStatus);
    g.measure = Measure {
        card_type_key: Some("idiom".into()),
        min_status: Some("applied".into()),
        ..Measure::default()
    };
    let goal = save_goal(&mut conn, None, &g, None).unwrap();
    // Remembered on several days, never used.
    set_status_sql(&conn, a, "consolidating");
    assert_eq!(get_goal(&conn, goal.id, None).unwrap().progress.current, 0);
    let use_it = |conn: &mut Connection, corrects_id: Option<i64>| {
        kn::record_application(
            conn,
            &kn::ApplicationInput {
                item_id: b,
                kind: "speaking".into(),
                description: "En una reunión".into(),
                occurred_on: "2026-12-20".into(),
                corrects_id,
            },
        )
        .unwrap()
    };
    use_it(&mut conn, None);
    use_it(&mut conn, None);
    let goal = get_goal(&conn, goal.id, None).unwrap();
    assert_eq!(goal.progress.current, 1, "each card counts once");
    assert!(gained_since(&conn, &goal, "2026-01-01T00:00:00.000Z").unwrap());
    assert!(!gained_since(&conn, &goal, "9999-01-01T00:00:00.000Z").unwrap());
}
