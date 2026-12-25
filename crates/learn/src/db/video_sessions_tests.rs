use serde_json::json;

use super::*;
use crate::db::sources::tests_support::source_input;
use crate::db::transcripts::{add_transcript, TranscriptInput};
use crate::db::video::{add_marker, create_video_source};
use crate::db::{self};
use crate::domain::focus::EventKind;
use crate::domain::source::AttachmentOrigin;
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

fn start(
    conn: &mut Connection,
    sid: i64,
    domain: &str,
    interval: Option<u32>,
    keys: &[&str],
) -> Session {
    start_session(
        conn,
        &StartInput {
            source_id: sid,
            domain_id: domain.into(),
            objective: "Entender la crisis".into(),
            pause_interval_minutes: interval,
            activity_keys: keys.iter().map(|k| k.to_string()).collect(),
        },
        T0,
    )
    .unwrap()
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn act(
    conn: &mut Connection,
    id: i64,
    key: &str,
    at: u32,
    response: Value,
    from_prompt: bool,
) -> AppResult<ActivityResult> {
    record_activity(
        conn,
        &ActivityInput {
            session_id: id,
            type_key: key.into(),
            seconds: at,
            window_start: None,
            response,
            from_prompt,
        },
    )
}

#[test]
fn start_with_interval_or_continuous() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let s = start(
        &mut conn,
        sid,
        "history",
        Some(10),
        &["pause_recall", "predict"],
    );
    assert_eq!(s.status, "active");
    assert_eq!(s.pause_interval_minutes, Some(10));
    assert_eq!(s.next_pause_at, Some(600));
    assert_eq!(count(&conn, "SELECT count(*) FROM video_session_event"), 1);
    finish_session(&mut conn, s.id, "", None, T0 + 10).unwrap();
    let c = start(&mut conn, sid, "history", None, &[]);
    assert_eq!(c.pause_interval_minutes, None);
    assert_eq!(c.next_pause_at, None);
    assert!(next_prompt(&conn, c.id, 5000).unwrap().is_none());
}

#[test]
fn start_validates_and_allows_a_single_open_session() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let book = sources_book(&mut conn);
    let bad = |conn: &mut Connection, source_id, domain: &str, interval, keys: Vec<String>| {
        start_session(
            conn,
            &StartInput {
                source_id,
                domain_id: domain.into(),
                objective: String::new(),
                pause_interval_minutes: interval,
                activity_keys: keys,
            },
            T0,
        )
    };
    assert!(bad(&mut conn, book, "history", None, vec![]).is_err());
    assert!(bad(&mut conn, 999, "history", None, vec![]).is_err());
    assert!(bad(&mut conn, sid, "nope", None, vec![]).is_err());
    assert!(bad(&mut conn, sid, "history", Some(1), vec!["predict".into()]).is_err());
    assert!(bad(&mut conn, sid, "history", Some(10), vec![]).is_err());
    assert!(bad(
        &mut conn,
        sid,
        "history",
        Some(10),
        vec!["en_vocabulary".into()]
    )
    .is_err());
    let s = start(&mut conn, sid, "history", None, &[]);
    assert!(matches!(
        bad(&mut conn, sid, "history", None, vec![]),
        Err(AppError::Conflict(_))
    ));
    finish_session(&mut conn, s.id, "", None, T0 + 5).unwrap();
    assert!(bad(&mut conn, sid, "history", None, vec![]).is_ok());
}

fn sources_book(conn: &mut Connection) -> i64 {
    crate::db::sources::create_source(conn, &source_input(SourceKind::Book, "Libro", ""))
        .unwrap()
        .source
        .id
}

#[test]
fn time_counts_only_watched_time_between_events() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let s = start(&mut conn, sid, "history", None, &[]);
    record_event(&mut conn, s.id, EventKind::Pause, Some(300), T0 + 300).unwrap();
    record_event(&mut conn, s.id, EventKind::Resume, Some(300), T0 + 3000).unwrap();
    let done = finish_session(&mut conn, s.id, "Reflexión", Some(500), T0 + 3200).unwrap();
    assert_eq!(done.active_seconds, 500);
    assert_eq!(done.status, "completed");
    assert_eq!(done.reflection, "Reflexión");
    // Events are append-only and a finished session is immutable.
    assert!(conn
        .execute("UPDATE video_session_event SET at = at", [])
        .is_err());
    assert!(conn.execute("DELETE FROM video_session_event", []).is_err());
    assert!(record_event(&mut conn, s.id, EventKind::Pause, None, T0 + 4000).is_err());
}

