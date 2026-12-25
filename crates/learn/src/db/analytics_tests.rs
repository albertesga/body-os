use rusqlite::params;

use super::*;
use crate::db::{self, knowledge as kn};
use crate::domain::analytics::stats::Trend;
use crate::domain::knowledge::ItemInput;

fn fresh() -> Connection {
    db::open_in_memory().unwrap()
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

fn prompt(conn: &Connection, item: i64, state: &str) -> i64 {
    conn.execute(
        "INSERT INTO retrieval_prompt (item_id, knowledge_state, question_type, prompt, scheduler)
         VALUES (?1, ?2, 'short_answer', 'q', CASE WHEN ?2 IN ('recognition','meaning_recall','form_recall','contextual_use') THEN 'fsrs' ELSE 'skill' END)",
        params![item, state],
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// Inserts `n` reviews of a prompt, the first `ok` successful, `days_ago` days before now.
#[allow(clippy::too_many_arguments)]
fn reviews(
    conn: &Connection,
    prompt_id: i64,
    item: i64,
    state: &str,
    ok: u32,
    n: u32,
    days_ago: i64,
    elapsed: f64,
) {
    for k in 0..n {
        let outcome = if k < ok { "success" } else { "fail" };
        conn.execute(
            "INSERT INTO review_log (prompt_id, item_id, knowledge_state, question_type, attempt_no, rating,
               outcome, reviewed_at, elapsed_days, state_after_json, next_due_at, algorithm, desired_retention)
             VALUES (?1, ?2, ?3, 'short_answer', 1, ?4, ?5,
               strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?6), ?7, '{}', strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '+1 day'), 'fsrs-6', 0.9)",
            params![prompt_id, item, state, if k < ok { 3 } else { 1 }, outcome,
                    format!("-{days_ago} days"), elapsed],
        )
        .unwrap();
    }
}

fn indicator<'a>(a: &'a DomainAnalytics, key: &str) -> &'a Indicator {
    a.groups
        .iter()
        .flat_map(|g| g.indicators.iter())
        .find(|i| i.key == key)
        .unwrap_or_else(|| panic!("indicator {key}"))
}

#[test]
fn empty_database_shows_no_data_not_zero_trends() {
    let conn = fresh();
    let a = domain_analytics(&conn, "english", Period::D30, Some(0)).unwrap();
    assert_eq!(indicator(&a, "recall_all").value, IndicatorValue::NoData);
    assert_eq!(
        indicator(&a, "recall_long_term").value,
        IndicatorValue::NoData
    );
    assert!(a.practice_by_dimension.is_empty() && a.rubrics.is_empty());
    cross_domain(&conn, Period::All, Some(0)).unwrap();
    let d = dashboard(&conn, Some(0)).unwrap();
    assert!(d.plan.is_empty() && d.active_goals.is_empty());
}

#[test]
fn unknown_domain_is_not_found() {
    let conn = fresh();
    assert!(matches!(
        domain_analytics(&conn, "nope", Period::D7, Some(0)),
        Err(AppError::NotFound(_))
    ));
}

#[test]
fn enough_observations_report_a_trend() {
    let mut conn = fresh();
    let item = card(&mut conn, "english", "break the ice");
    let p = prompt(&conn, item, "meaning_recall");
    reviews(&conn, p, item, "meaning_recall", 38, 40, 2, 3.0); // current ≈ 95 %
    reviews(&conn, p, item, "meaning_recall", 20, 40, 40, 3.0); // previous (30–60 d ago) = 50 %
    let a = domain_analytics(&conn, "english", Period::D30, Some(0)).unwrap();
    match &indicator(&a, "recall_all").value {
        IndicatorValue::Proportion { comparison } => {
            assert_eq!(comparison.trend, Trend::Improvement);
            assert_eq!((comparison.current_n, comparison.previous_n), (40, 40));
        }
        v => panic!("{v:?}"),
    }
}

#[test]
fn few_observations_are_insufficient_even_if_rate_jumps() {
    let mut conn = fresh();
    let item = card(&mut conn, "english", "idiom");
    let p = prompt(&conn, item, "meaning_recall");
    reviews(&conn, p, item, "meaning_recall", 4, 5, 2, 3.0);
    reviews(&conn, p, item, "meaning_recall", 1, 5, 40, 3.0);
    let a = domain_analytics(&conn, "english", Period::D30, Some(0)).unwrap();
    match &indicator(&a, "recall_all").value {
        IndicatorValue::Proportion { comparison } => {
            assert_eq!(comparison.trend, Trend::Insufficient);
            assert!(comparison.absolute_change.unwrap() > 0.5);
        }
        v => panic!("{v:?}"),
    }
}

