use super::*;
use KnowledgeState::*;

fn ask(id: i64, item: i64, state: KnowledgeState) -> Ask {
    Ask {
        prompt_id: id,
        item_id: item,
        state,
        est_seconds: 20,
    }
}

fn fresh(n: i64) -> Vec<Fresh> {
    (0..n)
        .map(|i| Fresh {
            item_id: 100 + i,
            recognition: Some(ask(1000 + 2 * i, 100 + i, Recognition)),
            meaning: Some(ask(1001 + 2 * i, 100 + i, MeaningRecall)),
        })
        .collect()
}

fn room(new_room: usize) -> Available {
    Available {
        new_room,
        ..Default::default()
    }
}

#[test]
fn sizes_and_default() {
    assert_eq!([5, 10, 12, 20, 45].map(new_cards_for), [2, 2, 4, 5, 5]);
    assert_eq!([5, 8, 15, 60].map(default_minutes), [5, 5, 12, 20]);
}

#[test]
fn a_session_mixes_new_cards_and_reviews_that_fit() {
    let a = Available {
        fresh: fresh(8),
        due: (0..40).map(|i| ask(i, i, MeaningRecall)).collect(),
        ..room(10)
    };
    let s = select(12, &a);
    assert_eq!(s.fresh.len(), 4);
    assert!(s.reviews > 5 && s.reviews == s.asks.len());
    let secs: u32 = s.asks.iter().map(|x| x.est_seconds).sum::<u32>() + 4 * 65 + USE_SECS;
    assert!(secs <= 12 * 60);
}

#[test]
fn new_questions_respect_the_daily_room() {
    // Room for three questions: two cards, the second one without the recognition question.
    let a = Available {
        fresh: fresh(8),
        ..room(3)
    };
    let s = select(20, &a);
    assert_eq!(s.fresh.len(), 2);
    assert!(s.fresh[0].recognition.is_some() && s.fresh[1].recognition.is_none());
    assert!(select(
        20,
        &Available {
            fresh: fresh(8),
            ..room(0)
        }
    )
    .fresh
    .is_empty());
    let paused = Available {
        fresh: fresh(8),
        new_paused: true,
        ..room(10)
    };
    assert!(select(20, &paused).fresh.is_empty());
}

#[test]
fn started_cards_get_their_deeper_questions() {
    let a = Available {
        fresh: fresh(8),
        deeper: (0..8).map(|i| ask(i, i, FormRecall)).collect(),
        ..room(10)
    };
    let s = select(20, &a);
    let new: usize = s.asks.len()
        + s.fresh
            .iter()
            .map(|f| usize::from(f.recognition.is_some()) + 1)
            .sum::<usize>();
    assert!(
        new <= 10 && !s.asks.is_empty() && !s.fresh.is_empty(),
        "{new}"
    );
    // Without new cards, the whole room goes to them.
    let s = select(20, &Available { fresh: vec![], ..a });
    assert_eq!(s.asks.len(), 8);
}

#[test]
fn at_most_two_different_questions_per_card() {
    let a = Available {
        due: vec![
            ask(1, 1, Recognition),
            ask(2, 1, Recognition),
            ask(3, 1, MeaningRecall),
            ask(4, 1, FormRecall),
        ],
        ..room(10)
    };
    let ids: Vec<i64> = select(12, &a).asks.iter().map(|x| x.prompt_id).collect();
    assert_eq!(ids, vec![1, 3]);
}

#[test]
fn free_practice_asks_known_cards_once_and_fits() {
    let known: Vec<Ask> = (0..40).map(|i| ask(i, i / 2, MeaningRecall)).collect();
    let s = free_practice(5, &known, false, 3);
    assert!(s.unscored && s.fresh.is_empty() && s.reviews == 0);
    assert_eq!(s.asks.len(), ((5 * 60 - USE_SECS) / 20) as usize);
    let items: BTreeSet<i64> = s.asks.iter().map(|a| a.item_id).collect();
    assert_eq!(items.len(), s.asks.len());
    assert_eq!(s, free_practice(5, &known, false, 3));
    assert!(free_practice(5, &[], false, 3).asks.is_empty());
}

#[test]
fn spread_avoids_repeating_a_card() {
    let out = spread(vec![1, 1, 1, 2, 3], |x| *x);
    assert!(out.windows(2).all(|w| w[0] != w[1]), "{out:?}");
    let out = spread(vec![2, 3, 1, 1], |x| *x);
    assert!(out.windows(2).all(|w| w[0] != w[1]), "{out:?}");
    assert_eq!(spread(vec![7, 7], |x| *x), vec![7, 7]);
}

fn material(id: i64, ty: &str, title: &str, fields: Value) -> Material {
    Material {
        card: crate::domain::exercise::CardData {
            id,
            title: title.into(),
            type_key: ty.into(),
            type_label: ty.into(),
            general: [(
                "short_definition".to_string(),
                format!("Definición de {title}"),
            )]
            .into(),
            type_fields: fields.as_object().cloned().unwrap_or_default(),
            type_field_labels: Default::default(),
            examples: vec![],
            created_at: String::new(),
        },
        examples: vec![],
        met: false,
    }
}

