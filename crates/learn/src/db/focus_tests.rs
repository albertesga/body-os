use serde_json::{json, Value};

use super::*;
use crate::db;
use crate::db::knowledge as kn;
use crate::db::knowledge_organization::{create_topic, NodeInput};
use crate::db::practice::{generate_exercise, submit_attempt, AttemptInput, GenerateInput};
use crate::domain::exercise::{AttemptAnswer, Generated};
use crate::domain::knowledge::ItemInput;
use crate::domain::knowledge_status::RetrievalOutcome;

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

fn add(
    conn: &mut Connection,
    domain: &str,
    key: &str,
    title: &str,
    fields: Value,
    topics: Vec<i64>,
) -> i64 {
    let input = ItemInput {
        title: title.into(),
        domain_id: domain.into(),
        card_type_id: type_id(conn, domain, key),
        type_fields: fields.as_object().cloned().unwrap_or_default(),
        topic_ids: topics,
        ..Default::default()
    };
    let id = kn::create_item(conn, &input).unwrap().id;
    conn.execute(
        "UPDATE knowledge_item SET created_at = '2026-11-01T10:00:00.000Z' WHERE id = ?1",
        [id],
    )
    .unwrap();
    id
}

fn idiom(conn: &mut Connection, title: &str, meaning: &str) -> i64 {
    add(
        conn,
        "english",
        "idiom",
        title,
        json!({"english_text": title, "spanish_meaning": meaning}),
        vec![],
    )
}

fn stage(s: &str) -> StageRequest {
    StageRequest {
        stage: s.into(),
        method_key: None,
        minutes: None,
    }
}

fn start_input(origin: &str, stages: &[&str]) -> FocusStartInput {
    FocusStartInput {
        domain_id: "english".into(),
        origin: origin.into(),
        topic_id: None,
        item_id: None,
        objective: String::new(),
        planned_minutes: 25,
        stages: stages.iter().map(|s| stage(s)).collect(),
    }
}

fn event(
    conn: &mut Connection,
    id: i64,
    kind: &str,
    position: Option<u32>,
) -> AppResult<FocusSessionDetail> {
    record_event(
        conn,
        &EventInput {
            session_id: id,
            kind: kind.into(),
            position,
        },
    )
}

#[test]
fn stage_registry_is_valid_and_offers_domain_methods() {
    let conn = fresh();
    assert!(stage_registry_problems(&conn).unwrap().is_empty());
    let setup = get_setup(&conn, "english").unwrap();
    let methods = |k: &str| -> Vec<String> {
        setup
            .stages
            .iter()
            .find(|s| s.def.key == k)
            .unwrap()
            .methods
            .iter()
            .map(|m| m.key.clone())
            .collect()
    };
    let r = methods("retrieval");
    for k in [
        "en_meaning_recall",
        "en_form_recall",
        "en_context_recall",
        "en_collocations",
    ] {
        assert!(r.contains(&k.to_string()), "{k}");
    }
    assert!(!r.iter().any(|k| k.starts_with("hi_")));
    let a = methods("application");
    for k in [
        "en_productive_vocab",
        "en_grammar_practice",
        "en_speaking",
        "en_task_repetition",
    ] {
        assert!(a.contains(&k.to_string()), "{k}");
    }
    assert!(methods("input").is_empty());
    assert_eq!(setup.preset_minutes, vec![15, 25, 45, 60]);

    let hist = get_setup(&conn, "history").unwrap();
    let hr: Vec<&str> = hist.stages[3]
        .methods
        .iter()
        .map(|m| m.key.as_str())
        .collect();
    assert!(hr.contains(&"hi_fact_recall") && hr.contains(&"hi_timeline"));
    let hu: Vec<&str> = hist.stages[2]
        .methods
        .iter()
        .map(|m| m.key.as_str())
        .collect();
    assert!(hu.contains(&"hi_cause_consequence"));

    for (domain, keys) in [
        ("rhetoric", vec!["rh_build_argument", "rh_identify_fallacy"]),
        (
            "humor",
            vec![
                "hu_observation_log",
                "hu_punchlines",
                "hu_storytelling",
                "hu_incongruity",
            ],
        ),
    ] {
        let s = get_setup(&conn, domain).unwrap();
        let all: Vec<&str> = s
            .stages
            .iter()
            .flat_map(|st| st.methods.iter().map(|m| m.key.as_str()))
            .collect();
        for k in keys {
            assert!(all.contains(&k), "{domain}: {k}");
        }
    }
}

