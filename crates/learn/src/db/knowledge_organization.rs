//! Organization of the library: nested topics and collections (many-to-many), tags, favorites
//! and recent items. Topics and collections are archived, never deleted.
use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::knowledge::{summary_row, ItemSummary, SUMMARY_COLS};
use super::knowledge_search::reindex_item;
use crate::domain::knowledge::{normalize, TEXT_MAX};
use crate::domain::profile_rules::has_unsafe_chars;
use crate::error::{AppError, AppResult, Issue};

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

fn invalid(path: &str, msg: impl Into<String>) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

fn clean_name(name: &str) -> AppResult<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 80 || has_unsafe_chars(n) {
        return Err(invalid(
            "name",
            "El nombre debe tener entre 1 y 80 caracteres válidos",
        ));
    }
    Ok(n.to_string())
}

/// A node of a nestable tree (topics or collections).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct TreeNode {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    /// Topics only: owning domain (None = cross-domain).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_id: Option<String>,
    pub description: String,
    pub archived: bool,
    pub item_count: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tree {
    Topic,
    Collection,
}

impl Tree {
    fn table(self) -> &'static str {
        match self {
            Tree::Topic => "knowledge_topic",
            Tree::Collection => "knowledge_collection",
        }
    }
    fn link(self) -> (&'static str, &'static str) {
        match self {
            Tree::Topic => ("knowledge_item_topic", "topic_id"),
            Tree::Collection => ("knowledge_collection_item", "collection_id"),
        }
    }
    fn noun(self) -> &'static str {
        match self {
            Tree::Topic => "tema",
            Tree::Collection => "colección",
        }
    }
}

