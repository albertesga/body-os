use serde_json::{json, Value};

use super::*;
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
        json!({"spanish_meaning": "llegar a fin de mes"}),
    )
}

fn fsrs_prompts(conn: &Connection, item: i64) -> Vec<i64> {
    conn.prepare(
        "SELECT id FROM retrieval_prompt WHERE item_id = ?1 AND scheduler = 'fsrs' AND archived_at IS NULL ORDER BY id",
    )
    .unwrap()
    .query_map([item], |r| r.get(0))
    .unwrap()
    .collect::<Result<Vec<_>, _>>()
    .unwrap()
}

fn input(prompt_id: i64, rating: i64) -> ReviewInput {
    serde_json::from_value(json!({"promptId": prompt_id, "rating": rating})).unwrap()
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn first_review_creates_log_evidence_and_schedule() {
    let mut conn = fresh();
    let item = expression(&mut conn, "to make ends meet");
    let p = fsrs_prompts(&conn, item)[0];
    let now = db_now(&conn).unwrap();
    let r = record_review_at(&mut conn, &input(p, 3), now).unwrap();
    assert_eq!(r.outcome, "success");
    assert!(r.interval_days >= 1.0);
    assert_eq!(count(&conn, "SELECT count(*) FROM review_log"), 1);
    assert_eq!(count(&conn, "SELECT count(*) FROM review_schedule"), 1);
    assert_eq!(
        count(
            &conn,
            "SELECT count(*) FROM knowledge_evidence WHERE origin = 'review'"
        ),
        1
    );
}

#[test]
fn again_relearns_in_minutes_and_hard_is_partial() {
    let mut conn = fresh();
    let item = expression(&mut conn, "to make ends meet");
    let ps = fsrs_prompts(&conn, item);
    let now = db_now(&conn).unwrap();
    let again = record_review_at(&mut conn, &input(ps[0], 1), now).unwrap();
    assert_eq!(again.outcome, "fail");
    assert!(again.interval_days <= 0.0);
    let hard = record_review_at(&mut conn, &input(ps[1], 2), now).unwrap();
    assert_eq!(hard.outcome, "partial");
}

#[test]
fn rebuild_schedule_reproduces_the_cache() {
    let mut conn = fresh();
    let item = expression(&mut conn, "to make ends meet");
    let p = fsrs_prompts(&conn, item)[0];
    let now = db_now(&conn).unwrap();
    record_review_at(&mut conn, &input(p, 3), now).unwrap();
    record_review_at(&mut conn, &input(p, 4), now + 3 * DAY).unwrap();
    let before = load_schedule(&conn, p).unwrap().unwrap();
    conn.execute("DELETE FROM review_schedule", []).unwrap();
    let settings = get_settings(&conn).unwrap();
    let tx = conn.transaction().unwrap();
    rebuild_schedule(&tx, p, &settings).unwrap();
    tx.commit().unwrap();
    let after = load_schedule(&conn, p).unwrap().unwrap();
    assert_eq!(before.due_secs, after.due_secs);
    assert_eq!(before.reps, after.reps);
}

#[test]
fn log_is_immutable_and_corrections_supersede() {
    let mut conn = fresh();
    let item = expression(&mut conn, "to make ends meet");
    let p = fsrs_prompts(&conn, item)[0];
    let now = db_now(&conn).unwrap();
    let r = record_review_at(&mut conn, &input(p, 1), now).unwrap();
    assert!(conn
        .execute("UPDATE review_log SET rating = 4", [])
        .is_err());
    assert!(conn.execute("DELETE FROM review_log", []).is_err());
    let c = correct_review(&mut conn, r.review_id, 3).unwrap();
    assert_ne!(c.review_id, r.review_id);
    assert_eq!(count(&conn, "SELECT count(*) FROM review_log"), 2);
    // a second correction of the same review is refused
    assert!(correct_review(&mut conn, r.review_id, 4).is_err());
    let hist = prompt_history(&conn, p).unwrap();
    assert_eq!(hist.len(), 2);
}

#[test]
fn rejects_prompts_that_are_not_fsrs_and_bad_ratings() {
    let mut conn = fresh();
    let item = expression(&mut conn, "to make ends meet");
    let skill: i64 = conn
        .query_row(
            "SELECT id FROM retrieval_prompt WHERE item_id = ?1 AND scheduler <> 'fsrs' LIMIT 1",
            [item],
            |r| r.get(0),
        )
        .unwrap();
    assert!(record_review(&mut conn, &input(skill, 3)).is_err());
    let p = fsrs_prompts(&conn, item)[0];
    assert!(record_review(&mut conn, &input(p, 0)).is_err());
    assert!(record_review(&mut conn, &input(p, 5)).is_err());
}

#[test]
fn queue_limits_new_cards_and_explains_deferrals() {
    let mut conn = fresh();
    for i in 0..6 {
        expression(&mut conn, &format!("idiom number {i}"));
    }
    let mut s = get_settings(&conn).unwrap();
    s.new_per_day = 2;
    update_settings(&mut conn, &s).unwrap();
    let q = get_queue(&conn, None, None).unwrap();
    let news = q.items.iter().filter(|i| i.is_new).count();
    assert!(news <= 2, "new items {news}");
    assert!(q.explanation.is_some());
    assert!(!q.deferred.is_empty());
}

#[test]
fn postponing_is_not_a_review_and_only_moves_forward() {
    let mut conn = fresh();
    let item = expression(&mut conn, "to make ends meet");
    let p = fsrs_prompts(&conn, item)[0];
    let now = db_now(&conn).unwrap();
    record_review_at(&mut conn, &input(p, 3), now).unwrap();
    let due_before = load_schedule(&conn, p).unwrap().unwrap().due_secs;
    let later = now + 30 * DAY;
    let r = postpone_at(
        &mut conn,
        &serde_json::from_value(json!({"scope": "prompt", "id": p, "days": 5})).unwrap(),
        later,
    )
    .unwrap();
    assert_eq!(r.postponed, 1);
    assert_eq!(count(&conn, "SELECT count(*) FROM review_log"), 1);
    assert_eq!(count(&conn, "SELECT count(*) FROM review_deferral"), 1);
    let due_after = load_schedule(&conn, p).unwrap().unwrap().due_secs;
    assert!(due_after > due_before);
    assert!(conn.execute("DELETE FROM review_deferral", []).is_err());
}

#[test]
fn manual_review_date_is_an_event_not_a_review() {
    let mut conn = fresh();
    let item = expression(&mut conn, "to make ends meet");
    let p = fsrs_prompts(&conn, item)[0];
    let now = db_now(&conn).unwrap();
    record_review_at(&mut conn, &input(p, 3), now).unwrap();
    set_card_review_date(&mut conn, item, "2099-01-15", Some(0)).unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM review_log"), 1);
    assert!(
        count(
            &conn,
            "SELECT count(*) FROM review_deferral WHERE kind = 'manual_date'"
        ) >= 1
    );
    let due = load_schedule(&conn, p).unwrap().unwrap().due_secs;
    assert_eq!(iso_from_secs(due).get(..10), Some("2099-01-15"));
    assert!(set_card_review_date(&mut conn, item, "no-fecha", None).is_err());
}

#[test]
fn recall_reviews_do_not_count_as_application() {
    let mut conn = fresh();
    let item = expression(&mut conn, "to make ends meet");
    let now = db_now(&conn).unwrap();
    for (n, p) in fsrs_prompts(&conn, item).into_iter().enumerate() {
        record_review_at(&mut conn, &input(p, 3), now + n as i64 * DAY).unwrap();
    }
    let mem = card_memory_at(&conn, item, now + 60 * DAY).unwrap();
    assert!(mem
        .prompts
        .iter()
        .filter(|p| p.reps > 0)
        .all(|p| p.prompt.knowledge_state.is_declarative()));
    assert!(mem.prompts.iter().any(|p| p.reps > 0));
    let applied = count(
        &conn,
        "SELECT count(*) FROM knowledge_evidence WHERE kind = 'application'",
    );
    assert_eq!(applied, 0);
}

#[test]
fn consolidation_policy_validation_and_priority() {
    let mut conn = fresh();
    let mut p = resolve_policy(&conn, "english", "expression").unwrap();
    p.required_states.push(KnowledgeState::WrittenProduction);
    assert!(update_policy(&mut conn, &p).is_err());
    let p = resolve_policy(&conn, "english", "expression").unwrap();
    let saved = update_policy(&mut conn, &p).unwrap();
    assert_eq!(saved.required_states, p.required_states);
    let item = expression(&mut conn, "to make ends meet");
    set_card_priority(&conn, item, 2).unwrap();
    assert!(set_card_priority(&conn, item, 3).is_err());
}

#[test]
fn settings_are_validated_and_persisted() {
    let mut conn = fresh();
    let mut s = get_settings(&conn).unwrap();
    assert_eq!(s.max_reviews_per_day, 100);
    s.max_reviews_per_day = 40;
    update_settings(&mut conn, &s).unwrap();
    assert_eq!(get_settings(&conn).unwrap().max_reviews_per_day, 40);
    s.desired_retention = 0.2;
    assert!(update_settings(&mut conn, &s).is_err());
}

#[test]
fn policy_blocks_consolidated_until_every_required_state_is_reviewed() {
    let mut conn = fresh();
    let item = expression(&mut conn, "to make ends meet");
    let ps = fsrs_prompts(&conn, item);
    let now = db_now(&conn).unwrap();
    // only one state reviewed, several times on distinct days
    for d in [0, 8, 20, 40] {
        record_review_at(&mut conn, &input(ps[0], 3), now + d * DAY).unwrap();
    }
    let detail = kn::get_item(&conn, item).unwrap();
    let consolidated = detail
        .status_options
        .iter()
        .find(|o| o.status == crate::domain::knowledge::KnowledgeStatus::Consolidated)
        .unwrap();
    assert!(!consolidated.allowed);
    assert!(
        consolidated
            .missing
            .iter()
            .any(|m| m.contains("Recuerdo de")),
        "{:?}",
        consolidated.missing
    );
}
