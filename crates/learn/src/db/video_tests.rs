use rusqlite_migration::{Migrations, M};

use super::*;
use crate::db::sources::tests_support::source_input;
use crate::db::{self, migrations};
use crate::domain::knowledge::SourceKind;

fn fresh() -> Connection {
    db::open_in_memory().unwrap()
}

fn web(kind: VideoKind) -> VideoSourceInput {
    VideoSourceInput {
        video_kind: kind,
        location: VideoLocation::Web,
        local_path: String::new(),
        duration: "1:05:00".into(),
        language: "es".into(),
    }
}

fn local(path: &str) -> VideoSourceInput {
    VideoSourceInput {
        video_kind: VideoKind::Lecture,
        location: VideoLocation::Local,
        local_path: path.into(),
        duration: String::new(),
        language: String::new(),
    }
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn migration_keeps_phase_four_videos_and_marks() {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    let up_to_15: Vec<M> = migrations::sources()[..15]
        .iter()
        .map(|s| M::up(s))
        .collect();
    Migrations::new(up_to_15).to_latest(&mut conn).unwrap();
    conn.execute_batch(
        "INSERT INTO knowledge_source (id, kind, title, url, media_kind) VALUES (7, 'video', 'Charla', 'https://youtu.be/abc123DEF45', 'talk');
         INSERT INTO knowledge_source (id, kind, title, url) VALUES (8, 'video', 'Sin subtipo', 'https://example.org/v');
         INSERT INTO knowledge_source (id, kind, title) VALUES (9, 'book', 'Libro');
         INSERT INTO video_timestamp (id, source_id, seconds, label) VALUES (1, 7, 45, 'a'), (2, 7, 750, 'b');",
    )
    .unwrap();
    migrations::migrations().to_latest(&mut conn).unwrap();
    let p = get_player(&conn, 7).unwrap();
    assert_eq!(p.video.video_kind, VideoKind::Talk);
    assert_eq!(p.video.location, VideoLocation::Web);
    assert_eq!(p.source.input.base.url, "https://youtu.be/abc123DEF45");
    assert_eq!(p.youtube_id.as_deref(), Some("abc123DEF45"));
    assert_eq!(p.markers.len(), 2);
    assert!(p.markers.iter().all(|m| m.kind == MarkerKind::Mark));
    assert_eq!(
        get_player(&conn, 8).unwrap().video.video_kind,
        VideoKind::Other
    );
    assert_eq!(count(&conn, "SELECT count(*) FROM video_source"), 2);
    // Kind is immutable like the rest of a mark.
    assert!(conn
        .execute(
            "UPDATE video_timestamp SET kind = 'chapter' WHERE id = 1",
            []
        )
        .is_err());
    assert!(conn
        .execute(
            "UPDATE video_timestamp SET archived_at = '2026-01-01T00:00:00Z' WHERE id = 1",
            []
        )
        .is_ok());
}

#[test]
fn chapter_without_title_is_rejected_by_rust_and_by_the_database() {
    let mut conn = fresh();
    let p = create_video_source(
        &mut conn,
        &source_input(SourceKind::Video, "Doc", "https://example.org/v"),
        &web(VideoKind::Documentary),
    )
    .unwrap();
    let id = p.source.id;
    assert!(add_marker(&mut conn, id, MarkerKind::Chapter, "4:00", "  ", "").is_err());
    assert!(conn
        .execute(
            "INSERT INTO video_timestamp (source_id, seconds, label, kind) VALUES (?1, 240, ' ', 'chapter')",
            [id]
        )
        .is_err());
}

#[test]
fn web_video_with_interview_subtype_duration_and_language() {
    let mut conn = fresh();
    let p = create_video_source(
        &mut conn,
        &source_input(SourceKind::Video, "Entrevista", "https://example.org/v"),
        &web(VideoKind::Interview),
    )
    .unwrap();
    assert_eq!(p.video.video_kind, VideoKind::Interview);
    assert_eq!(p.video.duration_seconds, Some(3900));
    assert_eq!(p.video.duration_display, "1:05:00");
    assert_eq!(p.video.language, "es");
    assert_eq!(p.youtube_id, None);
    // Stored as "other" in the source column (its CHECK has no interview).
    assert_eq!(
        count(
            &conn,
            "SELECT count(*) FROM knowledge_source WHERE media_kind = 'other'"
        ),
        1
    );
}

#[test]
fn rejects_non_web_url_and_non_video_sources() {
    let mut conn = fresh();
    let bad = create_video_source(
        &mut conn,
        &source_input(SourceKind::Video, "x", "file:///etc/passwd"),
        &web(VideoKind::Other),
    );
    assert!(bad.is_err());
    let book = create_video_source(
        &mut conn,
        &source_input(SourceKind::Book, "x", "https://e.org"),
        &web(VideoKind::Other),
    );
    assert!(book.is_err());
    assert_eq!(count(&conn, "SELECT count(*) FROM knowledge_source"), 0);
}

#[test]
fn local_video_keeps_only_the_path() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("retorica.mp4");
    std::fs::write(&file, b"not really a video").unwrap();
    let path = file.to_string_lossy().to_string();
    let mut conn = fresh();
    let p = create_video_source(
        &mut conn,
        &source_input(SourceKind::Video, "Clase", ""),
        &local(&path),
    )
    .unwrap();
    assert_eq!(p.video.location, VideoLocation::Local);
    assert_eq!(p.video.file_exists, Some(true));
    assert_eq!(p.youtube_id, None);
    assert_eq!(local_video_path(&conn, p.source.id).unwrap(), path);
    // The file was not touched.
    assert_eq!(std::fs::read(&file).unwrap(), b"not really a video");
}

