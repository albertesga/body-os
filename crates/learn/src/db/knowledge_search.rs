//! Full-text search (SQLite FTS5) and filters over the knowledge library.
use rusqlite::types::Value as SqlValue;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::knowledge::{summary_row, ItemSummary, SUMMARY_COLS};
use crate::domain::historical_date::HistoricalDate;
use crate::domain::knowledge::{
    is_iso_date_or_datetime, normalize, FieldKind, KnowledgeStatus, SourceKind,
};
use crate::error::{AppError, AppResult, Issue};

/// Bump when the indexed text changes so existing databases are re-indexed at startup.
pub const FTS_VERSION: &str = "1";
/// Snippet highlight delimiters: control characters can never appear in user text (validated).
pub const HIGHLIGHT_START: char = '\u{2}';
pub const HIGHLIGHT_END: char = '\u{3}';

fn push_json_text(out: &mut Vec<String>, v: &Value) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| push_json_text(out, x)),
        Value::Number(n) => out.push(n.to_string()),
        _ => {}
    }
}

/// Text of a card as indexed: every textual field, type fields, examples, questions and citations.
fn index_text(conn: &Connection, id: i64) -> AppResult<Option<(String, String, String)>> {
    let row = conn
        .query_row(
            "SELECT i.title, i.short_definition, i.explanation, i.own_explanation, i.context, i.notes,
                    i.related_concepts_json, i.type_fields_json, i.personal_example, i.real_world_application,
                    i.writing_application, i.speaking_application, i.related_skills_json, t.fields_json
             FROM knowledge_item i JOIN knowledge_card_type t ON t.id = i.card_type_id WHERE i.id = ?1",
            [id],
            |r| {
                let mut texts: Vec<String> = Vec::new();
                for col in [1, 2, 3, 4, 5, 8, 9, 10, 11] {
                    texts.push(r.get(col)?);
                }
                Ok((r.get::<_, String>(0)?, texts, r.get::<_, String>(6)?, r.get::<_, String>(7)?, r.get::<_, String>(12)?, r.get::<_, String>(13)?))
            },
        )
        .optional()?;
    let Some((title, mut body, related, type_fields, skills, fields_json)) = row else {
        return Ok(None);
    };
    for raw in [&related, &skills] {
        push_json_text(&mut body, &serde_json::from_str(raw)?);
    }
    let fields: Vec<crate::domain::knowledge::FieldDef> = serde_json::from_str(&fields_json)?;
    let values: serde_json::Map<String, Value> = serde_json::from_str(&type_fields)?;
    for (k, v) in &values {
        let is_date = fields
            .iter()
            .any(|f| f.key == *k && f.kind == FieldKind::HistoricalDate);
        if is_date {
            if let Ok(d) = serde_json::from_value::<HistoricalDate>(v.clone()) {
                body.push(d.display.clone().unwrap_or_else(|| d.default_display()));
                body.extend(d.notes.clone());
            }
        } else {
            push_json_text(&mut body, v);
        }
    }
    let mut stmt = conn.prepare("SELECT text, translation FROM knowledge_example WHERE item_id = ?1 AND archived_at IS NULL")?;
    for r in stmt.query_map([id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })? {
        let (a, b) = r?;
        body.push(a);
        body.push(b);
    }
    let mut stmt = conn.prepare(
        "SELECT prompt, answer FROM knowledge_question WHERE item_id = ?1 AND archived_at IS NULL",
    )?;
    for r in stmt.query_map([id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })? {
        let (a, b) = r?;
        body.push(a);
        body.push(b);
    }
    let mut stmt = conn.prepare(
        "SELECT c.excerpt, c.notes, s.title, s.author FROM knowledge_item_source c JOIN knowledge_source s ON s.id = c.source_id
         WHERE c.item_id = ?1 AND c.removed_at IS NULL",
    )?;
    for r in stmt.query_map([id], |r| {
        Ok([
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
        ])
    })? {
        body.extend(r?);
    }
    let tags: Vec<String> = conn
        .prepare("SELECT t.name FROM knowledge_item_tag it JOIN knowledge_tag t ON t.id = it.tag_id WHERE it.item_id = ?1")?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    body.retain(|s| !s.trim().is_empty());
    Ok(Some((title, body.join("\n"), tags.join(" "))))
}

