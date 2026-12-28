//! Starter path ("Ruta de inicio"): state of the bundled pack in the user's library, preview and
//! import of modules over the Phase 2 import flow, and the path order of imported cards.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::knowledge_import::{self as imp, CardDecision, ImportSummary, PendingImport, UidLink};
use crate::domain::knowledge::KnowledgeStatus;
use crate::domain::knowledge_import::ImportFormat;
use crate::domain::starter_pack::{
    self as sp, below_level, full_uid, matched_options, next_module, ModuleProgress, PackFile,
    ProfileAffinity, Recommendation, BUNDLED,
};
use crate::error::{AppError, AppResult};

/// SQL condition: the card with this id expression is the user's own, not one that came with the app.
pub(crate) fn own_card(id: &str) -> String {
    format!("NOT EXISTS (SELECT 1 FROM starter_pack_item sp WHERE sp.item_id = {id} AND sp.linked_existing = 0)")
}

/// Bundled packs, parsed once. A broken pack is a build error caught by the tests.
pub fn packs() -> &'static [PackFile] {
    static PACKS: OnceLock<Vec<PackFile>> = OnceLock::new();
    PACKS.get_or_init(|| {
        BUNDLED
            .iter()
            .filter_map(|(_, text)| sp::parse_pack(text).ok())
            .collect()
    })
}

