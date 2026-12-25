use serde_json::{json, Map, Value};

use super::*;

fn card(id: i64, type_key: &str, title: &str) -> CardData {
    CardData {
        id,
        title: title.into(),
        type_key: type_key.into(),
        ..Default::default()
    }
}

fn with_general(mut c: CardData, key: &str, v: &str) -> CardData {
    c.general.insert(key.into(), v.into());
    c
}

fn with_type_field(mut c: CardData, key: &str, v: Value) -> CardData {
    let mut m: Map<String, Value> = c.type_fields.clone();
    m.insert(key.into(), v);
    c.type_fields = m;
    c
}

fn tpl(key: &str, domain: Option<&str>, state: KnowledgeState, qt: QuestionType) -> Template {
    Template {
        key: key.into(),
        domain_id: domain.map(Into::into),
        card_type_keys: None,
        state,
        question_type: qt,
        pattern: "¿Qué significa «{title}»?".into(),
        answer_refs: vec!["t.spanish_meaning".into(), "short_definition".into()],
        requires: vec![],
        scheduler: state.default_scheduler(),
    }
}

fn english_templates() -> Vec<Template> {
    let mut meaning = tpl(
        "en_meaning",
        Some("english"),
        KnowledgeState::MeaningRecall,
        QuestionType::ShortAnswer,
    );
    meaning.requires = vec!["t.spanish_meaning|short_definition".into()];
    let mut form = tpl(
        "en_form",
        Some("english"),
        KnowledgeState::FormRecall,
        QuestionType::ReverseRecall,
    );
    form.pattern = "¿Cómo se dice «{t.spanish_meaning|short_definition}» en inglés?".into();
    form.answer_refs = vec!["title".into()];
    form.requires = vec!["t.spanish_meaning|short_definition".into()];
    let mut cloze = tpl(
        "en_cloze",
        Some("english"),
        KnowledgeState::ContextualUse,
        QuestionType::Cloze,
    );
    cloze.pattern = "Completa la frase".into();
    cloze.answer_refs = vec!["title".into()];
    cloze.requires = vec!["@cloze".into()];
    let mut choice = tpl(
        "en_choice",
        Some("english"),
        KnowledgeState::Recognition,
        QuestionType::MultipleChoice,
    );
    choice.requires = vec![
        "t.spanish_meaning|short_definition".into(),
        "@distractors:3".into(),
    ];
    let spoken = tpl(
        "en_spoken",
        Some("english"),
        KnowledgeState::SpokenProduction,
        QuestionType::ExampleCreation,
    );
    vec![meaning, form, cloze, choice, spoken]
}

fn expression() -> CardData {
    let c = card(1, "expression", "to make ends meet");
    with_type_field(c, "spanish_meaning", json!("llegar a fin de mes"))
}

fn keys(g: &[Generated]) -> Vec<(&str, bool)> {
    g.iter()
        .map(|x| (x.template_key.as_str(), x.draft.is_some()))
        .collect()
}

#[test]
fn schedulers_by_state() {
    for s in KnowledgeState::ALL {
        let expect = match s {
            KnowledgeState::WrittenProduction | KnowledgeState::SpokenProduction => {
                Scheduler::Skill
            }
            KnowledgeState::DelayedApplication => Scheduler::None,
            _ => Scheduler::Fsrs,
        };
        assert_eq!(s.default_scheduler(), expect, "{s:?}");
        assert!(scheduler_allowed(s, expect));
        assert!(scheduler_allowed(s, Scheduler::Skill));
        assert!(scheduler_allowed(s, Scheduler::None));
    }
}

#[test]
fn production_and_application_never_use_fsrs() {
    for s in [
        KnowledgeState::WrittenProduction,
        KnowledgeState::SpokenProduction,
        KnowledgeState::DelayedApplication,
    ] {
        assert!(!scheduler_allowed(s, Scheduler::Fsrs));
        assert!(scheduler_problem(s, Scheduler::Fsrs).is_some());
    }
    assert!(scheduler_problem(KnowledgeState::FormRecall, Scheduler::Fsrs).is_none());
}

#[test]
fn enums_round_trip() {
    for s in KnowledgeState::ALL {
        assert_eq!(KnowledgeState::parse(s.as_str()), Some(s));
    }
    for q in QuestionType::ALL {
        assert_eq!(QuestionType::parse(q.as_str()), Some(q));
    }
    assert_eq!(KnowledgeState::ALL.len(), 7);
    assert_eq!(QuestionType::ALL.len(), 10);
}