#[test]
fn invalid_transitions_are_rejected() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let s = start(&mut conn, sid, "history", None, &[]);
    assert!(record_event(&mut conn, s.id, EventKind::Resume, None, T0 + 1).is_err());
    assert!(record_event(&mut conn, s.id, EventKind::Complete, None, T0 + 1).is_err());
    record_event(&mut conn, s.id, EventKind::Pause, Some(10), T0 + 10).unwrap();
    assert!(record_event(&mut conn, s.id, EventKind::Pause, Some(10), T0 + 11).is_err());
}

#[test]
fn an_abandoned_session_is_paused_at_the_last_moment_it_was_seen() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let s = start(&mut conn, sid, "history", None, &[]);
    touch(&mut conn, s.id, 240, T0 + 240).unwrap();
    // The app was closed; reopened an hour later.
    let open = get_open_session(&mut conn, T0 + 3600).unwrap().unwrap();
    assert_eq!(open.status, "paused");
    assert_eq!(open.active_seconds, 240);
    assert_eq!(open.position_seconds, 240);
    let last: String = conn
        .query_row(
            "SELECT kind FROM video_session_event ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(last, "auto_pause");
    // A recent heartbeat does not pause it.
    let mut conn2 = db::open_in_memory().unwrap();
    let sid2 = video(&mut conn2);
    let s2 = start(&mut conn2, sid2, "history", None, &[]);
    touch(&mut conn2, s2.id, 30, T0 + 30).unwrap();
    assert_eq!(
        get_open_session(&mut conn2, T0 + 40)
            .unwrap()
            .unwrap()
            .status,
        "active"
    );
}

#[test]
fn prompts_are_due_rotate_and_can_be_skipped_or_snoozed() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let s = start(
        &mut conn,
        sid,
        "history",
        Some(5),
        &["pause_recall", "predict"],
    );
    assert!(next_prompt(&conn, s.id, 299).unwrap().is_none());
    let p = next_prompt(&conn, s.id, 300).unwrap().unwrap();
    assert_eq!(
        (p.activity.key.as_str(), p.window_start),
        ("pause_recall", 0)
    );
    let s = resolve_prompt(&mut conn, s.id, 300, PromptAction::Skip, T0).unwrap();
    assert_eq!(s.next_pause_at, Some(600));
    assert_eq!(
        count(&conn, "SELECT count(*) FROM video_learning_activity"),
        0
    );
    assert_eq!(
        next_prompt(&conn, s.id, 600).unwrap().unwrap().activity.key,
        "predict"
    );
    // Snooze: asks again a minute later and does not rotate.
    resolve_prompt(&mut conn, s.id, 600, PromptAction::Snooze, T0).unwrap();
    assert!(next_prompt(&conn, s.id, 630).unwrap().is_none());
    assert_eq!(
        next_prompt(&conn, s.id, 660).unwrap().unwrap().activity.key,
        "predict"
    );
    // Switching to continuous viewing stops prompts; the choice can be reversed.
    let s = set_pause_mode(&mut conn, s.id, None, None, 700, T0).unwrap();
    assert!(next_prompt(&conn, s.id, 99_999).unwrap().is_none());
    set_pause_mode(&mut conn, s.id, Some(5), None, 700, T0).unwrap();
    assert!(next_prompt(&conn, s.id, 900).unwrap().is_none());
    assert!(next_prompt(&conn, s.id, 1000).unwrap().is_some());
}

#[test]
fn answering_a_prompt_records_the_activity_and_advances() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let s = start(&mut conn, sid, "history", Some(5), &["predict"]);
    let r = act(
        &mut conn,
        s.id,
        "predict",
        300,
        json!({"prediction": "Habrá guerra"}),
        true,
    )
    .unwrap();
    assert!(r.reveal.is_none());
    let s = get_session(&conn, s.id, T0).unwrap();
    assert_eq!(s.next_pause_at, Some(600));
    assert_eq!(s.activities.len(), 1);
}

#[test]
fn notes_with_minute_kinds_and_archive() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let s = start(&mut conn, sid, "history", None, &[]);
    let n = |at: &str, kind, body: &str| NoteInput {
        at: at.into(),
        kind,
        body: body.into(),
    };
    add_note(
        &mut conn,
        s.id,
        &n("12:30", NoteKind::Note, "Cruce del Rubicón"),
        T0,
    )
    .unwrap();
    add_note(
        &mut conn,
        s.id,
        &n("", NoteKind::Verify, "¿Fecha exacta?"),
        T0,
    )
    .unwrap();
    assert!(add_note(&mut conn, s.id, &n("xx", NoteKind::Note, "a"), T0).is_err());
    assert!(add_note(&mut conn, s.id, &n("1:00", NoteKind::Note, "  "), T0).is_err());
    let s = get_session(&conn, s.id, T0).unwrap();
    assert_eq!(s.notes.len(), 2);
    assert_eq!(
        s.notes
            .iter()
            .find(|n| n.kind == NoteKind::Note)
            .unwrap()
            .seconds,
        Some(750)
    );
    let id = s.notes[0].id;
    let s2 = set_note_archived(&mut conn, id, true, T0).unwrap();
    assert!(s2
        .notes
        .iter()
        .any(|n| n.id == id && n.archived_at.is_some()));
    // The text is immutable and notes are never deleted.
    assert!(conn
        .execute("UPDATE video_note SET body = 'x'", [])
        .is_err());
    assert!(conn.execute("DELETE FROM video_note", []).is_err());
}

