//! Repository of the knowledge graph. Manual relationships live in `graph_link`; derived ones
//! (library "related" links, topic membership, source citations) are computed from existing data,
//! marked as derived and read-only. Nothing else is ever inferred.
use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::graph::{
    self as g, Edge, NodeKind, NodeRef, Origin, RelationType, DEFAULT_MAX_NODES,
};
use crate::error::{AppError, AppResult, Issue};

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct GraphNode {
    pub kind: NodeKind,
    pub id: i64,
    pub title: String,
    pub domains: Vec<String>,
    /// Card type label, "Tema" or the source kind.
    pub subtype: String,
    pub card_type_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct GraphEdge {
    pub key: String,
    pub from: NodeRef,
    pub to: NodeRef,
    pub relation_type: RelationType,
    pub label: String,
    pub origin: Origin,
    pub origin_label: String,
    pub explanation: String,
    pub cross_domain: bool,
    pub link_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Graph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    /// More nodes matched than `max_nodes`: nothing is drawn until the user narrows the filter.
    pub truncated: bool,
    pub total_nodes: usize,
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "learn/")]
pub struct GraphFilter {
    pub domain_id: Option<String>,
    pub card_type_key: Option<String>,
    pub relation_types: Vec<RelationType>,
    pub origin: Option<Origin>,
    pub cross_domain_only: bool,
    pub include_isolated: bool,
    pub center: Option<NodeRef>,
    pub hops: Option<u8>,
    pub max_nodes: Option<usize>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "GraphLinkInput")]
pub struct LinkInput {
    pub from: NodeRef,
    pub to: NodeRef,
    pub relation_type: RelationType,
    #[serde(default)]
    pub explanation: String,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "GraphLinkUpdate")]
pub struct LinkUpdate {
    pub relation_type: RelationType,
    #[serde(default)]
    pub explanation: String,
    /// Swap origin and destination (only meaningful for directed types).
    #[serde(default)]
    pub reverse: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "GraphLinkHistory")]
pub struct LinkHistory {
    pub id: i64,
    pub change_kind: String,
    pub from: NodeRef,
    pub to: NodeRef,
    pub relation_type: String,
    pub explanation: String,
    pub created_at: String,
}

fn invalid(path: &str, msg: impl Into<String>) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

fn kind_of(s: String) -> rusqlite::Result<NodeKind> {
    NodeKind::parse(&s).ok_or_else(|| rusqlite::Error::InvalidQuery)
}

// ---------- nodes ----------

fn load_nodes(conn: &Connection) -> AppResult<BTreeMap<NodeRef, GraphNode>> {
    let mut out = BTreeMap::new();
    let mut st = conn.prepare(
        "SELECT i.id, i.title, i.domain_id, ct.label, ct.key FROM knowledge_item i
         JOIN knowledge_card_type ct ON ct.id = i.card_type_id WHERE i.archived_at IS NULL",
    )?;
    for r in st.query_map([], |r| {
        Ok(GraphNode {
            kind: NodeKind::Card,
            id: r.get(0)?,
            title: r.get(1)?,
            domains: vec![r.get(2)?],
            subtype: r.get(3)?,
            card_type_key: Some(r.get(4)?),
        })
    })? {
        let n = r?;
        out.insert(
            NodeRef {
                kind: n.kind,
                id: n.id,
            },
            n,
        );
    }
    let mut st =
        conn.prepare("SELECT id, name, domain_id FROM knowledge_topic WHERE archived_at IS NULL")?;
    for r in st.query_map([], |r| {
        let d: Option<String> = r.get(2)?;
        Ok(GraphNode {
            kind: NodeKind::Topic,
            id: r.get(0)?,
            title: r.get(1)?,
            domains: d.into_iter().collect(),
            subtype: "Tema".into(),
            card_type_key: None,
        })
    })? {
        let n = r?;
        out.insert(
            NodeRef {
                kind: n.kind,
                id: n.id,
            },
            n,
        );
    }
    let mut st =
        conn.prepare("SELECT id, title, kind FROM knowledge_source WHERE archived_at IS NULL")?;
    let sources = st
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    // A source's domains are those of the cards that cite it.
    let mut st = conn.prepare(
        "SELECT DISTINCT s.source_id, i.domain_id FROM knowledge_item_source s
         JOIN knowledge_item i ON i.id = s.item_id WHERE s.removed_at IS NULL AND i.archived_at IS NULL",
    )?;
    let mut by_source: BTreeMap<i64, Vec<String>> = BTreeMap::new();
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (s, d) = r?;
        by_source.entry(s).or_default().push(d);
    }
    for (id, title, kind) in sources {
        let mut domains = by_source.remove(&id).unwrap_or_default();
        domains.sort();
        out.insert(
            NodeRef {
                kind: NodeKind::Source,
                id,
            },
            GraphNode {
                kind: NodeKind::Source,
                id,
                title,
                domains,
                subtype: kind,
                card_type_key: None,
            },
        );
    }
    Ok(out)
}

