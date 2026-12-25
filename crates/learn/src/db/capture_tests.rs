use super::*;
use crate::db::{self, DB_FILE_NAME};
use crate::domain::knowledge::SourceKind;

fn fresh() -> Connection {
    db::open_in_memory().unwrap()
}

fn cap(content: &str) -> CaptureInput {
    CaptureInput {
        content: content.into(),
        ..Default::default()
    }
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn quick_capture_with_only_content() {
    let mut conn = fresh();
    let c = create_capture(&mut conn, &cap("serendipity")).unwrap();
    assert_eq!(c.kind, CaptureKind::Text);
    assert_eq!(c.status, CaptureStatus::Pending);
    assert_eq!(
        c.missing,
        vec![Missing::Domain, Missing::Source, Missing::Title]
    );
    assert!(create_capture(&mut conn, &cap("  ")).is_err());
}

#[test]
fn captures_persist_across_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DB_FILE_NAME);
    {
        let mut conn = db::open(&path).unwrap();
        for t in ["a", "b", "c"] {
            create_capture(&mut conn, &cap(t)).unwrap();
        }
    }
    let conn = db::open(&path).unwrap();
    let page = list_captures(&conn, InboxView::Pending, 50, 0).unwrap();
    assert_eq!(page.items.len(), 3);
    assert_eq!(page.counts.pending, 3);
    assert_eq!(page.items[0].content, "c");
}

