use serde_json::json;

use super::*;
use crate::db::practice::{submit_attempt, AttemptInput};
use crate::db::review::{record_review_at, ReviewInput};
use crate::db::{self, knowledge as kn};
use crate::domain::exercise_format::Phase;
use crate::domain::knowledge::KnowledgeStatus;

const DAY: i64 = 86_400;
const DOMAINS: [&str; 4] = ["english", "history", "rhetoric", "humor"];

fn fresh_db() -> Connection {
    let c = db::open_in_memory().unwrap();
    c.execute_batch(
        "INSERT OR IGNORE INTO user_profile (id) VALUES (1);
         UPDATE user_profile SET onboarding_completed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
         UPDATE learning_budget SET daily_minutes = 15, sessions_per_week = 5, weekly_minutes = 75, review_share_pct = 40, max_new_concepts = 10;",
    )
    .unwrap();
    for (i, d) in DOMAINS.iter().enumerate() {
        c.execute(
            "INSERT OR REPLACE INTO user_domain_config (domain_id, is_selected, weekly_minutes, preferred_format, priority_rank) VALUES (?1, 1, 15, 'focus', ?2)",
            params![d, i as i64 + 1],
        )
        .unwrap();
    }
    for d in 0..7 {
        c.execute("INSERT OR REPLACE INTO weekly_availability (day_of_week, is_study_day, available_minutes) VALUES (?1, 1, 15)", [d]).unwrap();
    }
    c
}

fn input(domain: &str, minutes: u32) -> LessonInput {
    LessonInput {
        domain_id: domain.into(),
        module_key: None,
        minutes,
        seed: 7,
        audio: true,
        utc_offset_minutes: Some(0),
    }
}