#[test]
fn grammar_method_is_registered() {
    let conn = fresh();
    let reg = load_valid_registry(&conn).unwrap();
    let m = reg
        .methods
        .iter()
        .find(|m| m.key == "en_grammar_practice")
        .unwrap();
    assert_eq!(m.dimension_key, "en_grammar");
    assert!(reg
        .dimensions
        .iter()
        .any(|d| d.key == "en_grammar" && d.engine_id == "english"));
    assert_eq!(m.evidence_strength, EvidenceStrength::PracticalHeuristic);
    assert_eq!(m.content_types, vec!["grammar_rule", "common_mistake"]);
}

#[test]
fn custom_domain_uses_generic_methods() {
    let mut conn = fresh();
    let d = crate::db::profile::create_custom_domain(&mut conn, "Jardinería").unwrap();
    let s = get_setup(&conn, &d.id).unwrap();
    for st in &s.stages {
        assert!(
            st.methods.iter().all(|m| m.key.starts_with("ge_")),
            "{}",
            st.def.key
        );
    }
    assert!(s.stages[2]
        .methods
        .iter()
        .any(|m| m.key == "ge_self_explanation"));
}

#[test]
fn start_pause_resume_complete_and_immutability() {
    let mut conn = fresh();
    idiom(&mut conn, "break the ice", "romper el hielo");
    let s = start_session(
        &mut conn,
        &start_input("domain", &["warm_up", "retrieval", "reflection"]),
    )
    .unwrap();
    assert_eq!(s.status, "active");
    assert_eq!(s.stages.iter().map(|x| x.planned_minutes).sum::<u32>(), 25);
    assert_eq!(s.current_position, Some(0));
    assert_eq!(s.scope_count, 1);

    // Only one open session.
    assert!(matches!(
        start_session(&mut conn, &start_input("domain", &["retrieval"])),
        Err(AppError::Conflict(_))
    ));

    let p = event(&mut conn, s.id, "pause", None).unwrap();
    assert_eq!(p.status, "paused");
    assert!(!p.running);
    assert!(event(&mut conn, s.id, "pause", None).is_err());
    let r = event(&mut conn, s.id, "resume", None).unwrap();
    assert!(r.running);

    // Completing the current stage moves to the next one.
    let n = event(&mut conn, s.id, "stage_complete", Some(0)).unwrap();
    assert_eq!(n.current_position, Some(1));
    assert_eq!(n.stages[0].state, StageState::Done);

    save_notes(
        &conn,
        &NotesInput {
            session_id: s.id,
            notes: "phrasal verbs".into(),
        },
    )
    .unwrap();
    let done = complete_session(
        &mut conn,
        &CompleteInput {
            session_id: s.id,
            difficulties: "la forma".into(),
            reflection: String::new(),
            confidence: Some(3),
        },
    )
    .unwrap();
    assert_eq!(done.status, "completed");
    assert_eq!(done.notes, "phrasal verbs");
    assert_eq!(done.confidence, Some(3));
    assert_eq!(done.stages[1].state, StageState::Current);
    assert_eq!(done.stages[2].state, StageState::Pending);

    assert!(conn
        .execute("UPDATE focus_session SET notes = 'x' WHERE id = ?1", [s.id])
        .is_err());
    assert!(conn
        .execute("DELETE FROM focus_session WHERE id = ?1", [s.id])
        .is_err());
    assert!(conn
        .execute(
            "DELETE FROM focus_session_event WHERE session_id = ?1",
            [s.id]
        )
        .is_err());
    assert!(conn
        .execute("UPDATE focus_session_stage SET planned_minutes = 1", [])
        .is_err());
    assert!(save_notes(
        &conn,
        &NotesInput {
            session_id: s.id,
            notes: "y".into()
        }
    )
    .is_err());
    assert!(event(&mut conn, s.id, "resume", None).is_err());
    // A new session can start now.
    assert!(start_session(&mut conn, &start_input("domain", &["retrieval"])).is_ok());
}

#[test]
fn second_open_session_is_rejected_by_the_database() {
    let conn = fresh();
    let ins = "INSERT INTO focus_session (domain_id, origin, planned_minutes, status, started_at) VALUES ('english', 'domain', 25, 'active', '2026-12-10T10:00:00.000Z')";
    conn.execute(ins, []).unwrap();
    assert!(conn.execute(ins, []).is_err());
}