#[test]
fn four_prompts_for_an_expression() {
    let c = expression();
    let mut with_example = c.clone();
    with_example.examples = vec!["I work two jobs to make ends meet.".into()];
    let all = vec![with_example.clone()];
    let g = generate(&with_example, "english", &all, &[], &english_templates());
    let drafts: Vec<&PromptDraft> = g.iter().filter_map(|x| x.draft.as_ref()).collect();
    let states: Vec<_> = drafts.iter().map(|d| d.state).collect();
    assert!(states.contains(&KnowledgeState::MeaningRecall));
    assert!(states.contains(&KnowledgeState::FormRecall));
    assert!(states.contains(&KnowledgeState::ContextualUse));
    assert!(states.contains(&KnowledgeState::SpokenProduction));
    let form = drafts
        .iter()
        .find(|d| d.state == KnowledgeState::FormRecall)
        .unwrap();
    assert_eq!(
        form.prompt,
        "¿Cómo se dice «llegar a fin de mes» en inglés?"
    );
    assert_eq!(form.answer, "to make ends meet");
    let cloze = drafts
        .iter()
        .find(|d| d.question_type == QuestionType::Cloze)
        .unwrap();
    assert_eq!(cloze.prompt, "Completa la frase: I work two jobs ____.");
    assert_eq!(cloze.answer, "to make ends meet");
    let spoken = drafts
        .iter()
        .find(|d| d.state == KnowledgeState::SpokenProduction)
        .unwrap();
    assert_eq!(spoken.scheduler, Scheduler::Skill);
}

#[test]
fn cloze_only_when_an_example_contains_the_title() {
    let c = expression();
    let t = english_templates();
    let g = generate(&c, "english", std::slice::from_ref(&c), &[], &t);
    assert!(keys(&g).contains(&("en_cloze", false)), "sin ejemplos");
    let mut c2 = c.clone();
    c2.examples = vec![
        "Money is tight.".into(),
        "They struggle to make both ends meet.".into(),
    ];
    let g = generate(&c2, "english", std::slice::from_ref(&c2), &[], &t);
    assert!(
        keys(&g).contains(&("en_cloze", false)),
        "ninguna frase contiene el título completo"
    );
    c2.examples.push("It is hard to make ends meet.".into());
    let g = generate(&c2, "english", std::slice::from_ref(&c2), &[], &t);
    assert!(keys(&g).contains(&("en_cloze", true)));
}

#[test]
fn multiple_choice_needs_three_distractors() {
    let t = english_templates();
    let me = expression();
    let peer = |id: i64, title: &str, m: &str| {
        with_type_field(card(id, "expression", title), "spanish_meaning", json!(m))
    };
    let mut all = vec![
        me.clone(),
        peer(2, "break the ice", "romper el hielo"),
        peer(3, "piece of cake", "pan comido"),
    ];
    let g = generate(&me, "english", &all, &[], &t);
    assert!(
        keys(&g).contains(&("en_choice", false)),
        "solo 2 candidatas"
    );
    all.push(peer(4, "spill the beans", "irse de la lengua"));
    let g = generate(&me, "english", &all, &[], &t);
    let d = g
        .iter()
        .find(|x| x.template_key == "en_choice")
        .unwrap()
        .draft
        .as_ref()
        .unwrap();
    assert_eq!(d.options.len(), 4);
    assert!(d.options.contains(&"llegar a fin de mes".to_string()));
    assert_eq!(d.answer, "llegar a fin de mes");
    // Determinista.
    let g2 = generate(&me, "english", &all, &[], &t);
    assert_eq!(g, g2);
}

#[test]
fn generic_templates_for_custom_domains() {
    let mut free = tpl(
        "gen_free_recall",
        None,
        KnowledgeState::MeaningRecall,
        QuestionType::FreeRecall,
    );
    free.pattern = "¿Qué es «{title}»?".into();
    free.answer_refs = vec!["short_definition".into()];
    free.requires = vec!["short_definition".into()];
    let mut rev = tpl(
        "gen_reverse_recall",
        None,
        KnowledgeState::FormRecall,
        QuestionType::ReverseRecall,
    );
    rev.pattern = "¿Qué término se describe así: «{short_definition}»?".into();
    rev.answer_refs = vec!["title".into()];
    rev.requires = vec!["short_definition".into()];
    let mut all_t = english_templates();
    all_t.extend([free, rev]);
    let c = with_general(
        card(9, "concept", "Dasein"),
        "short_definition",
        "Ser-ahí, la existencia humana",
    );
    let g = generate(&c, "filosofia", std::slice::from_ref(&c), &[], &all_t);
    assert_eq!(
        keys(&g),
        vec![("gen_free_recall", true), ("gen_reverse_recall", true)]
    );
    // Sin definición: ninguna.
    let c = card(9, "concept", "Dasein");
    let g = generate(&c, "filosofia", std::slice::from_ref(&c), &[], &all_t);
    assert!(g.iter().all(|x| x.draft.is_none()));
}

fn date(year: i32) -> Value {
    json!({"start": {"year": year}, "precision": "year", "certainty": "certain"})
}