#[test]
fn meaning_and_form_recall_are_separate_indicators() {
    let mut conn = fresh();
    let item = card(&mut conn, "english", "make do");
    let pm = prompt(&conn, item, "meaning_recall");
    let pf = prompt(&conn, item, "form_recall");
    reviews(&conn, pm, item, "meaning_recall", 9, 10, 1, 2.0);
    reviews(&conn, pf, item, "form_recall", 3, 10, 1, 2.0);
    let a = domain_analytics(&conn, "english", Period::D7, Some(0)).unwrap();
    let rate = |k: &str| match &indicator(&a, k).value {
        IndicatorValue::Proportion { comparison } => comparison.current_rate.unwrap(),
        v => panic!("{v:?}"),
    };
    assert!((rate("recall_meaning") - 0.9).abs() < 1e-9);
    assert!((rate("recall_form") - 0.3).abs() < 1e-9);
    assert!((rate("recall_all") - 0.6).abs() < 1e-9);
}

#[test]
fn long_term_recall_uses_elapsed_days_threshold() {
    let mut conn = fresh();
    let item = card(&mut conn, "history", "Treaty");
    let p = prompt(&conn, item, "meaning_recall");
    reviews(&conn, p, item, "meaning_recall", 5, 5, 1, 3.0);
    reviews(&conn, p, item, "meaning_recall", 2, 4, 1, 45.0);
    let a = domain_analytics(&conn, "history", Period::D7, Some(0)).unwrap();
    match &indicator(&a, "recall_long_term").value {
        IndicatorValue::Proportion { comparison } => assert_eq!(comparison.current_n, 4),
        v => panic!("{v:?}"),
    }
}

#[test]
fn domains_are_independent() {
    let mut conn = fresh();
    let item = card(&mut conn, "english", "e");
    let p = prompt(&conn, item, "meaning_recall");
    reviews(&conn, p, item, "meaning_recall", 3, 3, 1, 1.0);
    let hist = domain_analytics(&conn, "history", Period::D7, Some(0)).unwrap();
    assert_eq!(indicator(&hist, "recall_all").value, IndicatorValue::NoData);
}

#[test]
fn capture_is_consumption_and_never_recall() {
    let mut conn = fresh();
    card(&mut conn, "english", "a");
    card(&mut conn, "english", "b");
    let a = domain_analytics(&conn, "english", Period::D7, Some(0)).unwrap();
    let cap = indicator(&a, "captured");
    assert_eq!(cap.kind, IndicatorKind::Consumption);
    match cap.value {
        IndicatorValue::Count { current, .. } => assert_eq!(current, 2),
        _ => panic!(),
    }
    assert_eq!(indicator(&a, "recall_all").value, IndicatorValue::NoData);
}

#[test]
fn rubrics_show_distribution_with_validity_note_and_no_total() {
    let mut conn = fresh();
    let item = card(&mut conn, "english", "story");
    let p = prompt(&conn, item, "spoken_production");
    let method: String = conn
        .query_row("SELECT key FROM practice_method LIMIT 1", [], |r| r.get(0))
        .unwrap();
    for ratio in [0.1, 0.5, 0.9] {
        conn.execute(
            "INSERT INTO practice_attempt (method_key, domain_id, seed, exercise_json, answer_json, dimension_key, occurred_at)
             VALUES (?1, 'english', 1, '{}', '{}', 'en_oral', strftime('%Y-%m-%dT%H:%M:%fZ','now','-1 day'))",
            [&method],
        )
        .unwrap();
        let attempt = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO skill_practice_log (prompt_id, practice_attempt_id, outcome, rubric_ratio, occurred_at, next_due_at)
             VALUES (?1, ?2, 'partial', ?3, strftime('%Y-%m-%dT%H:%M:%fZ','now','-1 day'), strftime('%Y-%m-%dT%H:%M:%fZ','now','+3 day'))",
            params![p, attempt, ratio],
        )
        .unwrap();
    }
    let a = domain_analytics(&conn, "english", Period::D7, Some(0)).unwrap();
    assert_eq!(a.rubrics.len(), 1);
    let r = &a.rubrics[0];
    assert_eq!((r.n, r.bands, r.median), (3, [1, 0, 1, 0, 1], Some(0.5)));
    assert!(a.rubric_note.contains("no es una medida validada"));
    let json = serde_json::to_string(&a).unwrap();
    assert!(
        !json.contains("overall") && !json.contains("total_score") && !json.contains("average")
    );
}

