use rusqlite::params;
use serde_json::Value;

use super::*;
use crate::db::{self, knowledge as kn};
use crate::domain::knowledge::ItemInput;

fn fresh() -> Connection {
    db::open_in_memory().unwrap()
}

fn now_ym(conn: &Connection) -> (i64, u32) {
    conn.query_row(
        "SELECT CAST(strftime('%Y','now') AS INTEGER), CAST(strftime('%m','now') AS INTEGER)",
        [],
        |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u32)),
    )
    .unwrap()
}

fn card(conn: &mut Connection, domain: &str, title: &str) -> i64 {
    let type_id: i64 = conn
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE domain_id = ?1 ORDER BY id LIMIT 1",
            [domain],
            |r| r.get(0),
        )
        .unwrap();
    let i = ItemInput {
        title: title.into(),
        domain_id: domain.into(),
        card_type_id: type_id,
        ..Default::default()
    };
    kn::create_item(conn, &i).unwrap().id
}

/// A review `elapsed` days after the one before, with the next one far away.
fn review(conn: &Connection, item: i64, outcome: &str, elapsed: f64) {
    conn.execute(
        "INSERT INTO retrieval_prompt (item_id, knowledge_state, question_type, prompt, scheduler)
         VALUES (?1, 'meaning_recall', 'short_answer', 'q', 'fsrs')",
        [item],
    )
    .unwrap();
    let prompt = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO review_log (prompt_id, item_id, knowledge_state, question_type, attempt_no, rating, outcome,
           reviewed_at, state_after_json, next_due_at, interval_days, elapsed_days, algorithm, desired_retention)
         VALUES (?1, ?2, 'meaning_recall', 'short_answer', 1, 3, ?3, strftime('%Y-%m-%dT%H:%M:%fZ','now'), '{}',
           strftime('%Y-%m-%dT%H:%M:%fZ','now','+1 day'), 999, ?4, 'fsrs-6', 0.9)",
        params![prompt, item, outcome, elapsed],
    )
    .unwrap();
}

fn monthly(conn: &Connection) -> StoredReport {
    let (y, m) = now_ym(conn);
    generate(conn, "monthly", y, Some(m), Some(0)).unwrap()
}

