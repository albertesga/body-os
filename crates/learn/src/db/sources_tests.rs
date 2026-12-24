use rusqlite_migration::{Migrations, M};

use super::*;
use crate::db::{self, migrations, DB_FILE_NAME};
use crate::domain::knowledge::ItemInput;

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

fn card(conn: &mut Connection, title: &str, domain: &str, key: &str) -> i64 {
    let input = ItemInput {
        title: title.into(),
        domain_id: domain.into(),
        card_type_id: type_id(conn, domain, key),
        ..Default::default()
    };
    cards::create_item(conn, &input).unwrap().id
}

pub(crate) fn source_input(kind: SourceKind, title: &str, url: &str) -> LearningSourceInput {
    LearningSourceInput {
        base: SourceInput {
            kind,
            title: title.into(),
            author: String::new(),
            url: url.into(),
            publisher: String::new(),
            published_on: String::new(),
            reliability_notes: String::new(),
        },
        media_kind: MediaKind::None,
        summary: String::new(),
        main_concepts: vec![],
        personal_notes: String::new(),
    }
}

fn ts(at: &str, label: &str) -> TimestampInput {
    TimestampInput {
        at: at.into(),
        label: label.into(),
        notes: String::new(),
    }
}

fn excerpt(text: &str, chapter: &str, page: &str) -> ExcerptInput {
    ExcerptInput {
        text: text.into(),
        chapter: chapter.into(),
        page: page.into(),
        notes: String::new(),
    }
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn book_with_summary_and_concepts() {
    let mut conn = fresh();
    let mut i = source_input(SourceKind::Book, "SPQR", "");
    i.base.author = "Mary Beard".into();
    i.summary = "Mil años de Roma".into();
    i.main_concepts = vec!["res publica".into(), "cursus honorum".into()];
    let d = create_source(&mut conn, &i).unwrap();
    assert_eq!(d.source.input.base.author, "Mary Beard");
    assert_eq!(d.source.input.main_concepts.len(), 2);
    assert!(!d.missing_transcript);
}

#[test]
fn rejects_file_url() {
    let mut conn = fresh();
    let i = source_input(SourceKind::Video, "Doc", "file:///etc/passwd");
    let e = create_source(&mut conn, &i).unwrap_err();
    assert_eq!(e.kind(), "validation");
}

#[test]
fn timestamps_ordered_and_immutable() {
    let mut conn = fresh();
    let mut i = source_input(
        SourceKind::Video,
        "Roma",
        "https://www.youtube.com/watch?v=abc",
    );
    i.media_kind = MediaKind::Documentary;
    let id = create_source(&mut conn, &i).unwrap().source.id;
    add_timestamp(&mut conn, id, &ts("1:02:03", "c")).unwrap();
    add_timestamp(&mut conn, id, &ts("12:30", "b")).unwrap();
    let d = add_timestamp(&mut conn, id, &ts("45", "a")).unwrap();
    let secs: Vec<u32> = d.timestamps.iter().map(|t| t.seconds).collect();
    assert_eq!(secs, vec![45, 750, 3723]);
    assert_eq!(d.timestamps[1].display, "12:30");
    assert!(d.missing_transcript);
    assert!(d.supports_seek);
    assert!(add_timestamp(&mut conn, id, &ts("12:75", "")).is_err());
    let tid = d.timestamps[0].id;
    assert!(conn
        .execute(
            "UPDATE video_timestamp SET seconds = 1 WHERE id = ?1",
            [tid]
        )
        .is_err());
    assert!(conn
        .execute("DELETE FROM video_timestamp WHERE id = ?1", [tid])
        .is_err());
    let d = set_part_archived(&mut conn, SourcePart::Timestamp, tid, true).unwrap();
    assert!(d.timestamps[0].archived_at.is_some());
}

#[test]
fn timestamps_only_for_videos() {
    let mut conn = fresh();
    let id = create_source(&mut conn, &source_input(SourceKind::Book, "Libro", ""))
        .unwrap()
        .source
        .id;
    assert!(add_timestamp(&mut conn, id, &ts("1:00", "")).is_err());
}

#[test]
fn excerpts_are_immutable() {
    let mut conn = fresh();
    let id = create_source(&mut conn, &source_input(SourceKind::Book, "SPQR", ""))
        .unwrap()
        .source
        .id;
    let d = add_excerpt(&mut conn, id, &excerpt("Senatus populusque", "3", "112")).unwrap();
    let ex = &d.excerpts[0];
    assert_eq!((ex.chapter.as_str(), ex.page.as_str()), ("3", "112"));
    assert!(conn
        .execute(
            "UPDATE source_excerpt SET text = 'x' WHERE id = ?1",
            [ex.id]
        )
        .is_err());
    assert!(conn
        .execute("DELETE FROM source_excerpt WHERE id = ?1", [ex.id])
        .is_err());
}

#[test]
fn attachments_need_lawful_url_and_clear_missing_transcript() {
    let mut conn = fresh();
    let id = create_source(
        &mut conn,
        &source_input(SourceKind::Video, "Charla", "https://vimeo.com/1"),
    )
    .unwrap()
    .source
    .id;
    let bad = AttachmentInput {
        kind: AttachmentKind::Transcript,
        title: String::new(),
        body: "hola".into(),
        origin: AttachmentOrigin::LawfulSource,
        origin_url: String::new(),
    };
    assert!(add_attachment(&mut conn, id, &bad).is_err());
    let ok = AttachmentInput {
        origin: AttachmentOrigin::UserProvided,
        ..bad
    };
    let d = add_attachment(&mut conn, id, &ok).unwrap();
    assert!(!d.missing_transcript);
    assert!(!d.supports_seek);
    assert_eq!(d.attachments[0].origin, AttachmentOrigin::UserProvided);
}

#[test]
fn one_source_many_cards_with_timestamp() {
    let mut conn = fresh();
    let id = create_source(
        &mut conn,
        &source_input(SourceKind::Video, "Roma", "https://youtu.be/abc"),
    )
    .unwrap()
    .source
    .id;
    let tid = add_timestamp(&mut conn, id, &ts("12:30", "Actium"))
        .unwrap()
        .timestamps[0]
        .id;
    let a = card(&mut conn, "Actium", "history", "event");
    let b = card(&mut conn, "Augusto", "history", "person");
    let c = card(&mut conn, "Rubicon", "english", "idiom");
    for (item, t) in [(a, Some(tid)), (b, None), (c, None)] {
        link_to_item(
            &mut conn,
            &LinkInput {
                source_id: id,
                item_id: item,
                excerpt_id: None,
                timestamp_id: t,
                page: String::new(),
                notes: String::new(),
            },
        )
        .unwrap();
    }
    let d = get_detail(&conn, id).unwrap();
    assert_eq!(d.linked_items.len(), 3);
    let item = cards::get_item(&conn, a).unwrap();
    assert_eq!(item.citations[0].timestamp_id, Some(tid));
    assert_eq!(item.citations[0].timestamp_seconds, Some(750));
    assert_eq!(item.current_version, 2);
    let summary = &list_sources(&conn, &SourceFilter::default()).unwrap()[0];
    assert_eq!(summary.card_count, 3);
}

#[test]
fn rejects_timestamp_of_another_source() {
    let mut conn = fresh();
    let v1 = create_source(&mut conn, &source_input(SourceKind::Video, "A", ""))
        .unwrap()
        .source
        .id;
    let v2 = create_source(&mut conn, &source_input(SourceKind::Video, "B", ""))
        .unwrap()
        .source
        .id;
    let tid = add_timestamp(&mut conn, v1, &ts("10", ""))
        .unwrap()
        .timestamps[0]
        .id;
    let item = card(&mut conn, "X", "history", "event");
    let e = link_to_item(
        &mut conn,
        &LinkInput {
            source_id: v2,
            item_id: item,
            excerpt_id: None,
            timestamp_id: Some(tid),
            page: String::new(),
            notes: String::new(),
        },
    )
    .unwrap_err();
    assert_eq!(e.kind(), "validation");
    // The card editor path checks it too.
    let mut content = cards::get_item(&conn, item).unwrap().content;
    content.citations.push(CitationInput {
        id: None,
        source_id: Some(v2),
        new_source: None,
        page: String::new(),
        timestamp_seconds: None,
        excerpt: String::new(),
        captured_at: None,
        notes: String::new(),
        excerpt_id: None,
        timestamp_id: Some(tid),
    });
    assert!(cards::update_item(&mut conn, item, 1, &content).is_err());
}

#[test]
fn open_target_youtube_and_other() {
    let mut conn = fresh();
    let yt = create_source(
        &mut conn,
        &source_input(
            SourceKind::Video,
            "Y",
            "https://www.youtube.com/watch?v=abc",
        ),
    )
    .unwrap()
    .source
    .id;
    let t = add_timestamp(&mut conn, yt, &ts("12:30", ""))
        .unwrap()
        .timestamps[0]
        .id;
    let o = open_target(&conn, yt, Some(t)).unwrap();
    assert_eq!(o.url, "https://www.youtube.com/watch?v=abc&t=750s");
    assert_eq!(o.seek_hint, None);
    let other = create_source(
        &mut conn,
        &source_input(SourceKind::Video, "V", "https://vimeo.com/1"),
    )
    .unwrap()
    .source
    .id;
    let t2 = add_timestamp(&mut conn, other, &ts("12:30", ""))
        .unwrap()
        .timestamps[0]
        .id;
    let o = open_target(&conn, other, Some(t2)).unwrap();
    assert_eq!(o.url, "https://vimeo.com/1");
    assert_eq!(o.seek_hint.as_deref(), Some("Ve al minuto 12:30"));
    let none = create_source(&mut conn, &source_input(SourceKind::Book, "L", ""))
        .unwrap()
        .source
        .id;
    assert!(open_target(&conn, none, None).is_err());
}

#[test]
fn sources_persist_across_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DB_FILE_NAME);
    {
        let mut conn = db::open(&path).unwrap();
        let id = create_source(&mut conn, &source_input(SourceKind::Video, "V", ""))
            .unwrap()
            .source
            .id;
        add_timestamp(&mut conn, id, &ts("1:00", "uno")).unwrap();
    }
    let conn = db::open(&path).unwrap();
    let list = list_sources(&conn, &SourceFilter::default()).unwrap();
    assert_eq!(list[0].timestamp_count, 1);
}

