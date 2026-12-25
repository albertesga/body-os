use rusqlite_migration::{Migrations, M};
use serde_json::json;

use super::*;
use crate::db::extraction::{approve, prepare_card, set_rejected, CandidateStatus};
use crate::db::focus::daily_plan;
use crate::db::sources::tests_support::source_input;
use crate::db::video::{add_marker, create_video_source};
use crate::db::video_sessions::{
    finish_session, record_activity, start_session, ActivityInput, NoteInput, StartInput,
};
use crate::db::{self, migrations};
use crate::domain::focus::DailyPlan;
use crate::domain::knowledge::SourceKind;
use crate::domain::video::{MarkerKind, VideoKind, VideoLocation, VideoSourceInput};

const T0: i64 = 1_800_000_000;

fn video(conn: &mut Connection) -> i64 {
    create_video_source(
        conn,
        &source_input(SourceKind::Video, "Roma", "https://example.org/v"),
        &VideoSourceInput {
            video_kind: VideoKind::Documentary,
            location: VideoLocation::Web,
            local_path: String::new(),
            duration: String::new(),
            language: String::new(),
        },
    )
    .unwrap()
    .source
    .id
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn note(conn: &mut Connection, id: i64, at: &str, kind: NoteKind, body: &str) {
    vs::add_note(
        conn,
        id,
        &NoteInput {
            at: at.into(),
            kind,
            body: body.into(),
        },
        T0,
    )
    .unwrap();
}

fn activity(conn: &mut Connection, id: i64, key: &str, seconds: u32, response: serde_json::Value) {
    record_activity(
        conn,
        &ActivityInput {
            session_id: id,
            type_key: key.into(),
            seconds,
            window_start: None,
            response,
            from_prompt: false,
        },
    )
    .unwrap();
}

/// A finished session of `domain` on a new video.
fn session(conn: &mut Connection, domain: &str) -> (i64, i64) {
    let sid = video(conn);
    let s = start_session(
        conn,
        &StartInput {
            source_id: sid,
            domain_id: domain.into(),
            objective: String::new(),
            pause_interval_minutes: None,
            activity_keys: vec![],
        },
        T0,
    )
    .unwrap();
    (sid, s.id)
}

fn finish(conn: &mut Connection, id: i64) {
    // The heartbeat of the watch view keeps the session from being treated as abandoned.
    vs::touch(conn, id, 890, T0 + 890).unwrap();
    finish_session(conn, id, "", Some(900), T0 + 900).unwrap();
}

#[test]
fn consolidation_needs_a_finished_session() {
    let mut conn = db::open_in_memory().unwrap();
    let (_, id) = session(&mut conn, "history");
    assert!(matches!(
        get_consolidation(&conn, id, T0),
        Err(AppError::Conflict(_))
    ));
    finish(&mut conn, id);
    assert!(get_consolidation(&conn, id, T0 + 1000).is_ok());
}

#[test]
fn shows_concepts_questions_notes_and_verification_from_the_session() {
    let mut conn = db::open_in_memory().unwrap();
    let (_, id) = session(&mut conn, "history");
    note(&mut conn, id, "1:00", NoteKind::Concept, "Pax Romana");
    note(&mut conn, id, "2:00", NoteKind::Concept, "Principado");
    note(
        &mut conn,
        id,
        "3:00",
        NoteKind::Question,
        "¿Por qué cayó la República?",
    );
    note(
        &mut conn,
        id,
        "4:00",
        NoteKind::Verify,
        "¿Fecha exacta de Actium?",
    );
    note(&mut conn, id, "5:00", NoteKind::Note, "Augusto");
    activity(
        &mut conn,
        id,
        "hi_source_check",
        300,
        json!({"claims": ["Actium fue en el 31 a. C."], "plan": ""}),
    );
    finish(&mut conn, id);
    let c = get_consolidation(&conn, id, T0 + 1000).unwrap();
    assert_eq!(
        c.concept_proposals
            .iter()
            .map(|p| p.text.as_str())
            .collect::<Vec<_>>(),
        ["Pax Romana", "Principado"]
    );
    assert_eq!(c.questions.len(), 1);
    assert_eq!(c.verify_notes.len(), 1);
    assert_eq!(c.source_checks, ["Actium fue en el 31 a. C."]);
    assert_eq!(c.session.notes.len(), 5);
    assert!(c.session.notes.iter().all(|n| n.seconds.is_some()));
    assert!(c.candidates.is_empty() && c.follow_ups.is_empty());
}

#[test]
fn confirming_concepts_does_not_duplicate() {
    let mut conn = db::open_in_memory().unwrap();
    let (sid, id) = session(&mut conn, "history");
    conn.execute(
        "UPDATE knowledge_source SET main_concepts_json = '[\"Pax Romana\"]' WHERE id = ?1",
        [sid],
    )
    .unwrap();
    note(&mut conn, id, "1:00", NoteKind::Concept, "pax romana");
    finish(&mut conn, id);
    let c = get_consolidation(&conn, id, T0 + 1000).unwrap();
    assert!(c.concept_proposals[0].confirmed);
    let c = confirm_concepts(
        &mut conn,
        id,
        &["pax romana".into(), "Principado".into()],
        T0 + 1000,
    )
    .unwrap();
    assert_eq!(c.main_concepts, ["Pax Romana", "Principado"]);
}

#[test]
fn proposals_carry_the_users_text_and_a_suggested_type() {
    let mut conn = db::open_in_memory().unwrap();
    let (sid, id) = session(&mut conn, "english");
    activity(
        &mut conn,
        id,
        "en_vocabulary",
        100,
        json!({"words": ["to bolster", "to wane"]}),
    );
    note(
        &mut conn,
        id,
        "2:00",
        NoteKind::Question,
        "What does wane mean?",
    );
    add_marker(
        &mut conn,
        sid,
        MarkerKind::Mark,
        "25:10",
        "Cruce del Rubicón",
        "",
    )
    .unwrap();
    add_marker(&mut conn, sid, MarkerKind::Mark, "26:00", "", "").unwrap(); // no label: no proposal
    finish(&mut conn, id);
    let c = generate_candidates(&mut conn, id, T0 + 1000).unwrap();
    let by_title = |t: &str| {
        c.candidates
            .iter()
            .find(|x| x.title == t)
            .unwrap_or_else(|| panic!("{t}"))
    };
    assert_eq!(c.candidates.len(), 4);
    for t in ["to bolster", "to wane"] {
        let x = by_title(t);
        assert_eq!(
            (
                x.suggested_domain_id.as_deref(),
                x.suggested_type_key.as_deref()
            ),
            (Some("english"), Some("word"))
        );
        assert_eq!(x.status, CandidateStatus::Pending);
        assert_eq!(x.video_session_id, Some(id));
    }
    assert_eq!(
        by_title("What does wane mean?")
            .suggested_type_key
            .as_deref(),
        Some("note")
    );
    let mark = by_title("Cruce del Rubicón");
    assert!(mark.timestamp_id.is_some() && mark.origin_label.contains("25:10"));
    // Regenerating adds nothing, and no card exists yet.
    let again = generate_candidates(&mut conn, id, T0 + 1000).unwrap();
    assert_eq!(again.candidates.len(), 4);
    assert_eq!(count(&conn, "SELECT count(*) FROM knowledge_item"), 0);
}

#[test]
fn history_activities_suggest_person_event_and_custom_domains_fall_back_to_note() {
    let mut conn = db::open_in_memory().unwrap();
    let (_, id) = session(&mut conn, "history");
    activity(
        &mut conn,
        id,
        "hi_people_events",
        100,
        json!({"people": ["Augusto"], "events": ["Batalla de Actium"]}),
    );
    activity(
        &mut conn,
        id,
        "hi_timeline",
        200,
        json!({"events": ["49 a. C. — Rubicón"]}),
    );
    activity(
        &mut conn,
        id,
        "key_arguments",
        250,
        json!({"arguments": ["no genera propuesta"]}),
    );
    finish(&mut conn, id);
    let c = generate_candidates(&mut conn, id, T0 + 1000).unwrap();
    let ty = |t: &str| {
        c.candidates
            .iter()
            .find(|x| x.title == t)
            .unwrap()
            .suggested_type_key
            .clone()
            .unwrap()
    };
    assert_eq!(ty("Augusto"), "person");
    assert_eq!(ty("Batalla de Actium"), "event");
    assert_eq!(ty("49 a. C. — Rubicón"), "event");
    assert_eq!(c.candidates.len(), 3);

    conn.execute("INSERT INTO learning_domain (id, name, is_builtin, sort_order) VALUES ('jardineria', 'Jardinería', 0, 9)", []).unwrap();
    let (_, id2) = session(&mut conn, "jardineria");
    note(
        &mut conn,
        id2,
        "1:00",
        NoteKind::Question,
        "¿Qué es el bien?",
    );
    finish(&mut conn, id2);
    let c2 = generate_candidates(&mut conn, id2, T0 + 1000).unwrap();
    assert_eq!(c2.candidates[0].suggested_type_key.as_deref(), Some("note"));
}

#[test]
fn what_was_noted_is_proposed_and_what_is_left_to_check_is_not() {
    let mut conn = db::open_in_memory().unwrap();
    let (_, id) = session(&mut conn, "history");
    note(&mut conn, id, "1:10", NoteKind::Note, "Vino de Alemania");
    note(&mut conn, id, "2:00", NoteKind::Verify, "¿Fue en 1066?");
    note(&mut conn, id, "3:00", NoteKind::Concept, "Sin confirmar");
    finish(&mut conn, id);
    let c = generate_candidates(&mut conn, id, T0 + 1000).unwrap();
    let all: Vec<_> = c
        .candidates
        .iter()
        .map(|x| {
            (
                x.title.as_str(),
                x.body.as_str(),
                x.suggested_type_key.as_deref(),
            )
        })
        .collect();
    assert_eq!(all, [("Vino de Alemania", "Minuto 1:10", Some("note"))]);
}

#[test]
fn only_confirmed_concepts_become_proposals() {
    let mut conn = db::open_in_memory().unwrap();
    let (_, id) = session(&mut conn, "history");
    note(&mut conn, id, "1:00", NoteKind::Concept, "Pax Romana");
    note(&mut conn, id, "2:00", NoteKind::Concept, "Principado");
    finish(&mut conn, id);
    confirm_concepts(&mut conn, id, &["Pax Romana".into()], T0 + 1000).unwrap();
    let c = generate_candidates(&mut conn, id, T0 + 1000).unwrap();
    assert_eq!(c.candidates.len(), 1);
    assert_eq!(c.candidates[0].title, "Pax Romana");
    assert_eq!(
        c.candidates[0].suggested_type_key.as_deref(),
        Some("concept")
    );
}

#[test]
fn approving_keeps_the_source_and_mark_and_not_approving_creates_nothing() {
    let mut conn = db::open_in_memory().unwrap();
    let (sid, id) = session(&mut conn, "history");
    add_marker(
        &mut conn,
        sid,
        MarkerKind::Mark,
        "25:10",
        "Cruce del Rubicón",
        "",
    )
    .unwrap();
    finish(&mut conn, id);
    let c = generate_candidates(&mut conn, id, T0 + 1000).unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM knowledge_item"), 0);
    let cand = &c.candidates[0];
    let type_id: i64 = conn
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE key = 'event' AND domain_id = 'history'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let input = prepare_card(&conn, cand.id, "history", type_id).unwrap();
    let item = approve(&mut conn, cand.id, &input).unwrap();
    assert_eq!(item.citations[0].source.id, sid);
    assert_eq!(item.citations[0].timestamp_id, cand.timestamp_id);
    let c = get_consolidation(&conn, id, T0 + 1000).unwrap();
    assert_eq!(c.candidates[0].status, CandidateStatus::Approved);
    let h = list_sessions(&conn, None).unwrap();
    assert_eq!(h[0].card_count, 1);
    // Rejecting is allowed and leaves no card either.
    let (sid2, id2) = session(&mut conn, "history");
    add_marker(&mut conn, sid2, MarkerKind::Mark, "1:00", "Otra", "").unwrap();
    finish(&mut conn, id2);
    let c2 = generate_candidates(&mut conn, id2, T0 + 1000).unwrap();
    set_rejected(&mut conn, c2.candidates[0].id, true).unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM knowledge_item"), 1);
}

#[test]
fn verification_is_set_once_and_pending_ones_stay_listed() {
    let mut conn = db::open_in_memory().unwrap();
    let (_, id) = session(&mut conn, "history");
    note(
        &mut conn,
        id,
        "4:00",
        NoteKind::Verify,
        "¿Fecha exacta de Actium?",
    );
    note(&mut conn, id, "5:00", NoteKind::Note, "no se verifica");
    finish(&mut conn, id);
    let pending = list_pending_verification(&conn).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].source_title, "Roma");
    let nid = pending[0].note.id;
    let other = conn
        .query_row("SELECT id FROM video_note WHERE kind = 'note'", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap();
    assert!(verify_note(&mut conn, other).is_err());
    let n = verify_note(&mut conn, nid).unwrap();
    assert!(n.verified_at.is_some());
    assert!(matches!(
        verify_note(&mut conn, nid),
        Err(AppError::Conflict(_))
    ));
    assert!(list_pending_verification(&conn).unwrap().is_empty());
    assert!(conn
        .execute(
            "UPDATE video_note SET verified_at = NULL WHERE id = ?1",
            [nid]
        )
        .is_err());
}

