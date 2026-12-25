use super::*;
use serde_json::{json, Value};

fn mat(id: i64, ty: &str, title: &str, def: &str, fields: Value) -> Material {
    Material {
        card: CardData {
            id,
            title: title.into(),
            type_key: ty.into(),
            type_label: ty.into(),
            general: [("short_definition".to_string(), def.to_string())].into(),
            type_fields: fields.as_object().cloned().unwrap_or_default(),
            type_field_labels: Default::default(),
            examples: vec![],
            created_at: String::new(),
        },
        examples: vec![],
        met: false,
    }
}

fn year(y: i32) -> Value {
    json!({"date": {"start": {"year": y}, "precision": "year", "certainty": "certain"}})
}

fn events() -> Vec<Material> {
    [
        (1, "Caída de Constantinopla", 1453),
        (2, "Toma de la Bastilla", 1789),
        (3, "Batalla de Maratón", -490),
        (4, "Tratado de Versalles", 1919),
    ]
    .into_iter()
    .map(|(id, t, y)| mat(id, "event", t, &format!("Definición número {id}"), year(y)))
    .collect()
}

fn d(start: i32, precision: DatePrecision, certainty: DateCertainty) -> HistoricalDate {
    let mut d: HistoricalDate = serde_json::from_value(year(start)["date"].clone()).unwrap();
    d.precision = precision;
    d.certainty = certainty;
    d
}

#[test]
fn centuries_skip_year_zero() {
    assert_eq!(
        [1, 100, 101, 1453, 1500, 1501].map(century_of),
        [1, 1, 2, 15, 15, 16]
    );
    assert_eq!([-1, -100, -101, -490].map(century_of), [-1, -1, -2, -5]);
    assert_eq!(century_label(-5), "Siglo V a. C.");
    assert_eq!(century_label(19), "Siglo XIX");
}

#[test]
fn century_options_are_consecutive_and_include_the_right_one() {
    for (y, right) in [(-490, "-5"), (30, "1"), (2001, "21"), (-50, "-1")] {
        let m = mat(1, "event", "X", "Y", year(y));
        for seed in 0..20 {
            let s = century(&m, Phase::Recognise, &mut Rng::new(seed)).unwrap();
            let ids: Vec<i32> = s.options.iter().map(|o| o.id.parse().unwrap()).collect();
            assert_eq!(s.correct, vec![right.to_string()]);
            assert!(ids.contains(&right.parse().unwrap()), "{y} {ids:?}");
            assert_eq!(ids.len(), OPTIONS);
            assert!(
                ids.windows(2).all(|w| w[0] < w[1]) && !ids.contains(&0) && ids[3] <= 21,
                "{ids:?}"
            );
        }
    }
}

#[test]
fn spans_cover_the_precision_and_reject_disputed_dates() {
    use DateCertainty::*;
    use DatePrecision::*;
    assert_eq!(span(&d(1453, Year, Certain)), Some((1453, 1453)));
    assert_eq!(span(&d(1401, Century, Certain)), Some((1401, 1500)));
    assert_eq!(span(&d(-450, Century, Certain)), Some((-500, -401)));
    assert_eq!(span(&d(1924, Decade, Certain)), Some((1920, 1929)));
    assert_eq!(span(&d(1000, Year, Approximate)), Some((990, 1010)));
    assert_eq!(span(&d(1000, Year, Disputed)), None);
}

#[test]
fn chronology_never_mixes_overlapping_dates() {
    let mut pool = events();
    pool.push(mat(5, "event", "El mismo año", "Otra", year(1453)));
    for seed in 0..20 {
        let s = timeline(None, &pool, Phase::Use, &mut Rng::new(seed)).unwrap();
        assert_eq!(s.correct.len(), 4);
        assert!(!(s.correct.contains(&"1".into()) && s.correct.contains(&"5".into())));
        assert_eq!(s.correct[0], "3");
        assert!(s.options.iter().map(|o| &o.id).ne(s.correct.iter()));
    }
    let same = vec![pool[0].clone(), pool[4].clone()];
    assert!(before(&same[0], &same, Phase::Recognise, &mut Rng::new(1)).is_none());
    assert!(timeline(None, &same, Phase::Use, &mut Rng::new(1)).is_none());
}

