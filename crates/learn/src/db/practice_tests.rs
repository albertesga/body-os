use serde_json::json;

use super::*;
use crate::db;
use crate::domain::knowledge::ExampleInput;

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

fn add_card(conn: &mut Connection, domain: &str, key: &str, title: &str, fields: Value) -> i64 {
    let input = ItemInput {
        title: title.into(),
        domain_id: domain.into(),
        card_type_id: type_id(conn, domain, key),
        type_fields: fields.as_object().cloned().unwrap_or_default(),
        ..Default::default()
    };
    let id = kn::create_item(conn, &input).unwrap().id;
    // Cards were captured a while ago.
    conn.execute(
        "UPDATE knowledge_item SET created_at = '2026-11-01T10:00:00.000Z' WHERE id = ?1",
        [id],
    )
    .unwrap();
    id
}

fn ready(g: Generated) -> Exercise {
    match g {
        Generated::Ready(e) => e,
        Generated::Insufficient { reason } => panic!("{reason}"),
    }
}

fn gen(conn: &Connection, domain: &str, method: &str, items: Vec<i64>, seed: u32) -> Exercise {
    ready(
        generate_exercise(
            conn,
            &GenerateInput {
                domain_id: domain.into(),
                method_key: method.into(),
                item_ids: items,
                seed: Some(seed),
                focus_session_id: None,
            },
        )
        .unwrap(),
    )
}

fn attempt(ex: &Exercise, domain: &str, answer: AttemptAnswer) -> AttemptInput {
    AttemptInput {
        domain_id: domain.into(),
        method_key: ex.method_key.clone(),
        item_ids: ex.item_ids.clone(),
        seed: ex.seed,
        answer,
        duration_seconds: Some(30),
        repeats_attempt_id: None,
        focus_session_id: None,
        stage_position: None,
    }
}

fn rated(o: RetrievalOutcome) -> AttemptAnswer {
    AttemptAnswer {
        self_outcome: Some(o),
        ..Default::default()
    }
}

#[test]
fn meaning_recall_hides_answer_and_records_retrieval_evidence() {
    let mut conn = fresh();
    let id = add_card(
        &mut conn,
        "english",
        "idiom",
        "break the ice",
        json!({"english_text": "break the ice", "spanish_meaning": "romper el hielo"}),
    );
    let ex = gen(&conn, "english", "en_meaning_recall", vec![], 3);
    assert_eq!(ex.prompt, "break the ice");
    assert!(!serde_json::to_string(&ex).unwrap().contains("hielo"));
    let r = submit_attempt(
        &mut conn,
        &attempt(&ex, "english", rated(RetrievalOutcome::Success)),
    )
    .unwrap();
    assert_eq!(r.feedback.answer.as_deref(), Some("romper el hielo"));
    assert_eq!(r.attempt.dimension_key, "en_receptive");
    let item = kn::get_item(&conn, id).unwrap();
    assert_eq!(item.evidence.len(), 1);
    assert_eq!(item.evidence[0].kind, "retrieval");
    assert!(item.last_reviewed_at.is_some());
}

#[test]
fn meaning_and_form_are_summarized_separately_without_cefr() {
    let mut conn = fresh();
    add_card(
        &mut conn,
        "english",
        "word",
        "decision",
        json!({"english_text": "decision", "spanish_meaning": "decisión"}),
    );
    for _ in 0..5 {
        let ex = gen(&conn, "english", "en_meaning_recall", vec![], 1);
        submit_attempt(
            &mut conn,
            &attempt(&ex, "english", rated(RetrievalOutcome::Success)),
        )
        .unwrap();
    }
    for _ in 0..3 {
        let ex = gen(&conn, "english", "en_form_recall", vec![], 1);
        submit_attempt(
            &mut conn,
            &attempt(&ex, "english", rated(RetrievalOutcome::Fail)),
        )
        .unwrap();
    }
    let s = capability_summary(&conn, "english").unwrap();
    let get = |k: &str| s.iter().find(|d| d.key == k).unwrap();
    assert_eq!(
        (get("en_receptive").success, get("en_receptive").attempts),
        (5, 5)
    );
    assert_eq!(
        (get("en_productive").fail, get("en_productive").attempts),
        (3, 3)
    );
    assert_eq!(get("en_oral").attempts, 0);
    let text = serde_json::to_string(&s).unwrap();
    for banned in ["score", "cefr", "\"B2\""] {
        assert!(
            !text.to_lowercase().contains(&banned.to_lowercase()),
            "{banned}"
        );
    }
}