// ---------- edges ----------

struct RawEdge {
    key: String,
    from: NodeRef,
    to: NodeRef,
    relation: RelationType,
    origin: Origin,
    origin_label: String,
    explanation: String,
    link_id: Option<i64>,
}

fn manual_edges(conn: &Connection) -> AppResult<Vec<RawEdge>> {
    let mut st = conn.prepare(
        "SELECT id, from_kind, from_id, to_kind, to_id, relation_type, explanation FROM graph_link
         WHERE removed_at IS NULL ORDER BY id",
    )?;
    let rows = st
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                kind_of(r.get(1)?)?,
                r.get::<_, i64>(2)?,
                kind_of(r.get(3)?)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = Vec::new();
    for (id, fk, fi, tk, ti, t, explanation) in rows {
        let relation = RelationType::parse(&t)
            .ok_or_else(|| AppError::Internal("tipo de relación desconocido".into()))?;
        out.push(RawEdge {
            key: format!("m{id}"),
            from: NodeRef { kind: fk, id: fi },
            to: NodeRef { kind: tk, id: ti },
            relation,
            origin: Origin::Manual,
            origin_label: "manual".into(),
            explanation,
            link_id: Some(id),
        });
    }
    Ok(out)
}

fn derived_edges(conn: &Connection) -> AppResult<Vec<RawEdge>> {
    let mut out = Vec::new();
    let mut st =
        conn.prepare("SELECT low_id, high_id FROM knowledge_relation WHERE removed_at IS NULL")?;
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (a, b) = r?;
        out.push(RawEdge {
            key: format!("d:rel:{a}-{b}"),
            from: NodeRef {
                kind: NodeKind::Card,
                id: a,
            },
            to: NodeRef {
                kind: NodeKind::Card,
                id: b,
            },
            relation: RelationType::RelatedTo,
            origin: Origin::Derived,
            origin_label: "derivada: vínculo «relacionada» de la biblioteca".into(),
            explanation: String::new(),
            link_id: None,
        });
    }
    let mut st = conn.prepare("SELECT item_id, topic_id FROM knowledge_item_topic")?;
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (i, t) = r?;
        out.push(RawEdge {
            key: format!("d:topic:{i}-{t}"),
            from: NodeRef {
                kind: NodeKind::Card,
                id: i,
            },
            to: NodeRef {
                kind: NodeKind::Topic,
                id: t,
            },
            relation: RelationType::PartOf,
            origin: Origin::Derived,
            origin_label: "derivada: pertenece al tema".into(),
            explanation: String::new(),
            link_id: None,
        });
    }
    let mut st = conn.prepare(
        "SELECT DISTINCT item_id, source_id FROM knowledge_item_source WHERE removed_at IS NULL",
    )?;
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (i, s) = r?;
        out.push(RawEdge {
            key: format!("d:src:{i}-{s}"),
            from: NodeRef {
                kind: NodeKind::Card,
                id: i,
            },
            to: NodeRef {
                kind: NodeKind::Source,
                id: s,
            },
            relation: RelationType::DerivedFrom,
            origin: Origin::Derived,
            origin_label: "derivada: la tarjeta cita esta fuente".into(),
            explanation: String::new(),
            link_id: None,
        });
    }
    Ok(out)
}

