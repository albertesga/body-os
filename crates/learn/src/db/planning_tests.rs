use serde_json::{json, Value};

use super::*;
use crate::db::review::{record_review_at, ReviewInput};
use crate::db::{self, knowledge as kn};
use crate::domain::knowledge::ItemInput;

const DAY: i64 = 86_400;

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

fn card(conn: &mut Connection, domain: &str, key: &str, title: &str, fields: Value) -> i64 {
    let i = ItemInput {
        title: title.into(),
        domain_id: domain.into(),
        card_type_id: type_id(conn, domain, key),
        type_fields: fields.as_object().cloned().unwrap_or_default(),
        ..Default::default()
    };
    kn::create_item(conn, &i).unwrap().id
}

fn expression(conn: &mut Connection, title: &str) -> i64 {
    card(
        conn,
        "english",
        "expression",
        title,
        json!({"spanish_meaning": "x"}),
    )
}

fn profile(c: &Connection) {
    c.execute("INSERT OR IGNORE INTO user_profile (id) VALUES (1)", [])
        .unwrap();
    c.execute("UPDATE user_profile SET onboarding_completed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1", []).unwrap();
    c.execute("UPDATE learning_budget SET daily_minutes = 60, sessions_per_week = 5, weekly_minutes = 300, review_share_pct = 50, max_new_concepts = 10", []).unwrap();
    c.execute("INSERT OR REPLACE INTO user_domain_config (domain_id, is_selected, weekly_minutes, preferred_format) VALUES ('english', 1, 120, 'focus')", []).unwrap();
    for d in 0..7 {
        c.execute("INSERT OR REPLACE INTO weekly_availability (day_of_week, is_study_day, available_minutes) VALUES (?1, 1, 60)", [d]).unwrap();
    }
}

fn today(c: &Connection) -> String {
    today_string(c, Some(0)).unwrap().0
}

fn prompt_in_state(c: &Connection, item: i64, state: &str) -> i64 {
    c.query_row("SELECT id FROM retrieval_prompt WHERE item_id = ?1 AND knowledge_state = ?2 AND scheduler = 'fsrs' AND archived_at IS NULL ORDER BY id LIMIT 1", params![item, state], |r| r.get(0)).unwrap()
}

fn review(c: &mut Connection, item: i64, state: &str) {
    let prompt = prompt_in_state(c, item, state);
    let now = crate::db::review::db_now(c).unwrap();
    let i: ReviewInput = serde_json::from_value(json!({"promptId": prompt, "rating": 3})).unwrap();
    record_review_at(c, &i, now).unwrap();
}

fn make_overdue(c: &Connection, days: i64) {
    let secs = crate::db::review::db_now(c).unwrap() - days * DAY;
    c.execute(
        "UPDATE review_schedule SET due_at = ?1",
        [crate::domain::review::iso_from_secs(secs)],
    )
    .unwrap();
}

#[test]
fn without_a_profile_the_plan_asks_for_one() {
    let c = fresh();
    assert_eq!(
        get_plan(&c, None, false, Some(0)).unwrap().status,
        "no_profile"
    );
}

#[test]
fn plan_mixes_new_material_and_respects_the_budget() {
    let mut c = fresh();
    profile(&c);
    for t in ["a", "b", "c"] {
        expression(&mut c, t);
    }
    let p = get_plan(&c, None, false, Some(0)).unwrap();
    assert_eq!(p.status, "ready");
    assert!(p.planned_minutes > 0 && p.planned_minutes <= 60);
    assert!(p.blocks.iter().any(|b| b.kind == "new"));
    assert_eq!(p, get_plan(&c, None, false, Some(0)).unwrap());
}

#[test]
fn overdue_reviews_become_a_capped_review_block() {
    let mut c = fresh();
    profile(&c);
    let item = expression(&mut c, "make ends meet");
    review(&mut c, item, "meaning_recall");
    make_overdue(&c, 10);
    let p = get_plan(&c, None, false, Some(0)).unwrap();
    assert!(p.blocks.iter().any(|b| b.kind == "review"));
    assert!(
        p.blocks
            .iter()
            .filter(|b| b.kind == "review")
            .map(|b| b.minutes)
            .sum::<u32>()
            <= 30
    );
}

#[test]
fn rest_day_is_empty_but_a_light_plan_can_be_requested() {
    let mut c = fresh();
    profile(&c);
    expression(&mut c, "a");
    cal_db::add_rest_day(&c, &today(&c), "descanso").unwrap();
    let p = get_plan(&c, None, false, Some(0)).unwrap();
    assert_eq!(p.status, "rest");
    assert!(p.notes[0].contains("día de descanso"));
    let l = get_plan(&c, None, true, Some(0)).unwrap();
    assert_eq!((l.status.as_str(), l.budget_minutes), ("ready", 30));
}

