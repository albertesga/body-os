use super::*;
use crate::db;
use crate::db::sources::{add_excerpt, add_timestamp, create_source, update_source};
use crate::domain::knowledge::SourceInput;
use crate::domain::source::{ExcerptInput, LearningSourceInput, MediaKind, TimestampInput};

fn type_id(conn: &Connection, domain: &str, key: &str) -> i64 {
    conn.query_row(
        "SELECT id FROM knowledge_card_type WHERE domain_id = ?1 AND key = ?2",
        params![domain, key],
        |r| r.get(0),
    )
    .unwrap()
}

fn documentary(conn: &mut Connection) -> i64 {
    let input = LearningSourceInput {
        base: SourceInput {
            kind: SourceKind::Video,
            title: "El Imperio romano".into(),
            author: String::new(),
            url: "https://youtu.be/roma".into(),
            publisher: String::new(),
            published_on: String::new(),
            reliability_notes: String::new(),
        },
        media_kind: MediaKind::Documentary,
        summary: String::new(),
        main_concepts: vec!["Pax Romana".into(), "cursus honorum".into()],
        personal_notes: String::new(),
    };
    let id = create_source(conn, &input).unwrap().source.id;
    add_excerpt(
        conn,
        id,
        &ExcerptInput {
            text: "Roma de ladrillo, Roma de mármol".into(),
            chapter: String::new(),
            page: String::new(),
            notes: String::new(),
        },
    )
    .unwrap();
    add_timestamp(
        conn,
        id,
        &TimestampInput {
            at: "12:30".into(),
            label: "Batalla de Actium".into(),
            notes: "31 a.C.".into(),
        },
    )
    .unwrap();
    add_timestamp(
        conn,
        id,
        &TimestampInput {
            at: "25:10".into(),
            label: String::new(),
            notes: String::new(),
        },
    )
    .unwrap();
    id
}

#[test]
fn generates_one_candidate_per_concept_excerpt_and_labelled_timestamp() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = documentary(&mut conn);
    let r = generate(&mut conn, sid).unwrap();
    assert_eq!(r.created, 4);
    assert!(r.missing.is_empty());
    let labels: Vec<&str> = r
        .candidates
        .iter()
        .map(|c| c.origin_label.as_str())
        .collect();
    assert_eq!(
        labels,
        vec![
            "Concepto principal",
            "Concepto principal",
            "Cita",
            "Marca 12:30"
        ]
    );
    assert!(r
        .candidates
        .iter()
        .all(|c| c.status == CandidateStatus::Pending));
    // Nothing was created as a card.
    let n: i64 = conn
        .query_row("SELECT count(*) FROM knowledge_item", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn empty_source_reports_missing() {
    let mut conn = db::open_in_memory().unwrap();
    let id = create_source(
        &mut conn,
        &LearningSourceInput {
            base: SourceInput {
                kind: SourceKind::Book,
                title: "Libro".into(),
                author: String::new(),
                url: String::new(),
                publisher: String::new(),
                published_on: String::new(),
                reliability_notes: String::new(),
            },
            media_kind: MediaKind::None,
            summary: String::new(),
            main_concepts: vec![],
            personal_notes: String::new(),
        },
    )
    .unwrap()
    .source
    .id;
    let r = generate(&mut conn, id).unwrap();
    assert_eq!(r.created, 0);
    assert_eq!(r.missing.len(), 2);
}

#[test]
fn regeneration_is_idempotent() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = documentary(&mut conn);
    let first = generate(&mut conn, sid).unwrap();
    set_rejected(&mut conn, first.candidates[0].id, true).unwrap();
    let mut s = sources::get_source(&conn, sid).unwrap().input;
    s.main_concepts.push("Senado".into());
    update_source(&mut conn, sid, &s).unwrap();
    let again = generate(&mut conn, sid).unwrap();
    assert_eq!(again.created, 1);
    assert_eq!(again.candidates.len(), 5);
    assert_eq!(again.candidates[0].status, CandidateStatus::Rejected);
}

