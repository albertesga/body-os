use rusqlite_migration::{Migrations, M};

use super::*;
use crate::db::extraction::{approve, prepare_card, CandidateStatus};
use crate::db::sources::tests_support::source_input;
use crate::db::video::{add_marker, create_video_source};
use crate::db::{self, migrations};
use crate::domain::source::AttachmentOrigin;
use crate::domain::video::{MarkerKind, VideoKind, VideoLocation, VideoSourceInput};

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

fn input(body: &str) -> TranscriptInput {
    TranscriptInput {
        title: "Transcripción".into(),
        body: body.into(),
        origin: AttachmentOrigin::UserProvided,
        origin_url: String::new(),
    }
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

const SRT: &str = "1\n00:00:01,000 --> 00:00:04,000\nPrimero.\n\n2\n00:00:05,000 --> 00:00:08,000\nSegundo.\n\n3\n00:00:09,000 --> 00:00:12,000\nTercero.\n";

#[test]
fn pasted_text_is_saved_whole_with_origin_and_segments() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let body = "[0:05] Ana: Hola\n[0:09] Luis: ¿Qué tal?";
    let tr = add_transcript(&mut conn, sid, &input(body)).unwrap();
    assert_eq!(tr.segments.len(), 2);
    assert_eq!(tr.segments[0].speaker, "Ana");
    assert_eq!(tr.segments[0].start_display, "0:05");
    assert_eq!(tr.origin, AttachmentOrigin::UserProvided);
    // The original text is stored untouched in the attachment.
    let stored: String = conn
        .query_row(
            "SELECT body FROM source_attachment WHERE id = ?1",
            [tr.attachment_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stored, body);
}

#[test]
fn srt_import_makes_one_segment_per_block() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let tr = add_transcript(&mut conn, sid, &input(SRT)).unwrap();
    assert_eq!(tr.segments.len(), 3);
    assert_eq!(
        (tr.segments[1].start_seconds, tr.segments[1].end_seconds),
        (Some(5), Some(8))
    );
}

#[test]
fn nothing_is_saved_when_the_text_or_the_origin_is_invalid() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let bad = add_transcript(
        &mut conn,
        sid,
        &input("1\n00:00:05,000 --> 00:00:02,000\nX\n"),
    );
    assert!(bad.is_err());
    let mut lawful = input("[0:01] Hola");
    lawful.origin = AttachmentOrigin::LawfulSource;
    assert!(add_transcript(&mut conn, sid, &lawful).is_err());
    assert_eq!(count(&conn, "SELECT count(*) FROM source_attachment"), 0);
    assert_eq!(count(&conn, "SELECT count(*) FROM transcript_segment"), 0);
}

#[test]
fn only_videos_take_transcripts() {
    let mut conn = db::open_in_memory().unwrap();
    let book =
        sources::create_source(&mut conn, &source_input(SourceKind::Book, "Libro", "")).unwrap();
    assert!(add_transcript(&mut conn, book.source.id, &input("[0:01] Hola")).is_err());
}

#[test]
fn sections_come_from_headings_or_from_the_chapter_in_force() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    add_marker(&mut conn, sid, MarkerKind::Chapter, "0:00", "Intro", "").unwrap();
    add_marker(&mut conn, sid, MarkerKind::Chapter, "4:00", "Causas", "").unwrap();
    let tr = add_transcript(
        &mut conn,
        sid,
        &input("[0:30] Uno\n[5:10] Dos\n# Final\n[6:00] Tres"),
    )
    .unwrap();
    let sections: Vec<&str> = tr.segments.iter().map(|s| s.section.as_str()).collect();
    assert_eq!(sections, vec!["Intro", "Causas", "Final"]);
}

#[test]
fn gaps_are_reported_and_never_filled() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let body = "1\n00:00:00,000 --> 00:02:00,000\nA\n\n2\n00:03:10,000 --> 00:03:20,000\nB\n";
    let tr = add_transcript(&mut conn, sid, &input(body)).unwrap();
    assert_eq!(tr.segments.len(), 2);
    assert_eq!(tr.gaps.len(), 1);
    assert_eq!(tr.gaps[0].label, "Sin transcripción (2:00–3:10)");
}

#[test]
fn segments_are_immutable_and_cannot_be_deleted() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    add_transcript(&mut conn, sid, &input(SRT)).unwrap();
    assert!(conn
        .execute("UPDATE transcript_segment SET text = 'x'", [])
        .is_err());
    assert!(conn.execute("DELETE FROM transcript_segment", []).is_err());
}

#[test]
fn archiving_hides_the_transcript_but_keeps_excerpts_and_cards() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let tr = add_transcript(&mut conn, sid, &input(SRT)).unwrap();
    create_excerpt_from_segments(&mut conn, tr.attachment_id, &[0, 1]).unwrap();
    sources::set_part_archived(
        &mut conn,
        sources::SourcePart::Attachment,
        tr.attachment_id,
        true,
    )
    .unwrap();
    assert!(get_transcripts(&mut conn, sid).unwrap().is_empty());
    assert_eq!(count(&conn, "SELECT count(*) FROM transcript_segment"), 3);
    let d = sources::get_detail(&conn, sid).unwrap();
    assert_eq!(d.excerpts.len(), 1);
    assert_eq!(d.excerpts[0].text, "Primero. Segundo.");
}