pub fn get_graph(conn: &Connection, f: &GraphFilter) -> AppResult<Graph> {
    let nodes = load_nodes(conn)?;
    let manual = manual_edges(conn)?;
    let manual_triples: BTreeSet<(NodeRef, NodeRef, RelationType)> = manual
        .iter()
        .map(|e| {
            let (a, b) = g::normalize(e.from, e.to, e.relation);
            (a, b, e.relation)
        })
        .collect();
    let mut raw = manual;
    for d in derived_edges(conn)? {
        let (a, b) = g::normalize(d.from, d.to, d.relation);
        if !manual_triples.contains(&(a, b, d.relation)) {
            raw.push(d);
        }
    }
    let passes = |n: &GraphNode| {
        f.domain_id
            .as_ref()
            .is_none_or(|d| n.domains.is_empty() || n.domains.contains(d))
            && (f.card_type_key.is_none()
                || n.kind != NodeKind::Card
                || n.card_type_key == f.card_type_key)
    };
    let mut edges: Vec<(RawEdge, bool)> = Vec::new();
    for e in raw {
        let (Some(a), Some(b)) = (nodes.get(&e.from), nodes.get(&e.to)) else {
            continue; // archived or missing endpoint
        };
        if !passes(a) || !passes(b) {
            continue;
        }
        if !f.relation_types.is_empty() && !f.relation_types.contains(&e.relation) {
            continue;
        }
        if f.origin.is_some_and(|o| o != e.origin) {
            continue;
        }
        let sa: BTreeSet<String> = a.domains.iter().cloned().collect();
        let sb: BTreeSet<String> = b.domains.iter().cloned().collect();
        let cross = g::is_cross_domain(&sa, &sb);
        if f.cross_domain_only && !cross {
            continue;
        }
        edges.push((e, cross));
    }
    let skeleton: Vec<Edge> = edges
        .iter()
        .map(|(e, c)| Edge {
            key: e.key.clone(),
            from: e.from,
            to: e.to,
            relation: e.relation,
            origin: e.origin,
            cross_domain: *c,
        })
        .collect();
    let mut keep: BTreeSet<NodeRef> = match f.center {
        Some(c) => g::neighborhood(c, f.hops.unwrap_or(1), &skeleton),
        None => skeleton.iter().flat_map(|e| [e.from, e.to]).collect(),
    };
    if f.include_isolated && f.center.is_none() {
        keep.extend(
            nodes
                .iter()
                .filter(|(_, n)| n.kind == NodeKind::Card && passes(n))
                .map(|(r, _)| *r),
        );
    }
    if let Some(c) = f.center {
        if nodes.contains_key(&c) {
            keep.insert(c);
        }
    }
    let total = keep.len();
    if total > f.max_nodes.unwrap_or(DEFAULT_MAX_NODES) {
        return Ok(Graph {
            nodes: vec![],
            edges: vec![],
            truncated: true,
            total_nodes: total,
        });
    }
    let out_edges = edges
        .into_iter()
        .filter(|(e, _)| keep.contains(&e.from) && keep.contains(&e.to))
        .map(|(e, cross)| GraphEdge {
            key: e.key,
            from: e.from,
            to: e.to,
            relation_type: e.relation,
            label: e.relation.label().into(),
            origin: e.origin,
            origin_label: e.origin_label,
            explanation: e.explanation,
            cross_domain: cross,
            link_id: e.link_id,
        })
        .collect();
    let out_nodes = keep.iter().filter_map(|r| nodes.get(r).cloned()).collect();
    Ok(Graph {
        nodes: out_nodes,
        edges: out_edges,
        truncated: false,
        total_nodes: total,
    })
}

// ---------- writing ----------

fn node_exists(conn: &Connection, n: NodeRef) -> AppResult<bool> {
    let sql = match n.kind {
        NodeKind::Card => {
            "SELECT count(*) FROM knowledge_item WHERE id = ?1 AND archived_at IS NULL"
        }
        NodeKind::Topic => {
            "SELECT count(*) FROM knowledge_topic WHERE id = ?1 AND archived_at IS NULL"
        }
        NodeKind::Source => {
            "SELECT count(*) FROM knowledge_source WHERE id = ?1 AND archived_at IS NULL"
        }
    };
    Ok(conn.query_row(sql, [n.id], |r| r.get::<_, i64>(0))? > 0)
}

fn log(conn: &Connection, id: i64, change: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO graph_link_history (link_id, change_kind, from_kind, from_id, to_kind, to_id, relation_type, explanation)
         SELECT id, ?2, from_kind, from_id, to_kind, to_id, relation_type, explanation FROM graph_link WHERE id = ?1",
        params![id, change],
    )?;
    Ok(())
}