#[test]
fn origins_resolve_scope() {
    let mut conn = fresh();
    let roma = create_topic(
        &mut conn,
        &NodeInput {
            name: "Roma".into(),
            parent_id: None,
            domain_id: Some("history".into()),
            description: String::new(),
        },
    )
    .unwrap();
    let late = create_topic(
        &mut conn,
        &NodeInput {
            name: "República tardía".into(),
            parent_id: Some(roma.id),
            domain_id: Some("history".into()),
            description: String::new(),
        },
    )
    .unwrap();
    let a = add(
        &mut conn,
        "history",
        "event",
        "Guerra Social",
        json!({}),
        vec![roma.id],
    );
    let b = add(
        &mut conn,
        "history",
        "person",
        "Cicerón",
        json!({}),
        vec![late.id],
    );
    add(
        &mut conn,
        "history",
        "event",
        "Batalla de Hastings",
        json!({}),
        vec![],
    );

    let mut i = start_input("topic", &["input"]);
    i.domain_id = "history".into();
    i.topic_id = Some(roma.id);
    let s = start_session(&mut conn, &i).unwrap();
    assert_eq!(s.scope_count, 2);
    assert_eq!(s.topic_name.as_deref(), Some("Roma"));
    let scope = open_session_scope(&conn, s.id, "history").unwrap();
    assert_eq!(scope, vec![a, b]);
    complete_session(
        &mut conn,
        &CompleteInput {
            session_id: s.id,
            difficulties: String::new(),
            reflection: String::new(),
            confidence: None,
        },
    )
    .unwrap();

    let mut o = start_input("objective", &["retrieval"]);
    o.domain_id = "history".into();
    let e = preview_plan(&conn, &o).unwrap_err();
    assert!(e.to_string().contains("objetivo"));
    o.objective = "Entender la crisis de la República".into();
    assert_eq!(preview_plan(&conn, &o).unwrap()[0].stage.minutes, 25);

    let mut c = start_input("card", &["retrieval"]);
    c.item_id = Some(a);
    assert!(preview_plan(&conn, &c).is_err(), "card from another domain");

    let mut big = start_input("domain", &["retrieval"]);
    big.planned_minutes = 300;
    assert!(preview_plan(&conn, &big)
        .unwrap_err()
        .to_string()
        .contains("240"));
    let none = start_input("domain", &[]);
    assert!(preview_plan(&conn, &none).is_err());
}

#[test]
fn review_queue_origin_needs_due_cards() {
    let mut conn = fresh();
    let a = idiom(&mut conn, "break the ice", "romper el hielo");
    let b = idiom(&mut conn, "spill the beans", "irse de la lengua");
    idiom(&mut conn, "hit the sack", "irse a dormir");
    let q = start_input("review_queue", &["warm_up"]);
    assert!(preview_plan(&conn, &q).is_err());
    // reviewed long ago: their question comes due, a is more overdue than b
    for (item, day) in [(b, "2026-01-02"), (a, "2026-01-01")] {
        let prompt: i64 = conn
            .query_row(
                "SELECT id FROM retrieval_prompt WHERE item_id = ?1 AND scheduler = 'fsrs' ORDER BY id LIMIT 1",
                [item],
                |r| r.get(0),
            )
            .unwrap();
        let input: crate::db::review::ReviewInput =
            serde_json::from_value(serde_json::json!({"promptId": prompt, "rating": 3})).unwrap();
        let at = crate::domain::review::parse_iso_secs(day).unwrap();
        crate::db::review::record_review_at(&mut conn, &input, at).unwrap();
    }
    let due: Vec<i64> = review_queue(&conn, "english")
        .unwrap()
        .iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(due, vec![a, b]);
    let s = start_session(&mut conn, &q).unwrap();
    assert_eq!(
        open_session_scope(&conn, s.id, "english").unwrap(),
        vec![a, b]
    );
}