#[test]
fn matching_board_needs_four_different_meanings() {
    let mut pool = events();
    let t: Vec<&Material> = vec![&pool[0]];
    let s = match_board(&t, &pool, Phase::Recognise, &mut Rng::new(3)).unwrap();
    assert_eq!((s.pairs.len(), s.options.len()), (4, 4));
    assert_eq!(s.pairs[0].item_id, 1, "the targets come first");
    pool[3]
        .card
        .general
        .insert("short_definition".into(), "Definición número 1".into());
    let t: Vec<&Material> = vec![&pool[0]];
    assert!(match_board(&t, &pool, Phase::Recognise, &mut Rng::new(3)).is_none());
}

#[test]
fn descriptions_do_not_reveal_the_title() {
    assert_eq!(
        mask("La Bastilla cayó", "Toma de la Bastilla"),
        "La ____ cayó"
    );
    assert_eq!(mask("Es una anáfora clara", "Anáfora"), "Es una ____ clara");
    assert_eq!(mask("Romanos y romanas", "Roma"), "Romanos y romanas");
    let pool = events();
    let s = who(&pool[1], &pool, Phase::Recognise, &mut Rng::new(1)).unwrap();
    assert!(s.hints.len() >= 2);
    assert!(s.hints.iter().all(|h| !h.contains("Bastilla")));
    assert_eq!(s.correct, vec!["2"]);
}

#[test]
fn true_false_always_teaches_the_real_definition() {
    let pool = events();
    let mut seen = BTreeSet::new();
    for seed in 0..20 {
        let s = true_false(&pool[0], &pool, Phase::Recognise, &mut Rng::new(seed)).unwrap();
        seen.insert(s.correct[0].clone());
        assert_eq!(s.answer, "Definición número 1");
        assert_eq!(s.correct[0] == "true", s.detail == s.answer);
    }
    assert_eq!(seen.len(), 2);
}

#[test]
fn sentences_need_four_to_twelve_words() {
    let mut m = mat(
        1,
        "expression",
        "run into",
        "encontrarse con",
        json!({"spanish_meaning": "encontrarse con"}),
    );
    assert!(dictation(&m, Phase::Recognise).is_none());
    m.examples = vec![
        ("Too short.".into(), String::new()),
        (
            "I ran into Marta at the station.".into(),
            "Me encontré con Marta en la estación.".into(),
        ),
    ];
    let s = dictation(&m, Phase::Recognise).unwrap();
    assert_eq!(s.speak.as_deref(), Some("I ran into Marta at the station."));
    let s = order_words(&m, Phase::Recognise, &mut Rng::new(2)).unwrap();
    let text = |id: &String| s.options.iter().find(|o| &o.id == id).unwrap().text.clone();
    assert_eq!(
        s.correct.iter().map(text).collect::<Vec<_>>().join(" "),
        s.answer
    );
    assert_eq!(s.question, "Me encontré con Marta en la estación.");
}

#[test]
fn translation_goes_both_ways() {
    let m = mat(
        1,
        "expression",
        "run into",
        "",
        json!({"english_text": "run into", "spanish_meaning": "encontrarse con"}),
    );
    let s = translate(&m, Target::Meaning, Phase::Recall).unwrap();
    assert_eq!(
        (s.question.as_str(), s.answer.as_str()),
        ("run into", "encontrarse con")
    );
    let s = translate(&m, Target::Term, Phase::Recall).unwrap();
    assert_eq!(
        (s.question.as_str(), s.answer.as_str()),
        ("encontrarse con", "run into")
    );
    assert_eq!(s.speak, None, "hearing it would give the answer away");
}

#[test]
fn only_real_english_is_heard_or_typed() {
    let card = |ty: &str, text: &str| {
        let mut m = mat(
            9,
            ty,
            text,
            "",
            json!({"english_text": text, "spanish_meaning": "significado"}),
        );
        m.examples = vec![(
            "I work from home on Fridays.".into(),
            "Los viernes trabajo desde casa.".into(),
        )];
        m
    };
    let rule = card("grammar_rule", "Present simple: hábitos");
    assert_eq!(utterance(&rule.card), None);
    assert!(build(Format::Listen, &rule, &events(), &mut Rng::new(1)).is_none());
    assert!(build(Format::Translate, &rule, &events(), &mut Rng::new(1)).is_none());
    assert_eq!(
        card_step(&rule).speak.as_deref(),
        Some("I work from home on Fridays."),
        "a rule is heard in its example"
    );
    let said = |ty, text| utterance(&card(ty, text).card).unwrap();
    assert_eq!(said("common_mistake", "I am agree → I agree"), "I agree");
    assert_eq!(
        said("phrasal_verb", "turn on / turn off"),
        "turn on, turn off"
    );
    let heard = build(
        Format::Listen,
        &card("expression", "in fact"),
        &events(),
        &mut Rng::new(1),
    )
    .unwrap();
    assert_eq!(heard.speak.as_deref(), Some("in fact"));
}