fn duplicate(
    conn: &Connection,
    from: NodeRef,
    to: NodeRef,
    t: RelationType,
    except: Option<i64>,
) -> AppResult<bool> {
    let n: i64 = conn.query_row(
        "SELECT count(*) FROM graph_link WHERE removed_at IS NULL AND from_kind = ?1 AND from_id = ?2
           AND to_kind = ?3 AND to_id = ?4 AND relation_type = ?5 AND id IS NOT ?6",
        params![from.kind.as_str(), from.id, to.kind.as_str(), to.id, t.as_str(), except],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

pub fn create_link(conn: &mut Connection, i: &LinkInput) -> AppResult<i64> {
    let issues = g::validate_link(i.from, i.to, &i.explanation);
    if !issues.is_empty() {
        return Err(AppError::issues(issues));
    }
    let tx = conn.transaction()?;
    if !node_exists(&tx, i.from)? || !node_exists(&tx, i.to)? {
        return Err(invalid(
            "toId",
            "Alguno de los nodos no existe o está archivado",
        ));
    }
    let (from, to) = g::normalize(i.from, i.to, i.relation_type);
    if duplicate(&tx, from, to, i.relation_type, None)? {
        return Err(invalid("relationType", "Esa relación ya existe"));
    }
    tx.execute(
        "INSERT INTO graph_link (from_kind, from_id, to_kind, to_id, relation_type, explanation) VALUES (?1,?2,?3,?4,?5,?6)",
        params![from.kind.as_str(), from.id, to.kind.as_str(), to.id, i.relation_type.as_str(), i.explanation.trim()],
    )?;
    let id = tx.last_insert_rowid();
    log(&tx, id, "create")?;
    tx.commit()?;
    Ok(id)
}

pub fn update_link(conn: &mut Connection, id: i64, u: &LinkUpdate) -> AppResult<()> {
    if u.explanation.chars().count() > g::EXPLANATION_MAX {
        return Err(invalid(
            "explanation",
            "La explicación admite hasta 1000 caracteres",
        ));
    }
    let tx = conn.transaction()?;
    let cur = tx
        .query_row(
            "SELECT from_kind, from_id, to_kind, to_id FROM graph_link WHERE id = ?1 AND removed_at IS NULL",
            [id],
            |r| Ok((kind_of(r.get(0)?)?, r.get::<_, i64>(1)?, kind_of(r.get(2)?)?, r.get::<_, i64>(3)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("La relación no existe".into()))?;
    let (mut from, mut to) = (
        NodeRef {
            kind: cur.0,
            id: cur.1,
        },
        NodeRef {
            kind: cur.2,
            id: cur.3,
        },
    );
    if u.reverse {
        std::mem::swap(&mut from, &mut to);
    }
    let (from, to) = g::normalize(from, to, u.relation_type);
    if duplicate(&tx, from, to, u.relation_type, Some(id))? {
        return Err(invalid("relationType", "Esa relación ya existe"));
    }
    tx.execute(
        "UPDATE graph_link SET from_kind=?2, from_id=?3, to_kind=?4, to_id=?5, relation_type=?6, explanation=?7,
                updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?1",
        params![id, from.kind.as_str(), from.id, to.kind.as_str(), to.id, u.relation_type.as_str(), u.explanation.trim()],
    )?;
    log(&tx, id, "edit")?;
    tx.commit()?;
    Ok(())
}

pub fn remove_link(conn: &mut Connection, id: i64) -> AppResult<()> {
    let tx = conn.transaction()?;
    let n = tx.execute(
        "UPDATE graph_link SET removed_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1 AND removed_at IS NULL",
        [id],
    )?;
    if n == 0 {
        return Err(AppError::NotFound("La relación no existe".into()));
    }
    log(&tx, id, "remove")?;
    tx.commit()?;
    Ok(())
}

pub fn link_history(conn: &Connection, id: i64) -> AppResult<Vec<LinkHistory>> {
    let mut st = conn.prepare(
        "SELECT id, change_kind, from_kind, from_id, to_kind, to_id, relation_type, explanation, created_at
         FROM graph_link_history WHERE link_id = ?1 ORDER BY id DESC",
    )?;
    let v = st
        .query_map([id], |r| {
            Ok(LinkHistory {
                id: r.get(0)?,
                change_kind: r.get(1)?,
                from: NodeRef {
                    kind: kind_of(r.get(2)?)?,
                    id: r.get(3)?,
                },
                to: NodeRef {
                    kind: kind_of(r.get(4)?)?,
                    id: r.get(5)?,
                },
                relation_type: r.get(6)?,
                explanation: r.get(7)?,
                created_at: r.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

#[cfg(test)]
#[path = "graph_tests.rs"]
mod tests;