pub(crate) fn pack_for(domain_id: &str) -> AppResult<&'static PackFile> {
    packs()
        .iter()
        .find(|p| p.domain_id == domain_id)
        .ok_or_else(|| AppError::validation(format!("No hay ruta de inicio para «{domain_id}»")))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct AffinityMatch {
    pub label: String,
    pub importance: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ModuleStatus {
    pub key: String,
    pub order: u32,
    pub title: String,
    pub level: Option<String>,
    pub era: Option<String>,
    pub description: String,
    pub base: bool,
    pub card_count: usize,
    pub imported: bool,
    pub topic_id: Option<i64>,
    /// Linked cards per status (only statuses with cards).
    pub status_counts: BTreeMap<String, u32>,
    pub pending_new: u32,
    /// Linked cards remembered at least once without seeing the answer ("retrieved" or higher).
    pub remembered: u32,
    pub affinity: Vec<AffinityMatch>,
    /// English module below the declared level ("repaso opcional").
    pub below_level: bool,
    /// Only in the domains learnt by doing.
    pub workshop: Option<WorkshopStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct WorkshopStatus {
    pub style: String,
    /// Its practice has been finished at least once.
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct DomainPath {
    pub domain_id: String,
    pub name: String,
    pub modules: Vec<ModuleStatus>,
    pub next: Option<NextModule>,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct NextModule {
    pub key: String,
    pub title: String,
    pub rule: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct StarterPath {
    pub pack_id: String,
    pub pack_version: String,
    /// The library has no cards at all (shows the "start here" prompt).
    pub library_empty: bool,
    pub domains: Vec<DomainPath>,
}

pub(crate) fn profile_for(conn: &Connection, domain_id: &str) -> AppResult<ProfileAffinity> {
    let options = conn
        .prepare(
            "SELECT o.key, o.label, ifnull(u.importance, 3) FROM user_domain_option u
             JOIN domain_option o ON o.id = u.option_id WHERE u.domain_id = ?1",
        )?
        .query_map([domain_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                (r.get::<_, String>(1)?, r.get::<_, i64>(2)? as u8),
            ))
        })?
        .collect::<Result<HashMap<_, _>, _>>()?;
    let (current_level, target_level) = conn
        .query_row(
            "SELECT current_level, target_level FROM learning_goal WHERE domain_id = ?1 AND skill_key IS NULL AND framework = 'cefr'",
            [domain_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or_default();
    Ok(ProfileAffinity {
        options,
        current_level,
        target_level,
    })
}

/// Topic id of a path (`Ruta de inicio · … › …`), if it exists.
pub(crate) fn topic_id(conn: &Connection, path: &[String]) -> AppResult<Option<i64>> {
    let mut parent: Option<i64> = None;
    for name in path {
        let found: Option<i64> = conn
            .query_row(
                "SELECT id FROM knowledge_topic WHERE parent_id IS ?1 AND norm_name = ?2",
                params![parent, crate::domain::knowledge::normalize(name)],
                |r| r.get(0),
            )
            .optional()?;
        match found {
            Some(id) => parent = Some(id),
            None => return Ok(None),
        }
    }
    Ok(parent)
}

fn domain_path(conn: &Connection, pack: &PackFile) -> AppResult<DomainPath> {
    Ok(domain_progress(conn, pack)?.0)
}

fn domain_progress(
    conn: &Connection,
    pack: &PackFile,
) -> AppResult<(DomainPath, Vec<ModuleProgress>)> {
    let name: String = conn
        .query_row(
            "SELECT name FROM learning_domain WHERE id = ?1",
            [&pack.domain_id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_else(|| pack.domain_id.clone());
    let profile = profile_for(conn, &pack.domain_id)?;
    let imported: BTreeSet<String> = conn
        .prepare("SELECT DISTINCT module_key FROM starter_pack_import WHERE pack_id = ?1 AND domain_id = ?2")?
        .query_map(params![pack.pack_id, pack.domain_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    // module key → (status, has evidence, the user already had it) of each linked card.
    let mut linked: HashMap<String, Vec<(String, bool, bool)>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT s.module_key, i.status,
                EXISTS (SELECT 1 FROM knowledge_evidence e WHERE e.item_id = i.id), s.linked_existing
         FROM starter_pack_item s JOIN knowledge_item i ON i.id = s.item_id
         WHERE s.pack_id = ?1 AND s.domain_id = ?2 AND i.archived_at IS NULL",
    )?;
    for row in stmt.query_map(params![pack.pack_id, pack.domain_id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, bool>(2)?,
            r.get::<_, bool>(3)?,
        ))
    })? {
        let (k, st, ev, own) = row?;
        linked.entry(k).or_default().push((st, ev, own));
    }
    let done = super::workshop::done(conn, pack)?;
    let mut modules = vec![];
    let mut progress = vec![];
    for m in &pack.modules {
        let cards = linked.get(&m.key).cloned().unwrap_or_default();
        let mut status_counts = BTreeMap::new();
        for (st, ..) in &cards {
            *status_counts.entry(st.clone()).or_insert(0) += 1;
        }
        let pending_new = cards.iter().filter(|c| !c.1).count() as u32;
        let is_imported = imported.contains(&m.key) || !cards.is_empty();
        progress.push(ModuleProgress {
            imported: is_imported,
            started: cards.iter().any(|(_, studied, own)| *studied && !own),
            pending_new,
        });
        modules.push(ModuleStatus {
            key: m.key.clone(),
            order: m.order,
            title: m.title.clone(),
            level: m.level.clone(),
            era: m.era.clone(),
            description: m.description.clone(),
            base: m.base,
            card_count: m.cards.len(),
            imported: is_imported,
            topic_id: if is_imported {
                topic_id(conn, &m.topic_path)?
            } else {
                None
            },
            remembered: cards
                .iter()
                .filter(|(st, ..)| {
                    KnowledgeStatus::parse(st).is_some_and(|s| s >= KnowledgeStatus::Retrieved)
                })
                .count() as u32,
            status_counts,
            pending_new,
            affinity: matched_options(m, &profile)
                .into_iter()
                .map(|(label, importance)| AffinityMatch { label, importance })
                .collect(),
            below_level: below_level(m, &profile),
            workshop: m.workshop.as_ref().map(|w| WorkshopStatus {
                style: w.style.clone(),
                done: done.contains(&m.key),
            }),
        });
    }
    if pack.modules.iter().any(|m| m.workshop.is_some()) {
        // It moves on with the practices done, always in order: a song is built step by step.
        let next = pack.modules.iter().find(|m| !done.contains(&m.key));
        let path = DomainPath {
            domain_id: pack.domain_id.clone(),
            name,
            modules,
            completed: next.is_none(),
            next: next.map(|m| NextModule {
                key: m.key.clone(),
                title: m.title.clone(),
                rule: "workshop".into(),
                reason: "Es la siguiente sesión del taller".into(),
            }),
        };
        return Ok((path, progress));
    }
    let next = next_module(&pack.modules, &progress, &profile).map(
        |Recommendation {
             index,
             rule,
             reason,
         }| {
            NextModule {
                key: pack.modules[index].key.clone(),
                title: pack.modules[index].title.clone(),
                rule,
                reason,
            }
        },
    );
    let completed = progress.iter().all(|p| p.imported && p.pending_new == 0);
    let path = DomainPath {
        domain_id: pack.domain_id.clone(),
        name,
        modules,
        next,
        completed,
    };
    Ok((path, progress))
}

/// SQL join that gives each card (alias `i`) its position among the new ones of a domain
/// (`sp.pos`, NULL outside the path): the recommended module, those already started, the rest in
/// the order of the current pack and, last, the ones below the declared level (with a higher
/// target, also the started ones that do not go beyond the current level). The order stored
/// when a card was imported is only used if its module is no longer in the pack.
pub(crate) fn order_join(conn: &Connection, domain_id: &str) -> AppResult<String> {
    let Some(pack) = packs().iter().find(|p| p.domain_id == domain_id) else {
        return Ok(
            "LEFT JOIN (SELECT NULL AS item_id, NULL AS pos) sp ON sp.item_id = i.id".into(),
        );
    };
    let (path, progress) = domain_progress(conn, pack)?;
    let next = path.next.as_ref().map(|n| n.key.as_str());
    let climbing = profile_for(conn, domain_id)?.is_climbing();
    let rows: Vec<String> = path
        .modules
        .iter()
        .zip(&progress)
        .map(|(m, p)| {
            let group = match () {
                _ if next == Some(m.key.as_str()) => 0,
                _ if p.started && !(climbing && m.below_level) => 1,
                _ if m.below_level => 3,
                _ => 2,
            };
            // Keys only have lowercase letters, digits and hyphens (checked by `validate`).
            format!("('{}', {})", m.key, group * 10_000 + m.order)
        })
        .collect();
    Ok(format!(
        "LEFT JOIN (SELECT s.item_id, min(ifnull(o.pos, 40000 + s.module_order) * 100000 + s.card_order) AS pos
                    FROM starter_pack_item s
                    LEFT JOIN (SELECT column1 AS module_key, column2 AS pos FROM (VALUES {})) o
                           ON o.module_key = s.module_key
                    WHERE s.domain_id = '{}' GROUP BY s.item_id) sp ON sp.item_id = i.id",
        rows.join(", "),
        pack.domain_id
    ))
}

/// The path of every selected domain (all built-in domains when none is selected), and the user's
/// own domains without topics.
pub fn get_path(conn: &Connection) -> AppResult<StarterPath> {
    let selected: BTreeSet<String> = conn
        .prepare("SELECT domain_id FROM user_domain_config WHERE is_selected = 1")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut domains = vec![];
    let order: HashMap<String, i64> = conn
        .prepare("SELECT id, sort_order FROM learning_domain")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut list: Vec<&PackFile> = packs()
        .iter()
        .filter(|p| selected.is_empty() || selected.contains(&p.domain_id))
        .collect();
    list.sort_by_key(|p| order.get(&p.domain_id).copied().unwrap_or(i64::MAX));
    for p in list {
        domains.push(domain_path(conn, p)?);
    }
    // The user's own domains have no topics.
    let own: Vec<(String, String)> = conn
        .prepare(
            "SELECT d.id, d.name FROM learning_domain d JOIN user_domain_config c ON c.domain_id = d.id
             WHERE c.is_selected = 1 AND d.is_builtin = 0 AND d.archived_at IS NULL
             ORDER BY d.sort_order, d.id",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    domains.extend(own.into_iter().map(|(domain_id, name)| DomainPath {
        domain_id,
        name,
        modules: vec![],
        next: None,
        completed: false,
    }));
    let first = packs().first();
    let library_empty: bool = conn.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM knowledge_item WHERE archived_at IS NULL)",
        [],
        |r| r.get(0),
    )?;
    Ok(StarterPath {
        library_empty,
        pack_id: first.map(|p| p.pack_id.clone()).unwrap_or_default(),
        pack_version: first.map(|p| p.pack_version.clone()).unwrap_or_default(),
        domains,
    })
}

/// What to import: one domain (some or all of its modules) or the whole pack.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StarterSelection {
    #[serde(default)]
    pub domain_id: Option<String>,
    #[serde(default)]
    pub module_keys: Vec<String>,
}