#[test]
fn analytics_never_modify_history() {
    let mut conn = fresh();
    let item = card(&mut conn, "english", "x");
    let p = prompt(&conn, item, "meaning_recall");
    reviews(&conn, p, item, "meaning_recall", 3, 6, 1, 1.0);
    let count = |c: &Connection| -> i64 {
        c.query_row("SELECT COUNT(*) FROM review_log", [], |r| r.get(0))
            .unwrap()
    };
    let before = count(&conn);
    for period in [
        Period::D7,
        Period::D30,
        Period::D90,
        Period::M6,
        Period::Y1,
        Period::All,
    ] {
        cross_domain(&conn, period, Some(0)).unwrap();
    }
    assert_eq!(count(&conn), before);
}

#[test]
fn planned_and_completed_are_distinct_numbers() {
    let conn = fresh();
    let kind: String = conn
        .query_row("SELECT key FROM calendar_entry_kind LIMIT 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    let today: String = conn
        .query_row("SELECT date('now')", [], |r| r.get(0))
        .unwrap();
    for (i, st) in ["planned", "done", "planned"].iter().enumerate() {
        conn.execute(
            "INSERT INTO calendar_entry (kind_key, title, planned_on, planned_minutes, status)
             VALUES (?1, ?2, ?3, 25, ?4)",
            params![kind, format!("t{i}"), today, st],
        )
        .unwrap();
    }
    let d = dashboard(&conn, Some(0)).unwrap();
    assert_eq!((d.plan_planned, d.plan_completed), (3, 1));
    let c = cross_domain(&conn, Period::D7, Some(0)).unwrap();
    assert_eq!(
        (
            c.planned_vs_completed.planned,
            c.planned_vs_completed.completed
        ),
        (3, 1)
    );
}

#[test]
fn analytics_references_are_linked_to_methodologies() {
    let conn = fresh();
    let linked: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM method_reference WHERE reference_id = 'JEONG-2015'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(linked > 0);
    let verification: String = conn
        .query_row(
            "SELECT verification FROM evidence_reference WHERE id = 'NEWCOMBE-1998'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(verification, "metadata_only");
}

#[test]
fn recall_needs_memory_and_another_day() {
    let mut conn = fresh();
    let item = card(&mut conn, "english", "e");
    let p = prompt(&conn, item, "meaning_recall");
    let r = prompt(&conn, item, "recognition");
    let recalled = |c: &Connection| match indicator(
        &domain_analytics(c, "english", Period::D7, Some(0)).unwrap(),
        "recall_all",
    )
    .value
    .clone()
    {
        IndicatorValue::Proportion { comparison } => {
            Some((comparison.current_successes, comparison.current_n))
        }
        _ => None,
    };
    reviews(&conn, p, item, "meaning_recall", 5, 5, 2, 0.0);
    reviews(&conn, r, item, "recognition", 3, 3, 1, 1.0);
    assert_eq!(recalled(&conn), None);
    reviews(&conn, p, item, "meaning_recall", 4, 5, 1, 1.0);
    assert_eq!(recalled(&conn), Some((4, 5)));
}

#[test]
fn a_corrected_rating_counts_once() {
    let mut conn = fresh();
    let item = card(&mut conn, "english", "e");
    let p = prompt(&conn, item, "meaning_recall");
    reviews(&conn, p, item, "meaning_recall", 0, 1, 1, 2.0);
    conn.execute_batch(
        "INSERT INTO review_log (prompt_id, item_id, knowledge_state, question_type, attempt_no, rating, outcome,
           reviewed_at, elapsed_days, state_after_json, next_due_at, algorithm, desired_retention, voids_id)
         SELECT prompt_id, item_id, knowledge_state, question_type, attempt_no, 3, 'success',
           reviewed_at, elapsed_days, state_after_json, next_due_at, algorithm, desired_retention, id FROM review_log",
    )
    .unwrap();
    let a = domain_analytics(&conn, "english", Period::D7, Some(0)).unwrap();
    match &indicator(&a, "recall_all").value {
        IndicatorValue::Proportion { comparison } => {
            assert_eq!((comparison.current_successes, comparison.current_n), (1, 1));
        }
        v => panic!("{v:?}"),
    }
    match &indicator(&a, "reviews_done").value {
        IndicatorValue::Count { current, .. } => assert_eq!(*current, 1),
        v => panic!("{v:?}"),
    }
}