#[test]
fn follow_ups_use_presets_or_a_future_date() {
    let mut conn = db::open_in_memory().unwrap();
    let (_, id) = session(&mut conn, "history");
    let sched = |conn: &mut Connection, in_days, date: Option<&str>| {
        schedule_follow_up(
            conn,
            &ScheduleInput {
                session_id: id,
                in_days,
                date: date.map(Into::into),
            },
            T0 + 1000,
        )
    };
    assert!(sched(&mut conn, Some(1), None).is_err()); // not finished yet
    finish(&mut conn, id);
    assert!(sched(&mut conn, Some(2), None).is_err());
    assert!(sched(&mut conn, None, Some("2020-01-01")).is_err());
    assert!(sched(&mut conn, None, Some("2026-13-45")).is_err());
    assert!(sched(&mut conn, None, None).is_err());
    sched(&mut conn, Some(1), None).unwrap();
    sched(&mut conn, Some(7), None).unwrap();
    let c = sched(&mut conn, None, Some("2099-01-01")).unwrap();
    assert_eq!(c.follow_ups.len(), 3);
    assert!(list_due_follow_ups(&conn).unwrap().is_empty());
    assert!(conn.execute("DELETE FROM video_follow_up", []).is_err());
}

#[test]
fn a_due_follow_up_asks_for_answers_before_showing_the_notes() {
    let mut conn = db::open_in_memory().unwrap();
    let (_, id) = session(&mut conn, "history");
    note(
        &mut conn,
        id,
        "3:00",
        NoteKind::Question,
        "¿Por qué cayó la República?",
    );
    note(
        &mut conn,
        id,
        "5:00",
        NoteKind::Note,
        "Augusto lo cambia todo",
    );
    finish(&mut conn, id);
    schedule_follow_up(
        &mut conn,
        &ScheduleInput {
            session_id: id,
            in_days: Some(1),
            date: None,
        },
        T0 + 1000,
    )
    .unwrap();
    // Make it due today (the preset is for tomorrow).
    conn.execute_batch("DROP TRIGGER video_follow_up_immutable")
        .unwrap();
    conn.execute(
        "UPDATE video_follow_up SET due_on = date('now', 'localtime', '-1 day')",
        [],
    )
    .unwrap();
    let due = list_due_follow_ups(&conn).unwrap();
    assert_eq!(due.len(), 1);
    assert!(due[0].overdue);
    let q = get_follow_up(&conn, due[0].id, T0 + 1000).unwrap();
    assert_eq!(q.questions.len(), 1);
    assert_eq!(q.questions[0].body, "¿Por qué cayó la República?");
    // No answers: the notes stay hidden and the follow-up stays pending.
    assert!(complete_follow_up(&mut conn, due[0].id, &[], T0 + 1000).is_err());
    assert!(complete_follow_up(
        &mut conn,
        due[0].id,
        &[Answer {
            note_id: q.questions[0].id,
            answer: "  ".into()
        }],
        T0 + 1000
    )
    .is_err());
    assert!(complete_follow_up(
        &mut conn,
        due[0].id,
        &[Answer {
            note_id: 9999,
            answer: "x".into()
        }],
        T0 + 1000
    )
    .is_err());
    assert_eq!(list_due_follow_ups(&conn).unwrap().len(), 1);
    let r = complete_follow_up(
        &mut conn,
        due[0].id,
        &[Answer {
            note_id: q.questions[0].id,
            answer: "Por las guerras civiles".into(),
        }],
        T0 + 1000,
    )
    .unwrap();
    assert!(r.follow_up.done_at.is_some());
    assert_eq!(r.notes.len(), 2);
    assert!(list_due_follow_ups(&conn).unwrap().is_empty());
    assert!(matches!(
        complete_follow_up(&mut conn, due[0].id, &[], T0 + 1000),
        Err(AppError::Conflict(_))
    ));
    assert!(matches!(
        get_follow_up(&conn, due[0].id, T0 + 1000),
        Err(AppError::Conflict(_))
    ));
}