fn count(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn answer(c: &mut Connection, prompt_id: i64, rating: i64, session: i64, now: i64) {
    let i: ReviewInput = serde_json::from_value(
        json!({"promptId": prompt_id, "rating": rating, "origin": "focus", "focusSessionId": session}),
    )
    .unwrap();
    record_review_at(c, &i, now).unwrap();
}

/// Prompts of the steps that are saved as a review, in the order they are asked.
fn review_prompts(steps: &[Step]) -> Vec<i64> {
    steps
        .iter()
        .flat_map(|s| {
            let own = match s.record {
                Record::Review { prompt_id } => Some(prompt_id),
                _ => None,
            };
            s.pairs.iter().filter_map(|p| p.prompt_id).chain(own)
        })
        .collect()
}

fn answer_all(c: &mut Connection, run: &LessonRun, now: i64) {
    for p in review_prompts(&run.steps) {
        answer(c, p, 3, run.session_id, now);
    }
}

#[test]
fn first_session_adds_the_suggested_topic_and_covers_the_four_phases() {
    for d in DOMAINS {
        let mut c = fresh_db();
        let t = today(&c, Some(0)).unwrap();
        let info = t.domains.iter().find(|x| x.domain_id == d).unwrap().clone();
        assert!(info.adds_cards > 0, "{d}: the button says what it adds");
        let run = start(&mut c, &input(d, 12)).unwrap();
        assert_eq!(run.added_cards, info.adds_cards, "{d}");
        assert_eq!(Some(&run.title), info.module_title.as_ref());
        let phase = |p: Phase| run.steps.iter().filter(|s| s.phase == p).count();
        let preview = info.sizes.iter().find(|s| s.minutes == 12).unwrap();
        assert_eq!(
            phase(Phase::Meet),
            preview.new_cards,
            "{d}: the preview is what happens"
        );
        assert_eq!(phase(Phase::Meet), 4, "{d}");
        assert!(phase(Phase::Recognise) >= 2, "{d}");
        assert_eq!(phase(Phase::Recall), 4, "{d}");
        assert_eq!(phase(Phase::Use), 1, "{d}");
        let order: Vec<_> = run.steps.iter().map(|s| s.phase as u8).collect();
        assert!(order.windows(2).all(|w| w[0] <= w[1]), "{d}: {order:?}");
    }
}

#[test]
fn every_scored_question_can_be_recorded_and_counts_as_study_time() {
    for d in DOMAINS {
        let mut c = fresh_db();
        let run = start(&mut c, &input(d, 12)).unwrap();
        let now = db_now(&c).unwrap();
        answer_all(&mut c, &run, now);
        for s in &run.steps {
            let Record::Practice {
                method_key,
                item_ids,
                ..
            } = &s.record
            else {
                continue;
            };
            let ans = match method_key.as_str() {
                "hi_timeline" => json!({"order": item_ids}),
                "en_productive_vocab" => {
                    json!({"fields": {"sentence_1": "One.", "sentence_2": "Two."}})
                }
                "rh_one_minute" => json!({"text": ""}),
                _ => json!({"responses": ["a"]}),
            };
            let mut ans = ans;
            if !s.criteria.is_empty() {
                let r: serde_json::Map<_, _> = s
                    .criteria
                    .iter()
                    .map(|x| (x.key.clone(), json!(true)))
                    .collect();
                ans["rubric"] = json!(r);
            }
            let a: AttemptInput = serde_json::from_value(json!({
                "domainId": d, "methodKey": method_key, "itemIds": item_ids, "seed": 1, "answer": ans,
                "durationSeconds": 30, "focusSessionId": run.session_id, "stagePosition": 0,
            }))
            .unwrap();
            submit_attempt(&mut c, &a).unwrap_or_else(|e| panic!("{d} {method_key}: {e:?}"));
        }
        let s = finish(&mut c, run.session_id, Some(0)).unwrap();
        assert_eq!(
            (s.asked, s.recalled),
            (4, 4),
            "{d}: recognising does not count as recalling"
        );
        assert_eq!(s.new_cards.len(), 4, "{d}");
        assert!(s.next_review.is_some());
        assert_eq!(
            count(
                &c,
                "SELECT count(*) FROM focus_session WHERE status = 'completed'"
            ),
            1
        );
        // Remembered cards move up on their own; recognised ones would not.
        let retrieved = count(
            &c,
            "SELECT count(*) FROM knowledge_item WHERE status IN ('retrieved', 'applied')",
        );
        assert_eq!(retrieved, 4, "{d}");
        assert_eq!(
            finish(&mut c, run.session_id, Some(0)).unwrap(),
            s,
            "finishing twice changes nothing"
        );
    }
}

#[test]
fn next_day_mixes_reviews_with_deeper_and_new_questions() {
    let mut c = fresh_db();
    let run = start(&mut c, &input("english", 12)).unwrap();
    // Everything of the first session happened three days ago.
    let now = db_now(&c).unwrap() - 3 * DAY;
    answer_all(&mut c, &run, now);
    finish(&mut c, run.session_id, Some(0)).unwrap();
    let run = start(&mut c, &input("english", 20)).unwrap();
    assert_eq!(run.added_cards, 0, "the topic still has cards to start");
    let first: HashSet<i64> = run
        .steps
        .iter()
        .filter(|s| s.phase == Phase::Meet)
        .flat_map(|s| s.item_ids.clone())
        .collect();
    assert!(!first.is_empty());
    let started = run
        .steps
        .iter()
        .filter(|s| s.phase == Phase::Recall && !first.contains(&s.item_ids[0]))
        .count();
    assert!(started > 0, "cards of the other day come back");
}

#[test]
fn daily_limit_and_backlog_leave_out_new_cards() {
    let mut c = fresh_db();
    c.execute("UPDATE review_settings SET new_per_day = 0", [])
        .unwrap();
    let t = today(&c, Some(0)).unwrap();
    assert!(t
        .domains
        .iter()
        .all(|d| d.adds_cards == 0 && d.sizes.iter().all(|s| s.new_cards == 0)));
    let e = start(&mut c, &input("english", 5));
    assert!(
        e.is_err(),
        "nothing in the library and no room for new cards"
    );
    assert_eq!(count(&c, "SELECT count(*) FROM focus_session"), 0);
}

#[test]
fn with_nothing_left_today_it_practises_only_what_was_studied() {
    let mut c = fresh_db();
    let run = start(&mut c, &input("humor", 5)).unwrap();
    let now = db_now(&c).unwrap();
    answer_all(&mut c, &run, now);
    finish(&mut c, run.session_id, Some(0)).unwrap();
    c.execute("UPDATE review_settings SET new_per_day = 0", [])
        .unwrap();
    let studied: HashSet<i64> = run
        .steps
        .iter()
        .filter(|s| s.phase == Phase::Meet)
        .flat_map(|s| s.item_ids.clone())
        .collect();
    let humor = today(&c, Some(0))
        .unwrap()
        .domains
        .into_iter()
        .find(|d| d.domain_id == "humor")
        .unwrap();
    assert_eq!(humor.known, studied.len());
    let again = start(&mut c, &input("humor", 5)).unwrap();
    assert!(again
        .steps
        .iter()
        .all(|s| s.phase == Phase::Recall || s.phase == Phase::Use));
    let asked: HashSet<i64> = again
        .steps
        .iter()
        .filter(|s| s.phase == Phase::Recall)
        .flat_map(|s| s.item_ids.clone())
        .collect();
    assert_eq!(asked, studied);
    assert!(
        review_prompts(&again.steps).is_empty(),
        "their reviews do not change"
    );
    assert!(again.steps.iter().all(|s| !matches!(
        s.record,
        Record::Practice {
            prompt_id: Some(_),
            ..
        }
    )));
}

#[test]
fn cards_left_for_tomorrow_are_not_shown_today() {
    let mut c = fresh_db();
    add_module(&mut c, "humor", "hu-01-anatomy").unwrap();
    c.execute("UPDATE review_settings SET new_per_day = 0", [])
        .unwrap();
    let e = start(&mut c, &input("humor", 5)).unwrap_err();
    assert!(e.to_string().contains("mañana"), "{e}");
    assert_eq!(count(&c, "SELECT count(*) FROM focus_session"), 0);
}

#[test]
fn adding_a_topic_twice_does_nothing() {
    let mut c = fresh_db();
    let a = add_module(&mut c, "rhetoric", "rh-01-foundations").unwrap();
    assert_eq!(a.created, 8);
    assert_eq!(
        add_module(&mut c, "rhetoric", "rh-01-foundations")
            .unwrap()
            .created,
        0
    );
    assert!(add_module(&mut c, "rhetoric", "nope").is_err());
    assert_eq!(count(&c, "SELECT count(*) FROM knowledge_item"), 8);
}

#[test]
fn adding_every_topic_fills_the_library_of_the_chosen_domains_only() {
    let mut c = fresh_db();
    c.execute(
        "UPDATE user_domain_config SET is_selected = 0 WHERE domain_id = 'humor'",
        [],
    )
    .unwrap();
    add_module(&mut c, "history", "hi-01-01").unwrap();
    let a = add_all_modules(&mut c).unwrap();
    let path = sp::get_path(&c).unwrap();
    let expected: usize = path
        .domains
        .iter()
        .flat_map(|d| &d.modules)
        .map(|m| m.card_count)
        .sum();
    assert!(path
        .domains
        .iter()
        .all(|d| d.domain_id != "humor" && d.modules.iter().all(|m| m.imported)));
    assert_eq!(a.created, expected - 4, "the module already there is kept");
    assert_eq!(count(&c, "SELECT count(*) FROM knowledge_evidence"), 0);
    // Added is not learned, and the day keeps its size.
    let run = start(&mut c, &input("rhetoric", 10)).unwrap();
    assert_eq!(run.added_cards, 0);
    assert!(run.steps.len() < 40, "{}", run.steps.len());
    let again = add_all_modules(&mut c).unwrap();
    assert_eq!((again.created, again.linked), (0, 0));
}

#[test]
fn if_adding_every_topic_fails_the_library_stays_as_it_was() {
    let mut c = fresh_db();
    c.execute_batch(
        "CREATE TRIGGER fail_late BEFORE INSERT ON starter_pack_item WHEN NEW.domain_id = 'humor'
         BEGIN SELECT RAISE(ABORT, 'disk'); END;",
    )
    .unwrap();
    assert!(add_all_modules(&mut c).is_err());
    for t in ["knowledge_item", "starter_pack_import", "knowledge_source"] {
        assert_eq!(count(&c, &format!("SELECT count(*) FROM {t}")), 0, "{t}");
    }
}

#[test]
fn a_chosen_topic_brings_its_own_cards() {
    let mut c = fresh_db();
    let mut i = input("history", 12);
    i.module_key = Some("hi-03-07".into());
    let run = start(&mut c, &i).unwrap();
    assert_eq!(run.title, "Roma · Monarquía y República");
    let ids: HashSet<i64> = module_items(&c, "history")
        .unwrap()
        .into_iter()
        .map(|x| x.0)
        .collect();
    assert!(run
        .steps
        .iter()
        .filter(|s| s.phase == Phase::Meet)
        .all(|s| ids.contains(&s.item_ids[0])));
}

#[test]
fn a_first_session_only_uses_the_cards_it_showed() {
    let mut c = fresh_db();
    for minutes in [5, 12, 20] {
        let run = start(&mut c, &input("history", minutes)).unwrap();
        let shown: HashSet<i64> = run
            .steps
            .iter()
            .filter(|s| s.phase == Phase::Meet)
            .flat_map(|s| s.item_ids.clone())
            .collect();
        let used: Vec<&Step> = run.steps.iter().filter(|s| s.phase == Phase::Use).collect();
        assert!(!used.is_empty());
        assert!(used
            .iter()
            .all(|s| s.item_ids.iter().all(|id| shown.contains(id))));
        close_abandoned(&mut c).unwrap();
    }
}

#[test]
fn the_history_shows_the_answers_of_a_guided_session() {
    let mut c = fresh_db();
    let run = start(&mut c, &input("english", 12)).unwrap();
    let now = db_now(&c).unwrap();
    let prompts = review_prompts(&run.steps);
    answer(&mut c, prompts[0], 3, run.session_id, now);
    answer(&mut c, prompts[1], 1, run.session_id, now);
    finish(&mut c, run.session_id, Some(0)).unwrap();
    let r = &focus::list_sessions(&c, &Default::default()).unwrap()[0].results;
    assert_eq!(
        (r.reviews_completed, r.reviews_success, r.reviews_fail),
        (2, 1, 1)
    );
}

#[test]
fn only_guided_sessions_are_closed_on_their_own() {
    let mut c = fresh_db();
    let run = start(&mut c, &input("humor", 5)).unwrap();
    assert!(close_abandoned(&mut c).unwrap());
    assert!(!close_abandoned(&mut c).unwrap());
    let status: String = c
        .query_row(
            "SELECT status FROM focus_session WHERE id = ?1",
            [run.session_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, "completed");
    let own = focus::start_session(
        &mut c,
        &FocusStartInput {
            domain_id: "humor".into(),
            origin: "domain".into(),
            topic_id: None,
            item_id: None,
            objective: "Mi sesión".into(),
            planned_minutes: 25,
            stages: vec![StageRequest {
                stage: "retrieval".into(),
                method_key: None,
                minutes: None,
            }],
        },
    )
    .unwrap();
    assert!(!close_abandoned(&mut c).unwrap());
    assert!(matches!(
        start(&mut c, &input("humor", 5)),
        Err(AppError::Conflict(_))
    ));
    assert!(finish(&mut c, own.id, None).is_err());
}

#[test]
fn written_answers_never_forgive_another_card() {
    let mut c = fresh_db();
    add_module(&mut c, "english", "en-02-core-verbs").unwrap();
    let (id, title): (i64, String) = c
        .query_row(
            "SELECT id, title FROM knowledge_item ORDER BY id LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let other: String = c
        .query_row(
            "SELECT title FROM knowledge_item WHERE id <> ?1 ORDER BY id LIMIT 1",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    let ok = [title.clone()];
    assert_eq!(
        check_answer(&c, id, &ok, &title.to_uppercase()).unwrap(),
        Verdict::Correct
    );
    assert_eq!(check_answer(&c, id, &ok, &other).unwrap(), Verdict::Wrong);
    assert!(check_answer(&c, id, &ok, &"a".repeat(501)).is_err());
    assert!(check_answer(&c, id, &[], "x").is_err());
}

#[test]
fn every_format_of_the_gallery_works_with_the_starter_cards() {
    let mut c = fresh_db();
    let empty = list_formats(&c).unwrap();
    assert!(
        empty
            .iter()
            .all(|f| f.available == ["minute", "speak"].contains(&f.key.as_str())),
        "{empty:?}"
    );
    add_all_modules(&mut c).unwrap();
    let all = list_formats(&c).unwrap();
    assert!(all.iter().all(|f| f.available), "{all:?}");
    for f in &all {
        for seed in 1..6 {
            let r = compose_round(
                &c,
                &RoundInput {
                    format: f.key.clone(),
                    domain_id: f.domain_id.clone(),
                    count: None,
                    seed,
                },
            )
            .unwrap_or_else(|e| panic!("{f:?}: {e:?}"));
            assert_eq!(
                r.steps.len(),
                default_count(Format::parse(&f.key).unwrap()),
                "{f:?}"
            );
            for s in &r.steps {
                consistent(s);
            }
        }
    }
    let r = compose_round(
        &c,
        &RoundInput {
            format: "device".into(),
            domain_id: "humor".into(),
            count: None,
            seed: 1,
        },
    );
    assert!(r.is_err(), "formats belong to their domain");
}

/// What the interface relies on to show and correct a step.
fn consistent(s: &Step) {
    let ids: HashSet<&String> = s.options.iter().map(|o| &o.id).collect();
    assert_eq!(ids.len(), s.options.len(), "{s:?}");
    if s.format != Format::OrderWords {
        let texts: HashSet<&String> = s.options.iter().map(|o| &o.text).collect();
        assert_eq!(texts.len(), s.options.len(), "two equal options: {s:?}");
    }
    assert!(s.correct.iter().all(|x| ids.contains(x)), "{s:?}");
    assert!(
        s.options.is_empty() || !s.correct.is_empty() || !s.pairs.is_empty(),
        "{s:?}"
    );
    assert!(s.options.iter().all(|o| !o.text.trim().is_empty()), "{s:?}");
    if matches!(
        s.format,
        Format::Translate | Format::Dictation | Format::Gap
    ) {
        assert!(!s.accepted.is_empty() && !s.answer.is_empty(), "{s:?}");
    }
    let reveals = s.question.to_lowercase().contains(&s.answer.to_lowercase());
    if matches!(
        s.format,
        Format::Device | Format::Technique | Format::Translate | Format::Say
    ) {
        assert!(!reveals, "the question gives the answer away: {s:?}");
    }
}

#[test]
fn rounds_only_record_what_is_due_or_allowed() {
    let mut c = fresh_db();
    add_module(&mut c, "english", "en-02-core-verbs").unwrap();
    let never_met = compose_round(
        &c,
        &RoundInput {
            format: "match".into(),
            domain_id: "english".into(),
            count: Some(2),
            seed: 1,
        },
    )
    .unwrap();
    assert!(
        review_prompts(&never_met.steps).is_empty(),
        "a card is read before it is asked for the first time"
    );
    // Their meaning was asked two days ago; recognising them is still new.
    let first: Vec<i64> = c
        .prepare("SELECT min(id) FROM retrieval_prompt WHERE knowledge_state = 'meaning_recall' GROUP BY item_id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let now = db_now(&c).unwrap();
    for p in first {
        let i: ReviewInput = serde_json::from_value(json!({"promptId": p, "rating": 3})).unwrap();
        record_review_at(&mut c, &i, now - 2 * DAY).unwrap();
    }
    let round = |c: &Connection| {
        compose_round(
            c,
            &RoundInput {
                format: "match".into(),
                domain_id: "english".into(),
                count: Some(2),
                seed: 1,
            },
        )
        .unwrap()
    };
    c.execute("UPDATE review_settings SET new_per_day = 5", [])
        .unwrap();
    let prompts = review_prompts(&round(&c).steps);
    assert_eq!(prompts.len(), 5);
    for p in prompts {
        let i: ReviewInput = serde_json::from_value(json!({"promptId": p, "rating": 3})).unwrap();
        record_review_at(&mut c, &i, now).unwrap();
    }
    let again = round(&c);
    assert!(
        !again.steps.is_empty() && review_prompts(&again.steps).is_empty(),
        "nothing left of today's five"
    );
}

/// Reviews the first question of a state, `rating` 3 = success.
fn review_state(c: &mut Connection, state: &str) -> i64 {
    let (p, item): (i64, i64) = c
        .query_row(
            "SELECT id, item_id FROM retrieval_prompt WHERE knowledge_state = ?1 AND archived_at IS NULL ORDER BY item_id DESC, id LIMIT 1",
            [state],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let now = db_now(c).unwrap();
    let i: ReviewInput = serde_json::from_value(json!({"promptId": p, "rating": 3})).unwrap();
    record_review_at(c, &i, now).unwrap();
    item
}

#[test]
fn recalling_raises_the_card_and_recognising_does_not() {
    let mut c = fresh_db();
    add_module(&mut c, "english", "en-02-core-verbs").unwrap();
    let status = |c: &Connection, id: i64| kn::get_item(c, id).unwrap().status;
    let item = review_state(&mut c, "recognition");
    assert!(status(&c, item) < KnowledgeStatus::Retrieved);
    assert_eq!(review_state(&mut c, "meaning_recall"), item);
    assert_eq!(status(&c, item), KnowledgeStatus::Retrieved);
    let last: String = c
        .query_row("SELECT reason FROM knowledge_status_history WHERE item_id = ?1 ORDER BY id DESC LIMIT 1", [item], |r| r.get(0))
        .unwrap();
    assert!(last.starts_with("Automático"));
}

#[test]
fn a_card_lowered_by_the_user_is_not_raised_again() {
    let mut c = fresh_db();
    add_module(&mut c, "english", "en-02-core-verbs").unwrap();
    let item = review_state(&mut c, "meaning_recall");
    kn::change_status(&mut c, item, KnowledgeStatus::Captured, "No la sé").unwrap();
    review_state(&mut c, "meaning_recall");
    assert_eq!(
        kn::get_item(&c, item).unwrap().status,
        KnowledgeStatus::Captured
    );
}

fn topics(c: &mut Connection, domain: &str) {
    let all = sp::StarterSelection {
        domain_id: Some(domain.into()),
        module_keys: vec![],
    };
    let pending = sp::prepare(c, &all).unwrap();
    sp::commit(c, &pending, &[]).unwrap();
}

/// Reviews the generated question of this state of every card of the library at `at`.
fn review_every_card(c: &mut Connection, state: &str, rating: i64, at: i64) -> usize {
    let ids: Vec<i64> = c
        .prepare("SELECT min(id) FROM retrieval_prompt WHERE knowledge_state = ?1 AND archived_at IS NULL GROUP BY item_id")
        .unwrap()
        .query_map([state], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for p in &ids {
        let i: ReviewInput =
            serde_json::from_value(json!({"promptId": p, "rating": rating})).unwrap();
        record_review_at(c, &i, at).unwrap();
    }
    ids.len()
}

#[test]
fn a_backlog_is_asked_up_to_the_daily_limit_and_nothing_new_is_added() {
    let mut c = fresh_db();
    topics(&mut c, "english");
    let now = db_now(&c).unwrap();
    let due = review_every_card(&mut c, "meaning_recall", 1, now - 30 * DAY);
    assert!(due > 100, "more than a day of reviews: {due}");
    let run = start(&mut c, &input("english", 20)).unwrap();
    let asked = review_prompts(&run.steps);
    assert!(
        asked.len() >= 40,
        "the session is full of reviews: {}",
        asked.len()
    );
    assert!(run.steps.iter().all(|s| s.phase != Phase::Meet));
    assert!(run.note.unwrap().contains("sin tarjetas nuevas"));
    // With most of today's reviews done, only the rest is left.
    c.execute("UPDATE review_settings SET max_reviews_per_day = 45", [])
        .unwrap();
    for p in asked.iter().take(40) {
        answer(&mut c, *p, 3, run.session_id, now);
    }
    finish(&mut c, run.session_id, Some(0)).unwrap();
    let run = start(&mut c, &input("english", 20)).unwrap();
    assert_eq!(review_prompts(&run.steps).len(), 5);
}

#[test]
fn new_questions_fit_in_what_the_reviews_leave_of_the_day() {
    let mut c = fresh_db();
    add_module(&mut c, "english", "en-02-core-verbs").unwrap();
    c.execute("UPDATE review_settings SET max_reviews_per_day = 3", [])
        .unwrap();
    let run = start(&mut c, &input("english", 20)).unwrap();
    assert_eq!(review_prompts(&run.steps).len(), 3);
}

#[test]
fn the_same_data_and_seed_give_the_same_session() {
    let runs: Vec<Vec<Step>> = (0..2)
        .map(|_| {
            let mut c = fresh_db();
            start(&mut c, &input("history", 20)).unwrap().steps
        })
        .collect();
    assert_eq!(runs[0], runs[1]);
}

#[test]
fn without_new_cards_it_starts_by_recalling() {
    let mut c = fresh_db();
    add_module(&mut c, "rhetoric", "rh-01-foundations").unwrap();
    let now = db_now(&c).unwrap();
    review_every_card(&mut c, "meaning_recall", 3, now - 20 * DAY);
    c.execute("UPDATE review_settings SET new_per_day = 0", [])
        .unwrap();
    let run = start(&mut c, &input("rhetoric", 12)).unwrap();
    assert_eq!(run.steps.first().map(|s| s.phase), Some(Phase::Recall));
    assert_eq!(run.steps.last().map(|s| s.phase), Some(Phase::Use));
    assert_eq!(review_prompts(&run.steps).len(), 8);
}

#[test]
fn without_a_local_voice_nothing_has_to_be_heard() {
    for seed in 0..12 {
        let mut c = fresh_db();
        let run = start(
            &mut c,
            &LessonInput {
                audio: false,
                seed,
                ..input("english", 20)
            },
        )
        .unwrap();
        assert!(run
            .steps
            .iter()
            .all(|s| !matches!(s.format, Format::Listen | Format::Dictation)));
    }
}

#[test]
fn warm_ups_leave_no_trace() {
    let mut c = fresh_db();
    topics(&mut c, "history");
    // Ordering facts never studied is one too: the attempt would be evidence of all of them.
    for format in ["who", "before", "century", "true_false", "timeline"] {
        let r = compose_round(
            &c,
            &RoundInput {
                format: format.into(),
                domain_id: "history".into(),
                count: None,
                seed: 4,
            },
        )
        .unwrap();
        assert!(r.steps.iter().all(|s| s.record == Record::None), "{format}");
    }
}

#[test]
fn an_abandoned_session_keeps_the_time_until_the_last_answer() {
    let mut c = fresh_db();
    let run = start(&mut c, &input("english", 20)).unwrap();
    let now = db_now(&c).unwrap();
    c.execute_batch(&format!(
        "DROP TRIGGER focus_session_event_no_update;
         UPDATE focus_session SET started_at = strftime('%Y-%m-%dT%H:%M:%fZ', {0}, 'unixepoch');
         UPDATE focus_session_event SET at = strftime('%Y-%m-%dT%H:%M:%fZ', {0}, 'unixepoch');",
        now - 5 * 3600
    ))
    .unwrap();
    let prompts = review_prompts(&run.steps);
    answer(&mut c, prompts[0], 3, run.session_id, now - 5 * 3600 + 60);
    answer(&mut c, prompts[1], 3, run.session_id, now - 5 * 3600 + 180);
    assert!(close_abandoned(&mut c).unwrap());
    let seconds = count(&c, "SELECT active_seconds FROM focus_session");
    assert!((179..=181).contains(&seconds), "{seconds}");
    // What was answered is kept and a new session can start.
    let s = finish(&mut c, run.session_id, Some(0)).unwrap();
    assert_eq!((s.minutes, s.new_cards.len()), (3, 2));
    start(&mut c, &input("english", 5)).unwrap();
}

#[test]
fn the_summary_tells_new_cards_from_the_ones_of_other_days() {
    let mut c = fresh_db();
    let run = start(&mut c, &input("english", 12)).unwrap();
    let now = db_now(&c).unwrap();
    answer_all(&mut c, &run, now - 3 * DAY);
    finish(&mut c, run.session_id, Some(0)).unwrap();
    // Everything is due again.
    c.execute(
        "UPDATE review_schedule SET due_at = '2020-01-01T00:00:00.000Z'",
        [],
    )
    .unwrap();
    let run = start(&mut c, &input("english", 20)).unwrap();
    let recall: Vec<(i64, bool)> = run
        .steps
        .iter()
        .filter(|s| s.phase == Phase::Recall && s.format != Format::Choice)
        .filter_map(|s| match s.record {
            Record::Review { prompt_id } => Some((
                prompt_id,
                run.steps
                    .iter()
                    .any(|m| m.phase == Phase::Meet && m.item_ids[0] == s.item_ids[0]),
            )),
            _ => None,
        })
        .collect();
    let new = recall.iter().filter(|x| x.1).count() as i64;
    assert!(new > 0 && new < recall.len() as i64, "{recall:?}");
    // The new ones are missed and the others are right, one of them with effort.
    let mut reviews = vec![];
    for (p, is_new) in &recall {
        let i: ReviewInput = serde_json::from_value(json!({
            "promptId": p, "rating": if *is_new { 1 } else { 3 }, "origin": "focus", "focusSessionId": run.session_id,
        }))
        .unwrap();
        reviews.push((
            record_review_at(&mut c, &i, now).unwrap().review_id,
            *is_new,
        ));
    }
    let hard = reviews.iter().find(|x| !x.1).unwrap().0;
    review::correct_review(&mut c, hard, 2).unwrap();
    let s = finish(&mut c, run.session_id, Some(0)).unwrap();
    let total = recall.len() as i64;
    assert_eq!((s.asked, s.recalled), (total, total - new));
    assert_eq!((s.new_asked, s.new_recalled), (new, 0));
}

#[test]
fn the_summary_shows_only_a_goal_this_session_moved() {
    use crate::db::goals::{save_goal, templates};
    use crate::domain::goals::GoalInput;
    let mut c = fresh_db();
    let add = |c: &mut Connection, key: &str, target: i64| {
        let t = templates(c, None)
            .unwrap()
            .into_iter()
            .find(|t| t.key == key)
            .unwrap();
        let g: GoalInput = serde_json::from_value(json!({
            "domainId": t.domain_id, "title": t.title, "targetValue": target, "unit": t.unit, "priority": 2,
            "measureKind": t.measure_kind, "measure": {"cardTypeKey": t.card_type_key, "minStatus": t.min_status},
            "startLevel": "", "deadlineOn": null, "milestones": [], "cardIds": [], "skillKeys": [],
        }))
        .unwrap();
        save_goal(c, None, &g, Some(0)).unwrap();
    };
    add(&mut c, "en_6_idioms", 6);
    let run = start(&mut c, &input("english", 5)).unwrap();
    let now = db_now(&c).unwrap() + 1;
    answer_all(&mut c, &run, now);
    assert_eq!(finish(&mut c, run.session_id, Some(0)).unwrap().goal, None);
    add(&mut c, "en_50_cards", 4);
    let run = start(&mut c, &input("english", 5)).unwrap();
    answer_all(&mut c, &run, now);
    let g = finish(&mut c, run.session_id, Some(0))
        .unwrap()
        .goal
        .unwrap();
    assert_eq!(
        (g.current, g.target),
        (4, 4),
        "also when it has just been reached"
    );
}

#[test]
fn a_corrected_rating_counts_as_evidence_too() {
    let mut c = fresh_db();
    add_module(&mut c, "english", "en-02-core-verbs").unwrap();
    let (p, item): (i64, i64) = c
        .query_row("SELECT id, item_id FROM retrieval_prompt WHERE knowledge_state = 'meaning_recall' LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    let now = db_now(&c).unwrap();
    let i: ReviewInput = serde_json::from_value(json!({"promptId": p, "rating": 1})).unwrap();
    let first = record_review_at(&mut c, &i, now).unwrap().review_id;
    assert!(kn::get_item(&c, item).unwrap().status < KnowledgeStatus::Retrieved);
    review::correct_review(&mut c, first, 3).unwrap();
    assert_eq!(
        kn::get_item(&c, item).unwrap().status,
        KnowledgeStatus::Retrieved
    );
}

#[test]
fn recognising_on_several_days_does_not_consolidate() {
    let mut c = fresh_db();
    add_module(&mut c, "english", "en-02-core-verbs").unwrap();
    let now = db_now(&c).unwrap();
    let ids = |c: &Connection, state: &str| -> i64 {
        c.query_row("SELECT min(id) FROM retrieval_prompt WHERE knowledge_state = ?1 AND item_id = (SELECT min(item_id) FROM retrieval_prompt WHERE knowledge_state = 'recognition')", [state], |r| r.get(0)).unwrap()
    };
    let (seen, recalled) = (ids(&c, "recognition"), ids(&c, "meaning_recall"));
    let mut ok = |p: i64, at: i64| {
        let i: ReviewInput = serde_json::from_value(json!({"promptId": p, "rating": 3})).unwrap();
        record_review_at(&mut c, &i, at).unwrap();
    };
    ok(recalled, now - 9 * DAY);
    ok(seen, now - 6 * DAY);
    ok(seen, now - 3 * DAY);
    let item: i64 = count(
        &c,
        "SELECT min(item_id) FROM retrieval_prompt WHERE knowledge_state = 'recognition'",
    );
    assert_eq!(
        kn::get_item(&c, item).unwrap().status,
        KnowledgeStatus::Retrieved
    );
}

#[test]
fn a_topic_that_cannot_be_added_leaves_nothing_behind() {
    let mut c = fresh_db();
    c.execute_batch(
        "CREATE TRIGGER fail_late BEFORE INSERT ON starter_pack_item WHEN NEW.card_order >= 3
         BEGIN SELECT RAISE(ABORT, 'disk'); END;",
    )
    .unwrap();
    assert!(start(&mut c, &input("humor", 5)).is_err());
    for t in [
        "knowledge_item",
        "starter_pack_item",
        "starter_pack_import",
        "focus_session",
    ] {
        assert_eq!(count(&c, &format!("SELECT count(*) FROM {t}")), 0, "{t}");
    }
}

#[test]
fn answers_of_the_starter_cards_are_checked_fairly() {
    let mut c = fresh_db();
    topics(&mut c, "english");
    let pool = load_pool(&c, "english").unwrap();
    let find = |title: &str| pool.iter().find(|m| m.card.title == title).unwrap();
    let verdict = |title: &str, target: Target, given: &str| {
        let m = find(title);
        let s = ef::translate(m, target, Phase::Recall).unwrap();
        check_answer(&c, m.card.id, &s.accepted, given).unwrap()
    };
    use Target::*;
    use Verdict::*;
    for (title, target, given, expected) in [
        ("find out", Meaning, "averiguar", Correct),
        ("find out", Meaning, "averigaur", Typo),
        ("give up", Meaning, "dejar", Correct),
        ("give up", Meaning, "un hábito", Wrong),
        (
            "Could you repeat that, please?",
            Meaning,
            "por favor",
            Wrong,
        ),
        ("Could you repeat that, please?", Term, "please", Wrong),
        (
            "Could you repeat that, please?",
            Term,
            "could you repeat that please",
            Correct,
        ),
        ("say / tell", Term, "tell", Correct),
        ("I am agree → I agree", Term, "I agree", Correct),
        ("I am agree → I agree", Term, "I am agree", Wrong),
        ("find out", Term, "figure out", Wrong),
        ("get", Meaning, "conseguir, recibir", Correct),
    ] {
        assert_eq!(verdict(title, target, given), expected, "{title}: {given}");
    }
}

#[test]
fn a_session_asks_the_own_questions_of_its_cards_one_per_day() {
    for d in ["history", "rhetoric", "humor"] {
        let mut c = fresh_db();
        let run = start(&mut c, &input(d, 12)).unwrap();
        let prompts = load_prompts(&c, d).unwrap();
        let recall = |run: &LessonRun| -> Vec<(i64, i64)> {
            run.steps
                .iter()
                .filter(|s| s.phase == Phase::Recall)
                .filter_map(|s| match s.record {
                    Record::Review { prompt_id } => Some((s.item_ids[0], prompt_id)),
                    _ => None,
                })
                .collect()
        };
        let first = recall(&run);
        assert_eq!(first.len(), 4, "{d}");
        assert!(
            first.iter().all(|(_, p)| !prompts[p].from_template),
            "{d}: the generic question is not used"
        );
        // Yesterday: started, and their first question is not due yet.
        let now = db_now(&c).unwrap() - DAY;
        answer_all(&mut c, &run, now);
        finish(&mut c, run.session_id, Some(0)).unwrap();
        // Another day: a question of those cards that has not been asked yet, once per session.
        let run = start(&mut c, &input(d, 20)).unwrap();
        let mut again: Vec<i64> = vec![];
        for (item, p) in recall(&run) {
            let own = prompts.get(&p).is_some_and(|i| !i.from_template);
            if own && first.iter().any(|(i, q)| *i == item && *q != p) {
                again.push(item);
            }
        }
        assert!(!again.is_empty(), "{d}: its other questions come later");
        let unique: HashSet<i64> = again.iter().copied().collect();
        assert_eq!(unique.len(), again.len(), "{d}");
    }
}

#[test]
fn a_card_without_own_questions_gets_the_generic_one() {
    let mut c = fresh_db();
    add_module(&mut c, "humor", "hu-01-anatomy").unwrap();
    c.execute_batch(
        "UPDATE retrieval_prompt SET archived_at = '2026-01-01T00:00:00.000Z' WHERE template_key IS NULL;",
    )
    .unwrap();
    let run = start(&mut c, &input("humor", 5)).unwrap();
    let prompts = load_prompts(&c, "humor").unwrap();
    let asked: Vec<i64> = run
        .steps
        .iter()
        .filter(|s| s.phase == Phase::Recall)
        .filter_map(|s| match s.record {
            Record::Review { prompt_id } => Some(prompt_id),
            _ => None,
        })
        .collect();
    assert!(!asked.is_empty());
    assert!(asked.iter().all(|p| prompts[p].from_template));
}

fn level(c: &Connection, current: &str, target: Option<&str>) {
    c.execute(
        "INSERT INTO learning_goal (domain_id, skill_key, framework, current_level, target_level) VALUES ('english', NULL, 'cefr', ?1, ?2)",
        params![current, target],
    )
    .unwrap();
}

#[test]
fn an_english_session_of_the_programme_ends_speaking() {
    let mut c = fresh_db();
    level(&c, "B1", Some("B2"));
    let run = start(&mut c, &input("english", 12)).unwrap();
    assert_eq!(
        (run.title.as_str(), run.added_cards),
        ("Ganar tiempo y seguir hablando", 10)
    );
    let last = run.steps.last().unwrap();
    assert_eq!((last.format, last.seconds), (Format::Speak, Some(75)));
    assert_eq!(
        run.steps.iter().filter(|s| s.phase == Phase::Use).count(),
        1
    );
    let guide = last.task.as_ref().unwrap();
    assert_eq!((guide.points.len(), guide.repeat_seconds), (3, 50));
    let of_topic: Vec<&str> = speaking::tasks("english")
        .iter()
        .filter(|t| t.module == "en-47-buying-time")
        .map(|t| t.prompt.as_str())
        .collect();
    assert!(of_topic.contains(&last.question.as_str()));
    assert!(!last.criteria.is_empty());
    // It counts for a card met in the session, which is the first one to use.
    let [card] = last.item_ids[..] else {
        panic!("{last:?}")
    };
    let met = run
        .steps
        .iter()
        .find(|s| s.format == Format::Card && s.item_ids == [card]);
    assert_eq!(met.map(|s| &s.question), Some(&guide.useful[0]));
    let formats: Vec<Format> = run.steps.iter().map(|s| s.format).collect();
    assert!(formats.contains(&Format::Say) && !formats.contains(&Format::OrderWords));

    // The attempt is saved as spoken production of that card.
    let Record::Practice {
        method_key,
        item_ids,
        prompt_id,
    } = last.record.clone()
    else {
        panic!("{last:?}")
    };
    let rubric: serde_json::Map<String, serde_json::Value> = last
        .criteria
        .iter()
        .map(|x| (x.key.clone(), json!(true)))
        .collect();
    let attempt: AttemptInput = serde_json::from_value(json!({
        "domainId": "english", "methodKey": method_key, "itemIds": item_ids, "seed": 0,
        "answer": {"text": "", "rubric": rubric}, "durationSeconds": 90,
        "focusSessionId": run.session_id, "stagePosition": 0
    }))
    .unwrap();
    let saved = submit_attempt(&mut c, &attempt).unwrap();
    assert_eq!(saved.attempt.item_ids, [card]);
    // A sentence mould has no spoken question of its own.
    assert_eq!(prompt_id, None);
}

#[test]
fn a_long_english_session_writes_and_then_speaks() {
    let mut c = fresh_db();
    level(&c, "B1", Some("B2"));
    let run = start(&mut c, &input("english", 20)).unwrap();
    let used: Vec<(Format, Option<u32>)> = run
        .steps
        .iter()
        .filter(|s| s.phase == Phase::Use)
        .map(|s| (s.format, s.seconds))
        .collect();
    assert_eq!(used, [(Format::Sentence, None), (Format::Speak, Some(90))]);
}

#[test]
fn without_a_level_a_first_topic_still_ends_writing() {
    let mut c = fresh_db();
    let run = start(&mut c, &input("english", 12)).unwrap();
    assert_eq!(run.steps.last().unwrap().format, Format::Sentence);
    assert!(run.steps.iter().all(|s| s.format != Format::Say));
    // From B1, any topic does: the task is not about it, but it can use its cards.
    let mut c = fresh_db();
    level(&c, "B1", None);
    let run = start(
        &mut c,
        &LessonInput {
            module_key: Some("en-07-social".into()),
            ..input("english", 5)
        },
    )
    .unwrap();
    let last = run.steps.last().unwrap();
    assert_eq!((last.format, last.seconds), (Format::Speak, Some(45)));
}

#[test]
fn a_whole_old_library_does_not_hide_the_programme() {
    let mut c = fresh_db();
    let old = include_str!("../../starter-pack/published/2026.12.3.txt");
    let keys: Vec<String> = old
        .lines()
        .filter_map(|l| l.strip_prefix("english ")?.split(' ').next())
        .map(String::from)
        .collect();
    let pending = sp::prepare_many(&c, &[("english".into(), keys)])
        .unwrap()
        .unwrap();
    sp::commit(&mut c, &pending, &[]).unwrap();
    level(&c, "B1", Some("B2"));
    let t = today(&c, Some(0)).unwrap();
    let en = t.domains.iter().find(|d| d.domain_id == "english").unwrap();
    assert_eq!(
        (en.module_key.as_deref(), en.adds_cards),
        (Some("en-47-buying-time"), 10)
    );
    let run = start(&mut c, &input("english", 12)).unwrap();
    assert_eq!(run.added_cards, 10);
    // The next one goes on with the same topic.
    finish(&mut c, run.session_id, Some(0)).unwrap();
    let t = today(&c, Some(0)).unwrap();
    let en = t.domains.iter().find(|d| d.domain_id == "english").unwrap();
    assert_eq!(
        (en.module_key.as_deref(), en.adds_cards),
        (Some("en-47-buying-time"), 0)
    );
}

#[test]
fn speaking_about_a_phrasal_verb_answers_its_spoken_question() {
    let mut c = fresh_db();
    level(&c, "B1", Some("B2"));
    let run = start(
        &mut c,
        &LessonInput {
            module_key: Some("en-64-conversation-phrasals".into()),
            ..input("english", 12)
        },
    )
    .unwrap();
    let last = run.steps.last().unwrap();
    let Record::Practice {
        method_key,
        item_ids,
        prompt_id: Some(prompt),
    } = last.record.clone()
    else {
        panic!("{last:?}")
    };
    let rubric: serde_json::Map<String, serde_json::Value> = last
        .criteria
        .iter()
        .map(|x| (x.key.clone(), json!(true)))
        .collect();
    let attempt: AttemptInput = serde_json::from_value(json!({
        "domainId": "english", "methodKey": method_key, "itemIds": item_ids, "seed": 0,
        "answer": {"text": "", "rubric": rubric}, "durationSeconds": 90,
        "focusSessionId": run.session_id, "stagePosition": 0
    }))
    .unwrap();
    let saved = submit_attempt(&mut c, &attempt).unwrap();
    crate::db::skill_practice::log_prompt_practice(&mut c, prompt, saved.attempt.id).unwrap();
}

/// Saves the last step of a run, a speaking task, as the interface does.
fn save_speaking(c: &mut Connection, step: &Step, session: Option<i64>) -> Vec<i64> {
    let Record::Practice {
        method_key,
        item_ids,
        ..
    } = &step.record
    else {
        panic!("{step:?}")
    };
    let rubric: serde_json::Map<String, serde_json::Value> = step
        .criteria
        .iter()
        .map(|x| (x.key.clone(), json!(true)))
        .collect();
    let attempt: AttemptInput = serde_json::from_value(json!({
        "domainId": "english", "methodKey": method_key, "itemIds": item_ids, "seed": 0,
        "answer": {"text": "", "rubric": rubric}, "durationSeconds": 90,
        "focusSessionId": session, "stagePosition": session.map(|_| 0)
    }))
    .unwrap();
    submit_attempt(c, &attempt).unwrap().attempt.item_ids
}

#[test]
fn a_speaking_task_without_a_suitable_card_is_saved_without_one() {
    let mut c = fresh_db();
    level(&c, "B1", Some("B2"));
    // The library has cards that the method accepts, but none of them is in the session.
    add_all_modules(&mut c).unwrap();
    let run = start(
        &mut c,
        &LessonInput {
            module_key: Some("en-62-b1-errors".into()),
            ..input("english", 5)
        },
    )
    .unwrap();
    let last = run.steps.last().unwrap();
    assert_eq!((last.format, last.item_ids.len()), (Format::Speak, 0));
    assert!(save_speaking(&mut c, last, Some(run.session_id)).is_empty());
}

#[test]
fn speaking_rounds_change_and_can_be_saved_with_nothing_studied() {
    let mut c = fresh_db();
    add_all_modules(&mut c).unwrap();
    let mut asked = HashSet::new();
    for seed in 1..6 {
        let r = compose_round(
            &c,
            &RoundInput {
                format: "speak".into(),
                domain_id: "english".into(),
                count: None,
                seed,
            },
        )
        .unwrap();
        asked.insert(r.steps[0].question.clone());
        assert!(save_speaking(&mut c, &r.steps[0], None).is_empty());
    }
    assert!(asked.len() > 1);
}

#[test]
fn a_topic_left_behind_by_the_target_is_still_reviewed() {
    let mut c = fresh_db();
    let run = start(
        &mut c,
        &LessonInput {
            module_key: Some("en-05-phrasal-1".into()),
            ..input("english", 12)
        },
    )
    .unwrap();
    answer_all(&mut c, &run, 0);
    finish(&mut c, run.session_id, Some(0)).unwrap();
    level(&c, "B1", Some("B2"));
    c.execute(
        "UPDATE review_schedule SET due_at = '2020-01-01T00:00:00.000Z'",
        [],
    )
    .unwrap();
    let run = start(&mut c, &input("english", 12)).unwrap();
    let old: HashSet<i64> = module_items(&c, "english")
        .unwrap()
        .into_iter()
        .filter(|(_, k)| k == "en-05-phrasal-1")
        .map(|(id, _)| id)
        .collect();
    let reviewed = run
        .steps
        .iter()
        .any(|s| s.phase == Phase::Recall && s.item_ids.iter().any(|i| old.contains(i)));
    assert!(reviewed, "{:?}", run.steps);
}

/// Whether the sheet of a card says it reached `key`.
fn reached(c: &Connection, item: i64, key: &str) -> bool {
    review::card_memory(c, item)
        .unwrap()
        .milestones
        .iter()
        .any(|m| m.key == key && m.reached)
}

#[test]
fn leaving_the_reviews_for_tomorrow_does_not_touch_what_was_never_studied() {
    let mut c = fresh_db();
    for d in ["english", "history"] {
        topics(&mut c, d);
    }
    let now = db_now(&c).unwrap();
    let ids: Vec<i64> = c
        .prepare("SELECT min(p.id) FROM retrieval_prompt p JOIN knowledge_item i ON i.id = p.item_id WHERE i.domain_id = 'english' GROUP BY p.item_id LIMIT 4")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for id in &ids {
        let i: ReviewInput = serde_json::from_value(json!({"promptId": id, "rating": 3})).unwrap();
        record_review_at(&mut c, &i, now - 60 * DAY).unwrap();
    }
    let all = serde_json::from_value(json!({"scope": "today", "days": 1, "utcOffsetMinutes": 0}));
    let moved = review::postpone(&mut c, &all.unwrap()).unwrap();
    assert_eq!(moved.postponed, 4);
    // Another domain starts with its new cards, as if nothing had happened.
    let run = start(&mut c, &input("history", 12)).unwrap();
    assert!(run.steps.iter().any(|s| s.phase == Phase::Meet));
    assert_eq!(run.note, None);
}

#[test]
fn the_sheet_of_a_card_tells_recognising_remembering_and_using_apart() {
    let mut c = fresh_db();
    add_module(&mut c, "english", "en-02-core-verbs").unwrap();
    let now = db_now(&c).unwrap();
    let item = count(
        &c,
        "SELECT min(item_id) FROM retrieval_prompt WHERE knowledge_state = 'recognition'",
    );
    let prompt = |c: &Connection, state: &str| -> i64 {
        count(c, &format!("SELECT min(id) FROM retrieval_prompt WHERE item_id = {item} AND knowledge_state = '{state}'"))
    };
    let mut say = |state: &str, rating: i64, at: i64| {
        let p = prompt(&c, state);
        let i: ReviewInput =
            serde_json::from_value(json!({"promptId": p, "rating": rating})).unwrap();
        record_review_at(&mut c, &i, at).unwrap();
    };
    say("recognition", 3, now - 60 * DAY);
    say("meaning_recall", 1, now - 5 * DAY);
    say("recognition", 3, now - 3 * DAY);
    assert!(reached(&c, item, "recognised"));
    // Recognising it two months later is still recognising it.
    for key in ["recalled", "recalled_long", "applied"] {
        assert!(!reached(&c, item, key), "{key}");
    }

    let p = prompt(&c, "meaning_recall");
    let i: ReviewInput = serde_json::from_value(json!({"promptId": p, "rating": 3})).unwrap();
    record_review_at(&mut c, &i, now - DAY).unwrap();
    assert!(reached(&c, item, "recalled") && !reached(&c, item, "applied"));

    // The last step of a session, where the card is used.
    let run = start(&mut c, &input("english", 5)).unwrap();
    let step = run.steps.iter().find(|s| s.phase == Phase::Use).unwrap();
    let Record::Practice {
        method_key,
        item_ids,
        ..
    } = &step.record
    else {
        panic!("{step:?}")
    };
    let used = item_ids[0];
    assert!(!reached(&c, used, "applied"));
    let rubric: serde_json::Map<String, serde_json::Value> = step
        .criteria
        .iter()
        .map(|x| (x.key.clone(), json!(true)))
        .collect();
    let attempt: AttemptInput = serde_json::from_value(json!({
        "domainId": "english", "methodKey": method_key, "itemIds": item_ids, "seed": 1,
        "answer": {
            "fields": {"sentence_1": "One.", "sentence_2": "Two."},
            "responses": ["One."],
            "rubric": rubric,
        },
        "focusSessionId": run.session_id, "stagePosition": 0,
    }))
    .unwrap();
    submit_attempt(&mut c, &attempt).unwrap();
    assert!(reached(&c, used, "applied"));
}

#[test]
fn a_planned_length_says_what_it_brings() {
    let c = fresh_db();
    let (day, ..) = crate::db::calendar::today_string(&c, Some(0)).unwrap();
    let mut c = c;
    for (domain, minutes) in [("english", 15), ("history", 90)] {
        crate::db::calendar::set_session_max(&c, 120).unwrap();
        let b = crate::db::study_week::BlockInput {
            id: None,
            domain_id: Some(domain.into()),
            date: day.clone(),
            start_time: None,
            minutes,
        };
        crate::db::study_week::save_block(&mut c, &b).unwrap();
    }
    let t = today(&c, Some(0)).unwrap();
    let of = |id: &str| -> Vec<u32> {
        let d = t.domains.iter().find(|d| d.domain_id == id).unwrap();
        assert!(d.sizes.iter().all(|s| s.new_cards > 0));
        d.sizes.iter().map(|s| s.minutes).collect()
    };
    assert_eq!(of("english"), [5, 12, 15, 20]);
    // A guided session lasts an hour at most.
    assert_eq!(of("history"), [5, 12, 20, 60]);
    assert_eq!(of("humor"), [5, 12, 20]);
}
