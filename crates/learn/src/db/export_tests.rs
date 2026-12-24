use std::io::{Cursor, Read};

use rusqlite::params;

use super::*;
use crate::db::{self, knowledge as kn};
use crate::domain::knowledge::ItemInput;

fn card(conn: &mut Connection, title: &str, explanation: &str) -> i64 {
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
        explanation: explanation.into(),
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

fn tricky() -> &'static str {
    "Comma, \"quotes\" and\nnew line"
}

#[test]
fn json_export_is_complete_and_keeps_original_dates() {
    let mut conn = db::open_in_memory().unwrap();
    let a = card(&mut conn, tricky(), "");
    review(&conn, a, "2025-03-04T10:00:00.000Z");
    let v: Value = serde_json::from_str(&export_json(&conn).unwrap()).unwrap();
    assert_eq!(v["format"], EXPORT_FORMAT);
    assert_eq!(v["formatVersion"], 1);
    let items = v["tables"]["knowledge_item"]["rows"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["title"], tricky());
    let logs = v["tables"]["review_log"]["rows"].as_array().unwrap();
    assert_eq!(logs[0]["reviewed_at"], "2025-03-04T10:00:00.000Z");
    // Every table in the database is present with the same number of rows.
    for t in export_tables(&conn).unwrap() {
        let n: i64 = conn
            .query_row(&format!("SELECT COUNT(*) FROM \"{t}\""), [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            v["tables"][&t]["rows"].as_array().unwrap().len() as i64,
            n,
            "{t}"
        );
    }
    assert!(v["tables"].get("knowledge_fts").is_none());
}

#[test]
fn csv_zip_has_one_rfc4180_file_per_table_that_parses_back() {
    let mut conn = db::open_in_memory().unwrap();
    let a = card(&mut conn, tricky(), "");
    review(&conn, a, "2025-03-04T10:00:00.000Z");
    let mut buf = Cursor::new(Vec::new());
    export_csv_zip(&conn, &mut buf).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(buf.into_inner())).unwrap();
    assert_eq!(zip.len(), export_tables(&conn).unwrap().len());
    let mut text = String::new();
    zip.by_name("knowledge_item.csv")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    let mut rd = csv::Reader::from_reader(text.as_bytes());
    let headers = rd.headers().unwrap().clone();
    let title_col = headers.iter().position(|h| h == "title").unwrap();
    let rows: Vec<_> = rd.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(&rows[0][title_col], tricky());
    let mut log = String::new();
    zip.by_name("review_log.csv")
        .unwrap()
        .read_to_string(&mut log)
        .unwrap();
    assert!(log.contains("2025-03-04T10:00:00.000Z"));
}

#[test]
fn neither_formulas_nor_folders_go_out() {
    assert_eq!(csv_text("=1+1".into()), "'=1+1");
    for s in ["+a", "-a", "@a", "\ta", " =a", "\u{a0}+a", "＝a"] {
        assert_eq!(csv_text(s.into()), format!("'{s}"));
    }
    for s in ["", "a=b", "1066", "2026-01-01", "{\"a\":\"=1\"}"] {
        assert_eq!(csv_text(s.into()), s);
    }
    let mut conn = db::open_in_memory().unwrap();
    card(&mut conn, "=HYPERLINK(\"https://example.com\")", "");
    conn.execute_batch(
        "INSERT INTO knowledge_source (id, kind, title) VALUES (900, 'video', 'Charla');
         INSERT INTO video_source (source_id, video_kind, location, local_path)
         VALUES (900, 'talk', 'local', '/Users/me/Clases/charla.mp4');",
    )
    .unwrap();
    let mut buf = Cursor::new(Vec::new());
    export_csv_zip(&conn, &mut buf).unwrap();
    let mut zip = zip::ZipArchive::new(buf).unwrap();
    let mut csv = |name: &str| {
        let mut text = String::new();
        let mut f = zip.by_name(name).unwrap();
        f.read_to_string(&mut text).unwrap();
        text
    };
    assert!(csv("knowledge_item.csv").contains("\"'=HYPERLINK("));
    let json = export_json(&conn).unwrap();
    for text in [csv("video_source.csv"), json] {
        assert!(text.contains("charla.mp4") && !text.contains("Clases"));
    }
}

#[test]
fn markdown_groups_cards_by_domain_and_lists_applications() {
    let mut conn = db::open_in_memory().unwrap();
    let a = card(&mut conn, "break the ice", "Empezar una conversación.");
    review(&conn, a, "2025-03-04T10:00:00.000Z");
    conn.execute(
        "INSERT INTO knowledge_application (item_id, kind, description, occurred_on) VALUES (?1, 'speaking', 'Lo usé en una reunión', '2025-03-05')",
        [a],
    )
    .unwrap();
    let md = export_markdown(&conn).unwrap();
    assert!(md.contains("## Inglés"));
    assert!(md.contains("### break the ice"));
    assert!(md.contains("Empezar una conversación."));
    assert!(md.contains("Repasos: 1 (último: 2025-03-04T10:00:00.000Z)"));
    assert!(md.contains("- 2025-03-05 (speaking): Lo usé en una reunión"));
}

#[test]
fn export_never_contains_credentials_and_the_schema_stores_none() {
    let conn = db::open_in_memory().unwrap();
    for t in export_tables(&conn).unwrap() {
        for c in columns(&conn, &t).unwrap() {
            let name = format!("{t}.{c}").to_lowercase();
            for bad in ["password", "token", "secret", "credential", "api_key"] {
                assert!(!name.contains(bad), "{name}");
            }
        }
    }
}

#[test]
fn exporting_does_not_modify_the_data() {
    let mut conn = db::open_in_memory().unwrap();
    card(&mut conn, "x", "");
    let before = export_json(&conn).unwrap();
    let _ = export_markdown(&conn).unwrap();
    let after = export_json(&conn).unwrap();
    let strip = |s: &str| -> Value {
        let mut v: Value = serde_json::from_str(s).unwrap();
        v.as_object_mut().unwrap().remove("exportedAt");
        v
    };
    assert_eq!(strip(&before), strip(&after));
}