#[test]
fn attempts_in_session_are_scoped_linked_and_write_evidence() {
    let mut conn = fresh();
    let ice = idiom(&mut conn, "break the ice", "romper el hielo");
    for (t, m) in [
        ("spill the beans", "irse de la lengua"),
        ("hit the sack", "irse a dormir"),
    ] {
        idiom(&mut conn, t, m);
    }
    let mut i = start_input("card", &["retrieval", "application"]);
    i.item_id = Some(ice);
    let s = start_session(&mut conn, &i).unwrap();
    let method = s.stages[0].method_key.clone().unwrap();
    for seed in 1..6 {
        let g = generate_exercise(
            &conn,
            &GenerateInput {
                domain_id: "english".into(),
                method_key: method.clone(),
                item_ids: vec![],
                seed: Some(seed),
                focus_session_id: Some(s.id),
            },
        )
        .unwrap();
        let Generated::Ready(ex) = g else { panic!() };
        assert_eq!(ex.item_ids, vec![ice]);
    }
    let Generated::Ready(ex) = generate_exercise(
        &conn,
        &GenerateInput {
            domain_id: "english".into(),
            method_key: method.clone(),
            item_ids: vec![],
            seed: Some(9),
            focus_session_id: Some(s.id),
        },
    )
    .unwrap() else {
        panic!()
    };
    let input = AttemptInput {
        domain_id: "english".into(),
        method_key: method.clone(),
        item_ids: ex.item_ids.clone(),
        seed: ex.seed,
        answer: AttemptAnswer {
            text: "romper el hielo".into(),
            self_outcome: Some(RetrievalOutcome::Success),
            ..Default::default()
        },
        duration_seconds: Some(20),
        repeats_attempt_id: None,
        focus_session_id: Some(s.id),
        stage_position: Some(0),
    };
    submit_attempt(&mut conn, &input).unwrap();
    let ev: i64 = conn.query_row("SELECT count(*) FROM knowledge_evidence WHERE item_id = ?1 AND kind = 'retrieval' AND outcome = 'success'", [ice], |r| r.get(0)).unwrap();
    assert_eq!(ev, 1);
    let d = get_session(&conn, s.id).unwrap();
    assert_eq!(d.attempts.len(), 1);
    assert_eq!(d.attempts[0].stage_position, Some(0));
    assert_eq!(d.results.reviews_completed, 1);
    assert_eq!(d.results.reviews_success, 1);
    assert_eq!(d.results.tasks_completed, 0);
    assert_eq!(d.concepts.len(), 1);
    assert_eq!(d.new_concepts.len(), 1, "no evidence before the session");
    assert!(conn
        .execute("DELETE FROM focus_session_attempt", [])
        .is_err());
    let mut bad_stage = input.clone();
    bad_stage.stage_position = Some(9);
    assert!(submit_attempt(&mut conn, &bad_stage).is_err());

    // Paused session: attempts are refused.
    event(&mut conn, s.id, "pause", None).unwrap();
    assert!(matches!(
        submit_attempt(&mut conn, &input),
        Err(AppError::Conflict(_))
    ));
    // Other domain: refused.
    assert!(generate_exercise(
        &conn,
        &GenerateInput {
            domain_id: "history".into(),
            method_key: "hi_fact_recall".into(),
            item_ids: vec![],
            seed: Some(1),
            focus_session_id: Some(s.id)
        }
    )
    .is_err());
}