/// A prepared starter import: the Phase 2 pending import plus the path position of every card.
#[derive(Debug, Clone)]
pub struct PendingStarter {
    pub pending: PendingImport,
    /// (pack, domain, module key) of every module in the selection.
    modules: Vec<(&'static PackFile, String)>,
    /// full uid → (pack, domain, module key, module order, card order).
    positions: HashMap<String, (&'static PackFile, String, u32, u32)>,
}

fn selection(sel: &StarterSelection) -> AppResult<Vec<(&'static PackFile, Vec<String>)>> {
    match &sel.domain_id {
        Some(d) => Ok(vec![(pack_for(d)?, sel.module_keys.clone())]),
        None if sel.module_keys.is_empty() => Ok(packs().iter().map(|p| (p, vec![])).collect()),
        None => Err(AppError::validation("Indica el dominio de los módulos")),
    }
}

/// Modules of the user's domains that are not in the library: (domain, keys).
pub fn missing(conn: &Connection) -> AppResult<Vec<(String, Vec<String>)>> {
    Ok(get_path(conn)?
        .domains
        .into_iter()
        .map(|d| {
            let keys = d.modules.into_iter().filter(|m| !m.imported);
            (d.domain_id, keys.map(|m| m.key).collect::<Vec<_>>())
        })
        .filter(|(_, keys)| !keys.is_empty())
        .collect())
}

/// Prepares modules of several domains as one import. `None` if there is nothing to add.
pub fn prepare_many(
    conn: &Connection,
    modules: &[(String, Vec<String>)],
) -> AppResult<Option<PendingStarter>> {
    if modules.is_empty() {
        return Ok(None);
    }
    let chosen = modules
        .iter()
        .map(|(d, keys)| Ok((pack_for(d)?, keys.clone())))
        .collect::<AppResult<Vec<_>>>()?;
    prepare_chosen(conn, chosen, "biblioteca").map(Some)
}

pub fn prepare(conn: &Connection, sel: &StarterSelection) -> AppResult<PendingStarter> {
    let scope = match (&sel.domain_id, sel.module_keys.as_slice()) {
        (None, _) => "todo".to_string(),
        (Some(d), []) => d.clone(),
        (Some(d), keys) => format!("{d}/{}", keys.join(",")),
    };
    prepare_chosen(conn, selection(sel)?, &scope)
}

fn prepare_chosen(
    conn: &Connection,
    chosen: Vec<(&'static PackFile, Vec<String>)>,
    scope: &str,
) -> AppResult<PendingStarter> {
    let mut file = None;
    let mut modules = vec![];
    let mut positions = HashMap::new();
    for (pack, keys) in &chosen {
        let f = sp::to_import_file(pack, keys).map_err(AppError::validation)?;
        for m in pack
            .modules
            .iter()
            .filter(|m| keys.is_empty() || keys.contains(&m.key))
        {
            modules.push((*pack, m.key.clone()));
        }
        for (uid, (key, mo, co)) in sp::path_positions(pack) {
            positions.insert(uid, (*pack, key, mo, co));
        }
        match &mut file {
            None => file = Some(f),
            Some(all) => {
                let all: &mut crate::domain::knowledge_import::ExportFile = all;
                all.items.extend(f.items);
            }
        }
    }
    let file = file.ok_or_else(|| AppError::validation("No hay nada que importar"))?;
    let (pack_id, pack_version) = chosen
        .first()
        .map(|(p, _)| (p.pack_id.clone(), p.pack_version.clone()))
        .unwrap_or_default();
    let name = format!("starter-pack/{pack_id}@{pack_version}/{scope}");
    let pending = imp::prepare(
        conn,
        ImportFormat::Json,
        &name,
        serde_json::to_string_pretty(&file)?,
    )?;
    Ok(PendingStarter {
        pending,
        modules,
        positions,
    })
}

pub fn commit(
    conn: &mut Connection,
    p: &PendingStarter,
    decisions: &[CardDecision],
) -> AppResult<ImportSummary> {
    imp::commit_with(
        conn,
        &p.pending,
        decisions,
        |tx: &Transaction, summary, links: &[UidLink]| {
            for (pack, key) in &p.modules {
                tx.execute(
                "INSERT INTO starter_pack_import (pack_id, pack_version, domain_id, module_key, import_id)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![pack.pack_id, pack.pack_version, pack.domain_id, key, summary.import_id],
            )?;
            }
            for l in links {
                let Some((pack, key, mo, co)) = p.positions.get(&l.uid) else {
                    continue;
                };
                tx.execute(
                "INSERT INTO starter_pack_item (item_id, pack_id, domain_id, module_key, module_order, card_order, uid, linked_existing)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) ON CONFLICT DO NOTHING",
                params![l.item_id, pack.pack_id, pack.domain_id, key, mo, co, l.uid, l.existing],
            )?;
            }
            Ok(())
        },
    )
}

/// Cards of one module, as shown before importing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleCard {
    pub uid: String,
    pub title: String,
    pub card_type: String,
    pub definition: String,
    pub question_count: usize,
}

pub fn module_cards(domain_id: &str, module_key: &str) -> AppResult<Vec<ModuleCard>> {
    let pack = pack_for(domain_id)?;
    let m = pack
        .modules
        .iter()
        .find(|m| m.key == module_key)
        .ok_or_else(|| AppError::NotFound(format!("El módulo «{module_key}» no existe")))?;
    Ok(m.cards
        .iter()
        .map(|c| ModuleCard {
            uid: c.uid.clone(),
            title: c.title.clone(),
            card_type: c.card_type.clone(),
            definition: c.definition.clone(),
            question_count: c.questions.len(),
        })
        .collect())
}

/// A card of a topic: as the user has it, or as it will be added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct TopicCard {
    pub title: String,
    pub definition: String,
    /// `None` until the topic is added; also if the user archived it.
    pub item_id: Option<i64>,
    /// Remembered at least once without seeing the answer.
    pub known: bool,
}

pub fn topic_cards(
    conn: &Connection,
    domain_id: &str,
    module_key: &str,
) -> AppResult<Vec<TopicCard>> {
    let pack = pack_for(domain_id)?;
    let mut linked = conn.prepare(
        "SELECT i.id, i.title, i.short_definition, i.status
         FROM starter_pack_item s JOIN knowledge_item i ON i.id = s.item_id
         WHERE s.pack_id = ?1 AND s.uid = ?2 AND i.archived_at IS NULL",
    )?;
    module_cards(domain_id, module_key)?
        .into_iter()
        .map(|m| {
            let own = linked
                .query_row(
                    params![pack.pack_id, full_uid(&pack.pack_id, &m.uid)],
                    |r| {
                        Ok(TopicCard {
                            item_id: r.get(0)?,
                            title: r.get(1)?,
                            definition: r.get(2)?,
                            known: KnowledgeStatus::parse(&r.get::<_, String>(3)?)
                                .is_some_and(|s| s >= KnowledgeStatus::Retrieved),
                        })
                    },
                )
                .optional()?;
            Ok(own.unwrap_or(TopicCard {
                title: m.title,
                definition: m.definition,
                item_id: None,
                known: false,
            }))
        })
        .collect()
}

/// Path information used by the daily plan for one domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanStarter {
    /// Module in progress: (title, order, pending cards).
    pub current: Option<(String, u32, u32)>,
    /// Next module still to import: (title, order).
    pub unimported: Option<(String, u32)>,
}

pub fn plan_info(conn: &Connection, domain_id: &str) -> AppResult<Option<PlanStarter>> {
    let Some(pack) = packs().iter().find(|p| p.domain_id == domain_id) else {
        return Ok(None);
    };
    let path = domain_path(conn, pack)?;
    let next = path
        .next
        .as_ref()
        .and_then(|n| path.modules.iter().find(|m| m.key == n.key));
    let current = next
        .filter(|m| m.imported)
        .map(|m| (m.title.clone(), m.order, m.pending_new));
    let unimported = next
        .filter(|m| !m.imported)
        .map(|m| (m.title.clone(), m.order));
    Ok(Some(PlanStarter {
        current,
        unimported,
    }))
}

/// Statuses in display order (for the UI legend).
pub fn status_order() -> Vec<KnowledgeStatus> {
    KnowledgeStatus::ALL.to_vec()
}

#[cfg(test)]
#[path = "starter_pack_tests.rs"]
mod tests;