#[test]
fn excerpt_from_segments_keeps_exact_text_range_and_transcript() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let body = "1\n00:12:30,000 --> 00:12:41,000\nCruzó el Rubicón.\n\n2\n00:12:41,000 --> 00:12:52,000\nY empezó la guerra.\n";
    let tr = add_transcript(&mut conn, sid, &input(body)).unwrap();
    let r = create_excerpt_from_segments(&mut conn, tr.attachment_id, &[0, 1]).unwrap();
    let d = sources::get_detail(&conn, sid).unwrap();
    let e = &d.excerpts[0];
    assert_eq!(e.id, r.excerpt_id);
    assert_eq!(e.text, "Cruzó el Rubicón. Y empezó la guerra.");
    assert_eq!((e.start_seconds, e.end_seconds), (Some(750), Some(772)));
    assert_eq!(e.attachment_id, Some(tr.attachment_id));
    // A pending proposal exists; no card was created.
    assert_eq!(r.candidate.status, CandidateStatus::Pending);
    assert_eq!(r.candidate.excerpt_id, Some(r.excerpt_id));
    assert_eq!(count(&conn, "SELECT count(*) FROM knowledge_item"), 0);
    // The excerpt and its range are immutable.
    assert!(conn
        .execute("UPDATE source_excerpt SET start_seconds = 1", [])
        .is_err());
    assert!(conn
        .execute("UPDATE source_excerpt SET text = 'x'", [])
        .is_err());
}

#[test]
fn approving_the_proposal_creates_a_card_linked_to_the_source_and_excerpt() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let tr = add_transcript(&mut conn, sid, &input("[12:30] Expresión útil")).unwrap();
    let r = create_excerpt_from_segments(&mut conn, tr.attachment_id, &[0]).unwrap();
    let ty: i64 = conn
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE domain_id = 'english' AND key = 'expression'",
            [],
            |x| x.get(0),
        )
        .unwrap();
    let card = prepare_card(&conn, r.candidate.id, "english", ty).unwrap();
    let item = approve(&mut conn, r.candidate.id, &card).unwrap();
    assert_eq!(item.citations[0].source.id, sid);
    assert_eq!(item.citations[0].excerpt_id, Some(r.excerpt_id));
    let d = sources::get_detail(&conn, sid).unwrap();
    assert_eq!(d.linked_items.len(), 1);
    assert_eq!(d.linked_items[0].excerpt_id, Some(r.excerpt_id));
}

#[test]
fn rejects_non_contiguous_or_missing_segments() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    let tr = add_transcript(&mut conn, sid, &input(SRT)).unwrap();
    let e = create_excerpt_from_segments(&mut conn, tr.attachment_id, &[0, 2]).unwrap_err();
    assert!(e.to_string().contains("contiguos"));
    assert!(create_excerpt_from_segments(&mut conn, tr.attachment_id, &[2, 3]).is_err());
    assert!(create_excerpt_from_segments(&mut conn, tr.attachment_id, &[]).is_err());
    assert_eq!(count(&conn, "SELECT count(*) FROM source_excerpt"), 0);
}

#[test]
fn a_phase_four_transcript_is_segmented_once_on_first_open() {
    let mut conn = db::open_in_memory().unwrap();
    let sid = video(&mut conn);
    sources::add_attachment(
        &mut conn,
        sid,
        &AttachmentInput {
            kind: AttachmentKind::Transcript,
            title: String::new(),
            body: "[0:05] Hola\n[0:09] Adiós".into(),
            origin: AttachmentOrigin::UserProvided,
            origin_url: String::new(),
        },
    )
    .unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM transcript_segment"), 0);
    let first = get_transcripts(&mut conn, sid).unwrap();
    assert_eq!(first[0].segments.len(), 2);
    let again = get_transcripts(&mut conn, sid).unwrap();
    assert_eq!(again, first);
    assert_eq!(count(&conn, "SELECT count(*) FROM transcript_segment"), 2);
}

#[test]
fn migration_keeps_excerpts_and_protects_the_new_columns() {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    let up_to_16: Vec<M> = migrations::sources()[..16]
        .iter()
        .map(|s| M::up(s))
        .collect();
    Migrations::new(up_to_16).to_latest(&mut conn).unwrap();
    conn.execute_batch(
        "INSERT INTO knowledge_source (id, kind, title) VALUES (3, 'video', 'Doc');
         INSERT INTO source_excerpt (id, source_id, text, chapter, archived_at) VALUES (1, 3, 'cita', '2', NULL), (2, 3, 'vieja', '', '2026-01-01T00:00:00Z');",
    )
    .unwrap();
    migrations::migrations().to_latest(&mut conn).unwrap();
    let d = sources::get_detail(&conn, 3).unwrap();
    assert_eq!(d.excerpts.len(), 2);
    assert_eq!(d.excerpts[0].start_seconds, None);
    assert!(d.excerpts[1].archived_at.is_some());
    assert!(conn
        .execute("UPDATE source_excerpt SET end_seconds = 5 WHERE id = 1", [])
        .is_err());
    assert!(conn
        .execute(
            "UPDATE source_excerpt SET archived_at = '2026-02-01T00:00:00Z' WHERE id = 1",
            []
        )
        .is_ok());
}