fn list_tree(conn: &Connection, tree: Tree, include_archived: bool) -> AppResult<Vec<TreeNode>> {
    let (link, col) = tree.link();
    let extra = match tree {
        Tree::Topic => "n.domain_id, ''",
        Tree::Collection => "NULL, n.description",
    };
    let sql = format!(
        "SELECT n.id, n.parent_id, n.name, {extra}, n.archived_at IS NOT NULL,
                (SELECT count(*) FROM {link} l JOIN knowledge_item i ON i.id = l.item_id
                 WHERE l.{col} = n.id AND i.archived_at IS NULL)
         FROM {} n WHERE (?1 OR n.archived_at IS NULL) ORDER BY n.norm_name, n.id",
        tree.table()
    );
    let rows = conn
        .prepare(&sql)?
        .query_map([include_archived], |r| {
            Ok(TreeNode {
                id: r.get(0)?,
                parent_id: r.get(1)?,
                name: r.get(2)?,
                domain_id: r.get(3)?,
                description: r.get(4)?,
                archived: r.get(5)?,
                item_count: r.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn node(conn: &Connection, tree: Tree, id: i64) -> AppResult<TreeNode> {
    list_tree(conn, tree, true)?
        .into_iter()
        .find(|n| n.id == id)
        .ok_or_else(|| AppError::NotFound(format!("El {} no existe", tree.noun())))
}

fn check_sibling_name(
    conn: &Connection,
    tree: Tree,
    parent: Option<i64>,
    norm: &str,
    exclude: Option<i64>,
) -> AppResult<()> {
    let clash: Option<i64> = conn
        .query_row(
            &format!(
                "SELECT id FROM {} WHERE parent_id IS ?1 AND norm_name = ?2 AND id IS NOT ?3",
                tree.table()
            ),
            params![parent, norm, exclude],
            |r| r.get(0),
        )
        .optional()?;
    if clash.is_some() {
        return Err(invalid(
            "name",
            format!(
                "Ya existe un {} con ese nombre en el mismo nivel",
                tree.noun()
            ),
        ));
    }
    Ok(())
}

/// True if `candidate` is `id` itself or one of its descendants.
fn is_self_or_descendant(
    conn: &Connection,
    tree: Tree,
    id: i64,
    candidate: i64,
) -> AppResult<bool> {
    let sql = format!(
        "WITH RECURSIVE sub(id) AS (SELECT ?1 UNION SELECT n.id FROM {} n JOIN sub ON n.parent_id = sub.id)
         SELECT EXISTS (SELECT 1 FROM sub WHERE id = ?2)",
        tree.table()
    );
    Ok(conn.query_row(&sql, params![id, candidate], |r| r.get(0))?)
}

fn check_parent_exists(conn: &Connection, tree: Tree, parent: Option<i64>) -> AppResult<()> {
    if let Some(p) = parent {
        let ok: bool = conn.query_row(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM {} WHERE id = ?1)",
                tree.table()
            ),
            [p],
            |r| r.get(0),
        )?;
        if !ok {
            return Err(invalid(
                "parentId",
                format!("El {} padre no existe", tree.noun()),
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "learn/")]
pub struct NodeInput {
    pub name: String,
    pub parent_id: Option<i64>,
    /// Topics only.
    pub domain_id: Option<String>,
    /// Collections only.
    pub description: String,
}

/// Update: every field is optional; `parent_id: Some(None)` moves to the root and
/// `domain_id: Some(None)` leaves a topic for any domain. Collections have no domain.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "learn/")]
pub struct NodeUpdate {
    pub name: Option<String>,
    #[serde(with = "double_option")]
    #[ts(as = "Option<Option<i64>>", optional)]
    pub parent_id: Option<Option<i64>>,
    #[serde(with = "double_option")]
    #[ts(as = "Option<Option<String>>", optional)]
    pub domain_id: Option<Option<String>>,
    pub description: Option<String>,
    pub archived: Option<bool>,
}

mod double_option {
    use serde::{Deserialize, Deserializer};
    pub fn deserialize<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
        d: D,
    ) -> Result<Option<Option<T>>, D::Error> {
        Ok(Some(Option::<T>::deserialize(d)?))
    }
}

fn check_domain_exists(c: &Connection, domain: Option<&str>) -> AppResult<()> {
    let Some(d) = domain else {
        return Ok(());
    };
    let ok: bool = c.query_row(
        "SELECT EXISTS (SELECT 1 FROM learning_domain WHERE id = ?1)",
        [d],
        |r| r.get(0),
    )?;
    if ok {
        Ok(())
    } else {
        Err(invalid("domainId", "El dominio no existe"))
    }
}

fn create_node(conn: &mut Connection, tree: Tree, input: &NodeInput) -> AppResult<TreeNode> {
    let name = clean_name(&input.name)?;
    if input.description.chars().count() > TEXT_MAX || has_unsafe_chars(&input.description) {
        return Err(invalid("description", "Descripción no válida"));
    }
    let tx = conn.transaction()?;
    check_parent_exists(&tx, tree, input.parent_id)?;
    let norm = normalize(&name);
    check_sibling_name(&tx, tree, input.parent_id, &norm, None)?;
    match tree {
        Tree::Topic => {
            check_domain_exists(&tx, input.domain_id.as_deref())?;
            tx.execute(
                "INSERT INTO knowledge_topic (domain_id, parent_id, name, norm_name) VALUES (?1, ?2, ?3, ?4)",
                params![input.domain_id, input.parent_id, name, norm],
            )?;
        }
        Tree::Collection => {
            tx.execute(
                "INSERT INTO knowledge_collection (parent_id, name, norm_name, description) VALUES (?1, ?2, ?3, ?4)",
                params![input.parent_id, name, norm, input.description],
            )?;
        }
    }
    let id = tx.last_insert_rowid();
    tx.commit()?;
    node(conn, tree, id)
}

fn update_node(conn: &mut Connection, tree: Tree, id: i64, u: &NodeUpdate) -> AppResult<TreeNode> {
    let tx = conn.transaction()?;
    let current = node(&tx, tree, id)?;
    let name = match &u.name {
        Some(n) => clean_name(n)?,
        None => current.name.clone(),
    };
    let parent = u.parent_id.unwrap_or(current.parent_id);
    if let Some(p) = parent {
        check_parent_exists(&tx, tree, Some(p))?;
        if is_self_or_descendant(&tx, tree, id, p)? {
            return Err(invalid(
                "parentId",
                format!("No puedes mover un {} dentro de sí mismo", tree.noun()),
            ));
        }
    }
    let norm = normalize(&name);
    check_sibling_name(&tx, tree, parent, &norm, Some(id))?;
    tx.execute(
        &format!(
            "UPDATE {} SET name = ?2, norm_name = ?3, parent_id = ?4 WHERE id = ?1",
            tree.table()
        ),
        params![id, name, norm, parent],
    )?;
    if let (Tree::Topic, Some(d)) = (tree, &u.domain_id) {
        check_domain_exists(&tx, d.as_deref())?;
        tx.execute(
            "UPDATE knowledge_topic SET domain_id = ?2 WHERE id = ?1",
            params![id, d],
        )?;
    }
    if let (Tree::Collection, Some(d)) = (tree, &u.description) {
        if d.chars().count() > TEXT_MAX || has_unsafe_chars(d) {
            return Err(invalid("description", "Descripción no válida"));
        }
        tx.execute(
            "UPDATE knowledge_collection SET description = ?2 WHERE id = ?1",
            params![id, d],
        )?;
    }
    if let Some(a) = u.archived {
        tx.execute(
            &format!(
                "UPDATE {} SET archived_at = CASE WHEN ?2 THEN ifnull(archived_at, {NOW}) ELSE NULL END WHERE id = ?1",
                tree.table()
            ),
            params![id, a],
        )?;
    }
    tx.commit()?;
    node(conn, tree, id)
}

pub fn list_topics(conn: &Connection, include_archived: bool) -> AppResult<Vec<TreeNode>> {
    list_tree(conn, Tree::Topic, include_archived)
}
pub fn create_topic(conn: &mut Connection, input: &NodeInput) -> AppResult<TreeNode> {
    create_node(conn, Tree::Topic, input)
}
pub fn update_topic(conn: &mut Connection, id: i64, u: &NodeUpdate) -> AppResult<TreeNode> {
    update_node(conn, Tree::Topic, id, u)
}
pub fn list_collections(conn: &Connection, include_archived: bool) -> AppResult<Vec<TreeNode>> {
    list_tree(conn, Tree::Collection, include_archived)
}
pub fn create_collection(conn: &mut Connection, input: &NodeInput) -> AppResult<TreeNode> {
    create_node(conn, Tree::Collection, input)
}
pub fn update_collection(conn: &mut Connection, id: i64, u: &NodeUpdate) -> AppResult<TreeNode> {
    update_node(conn, Tree::Collection, id, u)
}

fn check_ids_exist(
    tx: &Transaction,
    table: &str,
    ids: &BTreeSet<i64>,
    path: &str,
) -> AppResult<()> {
    for id in ids {
        let ok: bool = tx.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE id = ?1)"),
            [id],
            |r| r.get(0),
        )?;
        if !ok {
            return Err(invalid(path, "Uno de los elementos no existe"));
        }
    }
    Ok(())
}

/// Replaces the topics of a card (called from the card write, inside its transaction).
pub(crate) fn write_item_topics(
    tx: &Transaction,
    item_id: i64,
    topic_ids: &[i64],
) -> AppResult<()> {
    let wanted: BTreeSet<i64> = topic_ids.iter().copied().collect();
    check_ids_exist(tx, "knowledge_topic", &wanted, "topicIds")?;
    tx.execute(
        "DELETE FROM knowledge_item_topic WHERE item_id = ?1",
        [item_id],
    )?;
    for t in wanted {
        tx.execute(
            "INSERT INTO knowledge_item_topic (item_id, topic_id) VALUES (?1, ?2)",
            params![item_id, t],
        )?;
    }
    Ok(())
}

/// Sets which collections a card belongs to, keeping its position in collections it stays in.
pub(crate) fn write_item_collections(
    tx: &Transaction,
    item_id: i64,
    collection_ids: &[i64],
) -> AppResult<()> {
    let wanted: BTreeSet<i64> = collection_ids.iter().copied().collect();
    check_ids_exist(tx, "knowledge_collection", &wanted, "collectionIds")?;
    let current: BTreeSet<i64> = tx
        .prepare("SELECT collection_id FROM knowledge_collection_item WHERE item_id = ?1")?
        .query_map([item_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for c in current.difference(&wanted) {
        tx.execute(
            "DELETE FROM knowledge_collection_item WHERE item_id = ?1 AND collection_id = ?2",
            params![item_id, c],
        )?;
    }
    for c in wanted.difference(&current) {
        tx.execute(
            "INSERT INTO knowledge_collection_item (collection_id, item_id, sort_order)
             VALUES (?1, ?2, (SELECT ifnull(max(sort_order), -1) + 1 FROM knowledge_collection_item WHERE collection_id = ?1))",
            params![c, item_id],
        )?;
    }
    Ok(())
}

/// Replaces a collection's cards, in the given order.
pub fn set_collection_items(
    conn: &mut Connection,
    collection_id: i64,
    item_ids: &[i64],
) -> AppResult<Vec<ItemSummary>> {
    let tx = conn.transaction()?;
    node(&tx, Tree::Collection, collection_id)?;
    let unique: BTreeSet<i64> = item_ids.iter().copied().collect();
    if unique.len() != item_ids.len() {
        return Err(invalid("itemIds", "Hay tarjetas repetidas"));
    }
    check_ids_exist(&tx, "knowledge_item", &unique, "itemIds")?;
    tx.execute(
        "DELETE FROM knowledge_collection_item WHERE collection_id = ?1",
        [collection_id],
    )?;
    for (pos, id) in item_ids.iter().enumerate() {
        tx.execute(
            "INSERT INTO knowledge_collection_item (collection_id, item_id, sort_order) VALUES (?1, ?2, ?3)",
            params![collection_id, id, pos as i64],
        )?;
    }
    tx.commit()?;
    collection_items(conn, collection_id)
}

pub fn collection_items(conn: &Connection, collection_id: i64) -> AppResult<Vec<ItemSummary>> {
    let rows = conn
        .prepare(&format!(
            "SELECT {SUMMARY_COLS} FROM knowledge_collection_item ci
             JOIN knowledge_item i ON i.id = ci.item_id JOIN knowledge_card_type t ON t.id = i.card_type_id
             WHERE ci.collection_id = ?1 ORDER BY ci.sort_order, ci.added_at"
        ))?
        .query_map([collection_id], summary_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

// ---------- tags ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Tag {
    pub id: i64,
    pub name: String,
    pub item_count: i64,
}

pub fn list_tags(conn: &Connection) -> AppResult<Vec<Tag>> {
    let rows = conn
        .prepare(
            "SELECT t.id, t.name, (SELECT count(*) FROM knowledge_item_tag it WHERE it.tag_id = t.id) AS n
             FROM knowledge_tag t WHERE n > 0 ORDER BY t.norm_name",
        )?
        .query_map([], |r| Ok(Tag { id: r.get(0)?, name: r.get(1)?, item_count: r.get(2)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn reindex_tag_items(tx: &Transaction, tag_id: i64) -> AppResult<()> {
    let ids: Vec<i64> = tx
        .prepare("SELECT item_id FROM knowledge_item_tag WHERE tag_id = ?1")?
        .query_map([tag_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for id in ids {
        reindex_item(tx, id)?;
    }
    Ok(())
}

/// Renames a tag on every card at once (no new card versions are created).
pub fn rename_tag(conn: &mut Connection, id: i64, name: &str) -> AppResult<Vec<Tag>> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > crate::domain::knowledge::TAG_MAX
        || has_unsafe_chars(name)
    {
        return Err(invalid("name", "Nombre de etiqueta no válido"));
    }
    let norm = normalize(name);
    let tx = conn.transaction()?;
    let exists: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM knowledge_tag WHERE id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(AppError::NotFound("La etiqueta no existe".into()));
    }
    let clash: Option<i64> = tx
        .query_row(
            "SELECT id FROM knowledge_tag WHERE norm_name = ?1 AND id <> ?2",
            params![norm, id],
            |r| r.get(0),
        )
        .optional()?;
    if clash.is_some() {
        return Err(invalid(
            "name",
            "Ya existe una etiqueta con ese nombre: fusiónalas",
        ));
    }
    tx.execute(
        "UPDATE knowledge_tag SET name = ?2, norm_name = ?3 WHERE id = ?1",
        params![id, name, norm],
    )?;
    reindex_tag_items(&tx, id)?;
    tx.commit()?;
    list_tags(conn)
}

/// Moves every card from `source_id` to `target_id` and removes the source tag.
pub fn merge_tags(conn: &mut Connection, source_id: i64, target_id: i64) -> AppResult<Vec<Tag>> {
    if source_id == target_id {
        return Err(invalid("targetId", "Elige dos etiquetas distintas"));
    }
    let tx = conn.transaction()?;
    for id in [source_id, target_id] {
        let ok: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM knowledge_tag WHERE id = ?1)",
            [id],
            |r| r.get(0),
        )?;
        if !ok {
            return Err(AppError::NotFound("La etiqueta no existe".into()));
        }
    }
    tx.execute(
        "INSERT OR IGNORE INTO knowledge_item_tag (item_id, tag_id) SELECT item_id, ?2 FROM knowledge_item_tag WHERE tag_id = ?1",
        params![source_id, target_id],
    )?;
    tx.execute(
        "DELETE FROM knowledge_item_tag WHERE tag_id = ?1",
        [source_id],
    )?;
    tx.execute("DELETE FROM knowledge_tag WHERE id = ?1", [source_id])?;
    reindex_tag_items(&tx, target_id)?;
    tx.commit()?;
    list_tags(conn)
}

// ---------- favorites and recents ----------

pub fn set_favorite(conn: &Connection, id: i64, favorite: bool) -> AppResult<ItemSummary> {
    let n = conn.execute(
        "UPDATE knowledge_item SET is_favorite = ?2 WHERE id = ?1",
        params![id, favorite],
    )?;
    if n == 0 {
        return Err(AppError::NotFound("La tarjeta no existe".into()));
    }
    Ok(conn.query_row(
        &format!("SELECT {SUMMARY_COLS} FROM knowledge_item i JOIN knowledge_card_type t ON t.id = i.card_type_id WHERE i.id = ?1"),
        [id],
        summary_row,
    )?)
}

/// Most recently opened or edited cards.
pub fn list_recent(conn: &Connection, limit: u32) -> AppResult<Vec<ItemSummary>> {
    let rows = conn
        .prepare(&format!(
            "SELECT {SUMMARY_COLS} FROM knowledge_item i JOIN knowledge_card_type t ON t.id = i.card_type_id
             WHERE i.archived_at IS NULL
             ORDER BY max(ifnull(i.last_opened_at, ''), i.updated_at) DESC, i.id DESC LIMIT ?1"
        ))?
        .query_map([limit.clamp(1, 100)], summary_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::knowledge::{create_item, get_item, open_item, update_item};
    use crate::db::knowledge_search::{search, SearchQuery};
    use crate::db::{self};
    use crate::domain::knowledge::ItemInput;

    fn mk(conn: &mut Connection, title: &str, f: impl FnOnce(&mut ItemInput)) -> i64 {
        let t: i64 = conn
            .query_row(
                "SELECT id FROM knowledge_card_type WHERE domain_id = 'history' AND key = 'event'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let mut i = ItemInput {
            title: title.into(),
            domain_id: "history".into(),
            card_type_id: t,
            ..Default::default()
        };
        f(&mut i);
        create_item(conn, &i).unwrap().id
    }

    fn topic(conn: &mut Connection, name: &str, parent: Option<i64>) -> i64 {
        create_topic(
            conn,
            &NodeInput {
                name: name.into(),
                parent_id: parent,
                domain_id: Some("history".into()),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    }

    #[test]
    fn nested_topics_filter_includes_descendants() {
        let mut conn = db::open_in_memory().unwrap();
        let roma = topic(&mut conn, "Roma", None);
        let late = topic(&mut conn, "República tardía", Some(roma));
        let rhet = create_topic(
            &mut conn,
            &NodeInput {
                name: "Retórica clásica".into(),
                ..Default::default()
            },
        )
        .unwrap()
        .id;
        let id = mk(&mut conn, "Cicerón", |i| i.topic_ids = vec![late, rhet]);
        for t in [late, rhet, roma] {
            let r = search(
                &conn,
                &SearchQuery {
                    topic_id: Some(t),
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(r.items[0].item.id, id, "topic {t}");
        }
        assert_eq!(get_item(&conn, id).unwrap().content.topic_ids.len(), 2);
        // Duplicates among siblings (case/accent-insensitive) are rejected; same name elsewhere is fine.
        assert!(create_topic(
            &mut conn,
            &NodeInput {
                name: "republica TARDIA".into(),
                parent_id: Some(roma),
                ..Default::default()
            }
        )
        .is_err());
        assert!(create_topic(
            &mut conn,
            &NodeInput {
                name: "República tardía".into(),
                ..Default::default()
            }
        )
        .is_ok());
    }

    #[test]
    fn moving_a_topic_into_its_descendant_is_rejected() {
        let mut conn = db::open_in_memory().unwrap();
        let roma = topic(&mut conn, "Roma", None);
        let late = topic(&mut conn, "República tardía", Some(roma));
        let err = update_topic(
            &mut conn,
            roma,
            &NodeUpdate {
                parent_id: Some(Some(late)),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(err.kind(), "validation");
        assert!(update_topic(
            &mut conn,
            roma,
            &NodeUpdate {
                parent_id: Some(Some(roma)),
                ..Default::default()
            }
        )
        .is_err());
        let moved = update_topic(
            &mut conn,
            late,
            &NodeUpdate {
                parent_id: Some(None),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(moved.parent_id, None);
        let archived = update_topic(
            &mut conn,
            roma,
            &NodeUpdate {
                archived: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(archived.archived);
        assert!(conn.execute("DELETE FROM knowledge_topic", []).is_err());
    }

    #[test]
    fn card_in_several_collections_with_order() {
        let mut conn = db::open_in_memory().unwrap();
        let talk = create_collection(
            &mut conn,
            &NodeInput {
                name: "Preparar charla".into(),
                ..Default::default()
            },
        )
        .unwrap()
        .id;
        let basics = create_collection(
            &mut conn,
            &NodeInput {
                name: "Retórica básica".into(),
                ..Default::default()
            },
        )
        .unwrap()
        .id;
        let a = mk(&mut conn, "Ethos", |i| {
            i.collection_ids = vec![talk, basics]
        });
        let b = mk(&mut conn, "Pathos", |i| i.collection_ids = vec![talk]);
        assert_eq!(
            collection_items(&conn, talk)
                .unwrap()
                .iter()
                .map(|s| s.id)
                .collect::<Vec<_>>(),
            vec![a, b]
        );
        assert_eq!(collection_items(&conn, basics).unwrap().len(), 1);
        let reordered = set_collection_items(&mut conn, talk, &[b, a]).unwrap();
        assert_eq!(
            reordered.iter().map(|s| s.id).collect::<Vec<_>>(),
            vec![b, a]
        );
        // Editing the card keeps membership; archiving a collection keeps its cards.
        let c = get_item(&conn, a).unwrap().content;
        update_item(&mut conn, a, 1, &c).unwrap();
        update_collection(
            &mut conn,
            basics,
            &NodeUpdate {
                archived: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(collection_items(&conn, basics).unwrap().len(), 1);
        assert_eq!(list_collections(&conn, false).unwrap().len(), 1);
    }

    #[test]
    fn rename_and_merge_tags_without_new_versions() {
        let mut conn = db::open_in_memory().unwrap();
        let a = mk(&mut conn, "Foro", |i| i.tags = vec!["rome".into()]);
        let b = mk(&mut conn, "Senado", |i| {
            i.tags = vec!["roma".into(), "rome".into()]
        });
        let tags = list_tags(&conn).unwrap();
        let rome = tags.iter().find(|t| t.name == "rome").unwrap().id;
        let roma = tags.iter().find(|t| t.name == "roma").unwrap().id;
        assert!(rename_tag(&mut conn, rome, "Roma").is_err()); // clash → merge instead
        let merged = merge_tags(&mut conn, rome, roma).unwrap();
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].item_count, 2);
        for id in [a, b] {
            let d = get_item(&conn, id).unwrap();
            assert_eq!(d.content.tags, vec!["roma".to_string()]);
            assert_eq!(d.current_version, 1);
        }
        rename_tag(&mut conn, roma, "Antigua Roma").unwrap();
        let r = search(
            &conn,
            &SearchQuery {
                text: Some("antigua".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(r.total, 2);
    }

    #[test]
    fn favorites_and_recents() {
        let mut conn = db::open_in_memory().unwrap();
        let ids: Vec<i64> = ["A", "B", "C"]
            .iter()
            .map(|t| mk(&mut conn, t, |_| {}))
            .collect();
        let fav = set_favorite(&conn, ids[1], true).unwrap();
        assert!(fav.is_favorite);
        assert_eq!(get_item(&conn, ids[1]).unwrap().current_version, 1);
        let favs = search(
            &conn,
            &SearchQuery {
                favorites_only: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(favs.total, 1);
        for id in [ids[0], ids[2], ids[1]] {
            std::thread::sleep(std::time::Duration::from_millis(5));
            open_item(&conn, id).unwrap();
        }
        let recent: Vec<String> = list_recent(&conn, 20)
            .unwrap()
            .into_iter()
            .map(|s| s.title)
            .collect();
        assert_eq!(recent, vec!["B", "C", "A"]);
    }
}