fn prompt(id: i64, state: KnowledgeState, question_type: QuestionType) -> PromptInfo {
    PromptInfo {
        id,
        item_id: id,
        state,
        question_type,
        from_template: true,
        user_edited: false,
        prompt: "¿A qué se refiere «Definición de Falacia»?".into(),
        answer: "Falacia".into(),
        options: vec![],
        context: serde_json::json!({}),
    }
}

#[test]
fn only_english_is_asked_to_be_typed_in_english() {
    let pool = vec![
        material(1, "fallacy", "Falacia", serde_json::json!({})),
        material(
            2,
            "expression",
            "in fact",
            serde_json::json!({"english_text": "in fact", "spanish_meaning": "de hecho"}),
        ),
    ];
    let s = ask_step(
        &prompt(1, FormRecall, QuestionType::ReverseRecall),
        &pool,
        &mut Rng::new(1),
    )
    .unwrap();
    assert_eq!((s.format, s.answer.as_str()), (Format::Recall, "Falacia"));
    assert!(!s.question.contains("Falacia"), "{}", s.question);
    let s = ask_step(
        &prompt(2, FormRecall, QuestionType::ReverseRecall),
        &pool,
        &mut Rng::new(1),
    )
    .unwrap();
    assert_eq!(
        (s.format, s.target),
        (Format::Translate, Some(Target::Term))
    );
}

#[test]
fn a_timeline_question_names_its_facts_or_places_its_own() {
    let year = |y: i32, certainty: &str| serde_json::json!({"date": {"start": {"year": y}, "precision": "year", "certainty": certainty}});
    let pool = vec![
        material(1, "event", "Uno", year(1200, "certain")),
        material(2, "event", "Dos", year(1400, "certain")),
        material(3, "event", "Tres", year(1600, "certain")),
        material(4, "event", "Cuatro", year(1500, "disputed")),
    ];
    let mut p = prompt(2, ContextualUse, QuestionType::TimelineReconstruction);
    let s = ask_step(&p, &pool, &mut Rng::new(1)).unwrap();
    assert_eq!((s.format, s.item_ids[0]), (Format::Timeline, 2));
    p.id = 4;
    p.item_id = 4;
    p.context = serde_json::json!({"items": [{"title": "Uno"}, {"title": "Cuatro"}]});
    let s = ask_step(&p, &pool, &mut Rng::new(1)).unwrap();
    assert_eq!(
        (s.format, s.detail.as_str()),
        (Format::Recall, "Cuatro · Uno")
    );
}

#[test]
fn new_questions_of_other_days_take_turns_by_kind() {
    let kinds = |v: Vec<Ask>| v.iter().map(|a| (a.state, a.item_id)).collect::<Vec<_>>();
    let out = take_turns(vec![
        ask(3, 3, MeaningRecall),
        ask(1, 1, MeaningRecall),
        ask(2, 2, MeaningRecall),
        ask(4, 2, ContextualUse),
        ask(5, 1, FormRecall),
    ]);
    assert_eq!(
        kinds(out),
        vec![
            (MeaningRecall, 1),
            (FormRecall, 1),
            (ContextualUse, 2),
            (MeaningRecall, 2),
            (MeaningRecall, 3)
        ]
    );
}

#[test]
fn the_minute_uses_what_the_session_taught() {
    let none = serde_json::json!({});
    let mut pool = vec![
        material(1, "debate_topic", "¿Votar?", none.clone()),
        material(2, "technique", "Anáfora", none.clone()),
        material(3, "technique", "Eco", none.clone()),
    ];
    let yes = |_: &str, _: &str| true;
    for seed in 0..6 {
        // A device of the session and an everyday thesis.
        let s = minute_step(&[&pool[2]], &pool, &yes, &mut Rng::new(seed));
        assert_eq!(s.item_ids, vec![3]);
        assert!(s.detail.starts_with("Prueba «Eco»"), "{}", s.detail);
        assert!(ef::THESES.contains(&s.question.as_str()));
        // A debate topic is what is argued, never the support.
        let s = minute_step(&[&pool[0]], &pool, &yes, &mut Rng::new(seed));
        assert_eq!(s.question, "¿Votar?");
        assert!(!s.detail.contains("Votar"), "{}", s.detail);
    }
    // Without one in the session, a known one goes before the rest.
    pool[1].met = true;
    for seed in 0..6 {
        let s = minute_step(&[], &pool, &yes, &mut Rng::new(seed));
        assert_eq!(s.item_ids, vec![2]);
    }
}

#[test]
fn speaking_takes_its_time_from_the_questions() {
    let due: Vec<Ask> = (0..60).map(|i| ask(i, i, MeaningRecall)).collect();
    for minutes in [5, 12, 20] {
        let asks = |speaks| {
            let a = Available {
                due: due.clone(),
                speaks,
                ..room(0)
            };
            select(minutes, &a).asks
        };
        assert!(asks(true).len() < asks(false).len(), "{minutes}");
        assert!(!asks(true).is_empty());
    }
    assert_eq!([5, 12, 20].map(speaking_seconds), [45, 75, 90]);
}

#[test]
fn from_b1_whole_sentences_are_said_and_not_ordered() {
    for audio in [true, false] {
        let formats = warm_ups("english", audio, true);
        assert!(formats.contains(&Format::Say) && !formats.contains(&Format::OrderWords));
        assert!(warm_ups("english", audio, false).contains(&Format::OrderWords));
    }
}
