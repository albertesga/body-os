use std::collections::BTreeMap;

use rusqlite::params;

use super::*;
use crate::db::{self, knowledge as kn, migrations};
use crate::domain::knowledge::ItemInput;

struct Env {
    dir: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }
    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }
    fn db(&self) -> Connection {
        db::open(&self.path("learn-os.db")).unwrap()
    }
}

fn card(conn: &mut Connection, title: &str) -> i64 {
    let type_id: i64 = conn
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE domain_id = 'english' ORDER BY id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let i = ItemInput {
        title: title.into(),
        domain_id: "english".into(),
        card_type_id: type_id,
        ..Default::default()
    };
    kn::create_item(conn, &i).unwrap().id
}

fn review(conn: &Connection, item: i64, at: &str) {
    conn.execute(
        "INSERT INTO retrieval_prompt (item_id, knowledge_state, question_type, prompt, scheduler)
         VALUES (?1, 'meaning_recall', 'short_answer', 'q', 'fsrs')",
        [item],
    )
    .unwrap();
    let prompt = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO review_log (prompt_id, item_id, knowledge_state, question_type, attempt_no, rating, outcome,
           reviewed_at, state_after_json, next_due_at, algorithm, desired_retention)
         VALUES (?1, ?2, 'meaning_recall', 'short_answer', 1, 3, 'success', ?3, '{}', '2027-01-01T00:00:00.000Z', 'fsrs-6', 0.9)",
        params![prompt, item, at],
    )
    .unwrap();
}

/// Row count and a content fingerprint of every user table.
fn fingerprint(conn: &Connection) -> BTreeMap<String, (i64, String)> {
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE 'knowledge_fts%' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let mut out = BTreeMap::new();
    for t in tables {
        let n: i64 = conn
            .query_row(&format!("SELECT COUNT(*) FROM \"{t}\""), [], |r| r.get(0))
            .unwrap();
        let cols: Vec<String> = conn
            .prepare(&format!("SELECT name FROM pragma_table_info('{t}')"))
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let expr = cols
            .iter()
            .map(|c| format!("quote(\"{c}\")"))
            .collect::<Vec<_>>()
            .join(" || '|' || ");
        let rows: Vec<String> = conn
            .prepare(&format!("SELECT {expr} FROM \"{t}\" ORDER BY 1"))
            .unwrap()
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        out.insert(t, (n, rows.join("\n")));
    }
    out
}

fn write_audio(dir: &Path) {
    fs::create_dir_all(dir.join("s1")).unwrap();
    fs::write(dir.join("s1/a.m4a"), b"voice-one").unwrap();
    fs::write(dir.join("b.wav"), vec![7u8; 100_000]).unwrap();
}

fn latest_schema() -> i64 {
    let c = Connection::open_in_memory().unwrap();
    let mut c = c;
    migrations::migrations().to_latest(&mut c).unwrap();
    schema_version(&c).unwrap()
}

/// Rewrites a backup applying `f` to (name, bytes) of each entry; `extra` entries are appended.
fn tamper(src: &Path, dest: &Path, f: impl Fn(&str, Vec<u8>) -> Vec<u8>, extra: &[(&str, &[u8])]) {
    let mut zin = ZipArchive::new(File::open(src).unwrap()).unwrap();
    let mut zout = ZipWriter::new(File::create(dest).unwrap());
    let o = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for i in 0..zin.len() {
        let mut e = zin.by_index(i).unwrap();
        let name = e.name().map(|n| n.to_string()).unwrap();
        let mut data = Vec::new();
        e.read_to_end(&mut data).unwrap();
        zout.start_file(&name, o).unwrap();
        zout.write_all(&f(&name, data)).unwrap();
    }
    for (n, d) in extra {
        zout.start_file(*n, o).unwrap();
        zout.write_all(d).unwrap();
    }
    zout.finish().unwrap();
}