#[test]
fn completed_time_today_reduces_the_plan() {
    let mut c = fresh();
    profile(&c);
    expression(&mut c, "a");
    let full = get_plan(&c, None, false, Some(0)).unwrap().budget_minutes;
    assert_eq!(full, 60);
    c.execute(
        "INSERT INTO focus_session (domain_id, origin, objective, status, started_at, ended_at, active_seconds, planned_minutes) VALUES ('english', 'domain', 'x', 'completed', strftime('%Y-%m-%dT%H:%M:%fZ','now'), strftime('%Y-%m-%dT%H:%M:%fZ','now'), 2400, 40)",
        [],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        get_plan(&c, None, false, Some(0)).unwrap().budget_minutes,
        20
    );
}

#[test]
fn past_dates_are_rejected() {
    let c = fresh();
    profile(&c);
    assert!(get_plan(&c, Some("2000-01-01"), false, Some(0)).is_err());
}

fn block(kind: &str, m: u32) -> AcceptBlock {
    AcceptBlock {
        kind_key: kind.into(),
        domain_id: Some("english".into()),
        title: "Bloque".into(),
        minutes: m,
        linked_kind: None,
        linked_id: None,
        notes: "motivo".into(),
    }
}

#[test]
fn accepting_blocks_creates_plan_entries_without_starting_anything() {
    let mut c = fresh();
    let d = today(&c);
    let ids = accept_blocks(&mut c, &d, &[block("focus", 30), block("practice", 15)]).unwrap();
    assert_eq!(ids.len(), 2);
    let n: i64 = c
        .query_row(
            "SELECT count(*) FROM calendar_entry WHERE origin = 'plan' AND status = 'planned'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 2);
    assert_eq!(
        c.query_row::<i64, _, _>("SELECT count(*) FROM focus_session", [], |r| r.get(0))
            .unwrap(),
        0
    );
}

#[test]
fn a_bad_block_creates_nothing() {
    let mut c = fresh();
    let d = today(&c);
    assert!(accept_blocks(&mut c, &d, &[block("focus", 30), block("focus", 200)]).is_err());
    assert!(accept_blocks(&mut c, &d, &[]).is_err());
    assert_eq!(
        c.query_row::<i64, _, _>("SELECT count(*) FROM calendar_entry", [], |r| r.get(0))
            .unwrap(),
        0
    );
}

#[test]
fn overdue_recommendation_and_dismissal_until_data_changes() {
    let mut c = fresh();
    let item = expression(&mut c, "make ends meet");
    review(&mut c, item, "meaning_recall");
    assert!(get_recommendations(&c, false, Some(0))
        .unwrap()
        .items
        .is_empty());
    make_overdue(&c, 4);
    let r = get_recommendations(&c, false, Some(0)).unwrap();
    assert_eq!(r.items[0].rule_key, "overdue_review");
    let it = &r.items[0];
    let fb = FeedbackInput {
        rule_key: it.rule_key.clone(),
        subject_kind: it.subject_kind.clone(),
        subject_id: it.subject_id.clone(),
        fingerprint: it.fingerprint.clone(),
        until_on: None,
    };
    dismiss(&c, &fb).unwrap();
    assert!(get_recommendations(&c, false, Some(0))
        .unwrap()
        .items
        .is_empty());
    // A second overdue review changes the data, so the recommendation returns.
    let item2 = expression(&mut c, "break the ice");
    review(&mut c, item2, "meaning_recall");
    make_overdue(&c, 4);
    assert_eq!(
        get_recommendations(&c, false, Some(0)).unwrap().items.len(),
        1
    );
    // Feedback is append-only.
    assert!(c
        .execute("DELETE FROM recommendation_feedback", [])
        .is_err());
}

#[test]
fn snooze_validates_the_date_and_hides_the_recommendation() {
    let mut c = fresh();
    let item = expression(&mut c, "x");
    review(&mut c, item, "meaning_recall");
    make_overdue(&c, 3);
    let it = get_recommendations(&c, false, Some(0)).unwrap().items[0].clone();
    let mut fb = FeedbackInput {
        rule_key: it.rule_key,
        subject_kind: it.subject_kind,
        subject_id: it.subject_id,
        fingerprint: it.fingerprint,
        until_on: Some("2000-01-01".into()),
    };
    assert!(snooze(&c, &fb, Some(0)).is_err());
    let (_, day, _) = today_string(&c, Some(0)).unwrap();
    fb.until_on = Some(local_date_string(day + 7));
    snooze(&c, &fb, Some(0)).unwrap();
    assert!(get_recommendations(&c, false, Some(0))
        .unwrap()
        .items
        .is_empty());
    fb.rule_key = "nope".into();
    assert!(dismiss(&c, &fb).is_err());
}

#[test]
fn receptive_only_vocabulary_needs_three_cards_without_oral_practice() {
    let mut c = fresh();
    let cards: Vec<i64> = ["a", "b", "c"]
        .iter()
        .map(|t| expression(&mut c, t))
        .collect();
    for id in &cards {
        review(&mut c, *id, "meaning_recall");
    }
    let r = get_recommendations(&c, false, Some(0)).unwrap();
    assert!(r
        .items
        .iter()
        .any(|x| x.rule_key == "receptive_only_vocabulary" && x.action.target_ids.len() == 3));
    // Oral practice on one card removes it from the list; under the minimum the rule is silent.
    c.execute(
        "INSERT INTO practice_attempt (method_key, domain_id, item_id, seed, exercise_json, answer_json, dimension_key, occurred_at) VALUES ('en_speaking', 'english', ?1, 1, '{}', '{}', (SELECT key FROM capability_dimension LIMIT 1), strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        [cards[0]],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = get_recommendations(&c, false, Some(0)).unwrap();
    assert!(!r
        .items
        .iter()
        .any(|x| x.rule_key == "receptive_only_vocabulary"));
}

#[test]
fn timeline_rule_needs_five_dated_events() {
    let mut c = fresh();
    c.execute("INSERT INTO knowledge_topic (domain_id, name, norm_name) VALUES ('history', 'República romana', 'republica romana')", []).unwrap();
    let topic = c.last_insert_rowid();
    for n in 0..5 {
        let id = card(
            &mut c,
            "history",
            "event",
            &format!("Evento {n}"),
            json!({"date": {"start": {"year": -500 + n}, "precision": "year", "certainty": "certain"}}),
        );
        c.execute(
            "INSERT INTO knowledge_item_topic (item_id, topic_id) VALUES (?1, ?2)",
            params![id, topic],
        )
        .unwrap();
        if n == 3 {
            let r = get_recommendations(&c, true, Some(0)).unwrap();
            assert!(!r
                .items
                .iter()
                .any(|x| x.rule_key == "timeline_reconstruction"));
        }
    }
    let r = get_recommendations(&c, true, Some(0)).unwrap();
    let t = r
        .items
        .iter()
        .find(|x| x.rule_key == "timeline_reconstruction")
        .expect("timeline rule");
    assert!(t.why[0].text.contains("5 acontecimientos"));
}

#[test]
fn connect_concepts_disappears_once_a_typed_link_exists() {
    let mut c = fresh();
    c.execute("INSERT INTO knowledge_topic (domain_id, name, norm_name) VALUES ('history', 'Roma', 'roma')", []).unwrap();
    let topic = c.last_insert_rowid();
    let a = card(&mut c, "history", "event", "A", json!({}));
    let b = card(&mut c, "history", "event", "B", json!({}));
    for id in [a, b] {
        c.execute(
            "INSERT INTO knowledge_item_topic (item_id, topic_id) VALUES (?1, ?2)",
            params![id, topic],
        )
        .unwrap();
    }
    let r = get_recommendations(&c, true, Some(0)).unwrap();
    assert!(
        !r.items.iter().any(|x| x.rule_key == "connect_concepts"),
        "not yet recalled"
    );
    c.execute("UPDATE knowledge_item SET status = 'retrieved'", [])
        .unwrap();
    let r = get_recommendations(&c, true, Some(0)).unwrap();
    assert!(r.items.iter().any(|x| x.rule_key == "connect_concepts"));
    c.execute("INSERT INTO graph_link (from_kind, from_id, to_kind, to_id, relation_type) VALUES ('card', ?1, 'card', ?2, 'occurred_before')", params![b, a]).unwrap();
    let r = get_recommendations(&c, true, Some(0)).unwrap();
    assert!(!r.items.iter().any(|x| x.rule_key == "connect_concepts"));
}

#[test]
fn revisit_source_points_to_the_citation() {
    let mut c = fresh();
    let id = expression(&mut c, "x");
    c.execute(
        "INSERT INTO knowledge_source (kind, title) VALUES ('book', 'Libro')",
        [],
    )
    .unwrap();
    let s = c.last_insert_rowid();
    c.execute(
        "INSERT INTO knowledge_item_source (item_id, source_id, page) VALUES (?1, ?2, '12')",
        params![id, s],
    )
    .unwrap();
    let r = get_recommendations(&c, true, Some(0)).unwrap();
    let v = r
        .items
        .iter()
        .find(|x| x.rule_key == "revisit_source")
        .expect("revisit");
    assert!(v.title.contains("p. 12"));
}