#[test]
fn first_hint_keeps_roman_numerals() {
    let e = events();
    let s = who(&e[2], &e, Phase::Recognise, &mut Rng::new(1)).unwrap();
    assert_eq!(s.hints[0], "event · siglo V a. C.");
}

#[test]
fn clip_keeps_whole_sentences_or_words() {
    assert_eq!(clip("Uno. Dos tres cuatro", 10), "Uno.");
    assert_eq!(clip("palabra larga, otra", 16), "palabra larga…");
}

#[test]
fn catalogue_keys_are_unique() {
    let keys: BTreeSet<_> = CATALOGUE.iter().map(|d| d.key).collect();
    assert_eq!(keys.len(), CATALOGUE.len());
    for d in CATALOGUE {
        assert_eq!(serde_json::to_value(d.format).unwrap(), json!(d.key));
        assert_eq!(Format::parse(d.key), Some(d.format));
    }
}

fn english(id: i64, title: &str, meaning: &str) -> Material {
    mat(
        id,
        "common_mistake",
        title,
        "",
        json!({"english_text": title, "spanish_meaning": meaning}),
    )
}

#[test]
fn cards_that_share_a_meaning_never_compete() {
    let pool = vec![
        english(1, "find out", "enterarse, averiguar"),
        english(2, "discover", "descubrir, averiguar"),
        english(3, "run into", "encontrarse con"),
        english(4, "give up", "rendirse"),
        english(5, "go on", "continuar"),
    ];
    for seed in 0..20 {
        let s = choose_meaning(&pool[0], &pool, Phase::Recall, &mut Rng::new(seed)).unwrap();
        assert!(s.options.iter().all(|o| o.id != "2"), "{s:?}");
        let b = match_board(&[&pool[0]], &pool, Phase::Recognise, &mut Rng::new(seed)).unwrap();
        assert!(b.pairs.iter().all(|p| p.item_id != 2), "{b:?}");
    }
}

#[test]
fn a_correction_asks_for_the_right_form_only() {
    let m = english(1, "I am agree → I agree", "Estoy de acuerdo");
    let s = fix(&m, Phase::Recall).unwrap();
    assert_eq!(
        (s.question.as_str(), s.answer.as_str()),
        ("I am agree", "I agree")
    );
    assert_eq!(s.accepted, ["I agree"]);
    let s = translate(&m, Target::Meaning, Phase::Recall).unwrap();
    assert_eq!(s.question, "I agree");
    let s = translate(&m, Target::Term, Phase::Recall).unwrap();
    assert!(s.accepted.iter().all(|a| a == "I agree"), "{s:?}");
    assert!(fix(&english(2, "actually", "en realidad"), Phase::Recall).is_none());
}

#[test]
fn a_century_is_only_asked_when_the_card_leaves_no_doubt() {
    let ask = |title: &str, def: &str, date: Value| {
        century(
            &mat(1, "event", title, def, date),
            Phase::Recognise,
            &mut Rng::new(1),
        )
    };
    let about = |y: i32| json!({"date": {"start": {"year": y}, "precision": "year", "certainty": "approximate"}});
    assert!(ask("Fundación", "Def", about(1450)).is_some());
    assert!(
        ask("Fundación", "Def", about(1495)).is_none(),
        "1485 or 1505"
    );
    assert!(ask("Revoluciones de 1848", "Def", year(1848)).is_none());
    assert!(ask("Renacimiento del siglo XII", "Def", year(1150)).is_none());
    assert!(ask("Siglo de Oro", "Def", year(1610)).is_some());
    let s = ask("Paz de Westfalia", "Tratados de 1648.", year(1648)).unwrap();
    assert_eq!(s.detail, "", "the description would say it");
}