#[test]
fn video_capture_and_source_from_it() {
    let mut conn = fresh();
    let c = create_capture(
        &mut conn,
        &CaptureInput {
            kind: CaptureKind::VideoReference,
            content: "Batalla de Actium".into(),
            url: "https://www.youtube.com/watch?v=abc".into(),
            timestamp: Some("12:30".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(c.timestamp_seconds, Some(750));
    let d = create_source_from_capture(&mut conn, c.id).unwrap();
    let sid = d.capture.source_id.unwrap();
    let s = sources::get_detail(&conn, sid).unwrap();
    assert_eq!(s.source.input.base.kind, SourceKind::Video);
    assert_eq!(s.source.input.media_kind, MediaKind::Youtube);
    assert_eq!(s.timestamps[0].seconds, 750);
    assert!(create_source_from_capture(&mut conn, c.id).is_err());
}

#[test]
fn postpone_and_due_again() {
    let mut conn = fresh();
    let a = create_capture(&mut conn, &cap("a")).unwrap();
    let b = create_capture(&mut conn, &cap("b")).unwrap();
    postpone(&mut conn, a.id, Some("2999-01-01")).unwrap();
    postpone(&mut conn, b.id, Some("2000-01-01")).unwrap();
    let c = counts(&conn).unwrap();
    assert_eq!((c.pending, c.postponed), (1, 1));
    let pending = list_captures(&conn, InboxView::Pending, 50, 0).unwrap();
    assert_eq!(pending.items[0].id, b.id);
    assert!(postpone(&mut conn, a.id, Some("mañana")).is_err());
    reactivate(&mut conn, a.id).unwrap();
    assert_eq!(counts(&conn).unwrap().pending, 2);
}

#[test]
fn archive_restore_and_delete_rules() {
    let mut conn = fresh();
    let a = create_capture(&mut conn, &cap("a")).unwrap();
    set_archived(&mut conn, a.id, true).unwrap();
    assert_eq!(counts(&conn).unwrap().archived, 1);
    set_archived(&mut conn, a.id, false).unwrap();
    delete(&mut conn, a.id).unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM capture_record"), 0);

    let b = create_capture(
        &mut conn,
        &CaptureInput {
            domain_id: Some("english".into()),
            ..cap("serendipity")
        },
    )
    .unwrap();
    let input = prepare_card(&conn, b.id, None, None).unwrap();
    create_item_from_capture(&mut conn, b.id, &input).unwrap();
    // A processed capture cannot be postponed back into the inbox.
    assert!(postpone(&mut conn, b.id, Some("2000-01-01")).is_err());
    let e = delete(&mut conn, b.id).unwrap_err();
    assert_eq!(e.kind(), "validation");
    // The trigger protects provenance even outside the repository.
    assert!(conn
        .execute("DELETE FROM capture_record WHERE id = ?1", [b.id])
        .is_err());
    assert!(conn.execute("DELETE FROM capture_card", []).is_err());
}

#[test]
fn vocabulary_to_card_keeps_link() {
    let mut conn = fresh();
    let c = create_capture(
        &mut conn,
        &CaptureInput {
            kind: CaptureKind::Vocabulary,
            examples: vec!["It was pure serendipity.".into()],
            ..cap("serendipity")
        },
    )
    .unwrap();
    // No domain: preparing needs one.
    assert!(prepare_card(&conn, c.id, None, None).is_err());
    assert_eq!(
        get_detail(&conn, c.id)
            .unwrap()
            .suggested_domain_id
            .as_deref(),
        Some("english")
    );
    let input = prepare_card(&conn, c.id, Some("english"), None).unwrap();
    assert_eq!(input.title, "serendipity");
    assert_eq!(input.notes, "serendipity");
    assert_eq!(input.examples[0].text, "It was pure serendipity.");
    let ty = cards::get_card_type(&conn, input.card_type_id).unwrap();
    assert_eq!(ty.key, "word");
    let item = create_item_from_capture(&mut conn, c.id, &input).unwrap();
    assert_eq!(item.captured_from.as_ref().unwrap().capture_id, c.id);
    let d = get_detail(&conn, c.id).unwrap();
    assert_eq!(d.capture.status, CaptureStatus::Processed);
    assert_eq!(d.cards.len(), 1);
    // A second card from the same capture.
    let mut second = input.clone();
    second.title = "serendipitous".into();
    create_item_from_capture(&mut conn, c.id, &second).unwrap();
    assert_eq!(get_detail(&conn, c.id).unwrap().cards.len(), 2);
    // Captures are not cards.
    assert_eq!(count(&conn, "SELECT count(*) FROM knowledge_item"), 2);
}

#[test]
fn failed_card_creation_leaves_capture_pending() {
    let mut conn = fresh();
    let c = create_capture(&mut conn, &cap("x")).unwrap();
    let mut input = prepare_card(&conn, c.id, Some("history"), None).unwrap();
    input.title = String::new();
    assert!(create_item_from_capture(&mut conn, c.id, &input).is_err());
    assert_eq!(
        get_capture(&conn, c.id).unwrap().status,
        CaptureStatus::Pending
    );
    assert_eq!(count(&conn, "SELECT count(*) FROM capture_card"), 0);
}

#[test]
fn prepared_card_links_source_timestamp() {
    let mut conn = fresh();
    let c = create_capture(
        &mut conn,
        &CaptureInput {
            kind: CaptureKind::VideoReference,
            domain_id: Some("history".into()),
            url: "https://youtu.be/abc".into(),
            timestamp: Some("12:30".into()),
            notes: "mi nota".into(),
            ..cap("Actium")
        },
    )
    .unwrap();
    create_source_from_capture(&mut conn, c.id).unwrap();
    let input = prepare_card(&conn, c.id, None, None).unwrap();
    assert_eq!(input.notes, "Actium\n\nmi nota");
    let cit = &input.citations[0];
    assert!(cit.source_id.is_some() && cit.timestamp_id.is_some());
    assert_eq!(cit.timestamp_seconds, Some(750));
    let item = create_item_from_capture(&mut conn, c.id, &input).unwrap();
    assert_eq!(item.citations[0].timestamp_seconds, Some(750));
}

#[test]
fn question_capture_becomes_question() {
    let mut conn = fresh();
    let c = create_capture(
        &mut conn,
        &CaptureInput {
            kind: CaptureKind::Question,
            domain_id: Some("history".into()),
            ..cap("¿Por qué cayó Roma?")
        },
    )
    .unwrap();
    let input = prepare_card(&conn, c.id, None, None).unwrap();
    assert_eq!(input.questions[0].prompt, "¿Por qué cayó Roma?");
    assert_eq!(
        cards::get_card_type(&conn, input.card_type_id).unwrap().key,
        "note"
    );
}

#[test]
fn duplicates_and_merge() {
    let mut conn = fresh();
    let a = create_capture(
        &mut conn,
        &CaptureInput {
            url: "https://youtu.be/abc".into(),
            ..cap("A")
        },
    )
    .unwrap();
    let b = create_capture(
        &mut conn,
        &CaptureInput {
            url: "https://youtu.be/abc/".into(),
            examples: vec!["ej".into()],
            domain_id: Some("english".into()),
            ..cap("B")
        },
    )
    .unwrap();
    create_capture(&mut conn, &cap("C")).unwrap();
    assert_eq!(
        duplicate_groups_open(&conn).unwrap(),
        vec![vec![a.id, b.id]]
    );
    assert_eq!(get_detail(&conn, a.id).unwrap().duplicate_ids, vec![b.id]);
    let d = merge_captures(&mut conn, a.id, &[b.id]).unwrap();
    assert_eq!(d.capture.content, "A");
    assert_eq!(d.capture.notes, "— Fusionado: B");
    assert_eq!(d.capture.examples, vec!["ej"]);
    assert_eq!(d.capture.domain_id.as_deref(), Some("english"));
    let merged = get_capture(&conn, b.id).unwrap();
    assert_eq!(merged.status, CaptureStatus::Merged);
    assert_eq!(merged.merged_into_id, Some(a.id));
    assert!(duplicate_groups_open(&conn).unwrap().is_empty());
    // The target cannot be deleted now (B points to it); B cannot be merged again.
    assert!(delete(&mut conn, a.id).is_err());
    assert!(merge_captures(&mut conn, a.id, &[b.id]).is_err());
    assert!(merge_captures(&mut conn, a.id, &[a.id]).is_err());
    assert!(delete(&mut conn, b.id).is_err());
    // A text capture does not inherit a timestamp.
    assert_eq!(get_capture(&conn, a.id).unwrap().timestamp_seconds, None);
    assert_eq!(counts(&conn).unwrap().archived, 1);
}

#[test]
fn edit_and_categorize() {
    let mut conn = fresh();
    let c = create_capture(&mut conn, &cap("break the ice")).unwrap();
    let u = update_capture(
        &mut conn,
        c.id,
        &CaptureInput {
            kind: CaptureKind::Vocabulary,
            title: "Break the ice".into(),
            domain_id: Some("english".into()),
            source_note: "Serie".into(),
            examples: vec!["Let's break the ice".into()],
            ..cap("break the ice")
        },
    )
    .unwrap();
    assert!(u.missing.is_empty());
    assert!(update_capture(
        &mut conn,
        c.id,
        &CaptureInput {
            domain_id: Some("nope".into()),
            ..cap("x")
        }
    )
    .is_err());
}