#[test]
fn input_stage_lists_new_first_limited_and_studied_is_not_evidence() {
    let mut conn = fresh();
    let mut ids = vec![];
    for n in 0..8 {
        ids.push(idiom(&mut conn, &format!("idiom {n}"), "x"));
    }
    // One card already practised.
    kn::record_evidence(
        &mut conn,
        &kn::EvidenceInput {
            item_id: ids[0],
            kind: "practice".into(),
            outcome: None,
            notes: String::new(),
            occurred_at: "2026-11-02T10:00:00.000Z".into(),
            corrects_id: None,
        },
    )
    .unwrap();
    let s = start_session(&mut conn, &start_input("domain", &["input"])).unwrap();
    let sc = scope_items(&conn, s.id).unwrap();
    assert_eq!(sc.max_new_concepts, 5); // default without budget
    assert_eq!(sc.new_items.len(), 5);
    assert_eq!(sc.new_total, 7);
    assert_eq!(sc.other_items.len(), 1);
    assert_eq!(sc.other_items[0].id, ids[0]);

    mark_item(
        &conn,
        &MarkItemInput {
            session_id: s.id,
            item_id: ids[3],
            role: "studied".into(),
        },
    )
    .unwrap();
    let ev: i64 = conn
        .query_row(
            "SELECT count(*) FROM knowledge_evidence WHERE item_id = ?1",
            [ids[3]],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(ev, 0);
    assert!(scope_items(&conn, s.id)
        .unwrap()
        .new_items
        .iter()
        .any(|i| i.id == ids[3] && i.studied));
    // Old card cannot be marked as created in the session.
    assert!(mark_item(
        &conn,
        &MarkItemInput {
            session_id: s.id,
            item_id: ids[1],
            role: "created".into()
        }
    )
    .is_err());

    // A card created during the session through the normal editor.
    let input = ItemInput {
        title: "Cursus honorum".into(),
        domain_id: "english".into(),
        card_type_id: type_id(&conn, "english", "word"),
        ..Default::default()
    };
    let new_id = kn::create_item(&mut conn, &input).unwrap().id;
    mark_item(
        &conn,
        &MarkItemInput {
            session_id: s.id,
            item_id: new_id,
            role: "created".into(),
        },
    )
    .unwrap();
    let d = get_session(&conn, s.id).unwrap();
    assert_eq!(d.created.len(), 1);
    assert!(d.new_concepts.iter().any(|i| i.id == new_id));
    assert!(d.studied.iter().any(|i| i.id == ids[3]));
}

#[test]
fn interrupted_session_is_auto_paused_on_reopen() {
    let mut conn = fresh();
    let s = start_session(&mut conn, &start_input("domain", &["retrieval"])).unwrap();
    // Pretend everything happened yesterday.
    conn.execute_batch("DROP TRIGGER focus_session_event_no_update")
        .unwrap();
    conn.execute(
        "UPDATE focus_session_event SET at = '2026-01-01T10:00:00.000Z' WHERE session_id = ?1",
        [s.id],
    )
    .unwrap();
    conn.execute(
        "UPDATE focus_session SET started_at = '2026-01-01T10:00:00.000Z' WHERE id = ?1",
        [s.id],
    )
    .unwrap();
    let open = get_open_session(&mut conn).unwrap().unwrap();
    assert_eq!(open.status, "paused");
    assert_eq!(open.active_seconds, 25 * 60);
    let at: String = conn
        .query_row(
            "SELECT at FROM focus_session_event WHERE kind = 'auto_pause'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(at.starts_with("2026-01-01T10:25:00"), "{at}");
}

#[test]
fn history_lists_recent_first() {
    let mut conn = fresh();
    for _ in 0..2 {
        let s = start_session(&mut conn, &start_input("domain", &["retrieval"])).unwrap();
        complete_session(
            &mut conn,
            &CompleteInput {
                session_id: s.id,
                difficulties: String::new(),
                reflection: String::new(),
                confidence: None,
            },
        )
        .unwrap();
    }
    let h = list_sessions(&conn, &SessionFilter::default()).unwrap();
    assert_eq!(h.len(), 2);
    assert!(h[0].id > h[1].id);
    assert_eq!(h[0].stages_total, 1);
    assert_eq!(
        list_sessions(
            &conn,
            &SessionFilter {
                domain_id: Some("history".into()),
                limit: None
            }
        )
        .unwrap()
        .len(),
        0
    );
}

#[test]
fn daily_plan_without_profile_is_unavailable() {
    let conn = fresh();
    assert!(matches!(
        daily_plan(&conn).unwrap(),
        DailyPlan::Unavailable { .. }
    ));
}

#[test]
fn forgotten_session_is_capped_when_paused_or_completed() {
    let mut conn = fresh();
    let s = start_session(&mut conn, &start_input("domain", &["retrieval"])).unwrap();
    conn.execute_batch("DROP TRIGGER focus_session_event_no_update")
        .unwrap();
    conn.execute(
        "UPDATE focus_session_event SET at = '2026-01-01T10:00:00.000Z' WHERE session_id = ?1",
        [s.id],
    )
    .unwrap();
    // Pressing "Pausar" after a night: the session was already paused at the cap.
    let p = event(&mut conn, s.id, "pause", None).unwrap();
    assert_eq!(p.status, "paused");
    assert_eq!(p.active_seconds, 25 * 60);
    event(&mut conn, s.id, "resume", None).unwrap();
    let done = complete_session(
        &mut conn,
        &CompleteInput {
            session_id: s.id,
            difficulties: String::new(),
            reflection: String::new(),
            confidence: None,
        },
    )
    .unwrap();
    assert!(
        done.active_seconds >= 25 * 60 && done.active_seconds < 25 * 60 + 60,
        "{}",
        done.active_seconds
    );
}