#[test]
fn catalog_is_per_domain_and_custom_domains_get_only_generic_activities() {
    let conn = db::open_in_memory().unwrap();
    for (d, prefix) in [
        ("english", "en_"),
        ("history", "hi_"),
        ("rhetoric", "rh_"),
        ("humor", "hu_"),
    ] {
        let t = list_types(&conn, d).unwrap();
        assert_eq!(t.len(), 13, "{d}");
        assert_eq!(
            t.iter().filter(|x| x.key.starts_with(prefix)).count(),
            5,
            "{d}"
        );
        assert!(t
            .iter()
            .all(|x| !x.fields.is_empty() && !x.instructions.is_empty()));
    }
    conn.execute("INSERT INTO learning_domain (id, name, is_builtin, sort_order) VALUES ('jardineria', 'Jardinería', 0, 9)", []).unwrap();
    let t = list_types(&conn, "jardineria").unwrap();
    assert_eq!(t.len(), 8);
    assert!(t.iter().all(|x| x.domain_id.is_none()));
    let setup = get_setup(&conn, "history").unwrap();
    assert_eq!(setup.pause_interval_minutes, Some(10));
    // Every rubric an activity references exists, with criteria.
    for d in ["english", "history", "rhetoric", "humor"] {
        for t in list_types(&conn, d).unwrap() {
            if t.rubric_label.is_some() {
                assert!(!t.criteria.is_empty(), "{}", t.key);
            }
        }
    }
}

#[test]
fn responses_are_validated_against_the_activity_fields() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let s = start(&mut conn, sid, "english", None, &[]);
    let r = act(
        &mut conn,
        s.id,
        "en_vocabulary",
        100,
        json!({"words": ["  resilient ", "", "cope with"]}),
        false,
    )
    .unwrap();
    assert_eq!(
        r.activity.response,
        json!({"words": ["resilient", "cope with"]})
    );
    assert!(act(
        &mut conn,
        s.id,
        "en_vocabulary",
        100,
        json!({"words": []}),
        false
    )
    .is_err());
    assert!(act(
        &mut conn,
        s.id,
        "en_vocabulary",
        100,
        json!({"words": "x"}),
        false
    )
    .is_err());
    assert!(act(&mut conn, s.id, "nope", 100, json!({}), false).is_err());
    // An activity of another domain is rejected.
    assert!(act(
        &mut conn,
        s.id,
        "hi_timeline",
        100,
        json!({"events": ["49 a. C."]}),
        false
    )
    .is_err());
    // Responses cannot be edited afterwards.
    assert!(conn
        .execute(
            "UPDATE video_learning_activity SET response_json = '{}'",
            []
        )
        .is_err());
}

#[test]
fn pause_and_recall_reveals_only_after_saving_and_only_the_users_own_data() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let s = start(&mut conn, sid, "history", None, &[]);
    // Without notes or transcript: nothing is invented.
    let r = act(
        &mut conn,
        s.id,
        "pause_recall",
        600,
        json!({"recall": "Roma cae"}),
        false,
    )
    .unwrap();
    let rev = r.reveal.unwrap();
    assert!(
        rev.no_transcript
            && rev.notes.is_empty()
            && rev.marks.is_empty()
            && rev.segments.is_empty()
    );
    // With notes, marks and transcript in the window.
    add_note(
        &mut conn,
        s.id,
        &NoteInput {
            at: "5:00".into(),
            kind: NoteKind::Note,
            body: "César cruza".into(),
        },
        T0,
    )
    .unwrap();
    add_note(
        &mut conn,
        s.id,
        &NoteInput {
            at: "30:00".into(),
            kind: NoteKind::Note,
            body: "fuera de la ventana".into(),
        },
        T0,
    )
    .unwrap();
    add_marker(&mut conn, sid, MarkerKind::Mark, "7:00", "Rubicón", "").unwrap();
    let body = "1\n00:05:10,000 --> 00:05:20,000\nCruzó el Rubicón.\n\n2\n00:40:00,000 --> 00:40:10,000\nOtra cosa.\n";
    add_transcript(
        &mut conn,
        sid,
        &TranscriptInput {
            title: "T".into(),
            body: body.into(),
            origin: AttachmentOrigin::UserProvided,
            origin_url: String::new(),
        },
    )
    .unwrap();
    let r = act(
        &mut conn,
        s.id,
        "pause_recall",
        900,
        json!({"recall": "Roma cae otra vez"}),
        false,
    )
    .unwrap();
    let rev = r.reveal.unwrap();
    assert_eq!((rev.window_start, rev.window_end), (0, 900));
    assert_eq!(rev.notes.len(), 1);
    assert_eq!(rev.marks.len(), 1);
    assert_eq!(rev.segments.len(), 1);
    assert!(!rev.no_transcript);
    // The response was saved before the reveal.
    assert_eq!(
        count(
            &conn,
            "SELECT count(*) FROM video_learning_activity WHERE type_key = 'pause_recall'"
        ),
        2
    );
    // An empty recall answer is not accepted, so nothing is revealed.
    assert!(act(
        &mut conn,
        s.id,
        "pause_recall",
        950,
        json!({"recall": " "}),
        false
    )
    .is_err());
}

