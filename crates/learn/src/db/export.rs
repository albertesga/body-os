//! Portable exports of all learning data: JSON (`learn-os.export` v1), CSV (one file per table in a
//! ZIP) and a readable Markdown of the knowledge cards. Exports are read-only, complete (history
//! and review logs are never summarised) and never include credentials (the core stores none) or
//! where the files of the user are: of a video of the computer only the name of the file goes out.
//! Restoring is done with the complete backup, not with these files.
use std::io::Write;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, Row};
use serde_json::{json, Map, Value};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::error::{AppError, AppResult};

pub const EXPORT_FORMAT: &str = "learn-os.export";
pub const EXPORT_VERSION: u32 = 1;

/// Tables that hold user or catalog data (the full-text index and SQLite internals are rebuilt).
pub fn export_tables(conn: &Connection) -> AppResult<Vec<String>> {
    Ok(conn
        .prepare(
            "SELECT name FROM sqlite_master
             WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE 'knowledge_fts%'
             ORDER BY name",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

fn columns(conn: &Connection, table: &str) -> AppResult<Vec<String>> {
    Ok(conn
        .prepare("SELECT name FROM pragma_table_info(?1)")?
        .query_map([table], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn json_value(v: ValueRef<'_>) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number),
        ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(b) => json!({ "$blob": hex(b) }),
    }
}

/// A text that a spreadsheet would read as a formula goes with an
/// apostrophe in front, as in the CSV of the reports (OWASP "CSV Injection").
fn csv_text(s: String) -> String {
    let formula = |c: Option<char>| {
        matches!(
            c,
            Some('=' | '+' | '-' | '@' | '\t' | '\r' | '\n' | '＝' | '＋' | '－' | '＠')
        )
    };
    let first = s.trim_start_matches([' ', '\u{a0}', '\u{3000}', '\n', '\r', '\t']);
    if formula(s.chars().next()) || formula(first.chars().next()) {
        format!("'{s}")
    } else {
        s
    }
}

/// The value of a column as it goes out.
fn shown<T>(
    row: &Row<'_>,
    (i, column): (usize, &String),
    write: fn(ValueRef<'_>) -> T,
) -> rusqlite::Result<T> {
    let v = row.get_ref(i)?;
    Ok(match v {
        ValueRef::Text(path) if column == "local_path" => write(ValueRef::Text(
            super::video::file_name(&String::from_utf8_lossy(path)).as_bytes(),
        )),
        v => write(v),
    })
}

fn csv_value(v: ValueRef<'_>) -> String {
    match v {
        ValueRef::Null => String::new(),
        ValueRef::Integer(i) => i.to_string(),
        ValueRef::Real(f) => f.to_string(),
        ValueRef::Text(t) => csv_text(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(b) => hex(b),
    }
}

fn now(conn: &Connection) -> AppResult<String> {
    Ok(
        conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |r| {
            r.get(0)
        })?,
    )
}

/// Full export as pretty JSON: every table with its rows, as stored.
pub fn export_json(conn: &Connection) -> AppResult<String> {
    let mut tables = Map::new();
    for t in export_tables(conn)? {
        let cols = columns(conn, &t)?;
        let mut st = conn.prepare(&format!("SELECT * FROM \"{t}\""))?;
        let mut rows = Vec::new();
        let mut q = st.query([])?;
        while let Some(r) = q.next()? {
            let mut o = Map::new();
            for (i, c) in cols.iter().enumerate() {
                o.insert(c.clone(), shown(r, (i, c), json_value)?);
            }
            rows.push(Value::Object(o));
        }
        tables.insert(t, json!({ "columns": cols, "rows": rows }));
    }
    let doc = json!({
        "format": EXPORT_FORMAT,
        "formatVersion": EXPORT_VERSION,
        "appVersion": env!("CARGO_PKG_VERSION"),
        "schemaVersion": super::schema_version(conn)?,
        "exportedAt": now(conn)?,
        "tables": tables,
    });
    Ok(serde_json::to_string_pretty(&doc)?)
}

/// One RFC 4180 CSV per table, packed in a ZIP (`<table>.csv`, UTF-8, ISO-8601 UTC dates).
pub fn export_csv_zip<W: Write + std::io::Seek>(conn: &Connection, out: W) -> AppResult<()> {
    let io = |e: &dyn std::fmt::Display| AppError::Internal(format!("Error de archivo: {e}"));
    let mut zip = ZipWriter::new(out);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for t in export_tables(conn)? {
        let cols = columns(conn, &t)?;
        let mut w = csv::WriterBuilder::new()
            .terminator(csv::Terminator::CRLF)
            .from_writer(Vec::new());
        w.write_record(&cols).map_err(|e| io(&e))?;
        let mut st = conn.prepare(&format!("SELECT * FROM \"{t}\""))?;
        let mut q = st.query([])?;
        while let Some(r) = q.next()? {
            let rec: Vec<String> = cols
                .iter()
                .enumerate()
                .map(|c| shown(r, c, csv_value))
                .collect::<Result<_, _>>()?;
            w.write_record(&rec).map_err(|e| io(&e))?;
        }
        let bytes = w.into_inner().map_err(|e| io(&e))?;
        zip.start_file(format!("{t}.csv"), opts)
            .map_err(|e| io(&e))?;
        zip.write_all(&bytes).map_err(|e| io(&e))?;
    }
    zip.finish().map_err(|e| io(&e))?;
    Ok(())
}

/// Readable Markdown of the cards by domain (also a handy way to keep notes outside the app).
pub fn export_markdown(conn: &Connection) -> AppResult<String> {
    let mut out = String::from("# Aprender: tus tarjetas\n\n");
    out.push_str(&format!(
        "Exportado el {}. Este archivo es de lectura: para restaurar usa una copia de seguridad.\n",
        now(conn)?
    ));
    let mut st = conn.prepare(
        "SELECT d.name, i.id, i.title, i.status, i.short_definition, i.explanation, i.own_explanation,
                i.context, i.notes, i.created_at, i.archived_at,
                (SELECT COUNT(*) FROM review_log l WHERE l.item_id = i.id),
                (SELECT MAX(l.reviewed_at) FROM review_log l WHERE l.item_id = i.id)
         FROM knowledge_item i JOIN learning_domain d ON d.id = i.domain_id
         ORDER BY d.sort_order, d.name, i.title COLLATE NOCASE, i.id",
    )?;
    let mut q = st.query([])?;
    let mut domain = String::new();
    while let Some(r) = q.next()? {
        let d: String = r.get(0)?;
        if d != domain {
            out.push_str(&format!("\n## {d}\n"));
            domain = d;
        }
        let id: i64 = r.get(1)?;
        let title: String = r.get(2)?;
        out.push_str(&format!(
            "\n### {title}\n\n- Estado: {}\n- Creada: {}\n",
            r.get::<_, String>(3)?,
            r.get::<_, String>(9)?
        ));
        if let Some(a) = r.get::<_, Option<String>>(10)? {
            out.push_str(&format!("- Archivada: {a}\n"));
        }
        let reviews: i64 = r.get(11)?;
        if reviews > 0 {
            out.push_str(&format!(
                "- Repasos: {reviews} (último: {})\n",
                r.get::<_, String>(12)?
            ));
        }
        for (label, idx) in [
            ("Definición", 4),
            ("Explicación", 5),
            ("Mi explicación", 6),
            ("Contexto", 7),
            ("Notas", 8),
        ] {
            let v: String = r.get(idx)?;
            if !v.trim().is_empty() {
                out.push_str(&format!("\n**{label}**\n\n{}\n", v.trim()));
            }
        }
        let mut apps = conn.prepare(
            "SELECT occurred_on, kind, description FROM knowledge_application WHERE item_id = ?1
             AND id NOT IN (SELECT corrects_id FROM knowledge_application WHERE corrects_id IS NOT NULL) ORDER BY occurred_on",
        )?;
        let rows: Vec<(String, String, String)> = apps
            .query_map([id], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?)))?
            .collect::<Result<_, _>>()?;
        if !rows.is_empty() {
            out.push_str("\n**Aplicaciones**\n\n");
            for (on, kind, desc) in rows {
                out.push_str(&format!("- {on} ({kind}): {desc}\n"));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