#[test]
fn immediate_and_delayed_recall_are_split() {
    let mut conn = fresh();
    add_card(
        &mut conn,
        "english",
        "word",
        "decision",
        json!({"english_text": "decision", "spanish_meaning": "decisión"}),
    );
    // Same day as the card was created → immediate; first attempt after → delayed.
    conn.execute(
        "UPDATE knowledge_item SET created_at = '2026-12-01T08:00:00.000Z'",
        [],
    )
    .unwrap();
    let ex = gen(&conn, "english", "en_meaning_recall", vec![], 1);
    let a = attempt(&ex, "english", rated(RetrievalOutcome::Success));
    let first = submit_attempt_at(&mut conn, &a, Some("2026-12-01T09:00:00.000Z")).unwrap();
    assert_eq!(first.attempt.is_delayed, Some(false));
    let second = submit_attempt_at(&mut conn, &a, Some("2026-12-01T20:00:00.000Z")).unwrap();
    assert_eq!(second.attempt.is_delayed, Some(false));
    let third = submit_attempt_at(&mut conn, &a, Some("2026-12-04T09:00:00.000Z")).unwrap();
    assert_eq!(third.attempt.is_delayed, Some(true));
    let s = capability_summary(&conn, "english").unwrap();
    let r = s.iter().find(|d| d.key == "en_receptive").unwrap();
    assert_eq!(
        r.immediate,
        RecallSplit {
            total: 2,
            success: 2
        }
    );
    assert_eq!(
        r.delayed,
        RecallSplit {
            total: 1,
            success: 1
        }
    );
}

#[test]
fn attempts_are_immutable() {
    let mut conn = fresh();
    add_card(
        &mut conn,
        "english",
        "word",
        "decision",
        json!({"spanish_meaning": "decisión"}),
    );
    let ex = gen(&conn, "english", "en_meaning_recall", vec![], 1);
    let r = submit_attempt(
        &mut conn,
        &attempt(&ex, "english", rated(RetrievalOutcome::Partial)),
    )
    .unwrap();
    assert!(conn
        .execute(
            "UPDATE practice_attempt SET outcome = 'success' WHERE id = ?1",
            [r.attempt.id]
        )
        .is_err());
    assert!(conn
        .execute("DELETE FROM practice_attempt WHERE id = ?1", [r.attempt.id])
        .is_err());
}

#[test]
fn timeline_needs_dates_and_is_graded_by_the_backend() {
    let mut conn = fresh();
    let date = |y: i32| json!({"date": {"start": {"year": y}, "precision": "year", "certainty": "certain"}});
    let a = add_card(&mut conn, "history", "event", "Maratón", date(-490));
    match generate_exercise(
        &conn,
        &GenerateInput {
            domain_id: "history".into(),
            method_key: "hi_timeline".into(),
            item_ids: vec![],
            seed: Some(1),
            focus_session_id: None,
        },
    )
    .unwrap()
    {
        Generated::Insufficient { reason } => assert!(reason.contains("al menos 3")),
        other => panic!("{other:?}"),
    }
    let b = add_card(&mut conn, "history", "event", "Salamina", date(-480));
    let c = add_card(&mut conn, "history", "event", "Idus de marzo", date(-44));
    let ex = gen(&conn, "history", "hi_timeline", vec![], 4);
    let ans = AttemptAnswer {
        order: vec![b, a, c],
        ..Default::default()
    };
    let r = submit_attempt(&mut conn, &attempt(&ex, "history", ans)).unwrap();
    assert_eq!(r.attempt.outcome, Some(RetrievalOutcome::Partial));
    assert_eq!(
        r.feedback
            .correct_order
            .iter()
            .map(|e| e.id)
            .collect::<Vec<_>>(),
        [a, b, c]
    );
    for id in [a, b, c] {
        assert_eq!(kn::get_item(&conn, id).unwrap().evidence.len(), 1);
    }
}

#[test]
fn tampered_item_ids_are_rejected() {
    let mut conn = fresh();
    let id = add_card(
        &mut conn,
        "english",
        "word",
        "decision",
        json!({"spanish_meaning": "decisión"}),
    );
    let ex = gen(&conn, "english", "en_meaning_recall", vec![], 1);
    let mut a = attempt(&ex, "english", rated(RetrievalOutcome::Success));
    a.item_ids = vec![id + 100];
    assert_eq!(
        submit_attempt(&mut conn, &a).unwrap_err().kind(),
        "validation"
    );
}

#[test]
fn method_of_another_engine_is_rejected() {
    let conn = fresh();
    let err = generate_exercise(
        &conn,
        &GenerateInput {
            domain_id: "english".into(),
            method_key: "hi_timeline".into(),
            item_ids: vec![],
            seed: Some(1),
            focus_session_id: None,
        },
    )
    .unwrap_err();
    assert_eq!(err.kind(), "validation");
}

