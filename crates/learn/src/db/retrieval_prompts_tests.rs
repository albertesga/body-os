use rusqlite_migration::{Migrations, M};
use serde_json::{json, Value};

use super::*;
use crate::db::{self, knowledge as kn, migrations};
use crate::domain::knowledge::{ExampleInput, ExampleKind, ItemInput, QuestionInput, QuestionKind};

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

fn input(conn: &Connection, domain: &str, key: &str, title: &str, fields: Value) -> ItemInput {
    ItemInput {
        title: title.into(),
        domain_id: domain.into(),
        card_type_id: type_id(conn, domain, key),
        type_fields: fields.as_object().cloned().unwrap_or_default(),
        ..Default::default()
    }
}

fn add(conn: &mut Connection, i: &ItemInput) -> i64 {
    kn::create_item(conn, i).unwrap().id
}

fn states(conn: &Connection, id: i64) -> Vec<(String, String, String)> {
    list_prompts(conn, id, false)
        .unwrap()
        .into_iter()
        .map(|p| {
            (
                p.template_key.unwrap_or_default(),
                p.knowledge_state.as_str().to_string(),
                p.scheduler.as_str().to_string(),
            )
        })
        .collect()
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn expression(conn: &Connection) -> ItemInput {
    let mut i = input(
        conn,
        "english",
        "expression",
        "to make ends meet",
        json!({"spanish_meaning": "llegar a fin de mes"}),
    );
    i.examples = vec![ExampleInput {
        id: None,
        kind: ExampleKind::Sentence,
        text: "I work two jobs to make ends meet.".into(),
        translation: String::new(),
    }];
    i
}

#[test]
fn expression_gets_prompts_in_distinct_states() {
    let mut conn = fresh();
    let i = expression(&conn);
    let id = add(&mut conn, &i);
    let got = states(&conn, id);
    let has = |key: &str, state: &str, sched: &str| {
        assert!(
            got.contains(&(key.into(), state.into(), sched.into())),
            "falta {key}: {got:?}"
        );
    };
    has("en_meaning", "meaning_recall", "fsrs");
    has("en_form", "form_recall", "fsrs");
    has("en_cloze", "contextual_use", "fsrs");
    has("en_written", "written_production", "skill");
    has("en_spoken", "spoken_production", "skill");
    has("en_applied", "delayed_application", "none");
    // Sin otras expresiones no hay opción múltiple.
    assert!(!got.iter().any(|g| g.0 == "en_choice"));
    let form = list_prompts(&conn, id, false)
        .unwrap()
        .into_iter()
        .find(|p| p.template_key.as_deref() == Some("en_form"))
        .unwrap();
    assert_eq!(
        form.prompt,
        "¿Cómo se dice «llegar a fin de mes» en inglés?"
    );
    assert_eq!(form.answer, "to make ends meet");
    assert_eq!(form.origin, "template");
}

#[test]
fn generation_is_idempotent_and_follows_the_card() {
    let mut conn = fresh();
    let i = expression(&conn);
    let id = add(&mut conn, &i);
    let before = count(&conn, "SELECT count(*) FROM retrieval_prompt");
    regenerate(&mut conn, id).unwrap();
    regenerate(&mut conn, id).unwrap();
    assert_eq!(
        count(&conn, "SELECT count(*) FROM retrieval_prompt"),
        before
    );

    // Editing the card updates untouched prompts.
    let detail = kn::get_item(&conn, id).unwrap();
    let mut content = detail.content.clone();
    content
        .type_fields
        .insert("spanish_meaning".into(), json!("sobrevivir con poco"));
    kn::update_item(&mut conn, id, detail.current_version, &content).unwrap();
    let form = list_prompts(&conn, id, false)
        .unwrap()
        .into_iter()
        .find(|p| p.template_key.as_deref() == Some("en_form"))
        .unwrap();
    assert_eq!(
        form.prompt,
        "¿Cómo se dice «sobrevivir con poco» en inglés?"
    );
    assert_eq!(
        count(&conn, "SELECT count(*) FROM retrieval_prompt"),
        before
    );
}

#[test]
fn user_edits_and_archives_are_respected() {
    let mut conn = fresh();
    let i = expression(&conn);
    let id = add(&mut conn, &i);
    let meaning = list_prompts(&conn, id, false)
        .unwrap()
        .into_iter()
        .find(|p| p.template_key.as_deref() == Some("en_meaning"))
        .unwrap();
    update_prompt(
        &mut conn,
        meaning.id,
        &PromptInput {
            knowledge_state: KnowledgeState::MeaningRecall,
            question_type: QuestionType::ShortAnswer,
            prompt: "Mi enunciado".into(),
            answer: "mi respuesta".into(),
            options: vec![],
            scheduler: None,
        },
    )
    .unwrap();
    let spoken = list_prompts(&conn, id, false)
        .unwrap()
        .into_iter()
        .find(|p| p.template_key.as_deref() == Some("en_spoken"))
        .unwrap();
    archive_prompt(&mut conn, spoken.id).unwrap();

    let detail = kn::get_item(&conn, id).unwrap();
    let mut content = detail.content.clone();
    content
        .type_fields
        .insert("spanish_meaning".into(), json!("otra cosa"));
    kn::update_item(&mut conn, id, detail.current_version, &content).unwrap();

    let now = list_prompts(&conn, id, false).unwrap();
    let m = now
        .iter()
        .find(|p| p.template_key.as_deref() == Some("en_meaning"))
        .unwrap();
    assert_eq!(m.prompt, "Mi enunciado");
    assert!(m.user_edited);
    assert!(
        !now.iter()
            .any(|p| p.template_key.as_deref() == Some("en_spoken")),
        "no se revive"
    );
    // El historial sigue disponible.
    let all = list_prompts(&conn, id, true).unwrap();
    assert!(all
        .iter()
        .any(|p| p.id == spoken.id && p.archived_at.is_some()));
}

#[test]
fn prompt_needs_review_when_data_disappears_without_losing_history() {
    let mut conn = fresh();
    let i = expression(&conn);
    let id = add(&mut conn, &i);
    let detail = kn::get_item(&conn, id).unwrap();
    let mut content = detail.content.clone();
    content.examples.clear();
    kn::update_item(&mut conn, id, detail.current_version, &content).unwrap();
    let cloze = list_prompts(&conn, id, false)
        .unwrap()
        .into_iter()
        .find(|p| p.template_key.as_deref() == Some("en_cloze"))
        .unwrap();
    assert!(cloze.needs_review);
    // Vuelve a tener ejemplo: se limpia la marca.
    let detail = kn::get_item(&conn, id).unwrap();
    let mut content = detail.content.clone();
    content.examples = expression(&conn).examples;
    kn::update_item(&mut conn, id, detail.current_version, &content).unwrap();
    let cloze = get_prompt(&conn, cloze.id).unwrap();
    assert!(!cloze.needs_review);
}

#[test]
fn cloze_appears_only_with_an_example_containing_the_expression() {
    let mut conn = fresh();
    let mut i = expression(&conn);
    i.examples.clear();
    let id = add(&mut conn, &i);
    assert!(!states(&conn, id).iter().any(|s| s.0 == "en_cloze"));
    let detail = kn::get_item(&conn, id).unwrap();
    let mut content = detail.content.clone();
    content.examples = expression(&conn).examples;
    kn::update_item(&mut conn, id, detail.current_version, &content).unwrap();
    assert!(states(&conn, id).iter().any(|s| s.0 == "en_cloze"));
}

#[test]
fn multiple_choice_with_three_peers() {
    let mut conn = fresh();
    for (t, m) in [
        ("break the ice", "romper el hielo"),
        ("piece of cake", "pan comido"),
        ("spill the beans", "irse de la lengua"),
    ] {
        let i = input(
            &conn,
            "english",
            "expression",
            t,
            json!({"spanish_meaning": m}),
        );
        add(&mut conn, &i);
    }
    let i = expression(&conn);
    let id = add(&mut conn, &i);
    let choice = list_prompts(&conn, id, false)
        .unwrap()
        .into_iter()
        .find(|p| p.template_key.as_deref() == Some("en_choice"))
        .unwrap();
    assert_eq!(choice.question_type, QuestionType::MultipleChoice);
    assert_eq!(choice.knowledge_state, KnowledgeState::Recognition);
    assert_eq!(choice.options.len(), 4);
    assert!(choice.options.contains(&"llegar a fin de mes".to_string()));
}

#[test]
fn custom_domain_uses_generic_prompts() {
    let mut conn = fresh();
    conn.execute(
        "INSERT INTO learning_domain (id, name, is_builtin, sort_order) VALUES ('jardineria', 'Jardinería', 0, 9)",
        [],
    )
    .unwrap();
    let note: i64 = conn
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE key = 'note'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let i = ItemInput {
        title: "Dasein".into(),
        domain_id: "jardineria".into(),
        card_type_id: note,
        short_definition: "Ser-ahí".into(),
        ..Default::default()
    };
    let id = add(&mut conn, &i);
    let got = states(&conn, id);
    assert_eq!(
        got.iter().map(|g| g.0.as_str()).collect::<Vec<_>>(),
        vec!["gen_free_recall", "gen_reverse_recall"]
    );
}

#[test]
fn history_card_gets_short_answer_and_explanation() {
    let mut conn = fresh();
    let mut i = input(
        &conn,
        "history",
        "event",
        "Cruce del Rubicón",
        json!({"date": {"start": {"year": -49}, "precision": "year", "certainty": "certain"}, "causes": ["Ruptura con el Senado"]}),
    );
    i.short_definition = "César cruza el río con su ejército".into();
    let id = add(&mut conn, &i);
    let got = states(&conn, id);
    for k in ["hi_short", "hi_reverse", "hi_causes"] {
        assert!(got.iter().any(|g| g.0 == k), "falta {k}: {got:?}");
    }
    // Sin otros hechos con fecha no hay cronología.
    assert!(!got.iter().any(|g| g.0 == "hi_timeline"));
    for (t, y) in [("Idus de marzo", -44), ("Batalla de Accio", -31)] {
        let i = input(
            &conn,
            "history",
            "event",
            t,
            json!({"date": {"start": {"year": y}, "precision": "year", "certainty": "certain"}}),
        );
        add(&mut conn, &i);
    }
    regenerate(&mut conn, id).unwrap();
    assert!(states(&conn, id).iter().any(|g| g.0 == "hi_timeline"));
}

#[test]
fn card_questions_are_mirrored_as_free_recall() {
    let mut conn = fresh();
    let mut i = expression(&conn);
    i.questions = vec![QuestionInput {
        id: None,
        kind: QuestionKind::Question,
        prompt: "¿Cuándo se usa?".into(),
        answer: "Cuando el dinero no alcanza".into(),
    }];
    let id = add(&mut conn, &i);
    let q = list_prompts(&conn, id, false)
        .unwrap()
        .into_iter()
        .find(|p| p.legacy_question_id.is_some())
        .unwrap();
    assert_eq!(q.question_type, QuestionType::FreeRecall);
    assert_eq!(q.knowledge_state, KnowledgeState::MeaningRecall);
    assert_eq!(q.scheduler, Scheduler::Fsrs);
    assert_eq!(q.origin, "question");
    assert!(
        archive_prompt(&mut conn, q.id).is_err(),
        "se quita desde el editor"
    );
    // Quitarla de la tarjeta la archiva.
    let detail = kn::get_item(&conn, id).unwrap();
    let mut content = detail.content.clone();
    content.questions.clear();
    kn::update_item(&mut conn, id, detail.current_version, &content).unwrap();
    assert!(get_prompt(&conn, q.id).unwrap().archived_at.is_some());
}

#[test]
fn migration_converts_existing_questions() {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    let up_to_20: Vec<M> = migrations::sources()[..20]
        .iter()
        .map(|s| M::up(s))
        .collect();
    Migrations::new(up_to_20).to_latest(&mut conn).unwrap();
    let ty = type_id(&conn, "english", "expression");
    conn.execute_batch(&format!(
        "INSERT INTO knowledge_item (id, domain_id, card_type_id, title) VALUES (1, 'english', {ty}, 'break the ice');
         INSERT INTO knowledge_question (id, item_id, kind, prompt, answer) VALUES
           (1, 1, 'question', '¿Cuándo se usa?', 'Para empezar'),
           (2, 1, 'practice_task', 'Escribe una frase', '');"
    ))
    .unwrap();
    migrations::migrations().to_latest(&mut conn).unwrap();
    let p = list_prompts(&conn, 1, false).unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].prompt, "¿Cuándo se usa?");
    assert_eq!(p[0].answer, "Para empezar");
    assert_eq!(p[0].question_type, QuestionType::FreeRecall);
    // Las tareas de práctica no se convierten.
    assert_eq!(count(&conn, "SELECT count(*) FROM knowledge_question"), 2);
    // El rellenado inicial genera las plantillas de la tarjeta existente.
    backfill(&mut conn).unwrap();
    assert!(list_prompts(&conn, 1, false).unwrap().len() > 1);
    backfill(&mut conn).unwrap();
}