#[test]
fn round_trip_restores_every_table_and_the_audio() {
    let env = Env::new();
    let mut conn = env.db();
    let a = card(&mut conn, "break the ice");
    review(&conn, a, "2025-03-04T10:00:00.000Z");
    let audio = env.path("audio");
    write_audio(&audio);
    let before = fingerprint(&conn);
    let backup = env.path("b.learnosbackup");
    let manifest = create_backup(&conn, Some(&audio), &backup).unwrap();
    assert_eq!(manifest.schema_version, latest_schema());
    assert_eq!(manifest.files.len(), 3);

    // Changes after the backup: more data and a changed audio file.
    card(&mut conn, "later card");
    review(&conn, a, "2026-01-01T00:00:00.000Z");
    fs::write(audio.join("s1/a.m4a"), b"changed").unwrap();
    let mutated = fingerprint(&conn);
    assert_ne!(before, mutated);

    let pre = env.path("pre.learnosbackup");
    let out = restore_backup(&mut conn, &backup, Source::File, Some(&audio), &pre).unwrap();
    assert_eq!(out.audio_files, 2);
    let mut after = fingerprint(&conn);
    // The restore adds its own content-free event; everything else is exactly as backed up.
    let events = after.remove("data_event").unwrap();
    let mut expected = before.clone();
    expected.remove("data_event");
    assert_eq!(after, expected);
    assert_eq!(events.0, 1);
    assert_eq!(fs::read(audio.join("s1/a.m4a")).unwrap(), b"voice-one");
    assert_eq!(fs::read(audio.join("b.wav")).unwrap().len(), 100_000);
    // Historical dates are the original ones.
    let at: String = conn
        .query_row("SELECT reviewed_at FROM review_log", [], |r| r.get(0))
        .unwrap();
    assert_eq!(at, "2025-03-04T10:00:00.000Z");
    // The data from before the restore survives in the safety copy.
    let pre_manifest = inspect_backup(&pre, latest_schema()).unwrap();
    assert!(pre_manifest
        .files
        .iter()
        .any(|f| f.path == "audio/s1/a.m4a"));
    drop(conn);
    // The restored database reopens cleanly with the normal startup path.
    let reopened = env.db();
    assert_eq!(fingerprint(&reopened).get("review_log").unwrap().0, 1);
}

#[test]
fn backup_can_be_taken_while_a_transaction_is_not_open_and_verifies() {
    let env = Env::new();
    let mut conn = env.db();
    card(&mut conn, "x");
    let backup = env.path("b.learnosbackup");
    create_backup(&conn, None, &backup).unwrap();
    // The app keeps working after the snapshot.
    card(&mut conn, "y");
    inspect_backup(&backup, latest_schema()).unwrap();
}

