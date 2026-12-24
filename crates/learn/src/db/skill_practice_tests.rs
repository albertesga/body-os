use serde_json::json;

use super::*;
use crate::db::{self, knowledge as kn, practice};
use crate::domain::exercise::AttemptAnswer;
use crate::domain::knowledge::ItemInput;

const DAY: i64 = SECS_PER_DAY;

fn fresh() -> Connection {
    db::open_in_memory().unwrap()
}

fn plan_input(skill: &str, domain: &str, assessment: &str) -> PlanInput {
    PlanInput {
        skill_key: skill.into(),
        domain_id: domain.into(),
        goal: "contar mi fin de semana 2 minutos sin parar".into(),
        frequency_per_week: 2,
        difficulty: 2,
        assessment_key: assessment.into(),
        target_repetitions: (skill == "repeated_narratives").then_some(3),
    }
}

/// An oral attempt of `en_task_repetition` with `met` of the 4 rubric criteria met.
fn attempt(conn: &mut Connection, met: usize, at: &str, repeats: Option<i64>) -> i64 {
    let ex = match practice::generate_exercise(
        conn,
        &practice::GenerateInput {
            domain_id: "english".into(),
            method_key: "en_task_repetition".into(),
            item_ids: vec![],
            seed: Some(1),
            focus_session_id: None,
        },
    )
    .unwrap()
    {
        crate::domain::exercise::Generated::Ready(e) => e,
        _ => panic!("no ejercicio"),
    };
    let mut ans = AttemptAnswer {
        notes: "Conté mi viaje".into(),
        ..Default::default()
    };
    for (i, k) in ["task", "fluency", "accuracy", "range"].iter().enumerate() {
        ans.rubric.insert((*k).into(), i < met);
    }
    let input = practice::AttemptInput {
        domain_id: "english".into(),
        method_key: ex.method_key.clone(),
        item_ids: vec![],
        seed: ex.seed,
        answer: ans,
        duration_seconds: Some(60),
        repeats_attempt_id: repeats,
        focus_session_id: None,
        stage_position: None,
    };
    practice::submit_attempt_at(conn, &input, Some(at))
        .unwrap()
        .attempt
        .id
}