/// Re-indexes one card. Must run inside the transaction that changed it.
pub fn reindex_item(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute("DELETE FROM knowledge_fts WHERE rowid = ?1", [id])?;
    if let Some((title, body, tags)) = index_text(conn, id)? {
        conn.execute(
            "INSERT INTO knowledge_fts (rowid, title, body, tags) VALUES (?1, ?2, ?3, ?4)",
            params![id, title, body, tags],
        )?;
    }
    Ok(())
}

/// Rebuilds the whole index from the data.
pub fn rebuild_index(conn: &mut Connection) -> AppResult<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM knowledge_fts", [])?;
    let ids: Vec<i64> = tx
        .prepare("SELECT id FROM knowledge_item")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for id in ids {
        reindex_item(&tx, id)?;
    }
    tx.execute(
        "INSERT INTO app_meta (key, value) VALUES ('fts_version', ?1)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        [FTS_VERSION],
    )?;
    tx.commit()?;
    Ok(())
}

/// Called after migrations: rebuilds the index if it was never built or its format changed.
pub fn ensure_index(conn: &mut Connection) -> AppResult<()> {
    let v: Option<String> = conn
        .query_row(
            "SELECT value FROM app_meta WHERE key = 'fts_version'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if v.as_deref() != Some(FTS_VERSION) {
        rebuild_index(conn)?;
    }
    Ok(())
}

/// Turns free user text into a safe FTS5 query: each word becomes a quoted prefix term.
/// Returns None when nothing searchable remains.
pub fn fts_query(text: &str) -> Option<String> {
    let terms: Vec<String> = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .map(|w| w.replace('"', ""))
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .take(20)
        .map(|w| format!("\"{w}\"*"))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

/// Sort key from the first filled historical-date field of the card's type: year·10⁴ + month·10² + day.
const HISTORICAL_KEY: &str = "(SELECT CAST(json_extract(i.type_fields_json, '$.\"' || json_extract(f.value, '$.key') || '\".start.year') AS INTEGER) * 10000
       + ifnull(json_extract(i.type_fields_json, '$.\"' || json_extract(f.value, '$.key') || '\".start.month'), 0) * 100
       + ifnull(json_extract(i.type_fields_json, '$.\"' || json_extract(f.value, '$.key') || '\".start.day'), 0)
     FROM json_each(t.fields_json) f
     WHERE json_extract(f.value, '$.kind') = 'historical_date'
       AND json_extract(i.type_fields_json, '$.\"' || json_extract(f.value, '$.key') || '\".start.year') IS NOT NULL
     LIMIT 1)";
