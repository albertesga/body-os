use serde_json::json;

use super::*;
use crate::domain::methodology::{Criterion, EvidenceStrength, MethodParams};

fn method(
    key: &str,
    interaction: Interaction,
    types: &[&str],
    params: MethodParams,
) -> PracticeMethod {
    PracticeMethod {
        key: key.into(),
        engine_id: "e".into(),
        label: key.into(),
        description: String::new(),
        instructions: "Haz el ejercicio".into(),
        interaction,
        content_types: types.iter().map(|s| s.to_string()).collect(),
        techniques: vec!["retrieval".into()],
        dimension_key: "d".into(),
        assessment_key: "a".into(),
        review_compatible: true,
        evidence_strength: EvidenceStrength::Strong,
        evidence_statement: "x".into(),
        population_limitations: String::new(),
        implementation_notes: String::new(),
        params,
        references: vec![],
    }
}

fn card(id: i64, title: &str, type_key: &str, fields: Value) -> CardData {
    CardData {
        id,
        title: title.into(),
        type_key: type_key.into(),
        type_label: type_key.into(),
        type_fields: fields.as_object().cloned().unwrap_or_default(),
        created_at: "2026-12-01T10:00:00Z".into(),
        ..Default::default()
    }
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn ready(g: Generated) -> Exercise {
    match g {
        Generated::Ready(e) => e,
        Generated::Insufficient { reason } => panic!("insufficient: {reason}"),
    }
}

fn assessment(kind: AssessmentKind, criteria: &[&str]) -> Assessment {
    Assessment {
        key: "a".into(),
        engine_id: "e".into(),
        label: "A".into(),
        kind,
        description: String::new(),
        criteria: criteria
            .iter()
            .map(|k| Criterion {
                key: k.to_string(),
                label: k.to_string(),
            })
            .collect(),
    }
}

fn meaning_method() -> PracticeMethod {
    method(
        "en_meaning_recall",
        Interaction::Recall,
        &["idiom"],
        MethodParams {
            prompt_field: s(&["t.english_text", "title"]),
            answer_field: s(&["t.spanish_meaning", "short_definition"]),
            ..Default::default()
        },
    )
}

#[test]
fn meaning_recall_shows_english_and_hides_meaning() {
    let ice = card(
        1,
        "break the ice",
        "idiom",
        json!({"spanish_meaning": "romper el hielo"}),
    );
    let m = meaning_method();
    let ex = ready(generate(&m, std::slice::from_ref(&ice), &[], 7));
    assert_eq!(ex.prompt, "break the ice");
    let shown = serde_json::to_string(&ex).unwrap();
    assert!(!shown.contains("romper el hielo"));
    let fb = feedback(&m, &ex, &[ice]);
    assert_eq!(fb.answer.as_deref(), Some("romper el hielo"));
}

#[test]
fn form_recall_reverses_direction() {
    let ice = card(
        1,
        "break the ice",
        "idiom",
        json!({"spanish_meaning": "romper el hielo"}),
    );
    let mut m = meaning_method();
    std::mem::swap(&mut m.params.prompt_field, &mut m.params.answer_field);
    let ex = ready(generate(&m, std::slice::from_ref(&ice), &[], 1));
    assert_eq!(ex.prompt, "romper el hielo");
    assert_eq!(
        feedback(&m, &ex, &[ice]).answer.as_deref(),
        Some("break the ice")
    );
}

#[test]
fn recall_without_needed_fields_explains_what_is_missing() {
    let mut bare = card(1, "break the ice", "idiom", json!({}));
    bare.type_field_labels
        .insert("spanish_meaning".into(), "Significado en español".into());
    match generate(&meaning_method(), &[bare], &[], 1) {
        Generated::Insufficient { reason } => {
            assert!(reason.contains("Significado en español"), "{reason}")
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn cloze_blanks_the_expression_in_an_example() {
    let mut c = card(1, "make a decision", "collocation", json!({}));
    c.examples = vec!["We need to Make a Decision today".into()];
    let m = method(
        "en_context_recall",
        Interaction::Cloze,
        &["collocation"],
        MethodParams {
            target_field: s(&["t.english_text", "title"]),
            ..Default::default()
        },
    );
    let ex = ready(generate(&m, &[c.clone()], &[], 3));
    assert_eq!(ex.prompt, "We need to ____ today");
    assert!(ex.items[0].title.is_empty());
    assert_eq!(
        feedback(&m, &ex, &[c]).answer.as_deref(),
        Some("Make a Decision")
    );
}

#[test]
fn find_ci_handles_accents() {
    assert_eq!(find_ci("Él dijo ÁRBOL", "árbol"), Some((9, 15)));
    assert_eq!(find_ci("abc", ""), None);
}

fn fallacies() -> Vec<CardData> {
    let mut a = card(1, "Hombre de paja", "fallacy", json!({}));
    a.examples =
        vec!["Dices que hay que bajar impuestos, así que quieres cerrar hospitales".into()];
    let b = card(2, "Ad hominem", "fallacy", json!({}));
    let c = card(3, "Pendiente resbaladiza", "fallacy", json!({}));
    let d = card(4, "Falso dilema", "fallacy", json!({}));
    vec![a, b, c, d]
}

fn fallacy_method() -> PracticeMethod {
    method(
        "rh_identify_fallacy",
        Interaction::Choice,
        &["fallacy"],
        MethodParams {
            mode: Some("item_from_example".into()),
            options: Some(4),
            ..Default::default()
        },
    )
}

#[test]
fn same_seed_gives_same_options() {
    let cards = fallacies();
    let m = fallacy_method();
    let a = ready(generate(&m, &cards, &[], 42));
    let b = ready(generate(&m, &cards, &[], 42));
    assert_eq!(a, b);
    assert_eq!(a.options.len(), 4);
    assert!(a.options.contains(&"Hombre de paja".to_string()));
    assert!(a.prompt.contains("impuestos"));
}

#[test]
fn choosing_the_right_fallacy_is_auto_graded() {
    let cards = fallacies();
    let m = fallacy_method();
    let ex = ready(generate(&m, &cards, &[], 42));
    let asmt = assessment(AssessmentKind::AutoCheck, &[]);
    let right = AttemptAnswer {
        choice: Some("Hombre de paja".into()),
        ..Default::default()
    };
    assert_eq!(
        evaluate(&m, &asmt, &ex, &cards, &right).unwrap(),
        Some(RetrievalOutcome::Success)
    );
    let wrong = AttemptAnswer {
        choice: Some("Ad hominem".into()),
        ..Default::default()
    };
    assert_eq!(
        evaluate(&m, &asmt, &ex, &cards, &wrong).unwrap(),
        Some(RetrievalOutcome::Fail)
    );
    let foreign = AttemptAnswer {
        choice: Some("Otra".into()),
        ..Default::default()
    };
    assert!(evaluate(&m, &asmt, &ex, &cards, &foreign).is_err());
}

#[test]
fn what_the_method_does_not_use_is_limited_too() {
    let cards = fallacies();
    let ex = ready(generate(&fallacy_method(), &cards, &[], 42));
    let mut m = fallacy_method();
    m.interaction = Interaction::Recall;
    let asmt = assessment(AssessmentKind::SelfRating, &[]);
    let good = || AttemptAnswer {
        self_outcome: Some(RetrievalOutcome::Success),
        ..Default::default()
    };
    assert!(evaluate(&m, &asmt, &ex, &cards, &good()).is_ok());
    for wrong in [
        AttemptAnswer {
            choice: Some("a".repeat(RESPONSE_MAX + 1)),
            ..good()
        },
        AttemptAnswer {
            order: (0..=RESPONSES_MAX as i64).collect(),
            ..good()
        },
        AttemptAnswer {
            rubric: [("inventado".to_string(), true)].into(),
            ..good()
        },
    ] {
        assert!(evaluate(&m, &asmt, &ex, &cards, &wrong).is_err());
    }
}

#[test]
fn collocation_distractors_come_from_other_cards() {
    let a = card(
        1,
        "decision",
        "word",
        json!({"collocations": ["make a decision"]}),
    );
    let b = card(
        2,
        "party",
        "word",
        json!({"collocations": ["throw a party"]}),
    );
    let c = card(
        3,
        "mistake",
        "word",
        json!({"collocations": ["make a mistake"]}),
    );
    let m = method(
        "en_collocations",
        Interaction::Choice,
        &["word"],
        MethodParams {
            mode: Some("collocation".into()),
            options: Some(4),
            ..Default::default()
        },
    );
    let cards = vec![a, b, c];
    let ex = ready(generate(&m, &cards, &[1], 5));
    assert_eq!(ex.prompt, "decision");
    assert_eq!(ex.options.len(), 3);
    let fb = feedback(&m, &ex, &cards);
    assert_eq!(fb.correct_option.as_deref(), Some("make a decision"));
}

fn dated(id: i64, title: &str, year: i32, certainty: &str) -> CardData {
    card(
        id,
        title,
        "event",
        json!({"date": {"start": {"year": year}, "precision": "year", "certainty": certainty}}),
    )
}

fn timeline() -> PracticeMethod {
    method(
        "hi_timeline",
        Interaction::Ordering,
        &["event"],
        MethodParams {
            date_field: Some("t.date".into()),
            min_items: Some(3),
            max_items: Some(6),
            ..Default::default()
        },
    )
}

#[test]
fn timeline_needs_three_dated_cards() {
    let cards = vec![
        dated(1, "Maratón", -490, "certain"),
        card(2, "Sin fecha", "event", json!({})),
    ];
    match generate(&timeline(), &cards, &[], 1) {
        Generated::Insufficient { reason } => assert!(reason.contains("al menos 3")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn one_inverted_pair_is_partial_and_disputed_dates_are_flagged() {
    let cards = vec![
        dated(1, "Maratón", -490, "certain"),
        dated(2, "Salamina", -480, "certain"),
        dated(3, "Muerte de César", -44, "certain"),
        dated(4, "Caída de Roma", 476, "disputed"),
    ];
    let m = timeline();
    let ex = ready(generate(&m, &cards, &[], 9));
    assert_eq!(ex.items.len(), 4);
    let flagged = ex.items.iter().find(|i| i.id == 4).unwrap();
    assert_eq!(flagged.date_flag, Some(DateFlag::Disputed));
    let asmt = assessment(AssessmentKind::AutoCheck, &[]);
    let answer = |order: Vec<i64>| AttemptAnswer {
        order,
        ..Default::default()
    };
    assert_eq!(
        evaluate(&m, &asmt, &ex, &cards, &answer(vec![1, 2, 3, 4])).unwrap(),
        Some(RetrievalOutcome::Success)
    );
    assert_eq!(
        evaluate(&m, &asmt, &ex, &cards, &answer(vec![2, 1, 3, 4])).unwrap(),
        Some(RetrievalOutcome::Partial)
    );
    assert_eq!(
        evaluate(&m, &asmt, &ex, &cards, &answer(vec![4, 3, 2, 1])).unwrap(),
        Some(RetrievalOutcome::Fail)
    );
    assert!(evaluate(&m, &asmt, &ex, &cards, &answer(vec![1, 2, 3])).is_err());
    let fb = feedback(&m, &ex, &cards);
    let ids: Vec<i64> = fb.correct_order.iter().map(|e| e.id).collect();
    assert_eq!(ids, [1, 2, 3, 4]);
    assert!(fb.correct_order[3].date.contains("disputada"));
}

#[test]
fn ties_are_accepted_in_either_order() {
    let cards = [
        dated(1, "A", 1500, "certain"),
        dated(2, "B", 1500, "certain"),
        dated(3, "C", 1600, "certain"),
    ];
    let refs: Vec<&CardData> = cards.iter().collect();
    assert_eq!(
        order_outcome(&refs, "t.date", &[2, 1, 3]),
        Some(RetrievalOutcome::Success)
    );
}

#[test]
fn ordering_display_is_not_the_solution() {
    let cards: Vec<CardData> = (1..=5)
        .map(|i| dated(i, &format!("E{i}"), 1000 + i as i32, "certain"))
        .collect();
    for seed in 0..20 {
        let ex = ready(generate(&timeline(), &cards, &[], seed));
        let shown: Vec<i64> = ex.items.iter().map(|i| i.id).collect();
        let refs: Vec<&CardData> = cards
            .iter()
            .filter(|c| ex.item_ids.contains(&c.id))
            .collect();
        assert_ne!(
            order_outcome(&refs, "t.date", &shown),
            Some(RetrievalOutcome::Success)
        );
    }
}

fn source_method() -> PracticeMethod {
    method(
        "hi_source_analysis",
        Interaction::Structured,
        &["primary_source", "interpretation"],
        MethodParams {
            fields: [
                "author",
                "date",
                "audience",
                "purpose",
                "context",
                "limitations",
            ]
            .iter()
            .map(|k| TaskField {
                key: k.to_string(),
                label: k.to_string(),
                kind: "long_text".into(),
            })
            .collect(),
            model_fields: s(&["context"]),
            ..Default::default()
        },
    )
}

#[test]
fn rubric_outcome_follows_convention() {
    let m = source_method();
    let c = card(1, "Carta de Colón", "primary_source", json!({}));
    let ex = ready(generate(&m, std::slice::from_ref(&c), &[], 1));
    assert_eq!(ex.fields.len(), 6);
    let asmt = assessment(
        AssessmentKind::Rubric,
        &["author", "audience", "context", "limits"],
    );
    let mut a = AttemptAnswer::default();
    a.fields.insert("author".into(), json!("Colón"));
    for (k, v) in [
        ("author", true),
        ("audience", true),
        ("context", false),
        ("limits", false),
    ] {
        a.rubric.insert(k.into(), v);
    }
    assert_eq!(
        evaluate(&m, &asmt, &ex, std::slice::from_ref(&c), &a).unwrap(),
        Some(RetrievalOutcome::Partial)
    );
    a.rubric.insert("audience".into(), false);
    assert_eq!(
        evaluate(&m, &asmt, &ex, std::slice::from_ref(&c), &a).unwrap(),
        Some(RetrievalOutcome::Fail)
    );
    a.rubric.remove("limits");
    assert!(evaluate(&m, &asmt, &ex, std::slice::from_ref(&c), &a).is_err());
    a.rubric.insert("limits".into(), true);
    a.fields.insert("password".into(), json!("x"));
    assert!(evaluate(&m, &asmt, &ex, &[c], &a).is_err());
}

#[test]
fn interpretations_are_shown_attributed_with_competing_views() {
    let m = source_method();
    let c = card(
        7,
        "Pirenne: el islam rompió la unidad mediterránea",
        "interpretation",
        json!({"competing_interpretations": ["Continuidad tardoantigua (Brown)"]}),
    );
    let ex = ready(generate(&m, std::slice::from_ref(&c), &[], 1));
    assert!(ex.items[0].is_interpretation);
    assert_eq!(
        ex.items[0].competing_interpretations,
        ["Continuidad tardoantigua (Brown)"]
    );
    let fb = feedback(&m, &ex, &[c]);
    assert!(fb
        .model
        .iter()
        .any(|e| e.label == "Interpretaciones en disputa"));
}

#[test]
fn multi_response_requires_at_least_one_and_keeps_all() {
    let m = method(
        "hu_punchlines",
        Interaction::MultiResponse,
        &["premise"],
        MethodParams {
            min_responses: Some(3),
            prompt_field: s(&["t.setup", "title"]),
            ..Default::default()
        },
    );
    let c = card(
        1,
        "Mi gato",
        "premise",
        json!({"setup": "Mi gato me juzga"}),
    );
    let ex = ready(generate(&m, std::slice::from_ref(&c), &[], 1));
    assert_eq!(ex.prompt, "Mi gato me juzga");
    assert_eq!(ex.min_responses, Some(3));
    let asmt = assessment(AssessmentKind::Rubric, &["count"]);
    let mut a = AttemptAnswer::default();
    a.rubric.insert("count".into(), true);
    assert!(evaluate(&m, &asmt, &ex, std::slice::from_ref(&c), &a).is_err());
    a.responses = s(&["uno", "dos", "tres", "cuatro"]);
    assert_eq!(
        evaluate(&m, &asmt, &ex, &[c], &a).unwrap(),
        Some(RetrievalOutcome::Success)
    );
}

#[test]
fn optional_item_tasks_work_without_cards() {
    let m = method(
        "rh_one_minute",
        Interaction::Oral,
        &["debate_topic"],
        MethodParams {
            seconds: Some(60),
            item_optional: true,
            ..Default::default()
        },
    );
    let ex = ready(generate(&m, &[], &[], 1));
    assert!(ex.items.is_empty());
    assert_eq!(ex.seconds, Some(60));
}

#[test]
fn require_field_filters_cards() {
    let m = method(
        "en_listening",
        Interaction::Structured,
        &["word"],
        MethodParams {
            require_field: Some("t.audio_ref".into()),
            fields: vec![TaskField {
                key: "identified".into(),
                label: "x".into(),
                kind: "list".into(),
            }],
            ..Default::default()
        },
    );
    let without = card(1, "w", "word", json!({}));
    assert!(matches!(
        generate(&m, std::slice::from_ref(&without), &[], 1),
        Generated::Insufficient { .. }
    ));
    let with = card(
        2,
        "w2",
        "word",
        json!({"audio_ref": "https://example.org/a.mp3"}),
    );
    let ex = ready(generate(&m, &[without, with], &[], 1));
    assert_eq!(ex.item_ids, [2]);
}

#[test]
fn requested_card_must_be_compatible() {
    let c = card(1, "x", "joke", json!({}));
    assert!(matches!(
        generate(&meaning_method(), &[c], &[1], 1),
        Generated::Insufficient { .. }
    ));
}

#[test]
fn self_rating_requires_an_outcome() {
    let ice = card(
        1,
        "break the ice",
        "idiom",
        json!({"spanish_meaning": "romper el hielo"}),
    );
    let m = meaning_method();
    let ex = ready(generate(&m, std::slice::from_ref(&ice), &[], 1));
    let asmt = assessment(AssessmentKind::SelfRating, &[]);
    assert!(evaluate(
        &m,
        &asmt,
        &ex,
        std::slice::from_ref(&ice),
        &AttemptAnswer::default()
    )
    .is_err());
    let a = AttemptAnswer {
        text: "romper el hielo".into(),
        self_outcome: Some(RetrievalOutcome::Success),
        ..Default::default()
    };
    assert_eq!(
        evaluate(&m, &asmt, &ex, &[ice], &a).unwrap(),
        Some(RetrievalOutcome::Success)
    );
}

#[test]
fn delayed_recall_convention() {
    let created = "2026-12-01T09:00:00Z";
    assert_eq!(
        is_delayed(None, created, "2026-12-01T20:00:00Z"),
        Some(false)
    );
    assert_eq!(
        is_delayed(
            Some("2026-12-05T10:00:00Z"),
            created,
            "2026-12-05T23:00:00Z"
        ),
        Some(false)
    );
    assert_eq!(
        is_delayed(
            Some("2026-12-05T10:00:00Z"),
            created,
            "2026-12-08T08:00:00Z"
        ),
        Some(true)
    );
    assert_eq!(
        days_between("2026-12-01T10:00:00Z", "2026-12-09T09:00:00Z"),
        Some(8)
    );
}

#[test]
fn rng_is_deterministic_and_shuffles() {
    let mut a = Rng::new(1);
    let mut b = Rng::new(1);
    assert_eq!(a.next_u64(), b.next_u64());
    let mut v: Vec<i32> = (0..10).collect();
    Rng::new(3).shuffle(&mut v);
    assert_ne!(v, (0..10).collect::<Vec<_>>());
    let mut sorted = v.clone();
    sorted.sort();
    assert_eq!(sorted, (0..10).collect::<Vec<_>>());
}

#[test]
fn regenerating_from_selected_ids_gives_the_same_exercise() {
    let cards = fallacies();
    let m = fallacy_method();
    for seed in 0..10 {
        let random = ready(generate(&m, &cards, &[], seed));
        let again = ready(generate(&m, &cards, &random.item_ids, seed));
        assert_eq!(random, again);
    }
    let dated_cards: Vec<CardData> = (1..=6)
        .map(|i| dated(i, &format!("E{i}"), 1000 + i as i32, "certain"))
        .collect();
    for seed in 0..10 {
        let random = ready(generate(&timeline(), &dated_cards, &[], seed));
        let again = ready(generate(&timeline(), &dated_cards, &random.item_ids, seed));
        assert_eq!(random, again);
    }
}

#[test]
fn focus_scope_restricts_main_card_but_not_distractors() {
    let cards = fallacies();
    let m = fallacy_method();
    let target = cards[0].id;
    for seed in 1..20 {
        let ex = ready(generate_scoped(&m, &cards, &[], seed, Some(&[target])));
        assert_eq!(ex.item_ids, vec![target]);
        assert_eq!(
            ex.options.len(),
            4,
            "distractors come from the whole domain"
        );
        // Regenerating from the chosen ids (as submit does) gives the same exercise.
        assert_eq!(ready(generate(&m, &cards, &ex.item_ids, seed)), ex);
    }
    assert!(matches!(
        generate_scoped(&m, &cards, &[], 1, Some(&[])),
        Generated::Insufficient { .. }
    ));
}