fn secs(s: &str) -> i64 {
    parse_iso_secs(s).unwrap()
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn catalog_is_seeded_and_plans_are_validated() {
    let mut conn = fresh();
    assert_eq!(list_skills(&conn).unwrap().len(), 6);
    let ok = create_plan(
        &mut conn,
        &plan_input("speaking", "english", "en_oral_rubric"),
    )
    .unwrap();
    assert_eq!(ok.status, "active");
    assert!(
        ok.next_due_at.is_some(),
        "un plan sin prácticas está pendiente hoy"
    );
    // duplicates, wrong domain, foreign rubric, bad ranges
    assert!(create_plan(
        &mut conn,
        &plan_input("speaking", "english", "en_oral_rubric")
    )
    .is_err());
    assert!(create_plan(
        &mut conn,
        &plan_input("source_analysis", "english", "hi_source_rubric")
    )
    .is_err());
    assert!(create_plan(
        &mut conn,
        &plan_input("storytelling", "english", "rh_toulmin_rubric")
    )
    .is_err());
    let mut bad = plan_input("storytelling", "english", "en_oral_rubric");
    bad.frequency_per_week = 8;
    bad.difficulty = 0;
    assert!(create_plan(&mut conn, &bad).is_err());
    let mut with_target = plan_input("storytelling", "english", "en_oral_rubric");
    with_target.target_repetitions = Some(3);
    assert!(create_plan(&mut conn, &with_target).is_err());
}

#[test]
fn editing_and_pausing_keep_an_immutable_history() {
    let mut conn = fresh();
    let p = create_plan(
        &mut conn,
        &plan_input("speaking", "english", "en_oral_rubric"),
    )
    .unwrap();
    let mut edit = plan_input("speaking", "english", "en_oral_rubric");
    edit.difficulty = 3;
    update_plan(&mut conn, p.id, &edit).unwrap();
    let paused = set_plan_status(&mut conn, p.id, "paused").unwrap();
    assert!(
        paused.next_due_at.is_none(),
        "un plan pausado sale de la programación"
    );
    let h = plan_history(&conn, p.id).unwrap();
    assert_eq!(h.edits.len(), 3);
    assert!(conn
        .execute("UPDATE skill_plan_history SET reason = 'x'", [])
        .is_err());
    assert!(conn.execute("DELETE FROM skill_plan_history", []).is_err());
    assert!(update_plan(
        &mut conn,
        p.id,
        &plan_input("storytelling", "english", "en_oral_rubric")
    )
    .is_err());
}

#[test]
fn an_attempt_counts_for_the_plan_and_a_failure_brings_the_next_practice_forward() {
    let mut conn = fresh();
    let plan = create_plan(
        &mut conn,
        &plan_input("storytelling", "english", "en_oral_rubric"),
    )
    .unwrap();
    // storytelling includes en_speaking, not en_task_repetition: no log
    attempt(&mut conn, 4, "2026-12-01T10:00:00.000Z", None);
    assert_eq!(count(&conn, "SELECT count(*) FROM skill_practice_log"), 0);
    let rep = create_plan(
        &mut conn,
        &plan_input("repeated_narratives", "english", "en_oral_rubric"),
    )
    .unwrap();
    let id = attempt(&mut conn, 0, "2026-12-02T10:00:00.000Z", None);
    let h = plan_history(&conn, rep.id).unwrap();
    assert_eq!(h.practices.len(), 1);
    assert_eq!(h.practices[0].attempt_id, id);
    assert_eq!(h.practices[0].outcome, "fail");
    assert_eq!(h.practices[0].rubric_ratio, Some(0.0));
    // 2 per week = 3.5 days, failure ×0.5 → 2 days
    assert_eq!(h.practices[0].next_due_at.get(..10), Some("2026-12-04"));
    assert_eq!(plan_history(&conn, plan.id).unwrap().practices.len(), 0);
    assert!(conn
        .execute("UPDATE skill_practice_log SET outcome = 'success'", [])
        .is_err());
    assert!(conn.execute("DELETE FROM skill_practice_log", []).is_err());
}

#[test]
fn paused_plans_do_not_log_and_other_domains_are_ignored() {
    let mut conn = fresh();
    let rep = create_plan(
        &mut conn,
        &plan_input("repeated_narratives", "english", "en_oral_rubric"),
    )
    .unwrap();
    set_plan_status(&mut conn, rep.id, "paused").unwrap();
    attempt(&mut conn, 4, "2026-12-02T10:00:00.000Z", None);
    assert_eq!(count(&conn, "SELECT count(*) FROM skill_practice_log"), 0);
}

#[test]
fn repeated_narrative_completes_after_the_target_and_proposes_a_new_one() {
    let mut conn = fresh();
    let rep = create_plan(
        &mut conn,
        &plan_input("repeated_narratives", "english", "en_oral_rubric"),
    )
    .unwrap();
    let a1 = attempt(&mut conn, 2, "2026-12-01T10:00:00.000Z", None);
    let a2 = attempt(&mut conn, 3, "2026-12-04T10:00:00.000Z", Some(a1));
    let mid = get_plan(&conn, rep.id).unwrap();
    assert_eq!(mid.reference_attempt_id, Some(a1));
    assert_eq!(mid.last_attempt_id, Some(a2));
    assert_eq!(mid.status, "active");
    let a3 = attempt(&mut conn, 4, "2026-12-08T10:00:00.000Z", Some(a2));
    let done = get_plan(&conn, rep.id).unwrap();
    assert_eq!(done.status, "completed");
    assert_eq!(done.repetitions_done, 3);
    assert_eq!(done.last_attempt_id, Some(a3));
    // completed plans leave the schedule and a new narrative can be started
    assert!(done.next_due_at.is_none());
    assert!(create_plan(
        &mut conn,
        &plan_input("repeated_narratives", "english", "en_oral_rubric")
    )
    .is_ok());
    assert!(set_plan_status(&mut conn, rep.id, "active").is_err());
}

#[test]
fn queue_keeps_the_most_overdue_within_the_daily_limit_and_explains_the_rest() {
    let mut conn = fresh();
    for (skill, rub) in [
        ("speaking", "en_oral_rubric"),
        ("storytelling", "en_oral_rubric"),
        ("repeated_narratives", "en_oral_rubric"),
    ] {
        create_plan(&mut conn, &plan_input(skill, "english", rub)).unwrap();
    }
    let mut s = get_settings(&conn).unwrap();
    s.max_per_day = 2;
    update_settings(&conn, &s).unwrap();
    let now = db_now(&conn).unwrap() + DAY;
    let q = get_queue_at(&conn, Some("english"), Some(0), now).unwrap();
    assert_eq!(q.today.len(), 2);
    assert_eq!(q.deferred.len(), 1);
    assert!(q.explanation.as_deref().unwrap().contains("límite diario"));
    assert!(q.today.iter().all(|d| d.reason.contains("pendiente hoy")));
    assert!(
        q.today.iter().all(|d| !d.reason.contains('%')),
        "sin porcentajes de recuerdo"
    );
}

#[test]
fn done_today_reduces_the_room_and_not_yet_due_plans_wait() {
    let mut conn = fresh();
    create_plan(
        &mut conn,
        &plan_input("repeated_narratives", "english", "en_oral_rubric"),
    )
    .unwrap();
    attempt(&mut conn, 4, "2026-12-02T10:00:00.000Z", None);
    // next practice after 4 days (success keeps 3.5 → 4); two days later it is not due yet
    let q = get_queue_at(&conn, None, Some(0), secs("2026-12-04T09:00:00.000Z")).unwrap();
    assert!(q.today.iter().all(|d| d.kind != "plan"));
    let q = get_queue_at(&conn, None, Some(0), secs("2026-12-06T09:00:00.000Z")).unwrap();
    assert!(q.today.iter().any(|d| d.kind == "plan"));
    let same_day = get_queue_at(&conn, None, Some(0), secs("2026-12-02T20:00:00.000Z")).unwrap();
    assert_eq!(same_day.done_today, 1);
}

#[test]
fn production_prompt_ladder_follows_the_outcome() {
    let mut conn = fresh();
    let type_id: i64 = conn
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE domain_id = 'english' AND key = 'expression'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let item = kn::create_item(
        &mut conn,
        &ItemInput {
            title: "to make ends meet".into(),
            domain_id: "english".into(),
            card_type_id: type_id,
            type_fields: json!({"spanish_meaning": "llegar a fin de mes"})
                .as_object()
                .cloned()
                .unwrap(),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let prompt: i64 = conn
        .query_row("SELECT id FROM retrieval_prompt WHERE item_id = ?1 AND scheduler = 'skill' ORDER BY id LIMIT 1", [item], |r| r.get(0))
        .unwrap();
    let fsrs: i64 = conn
        .query_row(
            "SELECT id FROM retrieval_prompt WHERE item_id = ?1 AND scheduler = 'fsrs' LIMIT 1",
            [item],
            |r| r.get(0),
        )
        .unwrap();
    let a1 = attempt(&mut conn, 4, "2026-12-01T10:00:00.000Z", None);
    let first = log_prompt_practice(&mut conn, prompt, a1).unwrap();
    assert_eq!((first.ladder_step, first.interval_days), (1, 3));
    let a2 = attempt(&mut conn, 4, "2026-12-04T10:00:00.000Z", None);
    let second = log_prompt_practice(&mut conn, prompt, a2).unwrap();
    assert_eq!((second.ladder_step, second.interval_days), (2, 7)); // 3 d → 7 d
    let a3 = attempt(&mut conn, 0, "2026-12-11T10:00:00.000Z", None);
    assert_eq!(
        log_prompt_practice(&mut conn, prompt, a3)
            .unwrap()
            .ladder_step,
        1
    );
    // not for FSRS prompts, not twice for the same attempt
    assert!(log_prompt_practice(&mut conn, fsrs, a1).is_err());
    assert!(log_prompt_practice(&mut conn, prompt, a3).is_err());
    // production prompts appear in the queue when due, with a reason and no recall percentage
    let q = get_queue_at(
        &conn,
        Some("english"),
        Some(0),
        secs("2026-12-20T09:00:00.000Z"),
    )
    .unwrap();
    let d = q
        .today
        .iter()
        .chain(q.deferred.iter())
        .find(|d| d.prompt_id == Some(prompt))
        .unwrap();
    assert!(d.reason.contains("Última práctica"));
    assert!(prompt_practices(&conn, prompt).unwrap().len() == 3);
}

#[test]
fn difficulty_is_only_suggested_and_changes_with_confirmation() {
    let mut conn = fresh();
    let plan = create_plan(
        &mut conn,
        &plan_input("repeated_narratives", "english", "en_oral_rubric"),
    )
    .unwrap();
    let mut edit = plan_input("repeated_narratives", "english", "en_oral_rubric");
    edit.target_repetitions = Some(10);
    update_plan(&mut conn, plan.id, &edit).unwrap();
    attempt(&mut conn, 4, "2026-12-01T10:00:00.000Z", None);
    attempt(&mut conn, 4, "2026-12-05T10:00:00.000Z", None);
    let q = get_queue_at(
        &conn,
        Some("english"),
        Some(0),
        secs("2026-12-06T09:00:00.000Z"),
    )
    .unwrap();
    let s = q.suggestions.first().expect("sugerencia");
    assert_eq!((s.from, s.to), (2, 3));
    assert_eq!(
        get_plan(&conn, plan.id).unwrap().difficulty,
        2,
        "no cambia sin confirmación"
    );
    edit.difficulty = 3;
    update_plan(&mut conn, plan.id, &edit).unwrap();
    let q = get_queue_at(
        &conn,
        Some("english"),
        Some(0),
        secs("2026-12-06T09:00:00.000Z"),
    )
    .unwrap();
    assert!(q.suggestions.is_empty());
}

#[test]
fn settings_are_validated_and_persisted() {
    let conn = fresh();
    let mut s = get_settings(&conn).unwrap();
    assert_eq!(
        (s.max_per_day, s.ladder.clone()),
        (3, vec![1, 3, 7, 14, 30])
    );
    s.max_per_day = 5;
    assert_eq!(update_settings(&conn, &s).unwrap().max_per_day, 5);
    s.ladder = vec![5, 2];
    assert!(update_settings(&conn, &s).is_err());
}