const HISTORICAL_ORDER: &str = "hist_key IS NULL, hist_key, i.id";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum SortBy {
    #[default]
    Relevance,
    Updated,
    Created,
    Title,
    NextReview,
    /// Start of the card's first historical-date field (range start for ranges); undated last.
    HistoricalDate,
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "learn/")]
pub struct SearchQuery {
    pub text: Option<String>,
    pub domain_ids: Vec<String>,
    pub card_type_ids: Vec<i64>,
    pub statuses: Vec<KnowledgeStatus>,
    /// All of these tags (by name, case/accent-insensitive).
    pub tags: Vec<String>,
    /// Includes subtopics.
    pub topic_id: Option<i64>,
    pub collection_id: Option<i64>,
    pub created_from: Option<String>,
    pub created_to: Option<String>,
    pub source_kinds: Vec<SourceKind>,
    pub review_from: Option<String>,
    pub review_to: Option<String>,
    /// Local "today" (YYYY-MM-DD): only cards whose next review is before it.
    pub overdue_before: Option<String>,
    pub favorites_only: bool,
    /// `true`: only the cards the user made; `false`: only the ones that came with the app.
    pub own: Option<bool>,
    pub include_archived: bool,
    pub only_archived: bool,
    pub sort: SortBy,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SearchHit {
    #[serde(flatten)]
    pub item: ItemSummary,
    /// Fragment with matches wrapped in U+0002 … U+0003.
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SearchResult {
    pub total: i64,
    pub items: Vec<SearchHit>,
}

#[derive(Default)]
struct Params {
    values: Vec<SqlValue>,
}

impl Params {
    fn push(&mut self, v: SqlValue) -> String {
        self.values.push(v);
        format!("?{}", self.values.len())
    }

    fn in_list(&mut self, col: &str, values: Vec<SqlValue>) -> String {
        let ps: Vec<String> = values.into_iter().map(|v| self.push(v)).collect();
        format!("{col} IN ({})", ps.join(", "))
    }
}

fn check_date(path: &str, v: &Option<String>) -> AppResult<()> {
    match v {
        Some(d) if !is_iso_date_or_datetime(d) => {
            Err(AppError::issues(vec![Issue::new(path, "Fecha no válida")]))
        }
        _ => Ok(()),
    }
}

/// Upper bound for each list filter (keeps generated SQL small).
pub const FILTER_LIST_MAX: usize = 50;
/// Characters of a search.
pub const TEXT_MAX: usize = 200;

pub fn search(conn: &Connection, q: &SearchQuery) -> AppResult<SearchResult> {
    let longest = [
        q.domain_ids.len(),
        q.card_type_ids.len(),
        q.statuses.len(),
        q.tags.len(),
        q.source_kinds.len(),
    ]
    .into_iter()
    .max()
    .unwrap_or(0);
    if longest > FILTER_LIST_MAX {
        return Err(AppError::validation(format!(
            "Máximo {FILTER_LIST_MAX} valores por filtro"
        )));
    }
    if q.text
        .as_ref()
        .is_some_and(|t| t.chars().count() > TEXT_MAX)
    {
        return Err(AppError::validation(format!(
            "Busca con {TEXT_MAX} caracteres como mucho"
        )));
    }
    for (p, v) in [
        ("createdFrom", &q.created_from),
        ("createdTo", &q.created_to),
        ("reviewFrom", &q.review_from),
        ("reviewTo", &q.review_to),
        ("overdueBefore", &q.overdue_before),
    ] {
        check_date(p, v)?;
    }
    let mut wh: Vec<String> = vec![];
    let mut a = Params::default();

    let fts = q.text.as_deref().and_then(fts_query);
    let mut from =
        String::from("knowledge_item i JOIN knowledge_card_type t ON t.id = i.card_type_id");
    if let Some(m) = &fts {
        from.push_str(" JOIN knowledge_fts f ON f.rowid = i.id");
        let p = a.push(m.clone().into());
        wh.push(format!("knowledge_fts MATCH {p}"));
    }
    if q.only_archived {
        wh.push("i.archived_at IS NOT NULL".into());
    } else if !q.include_archived {
        wh.push("i.archived_at IS NULL".into());
    }
    if !q.domain_ids.is_empty() {
        wh.push(a.in_list(
            "i.domain_id",
            q.domain_ids.iter().map(|d| d.clone().into()).collect(),
        ));
    }
    if !q.card_type_ids.is_empty() {
        wh.push(a.in_list(
            "i.card_type_id",
            q.card_type_ids.iter().map(|d| (*d).into()).collect(),
        ));
    }
    if !q.statuses.is_empty() {
        wh.push(
            a.in_list(
                "i.status",
                q.statuses
                    .iter()
                    .map(|s| s.as_str().to_string().into())
                    .collect(),
            ),
        );
    }
    for tag in &q.tags {
        let p = a.push(normalize(tag).into());
        wh.push(format!(
            "EXISTS (SELECT 1 FROM knowledge_item_tag it JOIN knowledge_tag tg ON tg.id = it.tag_id WHERE it.item_id = i.id AND tg.norm_name = {p})"
        ));
    }
    if let Some(t) = q.topic_id {
        let p = a.push(t.into());
        wh.push(format!(
            "i.id IN (SELECT item_id FROM knowledge_item_topic WHERE topic_id IN (
               WITH RECURSIVE sub(id) AS (SELECT {p} UNION SELECT kt.id FROM knowledge_topic kt JOIN sub ON kt.parent_id = sub.id)
               SELECT id FROM sub))"
        ));
    }
    if let Some(c) = q.collection_id {
        let p = a.push(c.into());
        wh.push(format!(
            "i.id IN (SELECT item_id FROM knowledge_collection_item WHERE collection_id = {p})"
        ));
    }
    if let Some(d) = &q.created_from {
        let p = a.push(d[..10].to_string().into());
        wh.push(format!("substr(i.created_at, 1, 10) >= {p}"));
    }
    if let Some(d) = &q.created_to {
        let p = a.push(d[..10].to_string().into());
        wh.push(format!("substr(i.created_at, 1, 10) <= {p}"));
    }
    if !q.source_kinds.is_empty() {
        let kinds: Vec<SqlValue> = q
            .source_kinds
            .iter()
            .map(|k| {
                serde_json::to_value(k)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default()
                    .into()
            })
            .collect();
        let cond = a.in_list("s.kind", kinds);
        wh.push(format!(
            "EXISTS (SELECT 1 FROM knowledge_item_source c JOIN knowledge_source s ON s.id = c.source_id
                     WHERE c.item_id = i.id AND c.removed_at IS NULL AND {cond})"
        ));
    }
    if let Some(d) = &q.review_from {
        let p = a.push(d[..10].to_string().into());
        wh.push(format!(
            "i.next_review_at IS NOT NULL AND substr(i.next_review_at, 1, 10) >= {p}"
        ));
    }
    if let Some(d) = &q.review_to {
        let p = a.push(d[..10].to_string().into());
        wh.push(format!(
            "i.next_review_at IS NOT NULL AND substr(i.next_review_at, 1, 10) <= {p}"
        ));
    }
    if let Some(d) = &q.overdue_before {
        let p = a.push(d[..10].to_string().into());
        wh.push(format!(
            "i.next_review_at IS NOT NULL AND substr(i.next_review_at, 1, 10) < {p}"
        ));
    }
    if q.favorites_only {
        wh.push("i.is_favorite = 1".into());
    }
    if let Some(own) = q.own {
        let own_card = super::starter_pack::own_card("i.id");
        wh.push(if own {
            own_card
        } else {
            format!("NOT ({own_card})")
        });
    }
    let where_sql = if wh.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", wh.join(" AND "))
    };

    let total: i64 = conn.query_row(
        &format!("SELECT count(*) FROM {from} {where_sql}"),
        params_from_iter(a.values.iter()),
        |r| r.get(0),
    )?;

    let order = match (q.sort, fts.is_some()) {
        (SortBy::Relevance, true) => "bm25(knowledge_fts, 10.0, 1.0, 3.0), i.updated_at DESC",
        (SortBy::Relevance | SortBy::Updated, _) => "i.updated_at DESC, i.id DESC",
        (SortBy::Created, _) => "i.created_at DESC, i.id DESC",
        (SortBy::Title, _) => "i.title COLLATE NOCASE, i.id",
        (SortBy::NextReview, _) => "i.next_review_at IS NULL, i.next_review_at, i.id",
        (SortBy::HistoricalDate, _) => HISTORICAL_ORDER,
    };
    let snippet = if fts.is_some() {
        format!("snippet(knowledge_fts, -1, '{HIGHLIGHT_START}', '{HIGHLIGHT_END}', '…', 12)")
    } else {
        "NULL".into()
    };
    let lim = a.push(i64::from(q.limit.unwrap_or(50).clamp(1, 200)).into());
    let off = a.push(i64::from(q.offset.unwrap_or(0)).into());
    let sql = format!(
        "SELECT {SUMMARY_COLS}, {snippet}, {HISTORICAL_KEY} AS hist_key FROM {from} {where_sql} ORDER BY {order} LIMIT {lim} OFFSET {off}"
    );
    let items = conn
        .prepare(&sql)?
        .query_map(params_from_iter(a.values.iter()), |r| {
            Ok(SearchHit {
                item: summary_row(r)?,
                snippet: r.get(13)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(SearchResult { total, items })
}

/// Cards of a domain in three parts that never overlap. A count of cards, not an estimate of level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryArea {
    pub domain_id: String,
    pub name: String,
    pub total: u32,
    /// Recalled at least once without seeing the answer ("retrieved" or higher), as in the path.
    pub remembered: u32,
    /// With some recorded evidence, but not remembered yet.
    pub in_progress: u32,
}

/// Every domain that has cards, in the order of the catalogue. Archived cards do not count.
pub fn library_areas(conn: &Connection) -> AppResult<Vec<LibraryArea>> {
    let mut areas: Vec<LibraryArea> = vec![];
    let mut st = conn.prepare(
        "SELECT d.id, d.name, i.status, EXISTS (SELECT 1 FROM knowledge_evidence e WHERE e.item_id = i.id) AS seen, count(*)
         FROM knowledge_item i JOIN learning_domain d ON d.id = i.domain_id
         WHERE i.archived_at IS NULL GROUP BY d.id, i.status, seen ORDER BY d.sort_order, d.id",
    )?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        if areas.last().is_none_or(|a| a.domain_id != id) {
            areas.push(LibraryArea {
                domain_id: id,
                name: r.get(1)?,
                total: 0,
                remembered: 0,
                in_progress: 0,
            });
        }
        let Some(area) = areas.last_mut() else {
            continue;
        };
        let n: u32 = r.get(4)?;
        area.total += n;
        if KnowledgeStatus::parse(&r.get::<_, String>(2)?)
            .is_some_and(|s| s >= KnowledgeStatus::Retrieved)
        {
            area.remembered += n;
        } else if r.get(3)? {
            area.in_progress += n;
        }
    }
    Ok(areas)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::knowledge::{create_item, get_item, update_item};
    use crate::db::{self};
    use crate::domain::knowledge::{
        CitationInput, ExampleInput, ExampleKind, ItemInput, SourceInput,
    };
    use rusqlite::params;

    fn type_id(conn: &Connection, domain: Option<&str>, key: &str) -> i64 {
        conn.query_row(
            "SELECT id FROM knowledge_card_type WHERE domain_id IS ?1 AND key = ?2",
            params![domain, key],
            |r| r.get(0),
        )
        .unwrap()
    }

    fn mk(
        conn: &mut Connection,
        title: &str,
        domain: &str,
        key: &str,
        f: impl FnOnce(&mut ItemInput),
    ) -> i64 {
        let mut i = ItemInput {
            title: title.into(),
            domain_id: domain.into(),
            card_type_id: type_id(conn, Some(domain), key),
            ..Default::default()
        };
        f(&mut i);
        create_item(conn, &i).unwrap().id
    }

    fn titles(r: &SearchResult) -> Vec<String> {
        r.items.iter().map(|h| h.item.title.clone()).collect()
    }

    fn text(t: &str) -> SearchQuery {
        SearchQuery {
            text: Some(t.into()),
            ..Default::default()
        }
    }

    #[test]
    fn query_escaping() {
        assert_eq!(
            fts_query("roma imperio").as_deref(),
            Some("\"roma\"* \"imperio\"*")
        );
        assert_eq!(
            fts_query("\"roma\" OR (").as_deref(),
            Some("\"roma\"* \"OR\"*")
        );
        assert_eq!(fts_query("( ) \" -"), None);
    }

    #[test]
    fn accent_insensitive_prefix_search() {
        let mut conn = db::open_in_memory().unwrap();
        mk(&mut conn, "Batalla de Maratón", "history", "event", |_| {});
        mk(&mut conn, "Ethos", "rhetoric", "technique", |_| {});
        assert_eq!(
            titles(&search(&conn, &text("maraton")).unwrap()),
            vec!["Batalla de Maratón"]
        );
        assert_eq!(
            titles(&search(&conn, &text("Marat")).unwrap()),
            vec!["Batalla de Maratón"]
        );
        // Special characters never break the query.
        let r = search(&conn, &text("\"roma\" OR (")).unwrap();
        assert_eq!(r.total, 0);
    }

    #[test]
    fn matches_in_examples_type_fields_and_citations_with_snippet() {
        let mut conn = db::open_in_memory().unwrap();
        mk(&mut conn, "Break the ice", "english", "idiom", |i| {
            i.examples = vec![ExampleInput {
                id: None,
                kind: ExampleKind::Sentence,
                text: "A joke to melt the frost".into(),
                translation: String::new(),
            }];
            i.type_fields
                .insert("spanish_meaning".into(), "romper el hielo".into());
        });
        mk(&mut conn, "Hindsight", "rhetoric", "fallacy", |i| {
            i.citations = vec![CitationInput {
                id: None,
                source_id: None,
                new_source: Some(SourceInput {
                    kind: SourceKind::Book,
                    title: "Thinking, Fast and Slow".into(),
                    author: "Kahneman".into(),
                    url: String::new(),
                    publisher: String::new(),
                    published_on: String::new(),
                    reliability_notes: String::new(),
                }),
                page: String::new(),
                timestamp_seconds: None,
                excerpt: String::new(),
                captured_at: None,
                notes: String::new(),
                excerpt_id: None,
                timestamp_id: None,
            }];
        });
        let r = search(&conn, &text("frost")).unwrap();
        assert_eq!(titles(&r), vec!["Break the ice"]);
        let snip = r.items[0].snippet.clone().unwrap();
        assert!(
            snip.contains(&format!("{HIGHLIGHT_START}frost{HIGHLIGHT_END}")),
            "{snip}"
        );
        assert_eq!(
            titles(&search(&conn, &text("hielo")).unwrap()),
            vec!["Break the ice"]
        );
        assert_eq!(
            titles(&search(&conn, &text("kahneman")).unwrap()),
            vec!["Hindsight"]
        );
    }

    #[test]
    fn edits_are_reindexed_and_index_rebuilds() {
        let mut conn = db::open_in_memory().unwrap();
        let id = mk(&mut conn, "Pathos", "rhetoric", "technique", |_| {});
        let mut c = get_item(&conn, id).unwrap().content;
        c.title = "Logos".into();
        update_item(&mut conn, id, 1, &c).unwrap();
        assert_eq!(search(&conn, &text("logos")).unwrap().total, 1);
        assert_eq!(search(&conn, &text("pathos")).unwrap().total, 0);
        conn.execute("DELETE FROM knowledge_fts", []).unwrap();
        assert_eq!(search(&conn, &text("logos")).unwrap().total, 0);
        rebuild_index(&mut conn).unwrap();
        assert_eq!(search(&conn, &text("logos")).unwrap().total, 1);
    }

    #[test]
    fn combined_filters() {
        let mut conn = db::open_in_memory().unwrap();
        let a = mk(&mut conn, "Break the ice", "english", "idiom", |i| {
            i.tags = vec!["work".into(), "social".into()]
        });
        mk(&mut conn, "Call it a day", "english", "idiom", |i| {
            i.tags = vec!["social".into()]
        });
        mk(&mut conn, "Look up", "english", "phrasal_verb", |i| {
            i.tags = vec!["work".into()]
        });
        conn.execute(
            "UPDATE knowledge_item SET status = 'practiced' WHERE id = ?1",
            [a],
        )
        .unwrap();
        let q = SearchQuery {
            domain_ids: vec!["english".into()],
            card_type_ids: vec![type_id(&conn, Some("english"), "idiom")],
            statuses: vec![KnowledgeStatus::Practiced],
            tags: vec!["WORK".into()],
            ..Default::default()
        };
        assert_eq!(titles(&search(&conn, &q).unwrap()), vec!["Break the ice"]);
        let both_tags = SearchQuery {
            tags: vec!["work".into(), "social".into()],
            ..Default::default()
        };
        assert_eq!(search(&conn, &both_tags).unwrap().total, 1);
    }

    #[test]
    fn source_kind_review_dates_and_sorting() {
        let mut conn = db::open_in_memory().unwrap();
        mk(&mut conn, "Doc", "history", "event", |i| {
            i.citations = vec![CitationInput {
                id: None,
                source_id: None,
                new_source: Some(SourceInput {
                    kind: SourceKind::Video,
                    title: "Documental".into(),
                    author: String::new(),
                    url: String::new(),
                    publisher: String::new(),
                    published_on: String::new(),
                    reliability_notes: String::new(),
                }),
                page: String::new(),
                timestamp_seconds: Some(10),
                excerpt: String::new(),
                captured_at: None,
                notes: String::new(),
                excerpt_id: None,
                timestamp_id: None,
            }];
            i.next_review_at = Some("2026-12-01".into());
        });
        mk(&mut conn, "Beta", "history", "event", |i| {
            i.next_review_at = Some("2026-12-20".into())
        });
        mk(&mut conn, "Alpha", "history", "event", |_| {});
        let by_video = SearchQuery {
            source_kinds: vec![SourceKind::Video],
            ..Default::default()
        };
        assert_eq!(titles(&search(&conn, &by_video).unwrap()), vec!["Doc"]);
        let overdue = SearchQuery {
            overdue_before: Some("2026-12-10".into()),
            ..Default::default()
        };
        assert_eq!(titles(&search(&conn, &overdue).unwrap()), vec!["Doc"]);
        let window = SearchQuery {
            review_from: Some("2026-12-10".into()),
            review_to: Some("2026-12-31".into()),
            ..Default::default()
        };
        assert_eq!(titles(&search(&conn, &window).unwrap()), vec!["Beta"]);
        let by_title = SearchQuery {
            sort: SortBy::Title,
            ..Default::default()
        };
        assert_eq!(
            titles(&search(&conn, &by_title).unwrap()),
            vec!["Alpha", "Beta", "Doc"]
        );
        let by_review = SearchQuery {
            sort: SortBy::NextReview,
            ..Default::default()
        };
        assert_eq!(
            titles(&search(&conn, &by_review).unwrap()),
            vec!["Doc", "Beta", "Alpha"]
        );
        let paged = SearchQuery {
            sort: SortBy::Title,
            limit: Some(1),
            offset: Some(1),
            ..Default::default()
        };
        let r = search(&conn, &paged).unwrap();
        assert_eq!((r.total, titles(&r)), (3, vec!["Beta".to_string()]));
        let bad = SearchQuery {
            created_from: Some("ayer".into()),
            ..Default::default()
        };
        assert!(search(&conn, &bad).is_err());
    }

    #[test]
    fn sorts_by_historical_date_using_range_start_bce_first_undated_last() {
        let mut conn = db::open_in_memory().unwrap();
        let date = |y: i32, end: Option<i32>| {
            let mut v = serde_json::json!({ "start": { "year": y }, "precision": "year", "certainty": "disputed" });
            if let Some(e) = end {
                v["end"] = serde_json::json!({ "year": e });
            }
            v
        };
        mk(&mut conn, "Imprenta", "history", "event", |i| {
            i.type_fields.insert("date".into(), date(1450, Some(1460)));
        });
        mk(&mut conn, "Sin fecha", "history", "event", |_| {});
        mk(&mut conn, "Maratón", "history", "event", |i| {
            i.type_fields.insert("date".into(), date(-490, None));
        });
        mk(&mut conn, "Colón", "history", "event", |i| {
            i.type_fields.insert("date".into(), date(1455, None));
        });
        let r = search(
            &conn,
            &SearchQuery {
                sort: SortBy::HistoricalDate,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            titles(&r),
            vec!["Maratón", "Imprenta", "Colón", "Sin fecha"]
        );
    }

    #[test]
    fn archived_cards_are_excluded_unless_requested_and_collection_filter() {
        let mut conn = db::open_in_memory().unwrap();
        let a = mk(&mut conn, "Ethos", "rhetoric", "technique", |_| {});
        mk(&mut conn, "Pathos", "rhetoric", "technique", |_| {});
        crate::db::knowledge::set_archived(&mut conn, a, true).unwrap();
        assert_eq!(
            titles(&search(&conn, &SearchQuery::default()).unwrap()),
            vec!["Pathos"]
        );
        let all = SearchQuery {
            include_archived: true,
            sort: SortBy::Title,
            ..Default::default()
        };
        assert_eq!(
            titles(&search(&conn, &all).unwrap()),
            vec!["Ethos", "Pathos"]
        );
        let only = SearchQuery {
            only_archived: true,
            ..Default::default()
        };
        assert_eq!(titles(&search(&conn, &only).unwrap()), vec!["Ethos"]);
        let col = crate::db::knowledge_organization::create_collection(
            &mut conn,
            &crate::db::knowledge_organization::NodeInput {
                name: "Clase".into(),
                ..Default::default()
            },
        )
        .unwrap();
        crate::db::knowledge_organization::set_collection_items(&mut conn, col.id, &[a]).unwrap();
        let q = SearchQuery {
            collection_id: Some(col.id),
            include_archived: true,
            ..Default::default()
        };
        assert_eq!(titles(&search(&conn, &q).unwrap()), vec!["Ethos"]);
    }

    #[test]
    fn strange_or_endless_text_is_not_an_internal_error() {
        let mut conn = db::open_in_memory().unwrap();
        mk(&mut conn, "Ethos", "rhetoric", "technique", |_| {});
        assert_eq!(titles(&search(&conn, &text("eth\0")).unwrap()), ["Ethos"]);
        let e = search(&conn, &text(&"a".repeat(TEXT_MAX + 1))).unwrap_err();
        assert!(matches!(e, AppError::Validation { .. }), "{e:?}");
    }

    #[test]
    fn rejects_oversized_filter_lists() {
        let conn = db::open_in_memory().unwrap();
        let q = SearchQuery {
            tags: (0..=FILTER_LIST_MAX).map(|n| n.to_string()).collect(),
            ..Default::default()
        };
        assert!(search(&conn, &q).is_err());
    }

    #[test]
    fn cards_created_before_the_index_existed_are_indexed_on_open() {
        let mut conn = db::open_in_memory().unwrap();
        mk(&mut conn, "Anáfora", "rhetoric", "technique", |_| {});
        // Simulate a database whose cards predate the search index.
        conn.execute("DELETE FROM knowledge_fts", []).unwrap();
        conn.execute("DELETE FROM app_meta WHERE key = 'fts_version'", [])
            .unwrap();
        assert_eq!(search(&conn, &text("anafora")).unwrap().total, 0);
        ensure_index(&mut conn).unwrap();
        assert_eq!(
            titles(&search(&conn, &text("anafora")).unwrap()),
            vec!["Anáfora"]
        );
    }
}