#[test]
fn approval_creates_cards_in_different_domains_linked_to_source() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = documentary(&mut conn);
    let r = generate(&mut conn, sid).unwrap();
    let actium = r
        .candidates
        .iter()
        .find(|c| c.title == "Batalla de Actium")
        .unwrap();
    let input = prepare_card(
        &conn,
        actium.id,
        "history",
        type_id(&conn, "history", "event"),
    )
    .unwrap();
    assert_eq!(input.notes, "31 a.C.");
    assert!(input.citations[0].timestamp_id.is_some());
    let item = approve(&mut conn, actium.id, &input).unwrap();
    assert_eq!(item.citations[0].timestamp_seconds, Some(750));

    let ts25: i64 = conn
        .query_row(
            "SELECT id FROM video_timestamp WHERE seconds = 1510",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let manual = add_manual(
        &mut conn,
        &ManualCandidateInput {
            source_id: sid,
            title: "to cross the Rubicon".into(),
            excerpt_id: None,
            timestamp_id: Some(ts25),
        },
    )
    .unwrap();
    assert_eq!(manual.origin_label, "Marca 25:10");
    let input = prepare_card(
        &conn,
        manual.id,
        "english",
        type_id(&conn, "english", "idiom"),
    )
    .unwrap();
    approve(&mut conn, manual.id, &input).unwrap();

    let d = sources::get_detail(&conn, sid).unwrap();
    let domains: Vec<&str> = d
        .linked_items
        .iter()
        .map(|l| l.domain_id.as_str())
        .collect();
    assert_eq!(domains, vec!["history", "english"]);
    // Approved is final.
    assert!(approve(&mut conn, actium.id, &input).is_err());
    assert!(set_rejected(&mut conn, actium.id, true).is_err());
    assert!(conn
        .execute(
            "UPDATE extraction_candidate SET title = 'x' WHERE id = ?1",
            [actium.id]
        )
        .is_err());
    assert!(conn
        .execute("DELETE FROM extraction_candidate", [])
        .is_err());
}

#[test]
fn excerpt_candidate_becomes_sentence_example() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = documentary(&mut conn);
    let r = generate(&mut conn, sid).unwrap();
    let ex = r
        .candidates
        .iter()
        .find(|c| c.excerpt_id.is_some())
        .unwrap();
    let input = prepare_card(&conn, ex.id, "history", type_id(&conn, "history", "person")).unwrap();
    assert_eq!(input.examples[0].text, "Roma de ladrillo, Roma de mármol");
    assert_eq!(
        input.citations[0].excerpt,
        "Roma de ladrillo, Roma de mármol"
    );
}

#[test]
fn rejecting_keeps_candidate_and_cancel_creates_nothing() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = documentary(&mut conn);
    let r = generate(&mut conn, sid).unwrap();
    let c = set_rejected(&mut conn, r.candidates[1].id, true).unwrap();
    assert_eq!(c.status, CandidateStatus::Rejected);
    let c = set_rejected(&mut conn, c.id, false).unwrap();
    assert_eq!(c.status, CandidateStatus::Pending);
    // Preparing (opening the editor) saves nothing.
    prepare_card(&conn, c.id, "history", type_id(&conn, "history", "concept")).unwrap();
    let n: i64 = conn
        .query_row("SELECT count(*) FROM knowledge_item", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn approval_requires_source_link_and_valid_parts() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = documentary(&mut conn);
    let r = generate(&mut conn, sid).unwrap();
    let mut input = prepare_card(
        &conn,
        r.candidates[0].id,
        "history",
        type_id(&conn, "history", "concept"),
    )
    .unwrap();
    input.citations.clear();
    assert!(approve(&mut conn, r.candidates[0].id, &input).is_err());
    let ts_cand = r
        .candidates
        .iter()
        .find(|c| c.timestamp_id.is_some())
        .unwrap();
    let mut input = prepare_card(
        &conn,
        ts_cand.id,
        "history",
        type_id(&conn, "history", "event"),
    )
    .unwrap();
    input.citations[0].timestamp_id = None;
    assert!(approve(&mut conn, ts_cand.id, &input).is_err());
    let copy = sources::get_source(&conn, sid).unwrap().input;
    let other = create_source(&mut conn, &copy).unwrap().source.id;
    let ts: i64 = conn
        .query_row("SELECT id FROM video_timestamp LIMIT 1", [], |r| r.get(0))
        .unwrap();
    assert!(add_manual(
        &mut conn,
        &ManualCandidateInput {
            source_id: other,
            title: "x".into(),
            excerpt_id: None,
            timestamp_id: Some(ts)
        }
    )
    .is_err());
}