#[test]
fn source_analysis_uses_rubric_and_shows_model_afterwards() {
    let mut conn = fresh();
    let id = add_card(
        &mut conn,
        "history",
        "primary_source",
        "Carta de Colón (1493)",
        json!({}),
    );
    conn.execute(
        "UPDATE knowledge_item SET context = 'Regreso del primer viaje' WHERE id = ?1",
        [id],
    )
    .unwrap();
    let ex = gen(&conn, "history", "hi_source_analysis", vec![], 1);
    let keys: Vec<&str> = ex.fields.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "author",
            "date",
            "audience",
            "purpose",
            "context",
            "limitations"
        ]
    );
    let mut ans = AttemptAnswer::default();
    ans.fields.insert("author".into(), json!("Cristóbal Colón"));
    for (k, v) in [
        ("author", true),
        ("audience", true),
        ("context", true),
        ("limits", false),
    ] {
        ans.rubric.insert(k.into(), v);
    }
    let r = submit_attempt(&mut conn, &attempt(&ex, "history", ans)).unwrap();
    assert_eq!(r.attempt.outcome, Some(RetrievalOutcome::Partial));
    assert!(r
        .feedback
        .model
        .iter()
        .any(|m| m.value == "Regreso del primer viaje"));
    let ev = &kn::get_item(&conn, id).unwrap().evidence;
    assert_eq!(ev[0].kind, "practice");
}

#[test]
fn humor_punchlines_and_observations_build_the_portfolio() {
    let mut conn = fresh();
    add_card(
        &mut conn,
        "humor",
        "premise",
        "Mi gato me juzga",
        json!({"setup": "Mi gato me mira como un inspector"}),
    );
    let ex = gen(&conn, "humor", "hu_punchlines", vec![], 2);
    assert_eq!(ex.min_responses, Some(3));
    let mut ans = AttemptAnswer {
        responses: vec![
            "…de Hacienda".into(),
            "…de sanidad".into(),
            "…de exámenes".into(),
            "…de la ONU".into(),
        ],
        ..Default::default()
    };
    for k in ["count", "technique", "variety", "appropriate"] {
        ans.rubric.insert(k.into(), true);
    }
    let r = submit_attempt(&mut conn, &attempt(&ex, "humor", ans)).unwrap();
    assert_eq!(r.attempt.response_count, 4);
    assert_eq!(r.attempt.dimension_key, "hu_ideas");

    let log = gen(&conn, "humor", "hu_observation_log", vec![], 1);
    let mut obs = AttemptAnswer::default();
    obs.fields.insert(
        "situation".into(),
        json!("En el ascensor todos miran al techo"),
    );
    obs.fields
        .insert("absurd".into(), json!("Nadie sabe qué hay en el techo"));
    for k in ["count", "technique", "variety", "appropriate"] {
        obs.rubric.insert(k.into(), true);
    }
    let r2 = submit_attempt(&mut conn, &attempt(&log, "humor", obs)).unwrap();
    let created = r2.created_item_id.unwrap();
    let card = kn::get_item(&conn, created).unwrap();
    assert_eq!(card.card_type.key, "observation");
    assert_eq!(card.card_type.domain_id.as_deref(), Some("humor"));
    assert_eq!(card.content.title, "En el ascensor todos miran al techo");

    let p = portfolio(&conn, "humor").unwrap();
    assert!(p
        .iter()
        .any(|e| matches!(e, PortfolioEntry::Card { item_id, .. } if *item_id == created)));
    assert!(p
        .iter()
        .any(|e| matches!(e, PortfolioEntry::Production { texts, .. } if texts.len() == 4)));
    assert!(portfolio(&conn, "english").unwrap().is_empty());
}

#[test]
fn task_repetition_links_previous_attempt_and_counts_days() {
    let mut conn = fresh();
    let ex = gen(&conn, "english", "en_task_repetition", vec![], 1);
    assert!(ex.items.is_empty());
    assert!(ex.repeatable);
    assert_eq!(ex.repeat_after_days, Some(7));
    let mut ans = AttemptAnswer {
        notes: "Conté mi viaje a Lisboa".into(),
        ..Default::default()
    };
    for k in ["task", "fluency", "accuracy", "range"] {
        ans.rubric.insert(k.into(), true);
    }
    let first = submit_attempt_at(
        &mut conn,
        &attempt(&ex, "english", ans.clone()),
        Some("2026-12-01T10:00:00.000Z"),
    )
    .unwrap();
    let mut again = attempt(&ex, "english", ans);
    again.repeats_attempt_id = Some(first.attempt.id);
    let second = submit_attempt_at(&mut conn, &again, Some("2026-12-09T10:00:00.000Z")).unwrap();
    assert_eq!(second.previous.unwrap().id, first.attempt.id);
    assert_eq!(second.days_since_previous, Some(8));
    assert_eq!(second.attempt.repeats_attempt_id, Some(first.attempt.id));

    // Only attempts of the same method can be repeated.
    add_card(
        &mut conn,
        "english",
        "word",
        "x",
        json!({"spanish_meaning": "equis"}),
    );
    let other = gen(&conn, "english", "en_meaning_recall", vec![], 1);
    let mut bad = attempt(&other, "english", rated(RetrievalOutcome::Success));
    bad.repeats_attempt_id = Some(first.attempt.id);
    assert_eq!(
        submit_attempt(&mut conn, &bad).unwrap_err().kind(),
        "validation"
    );
}