#[test]
fn migration_keeps_phase_two_sources_and_citations() {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    let up_to_10: Vec<M> = migrations::sources()[..10]
        .iter()
        .map(|s| M::up(s))
        .collect();
    Migrations::new(up_to_10).to_latest(&mut conn).unwrap();
    let ty: i64 = conn
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE domain_id = 'history' AND key = 'event'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    conn.execute_batch(&format!(
        "INSERT INTO knowledge_item (id, domain_id, card_type_id, title) VALUES (1, 'history', {ty}, 'Actium');
         INSERT INTO knowledge_source (id, kind, title, url) VALUES (7, 'video', 'Doc', 'https://youtu.be/x');
         INSERT INTO knowledge_item_source (id, item_id, source_id, page, timestamp_seconds, excerpt, removed_at)
           VALUES (1, 1, 7, '', 750, 'frag', NULL), (2, 1, 7, '12', NULL, 'old', '2026-01-01T00:00:00Z');"
    ))
    .unwrap();
    migrations::migrations().to_latest(&mut conn).unwrap();
    let d = get_detail(&conn, 7).unwrap();
    assert_eq!(d.source.input.base.title, "Doc");
    assert_eq!(d.source.input.media_kind, MediaKind::None);
    assert_eq!(d.linked_items.len(), 2);
    assert_eq!(
        count(
            &conn,
            "SELECT count(*) FROM knowledge_item_source WHERE removed_at IS NOT NULL"
        ),
        1
    );
    assert_eq!(
        count(
            &conn,
            "SELECT timestamp_seconds FROM knowledge_item_source WHERE id = 1"
        ),
        750
    );
    // Trigger still protects citation data (including the new columns).
    assert!(conn
        .execute(
            "UPDATE knowledge_item_source SET excerpt = 'x' WHERE id = 1",
            []
        )
        .is_err());
    assert!(conn
        .execute(
            "UPDATE knowledge_item_source SET timestamp_id = 1 WHERE id = 1",
            []
        )
        .is_err());
    assert!(conn
        .execute(
            "UPDATE knowledge_item_source SET removed_at = '2026-02-01T00:00:00Z' WHERE id = 1",
            []
        )
        .is_ok());
}