#[test]
fn a_timeline_is_not_asked_about_a_card_without_a_clear_date() {
    let mut pool = events();
    let mut doubtful = year(1500);
    doubtful["date"]["certainty"] = json!("disputed");
    pool.push(mat(5, "event", "Fecha discutida", "Otra", doubtful));
    assert!(timeline(Some(&pool[4]), &pool, Phase::Recall, &mut Rng::new(1)).is_none());
    let s = timeline(Some(&pool[1]), &pool, Phase::Recall, &mut Rng::new(1)).unwrap();
    assert!(s.item_ids.contains(&2));
}

#[test]
fn a_joke_asks_for_its_technique_and_a_debate_topic_has_no_example_to_guess() {
    let joke = |id: i64, title: &str, technique: &str| {
        let mut m = mat(
            id,
            "joke",
            title,
            &format!("Chiste {id}"),
            json!({"technique": technique}),
        );
        m.examples = vec![(format!("El remate de {title}."), String::new())];
        m
    };
    let pool = vec![
        joke(1, "La dieta", "Regla de tres"),
        joke(2, "El piso", "Exageración"),
        joke(3, "El coche", "Exageración"),
        joke(4, "El GPS", "Personificación"),
        joke(5, "La cita", "Doble sentido"),
    ];
    for seed in 1..10 {
        let s = build(Format::Technique, &pool[1], &pool, &mut Rng::new(seed)).unwrap();
        assert_eq!(s.question, "El remate de El piso.");
        assert_eq!(s.answer, "Exageración");
        let mut texts: Vec<&str> = s.options.iter().map(|o| o.text.as_str()).collect();
        texts.sort_unstable();
        assert_eq!(
            texts,
            [
                "Doble sentido",
                "Exageración",
                "Personificación",
                "Regla de tres"
            ]
        );
        let right = s.options.iter().find(|o| o.id == s.correct[0]).unwrap();
        assert_eq!(right.text, "Exageración");
    }
    let mut topics: Vec<Material> = (1..6)
        .map(|i| {
            mat(
                i,
                "debate_topic",
                &format!("Tema {i}"),
                &format!("Def {i}"),
                json!({}),
            )
        })
        .collect();
    topics[0].examples = vec![("Caso útil.".into(), String::new())];
    assert!(build(Format::Device, &topics[0], &topics, &mut Rng::new(1)).is_none());
}

#[test]
fn wrong_options_come_from_close_cards_of_the_path() {
    let pool: Vec<Material> = (0..60)
        .map(|i| {
            mat(
                i,
                "event",
                &format!("Hecho {i}"),
                &format!("Definición {i}"),
                year(1000 + i as i32),
            )
        })
        .collect();
    for seed in 0..10 {
        let s = choose_meaning(&pool[50], &pool, Phase::Recognise, &mut Rng::new(seed)).unwrap();
        assert!(
            s.options
                .iter()
                .all(|o| o.id.parse::<i64>().unwrap() >= 50 - NEAR as i64),
            "{:?}",
            s.options
        );
        let b = match_board(&[&pool[5]], &pool, Phase::Recognise, &mut Rng::new(seed)).unwrap();
        assert!(b.item_ids.iter().all(|id| *id <= 5 + NEAR as i64));
    }
}

#[test]
fn a_timeline_prefers_what_the_user_already_knows() {
    let mut pool: Vec<Material> = (0..40)
        .map(|i| {
            mat(
                i,
                "event",
                &format!("Hecho {i}"),
                &format!("Definición {i}"),
                year(1000 + 10 * i as i32),
            )
        })
        .collect();
    for i in [3, 9, 20, 31, 38] {
        pool[i].met = true;
    }
    for seed in 0..10 {
        let s = timeline(Some(&pool[9]), &pool, Phase::Use, &mut Rng::new(seed)).unwrap();
        assert_eq!(s.item_ids.len(), PAIRS);
        assert!(s.item_ids.iter().all(|id| pool[*id as usize].met));
        let s = before(&pool[9], &pool, Phase::Recognise, &mut Rng::new(seed)).unwrap();
        assert!(s.item_ids.iter().all(|id| pool[*id as usize].met));
    }
}