#[test]
fn self_check_and_prediction_outcome_are_set_once() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let s = start(&mut conn, sid, "humor", None, &[]);
    let p = act(
        &mut conn,
        s.id,
        "predict",
        60,
        json!({"prediction": "Habrá un giro"}),
        false,
    )
    .unwrap()
    .activity;
    let p = set_prediction_outcome(&mut conn, p.id, Outcome::Partial).unwrap();
    assert_eq!(p.outcome, Some(Outcome::Partial));
    assert!(matches!(
        set_prediction_outcome(&mut conn, p.id, Outcome::Correct),
        Err(AppError::Conflict(_))
    ));
    let rc = act(
        &mut conn,
        s.id,
        "pause_recall",
        120,
        json!({"recall": "algo"}),
        false,
    )
    .unwrap()
    .activity;
    assert!(set_prediction_outcome(&mut conn, rc.id, Outcome::Correct).is_err());
    // Recall activities need a recall level; rubric criteria must exist.
    assert!(save_self_check(
        &mut conn,
        rc.id,
        &SelfCheck {
            criteria: vec![],
            recall: None
        }
    )
    .is_err());
    let saved = save_self_check(
        &mut conn,
        rc.id,
        &SelfCheck {
            criteria: vec![],
            recall: Some(rules::RecallLevel::Partial),
        },
    )
    .unwrap();
    assert!(saved.self_check.is_some());
    assert!(save_self_check(
        &mut conn,
        rc.id,
        &SelfCheck {
            criteria: vec![],
            recall: Some(rules::RecallLevel::Main)
        }
    )
    .is_err());
    // A rubric activity validates criteria keys.
    let t = list_types(&conn, "humor")
        .unwrap()
        .into_iter()
        .find(|t| t.key == "hu_callbacks")
        .unwrap();
    let a = act(
        &mut conn,
        s.id,
        "hu_callbacks",
        200,
        json!({"origin": "3:00", "callback": "Vuelve el chiste"}),
        false,
    )
    .unwrap()
    .activity;
    assert!(save_self_check(
        &mut conn,
        a.id,
        &SelfCheck {
            criteria: vec!["zzz".into()],
            recall: None
        }
    )
    .is_err());
    let k = t.criteria[0].key.clone();
    assert!(save_self_check(
        &mut conn,
        a.id,
        &SelfCheck {
            criteria: vec![k],
            recall: None
        }
    )
    .is_ok());
}

#[test]
fn video_sessions_create_no_capability_evidence() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let before = count(&conn, "SELECT count(*) FROM knowledge_item");
    let s = start(&mut conn, sid, "history", None, &[]);
    act(
        &mut conn,
        s.id,
        "pause_recall",
        100,
        json!({"recall": "algo"}),
        false,
    )
    .unwrap();
    finish_session(&mut conn, s.id, "", None, T0 + 100).unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM knowledge_item"), before);
    assert_eq!(count(&conn, "SELECT count(*) FROM extraction_candidate"), 0);
}

#[test]
fn marks_added_during_a_session_are_linked_to_it() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    add_marker(&mut conn, sid, MarkerKind::Mark, "1:00", "antes", "").unwrap();
    let s = start(&mut conn, sid, "history", None, &[]);
    add_marker(&mut conn, sid, MarkerKind::Mark, "2:00", "durante", "").unwrap();
    assert_eq!(
        count(
            &conn,
            &format!(
                "SELECT count(*) FROM video_timestamp WHERE session_id = {}",
                s.id
            )
        ),
        1
    );
    assert_eq!(get_session(&conn, s.id, T0).unwrap().mark_count, 1);
}

#[test]
fn require_video_checks_the_kind() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let book = sources_book(&mut conn);
    assert!(require_video(&conn, sid).is_ok());
    assert!(require_video(&conn, book).is_err());
    assert!(require_video(&conn, 999).is_err());
}