#[test]
fn completed_follow_ups_offer_the_cards_made_from_the_video() {
    let mut conn = db::open_in_memory().unwrap();
    let (sid, id) = session(&mut conn, "history");
    add_marker(
        &mut conn,
        sid,
        MarkerKind::Mark,
        "25:10",
        "Cruce del Rubicón",
        "",
    )
    .unwrap();
    finish(&mut conn, id);
    let c = generate_candidates(&mut conn, id, T0 + 1000).unwrap();
    let type_id: i64 = conn
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE key = 'event'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let input = prepare_card(&conn, c.candidates[0].id, "history", type_id).unwrap();
    approve(&mut conn, c.candidates[0].id, &input).unwrap();
    schedule_follow_up(
        &mut conn,
        &ScheduleInput {
            session_id: id,
            in_days: Some(1),
            date: None,
        },
        T0 + 1000,
    )
    .unwrap();
    let fid = count(&conn, "SELECT id FROM video_follow_up");
    let r = complete_follow_up(&mut conn, fid, &[], T0 + 1000).unwrap();
    assert_eq!(r.cards.len(), 1);
    assert_eq!(r.cards[0].title, "Cruce del Rubicón");
    assert_eq!(r.cards[0].domain_id, "history");
}

#[test]
fn history_lists_time_and_counts_apart() {
    let mut conn = db::open_in_memory().unwrap();
    let (sid, id) = session(&mut conn, "history");
    note(&mut conn, id, "1:00", NoteKind::Note, "a");
    note(&mut conn, id, "2:00", NoteKind::Note, "b");
    activity(&mut conn, id, "predict", 60, json!({"prediction": "x"}));
    finish(&mut conn, id);
    let h = list_sessions(&conn, None).unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!(
        (
            h[0].active_seconds,
            h[0].note_count,
            h[0].activity_count,
            h[0].card_count
        ),
        (900, 2, 1, 0)
    );
    assert_eq!(h[0].source_title, "Roma");
    assert_eq!(list_sessions(&conn, Some(sid)).unwrap().len(), 1);
    assert!(list_sessions(&conn, Some(9999)).unwrap().is_empty());
}