#[test]
fn fsrs_is_rejected_for_production_and_application() {
    let mut conn = fresh();
    let i = expression(&conn);
    let id = add(&mut conn, &i);
    for state in [
        KnowledgeState::WrittenProduction,
        KnowledgeState::SpokenProduction,
        KnowledgeState::DelayedApplication,
    ] {
        let err = create_prompt(
            &mut conn,
            id,
            &PromptInput {
                knowledge_state: state,
                question_type: QuestionType::ExampleCreation,
                prompt: "Úsala en una frase oral original".into(),
                answer: String::new(),
                options: vec![],
                scheduler: Some(Scheduler::Fsrs),
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("programador de habilidades"));
    }
    // La base de datos también lo impide.
    assert!(conn
        .execute(
            "INSERT INTO retrieval_prompt (item_id, knowledge_state, question_type, prompt, scheduler)
             VALUES (?1, 'spoken_production', 'free_recall', 'x', 'fsrs')",
            [id],
        )
        .is_err());
}

#[test]
fn user_prompts_default_to_their_states_scheduler() {
    let mut conn = fresh();
    let i = expression(&conn);
    let id = add(&mut conn, &i);
    let p = create_prompt(
        &mut conn,
        id,
        &PromptInput {
            knowledge_state: KnowledgeState::ContextualUse,
            question_type: QuestionType::ShortAnswer,
            prompt: "¿En qué situación la usaría con mi jefe?".into(),
            answer: String::new(),
            options: vec![],
            scheduler: None,
        },
    )
    .unwrap();
    assert_eq!(p.scheduler, Scheduler::Fsrs);
    assert_eq!(p.origin, "user");
    assert!(p.user_edited);
    // Opción múltiple necesita opciones y la respuesta entre ellas.
    let mut bad = |options: Vec<&str>, answer: &str| {
        create_prompt(
            &mut conn,
            id,
            &PromptInput {
                knowledge_state: KnowledgeState::Recognition,
                question_type: QuestionType::MultipleChoice,
                prompt: "¿Cuál?".into(),
                answer: answer.into(),
                options: options.into_iter().map(String::from).collect(),
                scheduler: None,
            },
        )
        .is_err()
    };
    assert!(bad(vec!["a"], "a"));
    assert!(bad(vec!["a", "b"], "c"));
    assert!(!bad(vec!["a", "b"], "b"));
}

#[test]
fn prompts_and_templates_cannot_be_deleted() {
    let mut conn = fresh();
    let i = expression(&conn);
    let id = add(&mut conn, &i);
    assert!(conn
        .execute("DELETE FROM retrieval_prompt WHERE item_id = ?1", [id])
        .is_err());
    assert!(conn
        .execute("DELETE FROM retrieval_prompt_template", [])
        .is_err());
    assert!(conn
        .execute(
            "UPDATE retrieval_prompt SET item_id = item_id + 1 WHERE item_id = ?1",
            [id]
        )
        .is_err());
}

#[test]
fn templates_are_listed_per_domain() {
    let conn = fresh();
    let en = list_templates(&conn, Some("english")).unwrap();
    assert!(en.iter().any(|t| t.key == "en_form"));
    assert!(en.iter().any(|t| t.key == "gen_free_recall"));
    assert!(!en.iter().any(|t| t.key.starts_with("hi_")));
}