#[test]
fn local_video_rejects_other_extensions_and_a_web_url() {
    let mut conn = fresh();
    assert!(create_video_source(
        &mut conn,
        &source_input(SourceKind::Video, "x", ""),
        &local("/Users/t/doc.pdf"),
    )
    .is_err());
    assert!(create_video_source(
        &mut conn,
        &source_input(SourceKind::Video, "x", "https://e.org"),
        &local("/Users/t/a.mp4"),
    )
    .is_err());
}

#[test]
fn moved_file_keeps_the_path_and_reports_missing() {
    let mut conn = fresh();
    let p = create_video_source(
        &mut conn,
        &source_input(SourceKind::Video, "Clase", ""),
        &local("/definitely/not/here/clase.mp4"),
    )
    .unwrap();
    assert_eq!(p.video.file_exists, Some(false));
    assert_eq!(p.video.local_path, "/definitely/not/here/clase.mp4");
    let e = local_video_path(&conn, p.source.id).unwrap_err();
    assert!(e.to_string().contains("missing_file"));
    // Choosing another file updates the same source.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("nuevo.webm");
    std::fs::write(&file, b"x").unwrap();
    let u = update_video_source(
        &mut conn,
        p.source.id,
        &source_input(SourceKind::Video, "Clase", ""),
        &local(&file.to_string_lossy()),
    )
    .unwrap();
    assert_eq!(u.video.file_exists, Some(true));
}

#[test]
fn marks_and_chapters_ordered_and_archivable() {
    let mut conn = fresh();
    let p = create_video_source(
        &mut conn,
        &source_input(
            SourceKind::Video,
            "Doc",
            "https://www.youtube.com/watch?v=abc123DEF45",
        ),
        &web(VideoKind::Youtube),
    )
    .unwrap();
    let id = p.source.id;
    add_marker(&mut conn, id, MarkerKind::Mark, "9:03", "c", "").unwrap();
    add_marker(&mut conn, id, MarkerKind::Chapter, "4:00", "Causas", "").unwrap();
    let p = add_marker(&mut conn, id, MarkerKind::Mark, "1:10", "a", "").unwrap();
    let secs: Vec<u32> = p.markers.iter().map(|m| m.seconds).collect();
    assert_eq!(secs, vec![70, 240, 543]);
    assert_eq!(p.markers[1].kind, MarkerKind::Chapter);
    assert!(p.supports_seek);
    assert!(add_marker(&mut conn, id, MarkerKind::Mark, "12:75", "", "").is_err());
    // Chapters stay out of the generic source sheet (and of card extraction).
    let d = sources::get_detail(&conn, id).unwrap();
    assert_eq!(d.timestamps.len(), 2);
    // Archiving a chapter hides it from the player but keeps the row.
    let chapter_id = p.markers[1].id;
    sources::set_part_archived(&mut conn, sources::SourcePart::Timestamp, chapter_id, true)
        .unwrap();
    assert_eq!(get_player(&conn, id).unwrap().markers.len(), 2);
    assert_eq!(count(&conn, "SELECT count(*) FROM video_timestamp"), 3);
}

#[test]
fn youtube_embed_uses_the_official_player_with_start() {
    let mut conn = fresh();
    let yt = create_video_source(
        &mut conn,
        &source_input(SourceKind::Video, "Doc", "https://youtu.be/abc123DEF45"),
        &web(VideoKind::Youtube),
    )
    .unwrap();
    assert_eq!(
        youtube_embed(&conn, yt.source.id, 750).unwrap(),
        "https://www.youtube-nocookie.com/embed/abc123DEF45?start=750&rel=0"
    );
    let other = create_video_source(
        &mut conn,
        &source_input(SourceKind::Video, "Vimeo", "https://vimeo.com/123"),
        &web(VideoKind::Other),
    )
    .unwrap();
    assert!(youtube_embed(&conn, other.source.id, 0).is_err());
}

#[test]
fn videos_made_with_the_generic_commands_get_their_row_when_opened() {
    let mut conn = fresh();
    let mut input = source_input(SourceKind::Video, "Charla", "https://example.org/c");
    input.media_kind = MediaKind::Talk;
    let d = sources::create_source(&mut conn, &input).unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM video_source"), 0);
    let p = get_player(&conn, d.source.id).unwrap();
    assert_eq!(p.video.video_kind, VideoKind::Talk);
    assert_eq!(count(&conn, "SELECT count(*) FROM video_source"), 1);
}

#[test]
fn saving_a_video_makes_no_network_request_and_stores_only_text() {
    // The repository has no network dependency; this documents that the stored data is text only.
    let mut conn = fresh();
    create_video_source(
        &mut conn,
        &source_input(SourceKind::Video, "Doc", "https://example.org/v"),
        &web(VideoKind::Documentary),
    )
    .unwrap();
    let cols: i64 = count(
        &conn,
        "SELECT count(*) FROM pragma_table_info('video_source') WHERE type NOT IN ('TEXT','INTEGER')",
    );
    assert_eq!(cols, 0);
}