#[test]
fn custom_domain_practices_with_generic_engine() {
    let mut conn = fresh();
    let d = crate::db::profile::create_custom_domain(&mut conn, "Jardinería").unwrap();
    let note = conn
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE domain_id IS NULL AND key = 'note'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap();
    kn::create_item(
        &mut conn,
        &ItemInput {
            title: "Imperativo categórico".into(),
            domain_id: d.id.clone(),
            card_type_id: note,
            ..Default::default()
        },
    )
    .unwrap();
    let ex = gen(&conn, &d.id, "ge_self_explanation", vec![], 1);
    assert_eq!(ex.interaction, Interaction::Structured);
    let mut ans = AttemptAnswer::default();
    ans.fields.insert(
        "explanation".into(),
        json!("Actúa según una máxima universalizable"),
    );
    for k in ["own_words", "why", "connection", "checked"] {
        ans.rubric.insert(k.into(), true);
    }
    submit_attempt(&mut conn, &attempt(&ex, &d.id, ans)).unwrap();
    let s = capability_summary(&conn, &d.id).unwrap();
    assert_eq!(
        s.iter()
            .find(|x| x.key == "ge_understanding")
            .unwrap()
            .success,
        1
    );
    // The method is not available to a domain engine only through its own engine.
    assert!(generate_exercise(
        &conn,
        &GenerateInput {
            domain_id: d.id.clone(),
            method_key: "en_meaning_recall".into(),
            item_ids: vec![],
            seed: Some(1),
            focus_session_id: None,
        }
    )
    .is_err());
}

#[test]
fn cloze_uses_examples_but_not_counterexamples() {
    let mut conn = fresh();
    let input = ItemInput {
        title: "make a decision".into(),
        domain_id: "english".into(),
        card_type_id: type_id(&conn, "english", "collocation"),
        examples: vec![
            ExampleInput {
                id: None,
                kind: crate::domain::knowledge::ExampleKind::Counterexample,
                text: "Do a decision is wrong: make a decision".into(),
                translation: String::new(),
            },
            ExampleInput {
                id: None,
                kind: crate::domain::knowledge::ExampleKind::Sentence,
                text: "We need to make a decision today".into(),
                translation: String::new(),
            },
        ],
        ..Default::default()
    };
    kn::create_item(&mut conn, &input).unwrap();
    let ex = gen(&conn, "english", "en_context_recall", vec![], 1);
    assert_eq!(ex.prompt, "We need to ____ today");
}

#[test]
fn list_attempts_filters_by_method_and_item() {
    let mut conn = fresh();
    let id = add_card(
        &mut conn,
        "english",
        "word",
        "decision",
        json!({"spanish_meaning": "decisión"}),
    );
    let ex = gen(&conn, "english", "en_meaning_recall", vec![], 1);
    submit_attempt(
        &mut conn,
        &attempt(&ex, "english", rated(RetrievalOutcome::Success)),
    )
    .unwrap();
    let by_item = list_attempts(
        &conn,
        &AttemptFilter {
            item_id: Some(id),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(by_item.len(), 1);
    assert_eq!(
        by_item[0].method_label,
        "Recuperación de significado (inglés → español)"
    );
    let none = list_attempts(
        &conn,
        &AttemptFilter {
            method_key: Some("en_form_recall".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(none.is_empty());
}

#[test]
fn reveal_matches_saved_feedback_and_saves_nothing() {
    let mut conn = fresh();
    add_card(
        &mut conn,
        "english",
        "word",
        "decision",
        json!({"spanish_meaning": "decisión"}),
    );
    let ex = gen(&conn, "english", "en_meaning_recall", vec![], 1);
    let fb = reveal_feedback(
        &conn,
        &RevealInput {
            domain_id: "english".into(),
            method_key: ex.method_key.clone(),
            item_ids: ex.item_ids.clone(),
            seed: ex.seed,
        },
    )
    .unwrap();
    assert_eq!(fb.answer.as_deref(), Some("decisión"));
    let n: i64 = conn
        .query_row("SELECT count(*) FROM practice_attempt", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
}