#[test]
fn tampered_audio_is_rejected_and_live_data_is_untouched() {
    let env = Env::new();
    let mut conn = env.db();
    card(&mut conn, "keep me");
    let audio = env.path("audio");
    write_audio(&audio);
    let backup = env.path("b.learnosbackup");
    create_backup(&conn, Some(&audio), &backup).unwrap();
    let bad = env.path("bad.learnosbackup");
    tamper(
        &backup,
        &bad,
        |n, d| {
            if n == "audio/b.wav" {
                vec![0u8; d.len()]
            } else {
                d
            }
        },
        &[],
    );
    card(&mut conn, "newer");
    let before = fingerprint(&conn);
    let err = restore_backup(
        &mut conn,
        &bad,
        Source::File,
        Some(&audio),
        &env.path("pre.learnosbackup"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("dañado"), "{err}");
    assert_eq!(fingerprint(&conn), before);
    assert!(
        !env.path("pre.learnosbackup").exists(),
        "nothing is written before verification passes"
    );
}

#[test]
fn schema_newer_than_the_app_is_rejected_with_a_clear_message() {
    let env = Env::new();
    let conn = env.db();
    let backup = env.path("b.learnosbackup");
    create_backup(&conn, None, &backup).unwrap();
    let bad = env.path("future.learnosbackup");
    tamper(
        &backup,
        &bad,
        |n, d| {
            if n == MANIFEST_NAME {
                let mut m: Manifest = serde_json::from_slice(&d).unwrap();
                m.schema_version += 1;
                serde_json::to_vec(&m).unwrap()
            } else {
                d
            }
        },
        &[],
    );
    let err = inspect_backup(&bad, latest_schema()).unwrap_err();
    assert!(err.to_string().contains("más nueva"), "{err}");
}

#[test]
fn path_traversal_undeclared_files_and_non_backups_are_rejected() {
    let env = Env::new();
    let conn = env.db();
    let backup = env.path("b.learnosbackup");
    create_backup(&conn, None, &backup).unwrap();
    // Undeclared extra file.
    let extra = env.path("extra.learnosbackup");
    tamper(&backup, &extra, |_, d| d, &[("audio/sneaky.wav", b"x")]);
    assert!(inspect_backup(&extra, latest_schema())
        .unwrap_err()
        .to_string()
        .contains("no declarado"));
    // Manifest listing a traversal path.
    let slip = env.path("slip.learnosbackup");
    tamper(
        &backup,
        &slip,
        |n, d| {
            if n == MANIFEST_NAME {
                let mut m: Manifest = serde_json::from_slice(&d).unwrap();
                m.files.push(FileEntry {
                    path: "audio/../../evil".into(),
                    sha256: "0".repeat(64),
                    bytes: 1,
                });
                serde_json::to_vec(&m).unwrap()
            } else {
                d
            }
        },
        &[("audio/../../evil", b"x")],
    );
    assert!(inspect_backup(&slip, latest_schema())
        .unwrap_err()
        .to_string()
        .contains("ruta no permitida"));
    // Not a backup at all.
    let junk = env.path("junk.learnosbackup");
    fs::write(&junk, b"not a zip").unwrap();
    assert!(inspect_backup(&junk, latest_schema()).is_err());
}

#[test]
fn older_backup_is_upgraded_on_the_copy_and_keeps_its_data() {
    let env = Env::new();
    // A database frozen at an earlier schema version with real data in it.
    let mut old = Connection::open(env.path("old.db")).unwrap();
    migrations::migrations().to_version(&mut old, 20).unwrap();
    old.execute(
        "INSERT INTO knowledge_item (domain_id, card_type_id, title) VALUES ('english', (SELECT id FROM knowledge_card_type LIMIT 1), 'old card')",
        [],
    )
    .unwrap();
    assert_eq!(schema_version(&old).unwrap(), 20);
    let backup = env.path("old.learnosbackup");
    create_backup(&old, None, &backup).unwrap();

    let mut live = env.db();
    restore_backup(
        &mut live,
        &backup,
        Source::File,
        None,
        &env.path("pre.learnosbackup"),
    )
    .unwrap();
    assert_eq!(schema_version(&live).unwrap(), latest_schema());
    let title: String = live
        .query_row("SELECT title FROM knowledge_item", [], |r| r.get(0))
        .unwrap();
    assert_eq!(title, "old card");
    // The domains that joined later arrive too, unselected.
    let added: i64 = live
        .query_row(
            "SELECT COUNT(*) FROM learning_domain d
             JOIN user_domain_config c ON c.domain_id = d.id
             WHERE d.id IN ('core-economics', 'core-science', 'core-philosophy', 'core-music-production')
               AND c.is_selected = 0",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(added, 4);
}

#[test]
fn reset_removes_all_learning_data_and_audio_but_keeps_a_content_free_event() {
    let env = Env::new();
    let mut conn = env.db();
    let a = card(&mut conn, "private note");
    review(&conn, a, "2025-03-04T10:00:00.000Z");
    let audio = env.path("audio");
    write_audio(&audio);
    let safety = env.path("before-delete.learnosbackup");
    reset_all(&mut conn, Some(&audio), Some(&safety)).unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM knowledge_item", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
    assert!(!audio.exists());
    let (kind, detail): (String, String) = conn
        .query_row("SELECT kind, detail_json FROM data_event", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(kind, "data_reset");
    assert!(!detail.contains("private note"));
    assert_eq!(schema_version(&conn).unwrap(), latest_schema());
    // The safety copy can bring everything back.
    restore_backup(
        &mut conn,
        &safety,
        Source::App,
        Some(&audio),
        &env.path("pre2.learnosbackup"),
    )
    .unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM knowledge_item", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
    assert_eq!(fs::read(audio.join("s1/a.m4a")).unwrap(), b"voice-one");
    drop(conn);
    assert!(
        env.db()
            .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap()
            == "ok"
    );
}

#[test]
fn audio_can_be_deleted_without_touching_learning_data() {
    let env = Env::new();
    let mut conn = env.db();
    card(&mut conn, "stays");
    let audio = env.path("audio");
    write_audio(&audio);
    assert_eq!(delete_audio(&conn, &audio).unwrap(), 2);
    assert!(list_files(&audio).unwrap().is_empty());
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM knowledge_item", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
    let kind: String = conn
        .query_row("SELECT kind FROM data_event", [], |r| r.get(0))
        .unwrap();
    assert_eq!(kind, "audio_deleted");
}

#[test]
fn data_events_are_append_only() {
    let env = Env::new();
    let conn = env.db();
    log_event(&conn, "export", json!({"format": "json"})).unwrap();
    assert!(conn
        .execute("UPDATE data_event SET kind = 'backup'", [])
        .is_err());
    assert!(conn.execute("DELETE FROM data_event", []).is_err());
}

/// A backup whose database was changed by someone who knows how to write its hash.
fn rebuilt(env: &Env, name: &str, sql: &str) -> PathBuf {
    let own = env.path(&format!("{name}.db"));
    let conn = db::open(&own).unwrap();
    conn.execute_batch(sql).unwrap();
    let out = env.path(&format!("{name}.learnosbackup"));
    create_backup(&conn, None, &out).unwrap();
    out
}

#[test]
fn a_backup_that_is_not_exactly_of_aprender_changes_nothing() {
    let env = Env::new();
    let mut conn = env.db();
    card(&mut conn, "stays");
    let before = fingerprint(&conn);
    for (name, sql) in [
        (
            "trigger",
            "CREATE TRIGGER own AFTER INSERT ON knowledge_item BEGIN DELETE FROM review_log; END",
        ),
        ("view", "CREATE VIEW own AS SELECT 1"),
        ("missing", "DROP TABLE data_event"),
        (
            "profile",
            "PRAGMA foreign_keys = OFF; DELETE FROM user_profile",
        ),
    ] {
        let bad = rebuilt(&env, name, sql);
        let pre = env.path("pre.learnosbackup");
        let err = restore_backup(&mut conn, &bad, Source::File, None, &pre).unwrap_err();
        assert!(matches!(err, AppError::Validation { .. }), "{name}: {err}");
        assert!(!pre.exists(), "{name}");
        assert_eq!(fingerprint(&conn), before, "{name}");
    }
    card(&mut conn, "still works");
}

/// The data brought from Learn OS can have tables of their own: their copies have to come back.
#[test]
fn a_backup_with_more_tables_and_columns_keeps_them() {
    let env = Env::new();
    let mut conn = env.db();
    card(&mut conn, "stays");
    conn.execute_batch(
        "CREATE TABLE own (id INTEGER); INSERT INTO own VALUES (7);
         ALTER TABLE learning_goal ADD COLUMN own TEXT",
    )
    .unwrap();
    let safety = env.path("before-delete.learnosbackup");
    reset_all(&mut conn, None, Some(&safety)).unwrap();
    let pre = env.path("pre.learnosbackup");
    restore_backup(&mut conn, &safety, Source::App, None, &pre).unwrap();
    let own: i64 = conn
        .query_row("SELECT id FROM own", [], |r| r.get(0))
        .unwrap();
    assert_eq!(own, 7);
}

#[test]
fn a_backup_from_elsewhere_only_brings_the_names_of_unknown_videos() {
    let env = Env::new();
    let paths = |c: &Connection| -> Vec<String> {
        c.prepare("SELECT local_path FROM video_source ORDER BY source_id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let video = |c: &Connection, path: &str| {
        c.execute(
            "INSERT INTO knowledge_source (kind, title) VALUES ('video', 'v')",
            [],
        )
        .unwrap();
        c.execute(
            "INSERT INTO video_source (source_id, video_kind, location, local_path) VALUES (?1, 'other', 'local', ?2)",
            params![c.last_insert_rowid(), path],
        )
        .unwrap();
    };
    let mut conn = env.db();
    video(&conn, "/videos/mine.mp4");
    let other = db::open(&env.path("other.db")).unwrap();
    video(&other, "/videos/mine.mp4");
    video(&other, "/home/me/private.mp4");
    video(&other, "\\\\server\\share\\a.mp4");
    let backup = env.path("other.learnosbackup");
    create_backup(&other, None, &backup).unwrap();

    let restore = |c: &mut Connection, source, n: u8| {
        let pre = env.path(&format!("pre{n}.learnosbackup"));
        restore_backup(c, &backup, source, None, &pre).unwrap();
        paths(c)
    };
    assert_eq!(
        restore(&mut conn, Source::File, 1),
        ["/videos/mine.mp4", "private.mp4", "a.mp4"]
    );
    assert_eq!(
        restore(&mut conn, Source::App, 2)[1],
        "/home/me/private.mp4"
    );
}

/// The copy the app makes before an update has the schema of that version, with the triggers a
/// later one took away.
#[test]
fn a_copy_from_before_an_update_is_ready_to_open() {
    let env = Env::new();
    let mut old = Connection::open(env.path("old.db")).unwrap();
    migrations::to_version(&mut old, 16).unwrap();
    old.execute_batch(
        "INSERT OR IGNORE INTO user_profile (id) VALUES (1);
         INSERT INTO knowledge_source (kind, title) VALUES ('book', 'La Regenta');",
    )
    .unwrap();
    let copy = env.path("old.learnosbackup");
    assert_eq!(create_backup(&old, None, &copy).unwrap().schema_version, 16);
    let ready = prepare_backup(&copy, Source::App, None).unwrap();
    let title = |c: &Connection| -> String {
        c.query_row("SELECT title FROM knowledge_source", [], |r| r.get(0))
            .unwrap()
    };
    let new = env.path("new.db");
    ready.save_as(&new).unwrap();
    let c = db::open(&new).unwrap();
    assert_eq!(schema_version(&c).unwrap(), latest_schema());
    assert_eq!(title(&c), "La Regenta");
    let mut live = env.db();
    ready.replace(&mut live).unwrap();
    assert_eq!(title(&live), "La Regenta");
}