#[test]
fn timeline_and_comparison_for_history() {
    let mut timeline = tpl(
        "hi_timeline",
        Some("history"),
        KnowledgeState::ContextualUse,
        QuestionType::TimelineReconstruction,
    );
    timeline.pattern = "Ordena cronológicamente estos hechos".into();
    timeline.answer_refs = vec![];
    timeline.requires = vec!["t.date".into(), "@timeline_peers:2".into()];
    let mut compare = tpl(
        "hi_compare",
        Some("history"),
        KnowledgeState::ContextualUse,
        QuestionType::Comparison,
    );
    compare.pattern = "Compara «{title}» con «{related}»".into();
    compare.answer_refs = vec!["short_definition".into()];
    compare.requires = vec!["@related:1".into()];
    let t = vec![timeline, compare];
    let ev = |id: i64, title: &str, year: i32| {
        with_type_field(card(id, "event", title), "date", date(year))
    };
    let rubicon = ev(1, "Cruce del Rubicón", -49);
    let idus = ev(2, "Idus de marzo", -44);
    let actium = ev(3, "Batalla de Accio", -31);
    let all = vec![rubicon.clone(), idus.clone(), actium.clone()];
    let g = generate(&rubicon, "history", &all, &[2], &t);
    let tl = g
        .iter()
        .find(|x| x.template_key == "hi_timeline")
        .unwrap()
        .draft
        .as_ref()
        .unwrap();
    let ids: Vec<i64> = tl.context["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_i64().unwrap())
        .collect();
    assert_eq!(ids, vec![1, 2, 3]);
    assert!(tl
        .answer
        .starts_with("Cruce del Rubicón (49 a.C.) → Idus de marzo"));
    let cmp = g
        .iter()
        .find(|x| x.template_key == "hi_compare")
        .unwrap()
        .draft
        .as_ref()
        .unwrap();
    assert_eq!(
        cmp.prompt,
        "Compara «Cruce del Rubicón» con «Idus de marzo»"
    );
    // Sin fecha o sin suficientes pares: nada.
    let undated = card(5, "event", "Sin fecha");
    let g = generate(&undated, "history", &all, &[], &t);
    assert!(g.iter().all(|x| x.draft.is_none()));
    let g = generate(&rubicon, "history", &all[..2], &[], &t);
    assert!(keys(&g).contains(&("hi_timeline", false)));
}

#[test]
fn domain_templates_replace_generic_ones() {
    let t = vec![
        tpl(
            "gen",
            None,
            KnowledgeState::MeaningRecall,
            QuestionType::FreeRecall,
        ),
        tpl(
            "en_a",
            Some("english"),
            KnowledgeState::MeaningRecall,
            QuestionType::ShortAnswer,
        ),
    ];
    let k = |d: &str| {
        select_templates(&t, d, "x")
            .iter()
            .map(|t| t.key.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(k("english"), vec!["en_a"]);
    assert_eq!(k("filosofia"), vec!["gen"]);
}

#[test]
fn an_answer_never_repeats_the_title_that_the_question_already_says() {
    let mut explain = tpl(
        "hu_explain",
        Some("humor"),
        KnowledgeState::MeaningRecall,
        QuestionType::Explanation,
    );
    explain.pattern = "Explica por qué funciona «{title}»".into();
    explain.answer_refs = vec!["t.technique".into(), "short_definition".into()];
    let answer = |technique: &str| {
        let c = with_type_field(
            with_general(
                card(1, "technique", "Regla de tres"),
                "short_definition",
                "Dos normales y una sorpresa.",
            ),
            "technique",
            json!(technique),
        );
        let g = generate(
            &c,
            "humor",
            std::slice::from_ref(&c),
            &[],
            std::slice::from_ref(&explain),
        );
        g[0].draft.as_ref().unwrap().answer.clone()
    };
    assert_eq!(answer("regla de tres"), "Dos normales y una sorpresa.");
    assert_eq!(answer("Misdirection"), "Misdirection");
}

#[test]
fn the_generic_question_fits_the_card_type() {
    let ask = |key: &str, domain: &str, ty: &str| {
        let mut t = tpl(
            key,
            Some(domain),
            KnowledgeState::MeaningRecall,
            QuestionType::ShortAnswer,
        );
        t.pattern = "Explica por qué funciona «{title}»".into();
        t.answer_refs = vec!["short_definition".into()];
        let c = with_general(card(1, ty, "X"), "short_definition", "Algo.");
        let g = generate(&c, domain, std::slice::from_ref(&c), &[], &[t]);
        g[0].draft.as_ref().unwrap().prompt.clone()
    };
    assert_eq!(ask("hi_short", "history", "person"), "¿Quién fue «X»?");
    assert_eq!(ask("hi_short", "history", "concept"), "¿Qué es «X»?");
    assert_eq!(ask("hi_short", "history", "event"), "¿Qué fue «X»?");
    assert_eq!(
        ask("hu_explain", "humor", "idea"),
        "Explica «X» con tus palabras"
    );
    assert_eq!(
        ask("hu_explain", "humor", "technique"),
        "Explica por qué funciona «X»"
    );
}