#[test]
fn video_time_counts_in_the_daily_plan() {
    let mut conn = db::open_in_memory().unwrap();
    conn.execute_batch(
        "UPDATE user_profile SET onboarding_completed_at = '2026-01-01T00:00:00.000Z' WHERE id = 1;
         INSERT OR REPLACE INTO user_domain_config (domain_id, is_selected, weekly_minutes) VALUES ('english', 1, 100), ('history', 1, 100);
         INSERT OR REPLACE INTO weekly_availability (day_of_week, is_study_day, available_minutes) VALUES (0,1,120),(1,1,120),(2,1,120),(3,1,120),(4,1,120),(5,1,120),(6,1,120);",
    )
    .unwrap();
    let domain = |p: DailyPlan| match p {
        DailyPlan::Ready { domain_id, .. } => domain_id,
        DailyPlan::Unavailable { reason } => panic!("{reason}"),
    };
    assert_eq!(domain(daily_plan(&conn).unwrap()), "english");
    // 100 minutes of finished video in English: the pending minutes are now History's.
    let sid = video(&mut conn);
    conn.execute(
        "INSERT INTO video_session (source_id, domain_id, status, last_seen_at, active_seconds, started_at, ended_at)
         VALUES (?1, 'english', 'completed', strftime('%Y-%m-%dT%H:%M:%fZ','now'), 6000, strftime('%Y-%m-%dT%H:%M:%fZ','now'), strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        [sid],
    )
    .unwrap();
    assert_eq!(domain(daily_plan(&conn).unwrap()), "history");
}

#[test]
fn migration_keeps_existing_candidates_and_sessions() {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    let up_to_19: Vec<M> = migrations::sources()[..19]
        .iter()
        .map(|s| M::up(s))
        .collect();
    Migrations::new(up_to_19).to_latest(&mut conn).unwrap();
    conn.execute_batch(
        "INSERT INTO knowledge_source (id, kind, title) VALUES (1, 'video', 'V');
         INSERT INTO extraction_candidate (source_id, origin_kind, origin_key, title) VALUES (1, 'manual', 'm:1', 'Antiguo');",
    )
    .unwrap();
    migrations::migrations().to_latest(&mut conn).unwrap();
    let (t, s, d, v): (String, Option<String>, Option<String>, Option<i64>) = conn
        .query_row("SELECT title, suggested_domain_id, suggested_type_key, video_session_id FROM extraction_candidate", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .unwrap();
    assert_eq!((t.as_str(), s, d, v), ("Antiguo", None, None, None));
}

#[test]
fn consolidation_and_follow_ups_create_no_evidence_or_card_states() {
    let mut conn = db::open_in_memory().unwrap();
    let tables = [
        "knowledge_evidence",
        "practice_attempt",
        "focus_session_attempt",
        "knowledge_item",
    ];
    let before: Vec<i64> = tables
        .iter()
        .map(|t| count(&conn, &format!("SELECT count(*) FROM {t}")))
        .collect();
    let (sid, id) = session(&mut conn, "history");
    note(&mut conn, id, "1:00", NoteKind::Question, "¿Por qué?");
    add_marker(&mut conn, sid, MarkerKind::Mark, "2:00", "Marca", "").unwrap();
    finish(&mut conn, id);
    generate_candidates(&mut conn, id, T0 + 1000).unwrap();
    schedule_follow_up(
        &mut conn,
        &ScheduleInput {
            session_id: id,
            in_days: Some(1),
            date: None,
        },
        T0 + 1000,
    )
    .unwrap();
    let fid = count(&conn, "SELECT id FROM video_follow_up");
    complete_follow_up(&mut conn, fid, &[], T0 + 1000).ok();
    let after: Vec<i64> = tables
        .iter()
        .map(|t| count(&conn, &format!("SELECT count(*) FROM {t}")))
        .collect();
    assert_eq!(before, after);
}