#[test]
fn monthly_report_has_the_ten_sections_and_matches_the_analytics() {
    let mut conn = fresh();
    let a = card(&mut conn, "english", "break the ice");
    for _ in 0..3 {
        review(&conn, a, "success", 5.0);
    }
    let r = monthly(&conn);
    let v = &r.report;
    for key in [
        "activity",
        "domains",
        "statusReached",
        "applications",
        "goals",
        "findings",
        "milestones",
    ] {
        assert!(v.get(key).is_some(), "missing {key}");
    }
    assert!(v["findings"].get("attention").is_some() && v["findings"].get("suggestions").is_some());
    assert_eq!(v["activity"]["reviews"], 3);
    assert_eq!(v["activity"]["captured"], 1);
    // Same figure as the analytics module over the same window.
    let english = v["domains"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["domainId"] == "english")
        .unwrap();
    let reviews_done = english["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["indicators"].as_array().unwrap())
        .find(|i| i["key"] == "reviews_done")
        .unwrap();
    assert_eq!(reviews_done["value"]["current"], 3);
    assert!(v["domains"][0]["period"].is_null());
}

#[test]
fn regenerating_creates_a_new_snapshot_and_keeps_the_old_one_intact() {
    let mut conn = fresh();
    let first = monthly(&conn);
    let a = card(&mut conn, "english", "x");
    review(&conn, a, "success", 2.0);
    let second = monthly(&conn);
    assert_ne!(first.id, second.id);
    assert_eq!(list(&conn).unwrap().len(), 2);
    assert_eq!(
        get(&conn, first.id).unwrap().report["activity"]["reviews"],
        0
    );
    assert_eq!(
        get(&conn, second.id).unwrap().report["activity"]["reviews"],
        1
    );
    assert!(conn
        .execute(
            "UPDATE report_snapshot SET kind = 'yearly' WHERE id = ?1",
            [first.id]
        )
        .is_err());
    assert!(conn
        .execute("DELETE FROM report_snapshot WHERE id = ?1", [first.id])
        .is_err());
}

#[test]
fn consumption_recall_and_application_stay_separate_in_the_report() {
    let mut conn = fresh();
    for t in ["a", "b", "c"] {
        card(&mut conn, "history", t);
    }
    let r = monthly(&conn);
    let hist = r.report["domains"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["domainId"] == "history")
        .unwrap()
        .clone();
    let kinds: Vec<&str> = hist["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["consumption", "recall", "application", "activity"]);
    let recall = hist["groups"][1]["indicators"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["key"] == "recall_all")
        .unwrap()
        .clone();
    assert_eq!(recall["value"]["type"], "no_data");
}

#[test]
fn capture_without_recall_is_an_attention_finding_with_its_data() {
    let mut conn = fresh();
    for k in 0..10 {
        card(&mut conn, "english", &format!("c{k}"));
    }
    let r = monthly(&conn);
    let attention = r.report["findings"]["attention"].as_array().unwrap();
    assert!(attention
        .iter()
        .any(|f| f["ruleId"] == "capture_without_recall"
            && f["data"].as_str().unwrap().contains("10 tarjetas")));
}

#[test]
fn planned_and_completed_are_reported_separately() {
    let conn = fresh();
    let kind: String = conn
        .query_row("SELECT key FROM calendar_entry_kind LIMIT 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    for st in ["planned", "planned", "done"] {
        conn.execute(
            "INSERT INTO calendar_entry (kind_key, title, planned_on, planned_minutes, status) VALUES (?1, 't', date('now'), 25, ?2)",
            params![kind, st],
        )
        .unwrap();
    }
    let r = monthly(&conn);
    assert_eq!(
        (
            r.report["activity"]["planned"].as_i64(),
            r.report["activity"]["completed"].as_i64()
        ),
        (Some(3), Some(1))
    );
}

#[test]
fn milestones_are_corrected_by_a_new_row_never_overwritten() {
    let conn = fresh();
    let id = add_milestone(
        &conn,
        "2026-03-01",
        "Primer debate",
        Some("rhetoric"),
        "",
        None,
    )
    .unwrap();
    let fixed = add_milestone(
        &conn,
        "2026-03-02",
        "Primer debate en público",
        Some("rhetoric"),
        "",
        Some(id),
    )
    .unwrap();
    let t = timeline(&conn, None, None).unwrap();
    assert_eq!(t.len(), 1);
    assert_eq!(
        (t[0].milestone_id, t[0].date.as_str()),
        (Some(fixed), "2026-03-02")
    );
    assert!(add_milestone(&conn, "2026-03-03", "otra", None, "", Some(id)).is_err());
    assert!(conn
        .execute("UPDATE milestone SET title = 'x' WHERE id = ?1", [id])
        .is_err());
    assert!(conn
        .execute("DELETE FROM milestone WHERE id = ?1", [id])
        .is_err());
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM milestone", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 2);
}

#[test]
fn milestone_validation_and_timeline_filter() {
    let conn = fresh();
    assert!(add_milestone(&conn, "2026-13-40", "x", None, "", None).is_err());
    assert!(add_milestone(&conn, "2026-01-01", "  ", None, "", None).is_err());
    let long = "a".repeat(TEXT_MAX + 1);
    assert!(add_milestone(&conn, "2026-01-01", &long, None, "", None).is_err());
    assert!(add_milestone(&conn, "2026-01-01", "x", None, &long, None).is_err());
    add_milestone(&conn, "2026-01-10", "enero", None, "", None).unwrap();
    add_milestone(&conn, "2026-06-10", "junio", None, "", None).unwrap();
    let t = timeline(&conn, Some("2026-05-01"), Some("2026-12-31")).unwrap();
    assert_eq!(
        t.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(),
        ["junio"]
    );
}

#[test]
fn timeline_mixes_derived_and_manual_events_in_date_order() {
    let mut conn = fresh();
    let a = card(&mut conn, "english", "idiom");
    conn.execute(
        "INSERT INTO knowledge_status_history (item_id, from_status, to_status, created_at) VALUES (?1, 'captured', 'consolidated', '2026-02-01T10:00:00.000Z')",
        [a],
    )
    .unwrap();
    add_milestone(&conn, "2026-01-05", "Empecé el curso", None, "", None).unwrap();
    let t = timeline(&conn, None, None).unwrap();
    assert_eq!(t[0].origin, "manual");
    assert_eq!(t[1].origin, "derived");
    assert!(t[1].title.contains("al cabo de mucho tiempo"));
}

#[test]
fn yearly_report_lists_self_assessments_without_inferring_a_level() {
    let mut conn = fresh();
    for level in ["B1", "B1", "B2"] {
        conn.execute(
            "INSERT INTO profile_snapshot (schema_version, payload_json) VALUES (1, ?1)",
            [format!(r#"{{"data":{{"goals":[{{"domainId":"english","skillKey":null,"framework":"cefr","currentLevel":"{level}","targetLevel":"C1"}}]}}}}"#)],
        )
        .unwrap();
    }
    for k in 0..200 {
        card(&mut conn, "english", &format!("card {k}"));
    }
    let (y, _) = now_ym(&conn);
    let r = generate(&conn, "yearly", y, None, Some(0)).unwrap();
    let sa = r.report["yearly"]["englishSelfAssessments"]
        .as_array()
        .unwrap();
    assert_eq!(
        sa.iter()
            .map(|e| e["level"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["B1", "B2"]
    );
    // 200 cards captured never turn into a level: the report only lists what the user declared.
    assert!(!r.report.to_string().contains("nivel estimado"));
    assert!(r.report["yearly"]["capturedByMonth"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["count"] == 200));
}

#[test]
fn yearly_report_shows_strongest_retention_from_successful_reviews() {
    let mut conn = fresh();
    let a = card(&mut conn, "history", "Treaty of Westphalia");
    let b = card(&mut conn, "history", "Magna Carta");
    review(&conn, a, "success", 120.0);
    review(&conn, b, "success", 15.0);
    review(&conn, b, "fail", 400.0);
    let (y, _) = now_ym(&conn);
    let r = generate(&conn, "yearly", y, None, Some(0)).unwrap();
    let top = r.report["yearly"]["strongestRetention"].as_array().unwrap();
    assert_eq!(top[0]["title"], "Treaty of Westphalia");
    assert_eq!(top[1]["intervalDays"], 15.0);
}

#[test]
fn only_cards_that_go_up_to_remembered_count_as_advanced() {
    let mut conn = fresh();
    let a = card(&mut conn, "history", "a");
    let b = card(&mut conn, "history", "b");
    for (item, from, to) in [
        (a, Some("captured"), "practiced"),
        (a, Some("practiced"), "retrieved"),
        (b, Some("consolidated"), "consolidating"),
    ] {
        conn.execute(
            "INSERT INTO knowledge_status_history (item_id, from_status, to_status) VALUES (?1, ?2, ?3)",
            params![item, from, to],
        )
        .unwrap();
    }
    let r = monthly(&conn);
    let up = r.report["statusReached"].as_array().unwrap();
    assert_eq!(up.len(), 1, "{up:?}");
    assert_eq!(
        (&up[0]["status"], &up[0]["count"]),
        (&"retrieved".into(), &1.into())
    );
}

#[test]
fn goals_achieved_in_the_period_come_from_history() {
    let conn = fresh();
    conn.execute(
        "INSERT INTO study_goal (domain_id, title, target_value, measure_kind, started_on, status)
         VALUES ('english', 'Mi meta', 10, 'cards_created', date('now'), 'achieved')",
        [],
    )
    .unwrap();
    let g = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO study_goal_history (goal_id, snapshot_json) VALUES (?1, '{\"status\":\"achieved\"}')",
        [g],
    )
    .unwrap();
    let r = monthly(&conn);
    assert_eq!(r.report["goals"]["achievedInPeriod"][0]["title"], "Mi meta");
    assert_eq!(r.report["goals"]["achieved"], 1);
}

#[test]
fn invalid_periods_are_rejected() {
    let conn = fresh();
    assert!(generate(&conn, "monthly", 2026, Some(13), Some(0)).is_err());
    assert!(generate(&conn, "monthly", 2026, None, Some(0)).is_err());
    assert!(generate(&conn, "yearly", 2026, Some(3), Some(0)).is_err());
    assert!(generate(&conn, "weekly", 2026, None, Some(0)).is_err());
    assert!(matches!(get(&conn, 999), Err(AppError::NotFound(_))));
    let _ = Value::Null;
}
