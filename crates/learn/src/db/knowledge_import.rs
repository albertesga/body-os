//! Import (Markdown, CSV, JSON) and JSON export of knowledge cards.
//! An import is prepared first (parsed and resolved against the database, nothing written), then
//! committed in a single transaction that also stores the original file and one immutable record
//! per card (migration 0007).
use std::collections::HashMap;
use std::time::Instant;

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::knowledge::{
    self as repo, current_facts, insert_status_change, record_application_tx, record_evidence_tx,
    ApplicationInput, ChangeKind, EvidenceInput,
};
use super::knowledge_search::{self, SearchQuery};
use crate::domain::knowledge::*;
use crate::domain::knowledge_import::*;
use crate::domain::knowledge_status::{EvidenceFacts, Retrieval, StatusRules};
use crate::error::{AppError, AppResult};

pub const PREVIEW_TTL_SECS: u64 = 30 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum DuplicateKind {
    /// Same normalized title, domain and type as an existing card.
    Exact,
    /// Same normalized title as an existing card of another domain or type.
    Possible,
    /// Same title, domain and type as an earlier card of the same file.
    InFile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PreviewDuplicate {
    pub kind: DuplicateKind,
    pub item_id: Option<i64>,
    pub title: String,
    /// Position of the earlier card in the file (`in_file`).
    pub position: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "ImportDecision")]
pub enum Decision {
    Create,
    Skip,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PreviewCard {
    pub index: usize,
    pub position: String,
    pub title: String,
    pub domain_id: String,
    pub card_type_label: String,
    /// A custom type from the JSON file that will be created.
    pub new_card_type: bool,
    pub status: KnowledgeStatus,
    pub declared_status: Option<String>,
    pub duplicate: Option<PreviewDuplicate>,
    pub default_decision: Decision,
    pub warnings: Vec<String>,
    pub evidence_count: usize,
    pub application_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ImportPreview {
    pub preview_id: String,
    pub file_name: String,
    pub format: ImportFormat,
    pub cards: Vec<PreviewCard>,
    pub errors: Vec<ParseError>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
struct ResolvedCard {
    raw: RawCard,
    input: ItemInput,
    card_type_label: String,
    /// Index into `PendingImport::new_types`.
    new_type: Option<usize>,
    status: KnowledgeStatus,
    status_note: Option<String>,
    duplicate: Option<PreviewDuplicate>,
    warnings: Vec<String>,
}

impl ResolvedCard {
    fn default_decision(&self) -> Decision {
        match self.duplicate.as_ref().map(|d| d.kind) {
            Some(DuplicateKind::Exact | DuplicateKind::InFile) => Decision::Skip,
            _ => Decision::Create,
        }
    }
}

/// A parsed and resolved file waiting for confirmation (kept in memory only).
#[derive(Debug, Clone)]
pub struct PendingImport {
    pub format: ImportFormat,
    pub file_name: String,
    raw_content: String,
    cards: Vec<ResolvedCard>,
    errors: Vec<(ParseError, String)>,
    warnings: Vec<String>,
    new_types: Vec<ExportCardType>,
    pub created: Instant,
}

impl PendingImport {
    pub fn preview(&self, preview_id: &str) -> ImportPreview {
        ImportPreview {
            preview_id: preview_id.to_string(),
            file_name: self.file_name.clone(),
            format: self.format,
            cards: self
                .cards
                .iter()
                .enumerate()
                .map(|(index, c)| PreviewCard {
                    index,
                    position: c.raw.position.clone(),
                    title: c.input.title.clone(),
                    domain_id: c.input.domain_id.clone(),
                    card_type_label: c.card_type_label.clone(),
                    new_card_type: c.new_type.is_some(),
                    status: c.status,
                    declared_status: c.raw.declared_status.clone(),
                    duplicate: c.duplicate.clone(),
                    default_decision: c.default_decision(),
                    warnings: c.warnings.clone(),
                    evidence_count: c.raw.evidence.len(),
                    application_count: c.raw.applications.len(),
                })
                .collect(),
            errors: self.errors.iter().map(|(e, _)| e.clone()).collect(),
            warnings: self.warnings.clone(),
        }
    }

    pub fn expired(&self) -> bool {
        self.created.elapsed().as_secs() > PREVIEW_TTL_SECS
    }
}

struct Catalog {
    domains: Vec<(String, String)>,
    types: Vec<CardType>,
    /// (id, title, domain, type id, type label, uid)
    items: Vec<(i64, String, String, i64, String, String)>,
}

fn load_catalog(conn: &Connection) -> AppResult<Catalog> {
    let domains = conn
        .prepare("SELECT id, name FROM learning_domain WHERE archived_at IS NULL")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    let items = conn
        .prepare(
            "SELECT i.id, i.title, i.domain_id, i.card_type_id, t.label, i.uid FROM knowledge_item i
             JOIN knowledge_card_type t ON t.id = i.card_type_id WHERE i.archived_at IS NULL",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Catalog {
        domains,
        types: repo::list_card_types(conn, None)?,
        items,
    })
}

fn same(a: &str, b: &str) -> bool {
    normalize(a) == normalize(b)
}

fn evidence_facts(input: &ItemInput, raw: &RawCard) -> EvidenceFacts {
    EvidenceFacts {
        has_own_explanation: !input.own_explanation.trim().is_empty(),
        practices: raw.evidence.iter().filter(|e| e.kind == "practice").count(),
        retrievals: raw
            .evidence
            .iter()
            .filter_map(|e| {
                e.outcome.map(|o| Retrieval {
                    occurred_at: e.occurred_at.clone(),
                    outcome: o,
                })
            })
            .collect(),
        applications: raw.applications.len(),
        state_policy: None,
    }
}

fn check_history(raw: &RawCard) -> Vec<String> {
    let mut out = vec![];
    for e in &raw.evidence {
        let kind_ok = matches!(
            (e.kind.as_str(), e.outcome),
            ("practice", None) | ("retrieval", Some(_))
        );
        if !kind_ok || !is_iso_date_or_datetime(&e.occurred_at) {
            out.push(format!(
                "Evidencia no válida ({}, {})",
                e.kind, e.occurred_at
            ));
        }
    }
    for a in &raw.applications {
        let ok = ["personal", "real_world", "writing", "speaking", "other"]
            .contains(&a.kind.as_str())
            && !a.description.trim().is_empty()
            && a.occurred_on.len() == 10
            && is_iso_date_or_datetime(&a.occurred_on);
        if !ok {
            out.push(format!(
                "Aplicación no válida ({}, {})",
                a.kind, a.occurred_on
            ));
        }
    }
    out
}

/// Parses a file and resolves it against the database without writing anything.
pub fn prepare(
    conn: &Connection,
    format: ImportFormat,
    file_name: &str,
    raw_content: String,
) -> AppResult<PendingImport> {
    let (parsed, file_types) = match format {
        ImportFormat::Json => {
            let (file, parsed) = parse_json(&raw_content).map_err(AppError::validation)?;
            (parsed, file.card_types)
        }
        _ => (
            parse(format, &raw_content).map_err(AppError::validation)?,
            vec![],
        ),
    };
    let catalog = load_catalog(conn)?;
    let rules = StatusRules::default();
    let mut pending = PendingImport {
        format,
        file_name: file_name.to_string(),
        raw_content: String::new(),
        cards: vec![],
        errors: parsed
            .errors
            .into_iter()
            .map(|e| (e, String::new()))
            .collect(),
        warnings: parsed.warnings,
        new_types: vec![],
        created: Instant::now(),
    };
    // (duplicate key, domain, type identity) → position of the first card in the file.
    let mut seen: HashMap<(String, String, String), String> = HashMap::new();

    for raw in parsed.cards {
        let fail = |pending: &mut PendingImport, raw: &RawCard, message: String| {
            pending.errors.push((
                ParseError {
                    position: raw.position.clone(),
                    message,
                },
                raw.raw_text.clone(),
            ));
        };
        // Domain: by id or name. Domains are never created by an import.
        if raw.domain.trim().is_empty() {
            fail(&mut pending, &raw, "Falta el dominio".into());
            continue;
        }
        let Some(domain_id) = catalog
            .domains
            .iter()
            .find(|(id, name)| {
                *id == raw.domain.trim() || same(id, &raw.domain) || same(name, &raw.domain)
            })
            .map(|(id, _)| id.clone())
        else {
            fail(
                &mut pending,
                &raw,
                format!("El dominio «{}» no existe", raw.domain.trim()),
            );
            continue;
        };
        // Card type: by key or label, in the domain or generic; a generic note by default.
        let wanted = if raw.card_type.trim().is_empty() {
            "note"
        } else {
            raw.card_type.trim()
        };
        let type_domain_ok = |t: &CardType| match &raw.card_type_domain {
            Some(d) => t.domain_id == *d,
            None => t.domain_id.is_none() || t.domain_id.as_deref() == Some(domain_id.as_str()),
        };
        let file_type = file_types.iter().position(|t| {
            t.key == wanted
                && t.domain_id
                    == raw
                        .card_type_domain
                        .clone()
                        .unwrap_or(Some(domain_id.clone()))
        });
        let existing = catalog
            .types
            .iter()
            .filter(|t| type_domain_ok(t))
            .find(|t| t.key == wanted || same(&t.label, wanted))
            .or_else(|| {
                let ft = &file_types[file_type?];
                catalog
                    .types
                    .iter()
                    .filter(|t| t.domain_id == ft.domain_id)
                    .find(|t| same(&t.label, &ft.label))
            })
            .cloned();
        let (card_type, new_type) = match (existing, file_type) {
            (Some(t), _) => (t, None),
            (None, Some(fi)) => {
                let ft = &file_types[fi];
                let issues = validate_card_type(
                    &CardTypeInput {
                        domain_id: ft.domain_id.clone(),
                        label: ft.label.clone(),
                        fields: ft.fields.clone(),
                    },
                    None,
                );
                if !issues.is_empty() || ft.key.trim().is_empty() {
                    let msg = issues
                        .first()
                        .map_or("clave vacía".to_string(), |i| i.message.clone());
                    fail(
                        &mut pending,
                        &raw,
                        format!("Tipo «{}» no válido: {msg}", ft.label),
                    );
                    continue;
                }
                let idx = match pending
                    .new_types
                    .iter()
                    .position(|t| t.key == ft.key && t.domain_id == ft.domain_id)
                {
                    Some(i) => i,
                    None => {
                        pending.new_types.push(ft.clone());
                        pending.new_types.len() - 1
                    }
                };
                let ty = CardType {
                    id: 0,
                    domain_id: ft.domain_id.clone(),
                    key: ft.key.clone(),
                    label: ft.label.clone(),
                    fields: ft.fields.clone(),
                    is_builtin: false,
                    archived: false,
                };
                (ty, Some(idx))
            }
            (None, None) => {
                fail(
                    &mut pending,
                    &raw,
                    format!("El tipo «{wanted}» no existe en el dominio «{domain_id}»"),
                );
                continue;
            }
        };

        let mut input = raw.input.clone();
        input.domain_id = domain_id.clone();
        input.card_type_id = card_type.id;
        let mut warnings = vec![];
        let mut extra = raw.extra.clone();
        if let Some(sub) = raw.subcategory.as_deref() {
            let id: Option<i64> = conn
                .prepare("SELECT id, key, label FROM domain_option WHERE domain_id = ?1")?
                .query_map([&domain_id], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .find(|(_, k, l)| k == sub || same(l, sub))
                .map(|(id, _, _)| id);
            match id {
                Some(id) => input.subcategory_option_id = Some(id),
                None => {
                    warnings.push(format!(
                        "La subcategoría «{sub}» no existe en el dominio; se guarda en notas"
                    ));
                    extra.push(("Subcategoría".into(), sub.to_string()));
                }
            }
        }
        let active_fields: Vec<FieldDef> = card_type.fields.clone();
        warnings.extend(apply_extra(&mut input, &active_fields, &extra));

        let ctx = ItemContext {
            card_type: &card_type,
            domain_exists: true,
            subcategory_in_domain: input.subcategory_option_id.map(|_| true),
        };
        let mut problems: Vec<String> = validate_item(&input, &ctx)
            .into_iter()
            .map(|i| i.message)
            .collect();
        problems.extend(check_history(&raw));
        if !problems.is_empty() {
            fail(&mut pending, &raw, problems.join("; "));
            continue;
        }

        let declared = match raw.declared_status.as_deref() {
            None => None,
            Some(s) => match parse_status(s) {
                Some(k) => Some(k),
                None => {
                    warnings.push(format!(
                        "Estado desconocido «{s}»; se importa como «Capturado»"
                    ));
                    None
                }
            },
        };
        let (status, status_note) = import_status(declared, &evidence_facts(&input, &raw), &rules);
        if let Some(n) = &status_note {
            warnings.push(n.clone());
        }

        // Duplicates: existing cards first, then earlier cards of the same file.
        let key = duplicate_key(&input.title);
        let type_ident = new_type.map_or(card_type.id.to_string(), |i| format!("new:{i}"));
        let by_uid = raw
            .uid
            .as_deref()
            .and_then(|u| catalog.items.iter().find(|it| it.5 == u));
        let same_title: Vec<_> = catalog
            .items
            .iter()
            .filter(|it| duplicate_key(&it.1) == key)
            .collect();
        let exact = by_uid.or_else(|| {
            same_title
                .iter()
                .copied()
                .find(|it| it.2 == domain_id && new_type.is_none() && it.3 == card_type.id)
        });
        let seen_key = (key.clone(), domain_id.clone(), type_ident);
        let duplicate = if let Some(it) = exact {
            Some(PreviewDuplicate {
                kind: DuplicateKind::Exact,
                item_id: Some(it.0),
                title: it.1.clone(),
                position: None,
            })
        } else if let Some(pos) = seen.get(&seen_key) {
            Some(PreviewDuplicate {
                kind: DuplicateKind::InFile,
                item_id: None,
                title: input.title.clone(),
                position: Some(pos.clone()),
            })
        } else {
            same_title.first().map(|it| PreviewDuplicate {
                kind: DuplicateKind::Possible,
                item_id: Some(it.0),
                title: format!("{} ({} · {})", it.1, it.2, it.4),
                position: None,
            })
        };
        seen.entry(seen_key).or_insert_with(|| raw.position.clone());

        pending.cards.push(ResolvedCard {
            card_type_label: card_type.label.clone(),
            raw,
            input,
            new_type,
            status,
            status_note,
            duplicate,
            warnings,
        });
    }
    pending.raw_content = raw_content;
    Ok(pending)
}

#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct CardDecision {
    pub index: usize,
    pub decision: Decision,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ImportSummary {
    pub import_id: i64,
    pub created: usize,
    pub skipped_duplicate: usize,
    pub skipped_user: usize,
    pub errors: usize,
    pub item_ids: Vec<i64>,
}

fn find_or_create_path(
    tx: &Transaction,
    table: &str,
    domain_id: Option<&str>,
    path: &[String],
) -> AppResult<Option<i64>> {
    let mut parent: Option<i64> = None;
    for name in path {
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > 80
            || crate::domain::profile_rules::has_unsafe_chars(name)
        {
            return Ok(None);
        }
        let norm = normalize(name);
        let found: Option<i64> = tx
            .query_row(
                &format!("SELECT id FROM {table} WHERE parent_id IS ?1 AND norm_name = ?2"),
                params![parent, norm],
                |r| r.get(0),
            )
            .optional()?;
        let id = match found {
            Some(id) => id,
            None if table == "knowledge_topic" => {
                tx.execute(
                    "INSERT INTO knowledge_topic (domain_id, parent_id, name, norm_name) VALUES (?1, ?2, ?3, ?4)",
                    params![domain_id, parent, name, norm],
                )?;
                tx.last_insert_rowid()
            }
            None => {
                tx.execute(
                    "INSERT INTO knowledge_collection (parent_id, name, norm_name) VALUES (?1, ?2, ?3)",
                    params![parent, name, norm],
                )?;
                tx.last_insert_rowid()
            }
        };
        parent = Some(id);
    }
    Ok(parent)
}

fn insert_record(
    tx: &Transaction,
    import_id: i64,
    position: &str,
    raw_text: &str,
    outcome: &str,
    message: &str,
) -> AppResult<i64> {
    tx.execute(
        "INSERT INTO knowledge_import_record (import_id, position, raw_text, outcome, message) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![import_id, position, raw_text, outcome, message],
    )?;
    Ok(tx.last_insert_rowid())
}

/// Writes the confirmed import in one transaction.
pub fn commit(
    conn: &mut Connection,
    pending: &PendingImport,
    decisions: &[CardDecision],
) -> AppResult<ImportSummary> {
    commit_with(conn, pending, decisions, |_, _, _| Ok(()))
}

/// A card of the file with a stable uid and the card it ended up as: created by this import, or
/// the existing exact duplicate that was skipped (`existing = true`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UidLink {
    pub uid: String,
    pub item_id: i64,
    pub existing: bool,
}

/// Like [`commit`], running `after` inside the same transaction, before it is committed.
pub fn commit_with(
    conn: &mut Connection,
    pending: &PendingImport,
    decisions: &[CardDecision],
    after: impl FnOnce(&Transaction, &ImportSummary, &[UidLink]) -> AppResult<()>,
) -> AppResult<ImportSummary> {
    let chosen: HashMap<usize, Decision> =
        decisions.iter().map(|d| (d.index, d.decision)).collect();
    if let Some(bad) = chosen.keys().find(|i| **i >= pending.cards.len()) {
        return Err(AppError::validation(format!(
            "Tarjeta {bad} fuera de rango"
        )));
    }
    let decision = |i: usize, c: &ResolvedCard| {
        chosen
            .get(&i)
            .copied()
            .unwrap_or_else(|| c.default_decision())
    };
    let mut summary = ImportSummary {
        errors: pending.errors.len(),
        ..Default::default()
    };
    for (i, c) in pending.cards.iter().enumerate() {
        match (decision(i, c), &c.duplicate) {
            (Decision::Create, _) => summary.created += 1,
            (Decision::Skip, Some(d)) if d.kind != DuplicateKind::Possible => {
                summary.skipped_duplicate += 1
            }
            (Decision::Skip, _) => summary.skipped_user += 1,
        }
    }

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO knowledge_import (format, file_name, raw_content, summary_json) VALUES (?1, ?2, ?3, ?4)",
        params![
            pending.format.as_str(),
            pending.file_name,
            pending.raw_content,
            serde_json::json!({
                "created": summary.created,
                "skippedDuplicate": summary.skipped_duplicate,
                "skippedUser": summary.skipped_user,
                "errors": summary.errors,
            })
            .to_string()
        ],
    )?;
    let import_id = tx.last_insert_rowid();
    summary.import_id = import_id;
    for (e, raw) in &pending.errors {
        insert_record(&tx, import_id, &e.position, raw, "error", &e.message)?;
    }

    // Custom card types from a JSON file, created only if a created card uses them.
    let mut type_ids: HashMap<usize, i64> = HashMap::new();
    for (i, c) in pending.cards.iter().enumerate() {
        let Some(ti) = c.new_type else { continue };
        if decision(i, c) == Decision::Skip || type_ids.contains_key(&ti) {
            continue;
        }
        let t = &pending.new_types[ti];
        tx.execute(
            "INSERT INTO knowledge_card_type (domain_id, key, label, fields_json, is_builtin) VALUES (?1, ?2, ?3, ?4, 0)",
            params![t.domain_id, t.key, t.label.trim(), serde_json::to_string(&t.fields)?],
        )?;
        type_ids.insert(ti, tx.last_insert_rowid());
    }

    let mut uid_map: HashMap<String, i64> = HashMap::new();
    let mut created: Vec<(i64, &ResolvedCard)> = vec![];
    for (i, c) in pending.cards.iter().enumerate() {
        let pos = &c.raw.position;
        if decision(i, c) == Decision::Skip {
            let (outcome, msg) = match &c.duplicate {
                Some(d) if d.kind != DuplicateKind::Possible => {
                    ("skipped_duplicate", format!("Duplicado de «{}»", d.title))
                }
                _ => ("skipped_user", "Omitida por el usuario".to_string()),
            };
            insert_record(&tx, import_id, pos, &c.raw.raw_text, outcome, &msg)?;
            continue;
        }
        let record_id = insert_record(
            &tx,
            import_id,
            pos,
            &c.raw.raw_text,
            "created",
            &c.warnings.join("; "),
        )?;
        let mut input = c.input.clone();
        if let Some(ti) = c.new_type {
            input.card_type_id = type_ids[&ti];
        }
        for path in &c.raw.topic_paths {
            if let Some(id) =
                find_or_create_path(&tx, "knowledge_topic", Some(&input.domain_id), path)?
            {
                input.topic_ids.push(id);
            }
        }
        for path in &c.raw.collection_paths {
            if let Some(id) = find_or_create_path(&tx, "knowledge_collection", None, path)? {
                input.collection_ids.push(id);
            }
        }
        input.topic_ids.sort_unstable();
        input.topic_ids.dedup();
        input.collection_ids.sort_unstable();
        input.collection_ids.dedup();
        let file_name = pending.file_name.clone();
        let item_id = repo::create_item_tx_with(
            &tx,
            &input,
            ChangeKind::Import,
            Some(record_id),
            |tx, id| {
                if let Some(uid) = c.raw.uid.as_deref().filter(|u| {
                    u.len() <= 64 && u.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
                }) {
                    let taken: bool = tx.query_row(
                        "SELECT EXISTS (SELECT 1 FROM knowledge_item WHERE uid = ?1)",
                        [uid],
                        |r| r.get(0),
                    )?;
                    if !taken {
                        tx.execute(
                            "UPDATE knowledge_item SET uid = ?2 WHERE id = ?1",
                            params![id, uid],
                        )?;
                    }
                }
                for e in &c.raw.evidence {
                    let ev = EvidenceInput {
                        item_id: id,
                        kind: e.kind.clone(),
                        outcome: e.outcome,
                        notes: e.notes.clone(),
                        occurred_at: e.occurred_at.clone(),
                        corrects_id: None,
                    };
                    record_evidence_tx(tx, &ev, "import")?;
                }
                for a in &c.raw.applications {
                    let ap = ApplicationInput {
                        item_id: id,
                        kind: a.kind.clone(),
                        description: a.description.clone(),
                        occurred_on: a.occurred_on.clone(),
                        corrects_id: None,
                    };
                    record_application_tx(tx, &ap)?;
                }
                if c.status != KnowledgeStatus::Captured {
                    let f = current_facts(tx, id)?;
                    let reason = match &c.status_note {
                    Some(_) => format!("Importada de «{file_name}» (estado de origen no respaldado por la evidencia)"),
                    None => format!("Importada de «{file_name}»"),
                };
                    insert_status_change(
                        tx,
                        id,
                        Some(KnowledgeStatus::Captured),
                        c.status,
                        &reason,
                        Some(&f),
                    )?;
                }
                Ok(())
            },
        )?;
        tx.execute(
            "UPDATE knowledge_import_record SET item_id = ?2 WHERE id = ?1",
            params![record_id, item_id],
        )?;
        if let Some(uid) = &c.raw.uid {
            uid_map.insert(uid.clone(), item_id);
        }
        summary.item_ids.push(item_id);
        created.push((item_id, c));
    }

    // Relations between cards (JSON), by stable uid: to cards of the file or already in the library.
    for (id, c) in &created {
        for uid in &c.raw.related_uids {
            let other = match uid_map.get(uid) {
                Some(o) => Some(*o),
                None => tx
                    .query_row("SELECT id FROM knowledge_item WHERE uid = ?1", [uid], |r| {
                        r.get(0)
                    })
                    .optional()?,
            };
            if let Some(o) = other.filter(|o| o != id) {
                let (lo, hi) = if o < *id { (o, *id) } else { (*id, o) };
                tx.execute(
                    "INSERT INTO knowledge_relation (low_id, high_id) VALUES (?1, ?2) ON CONFLICT (low_id, high_id) DO NOTHING",
                    params![lo, hi],
                )?;
            }
        }
    }
    let links: Vec<UidLink> = pending
        .cards
        .iter()
        .filter_map(|c| {
            let uid = c.raw.uid.clone()?;
            if let Some(id) = uid_map.get(&uid) {
                return Some(UidLink {
                    uid,
                    item_id: *id,
                    existing: false,
                });
            }
            match &c.duplicate {
                Some(PreviewDuplicate {
                    kind: DuplicateKind::Exact,
                    item_id: Some(id),
                    ..
                }) => Some(UidLink {
                    uid,
                    item_id: *id,
                    existing: true,
                }),
                _ => None,
            }
        })
        .collect();
    after(&tx, &summary, &links)?;
    tx.commit()?;
    Ok(summary)
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ImportMeta {
    pub id: i64,
    pub format: String,
    pub file_name: String,
    pub imported_at: String,
    pub summary: Value,
}

pub fn list_imports(conn: &Connection) -> AppResult<Vec<ImportMeta>> {
    let rows = conn
        .prepare("SELECT id, format, file_name, imported_at, summary_json FROM knowledge_import ORDER BY id DESC")?
        .query_map([], |r| {
            Ok(ImportMeta { id: r.get(0)?, format: r.get(1)?, file_name: r.get(2)?, imported_at: r.get(3)?, summary: repo::json(r.get(4)?)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ImportRecord {
    pub id: i64,
    pub import_id: i64,
    pub format: String,
    pub file_name: String,
    pub imported_at: String,
    pub position: String,
    pub raw_text: String,
    pub outcome: String,
    pub item_id: Option<i64>,
    pub message: String,
}

pub fn get_import_record(conn: &Connection, id: i64) -> AppResult<ImportRecord> {
    conn.query_row(
        "SELECT r.id, r.import_id, i.format, i.file_name, i.imported_at, r.position, r.raw_text, r.outcome, r.item_id, r.message
         FROM knowledge_import_record r JOIN knowledge_import i ON i.id = r.import_id WHERE r.id = ?1",
        [id],
        |r| {
            Ok(ImportRecord {
                id: r.get(0)?,
                import_id: r.get(1)?,
                format: r.get(2)?,
                file_name: r.get(3)?,
                imported_at: r.get(4)?,
                position: r.get(5)?,
                raw_text: r.get(6)?,
                outcome: r.get(7)?,
                item_id: r.get(8)?,
                message: r.get(9)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("El registro de importación no existe".into()))
}

// ---------- duplicates (manual editor) ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct DuplicateMatch {
    pub item_id: i64,
    pub title: String,
    pub domain_id: String,
    pub card_type_label: String,
    /// Same domain and type (otherwise only the title matches).
    pub exact: bool,
}

pub fn check_duplicates(
    conn: &Connection,
    title: &str,
    domain_id: &str,
    card_type_id: i64,
    exclude_id: Option<i64>,
) -> AppResult<Vec<DuplicateMatch>> {
    let key = duplicate_key(title);
    if key.is_empty() {
        return Ok(vec![]);
    }
    let mut out: Vec<DuplicateMatch> = load_catalog(conn)?
        .items
        .into_iter()
        .filter(|it| Some(it.0) != exclude_id && duplicate_key(&it.1) == key)
        .map(|it| DuplicateMatch {
            exact: it.2 == domain_id && it.3 == card_type_id,
            item_id: it.0,
            title: it.1,
            domain_id: it.2,
            card_type_label: it.4,
        })
        .collect();
    out.sort_by_key(|d| (!d.exact, d.item_id));
    out.truncate(10);
    Ok(out)
}

// ---------- export ----------

fn tree_path(conn: &Connection, table: &str, id: i64) -> AppResult<Vec<String>> {
    let mut names: Vec<String> = conn
        .prepare(&format!(
            "WITH RECURSIVE up(id, parent_id, name, depth) AS (
               SELECT id, parent_id, name, 0 FROM {table} WHERE id = ?1
               UNION ALL SELECT t.id, t.parent_id, t.name, up.depth + 1 FROM {table} t JOIN up ON t.id = up.parent_id
               WHERE up.depth < 64)
             SELECT name FROM up ORDER BY depth DESC"
        ))?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    names.retain(|n| !n.is_empty());
    Ok(names)
}

fn export_ids(conn: &Connection, filter: Option<&SearchQuery>) -> AppResult<Vec<i64>> {
    let Some(q) = filter else {
        return Ok(conn
            .prepare("SELECT id FROM knowledge_item ORDER BY id")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?);
    };
    let mut q = q.clone();
    let mut ids = vec![];
    let mut offset = 0u32;
    loop {
        q.limit = Some(200);
        q.offset = Some(offset);
        let page = knowledge_search::search(conn, &q)?;
        let n = page.items.len();
        ids.extend(page.items.into_iter().map(|h| h.item.id));
        offset += n as u32;
        if n == 0 || i64::from(offset) >= page.total {
            break;
        }
    }
    Ok(ids)
}

/// Builds the JSON export (format `learn-os.knowledge` v1) of all cards or of a search result.
pub fn export_file(conn: &Connection, filter: Option<&SearchQuery>) -> AppResult<ExportFile> {
    let card_types = conn
        .prepare("SELECT domain_id, key, label, fields_json FROM knowledge_card_type WHERE is_builtin = 0 ORDER BY id")?
        .query_map([], |r| Ok(ExportCardType { domain_id: r.get(0)?, key: r.get(1)?, label: r.get(2)?, fields: repo::json(r.get(3)?)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut items = vec![];
    for id in export_ids(conn, filter)? {
        let d = repo::get_item(conn, id)?;
        let subcategory: Option<String> = match d.content.subcategory_option_id {
            Some(o) => conn
                .query_row("SELECT key FROM domain_option WHERE id = ?1", [o], |r| {
                    r.get(0)
                })
                .optional()?,
            None => None,
        };
        let mut content = d.content.clone();
        content.examples.iter_mut().for_each(|e| e.id = None);
        content.questions.iter_mut().for_each(|q| q.id = None);
        content.citations.clear();
        content.related_item_ids.clear();
        content.topic_ids.clear();
        content.collection_ids.clear();
        content.subcategory_option_id = None;
        let related_uids = d
            .related
            .iter()
            .map(|r| {
                conn.query_row(
                    "SELECT uid FROM knowledge_item WHERE id = ?1",
                    [r.id],
                    |x| x.get(0),
                )
            })
            .collect::<Result<Vec<String>, _>>()?;
        let topic_paths = d
            .content
            .topic_ids
            .iter()
            .map(|t| tree_path(conn, "knowledge_topic", *t))
            .collect::<AppResult<Vec<_>>>()?;
        let collection_paths = d
            .content
            .collection_ids
            .iter()
            .map(|t| tree_path(conn, "knowledge_collection", *t))
            .collect::<AppResult<Vec<_>>>()?;
        let versions = conn
            .prepare("SELECT version_no, change_kind, created_at, payload_json FROM knowledge_item_version WHERE item_id = ?1 ORDER BY version_no")?
            .query_map([id], |r| {
                Ok(serde_json::json!({
                    "versionNo": r.get::<_, i64>(0)?,
                    "changeKind": r.get::<_, String>(1)?,
                    "createdAt": r.get::<_, String>(2)?,
                    "payload": repo::json::<Value>(r.get(3)?)?,
                }))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut status_history = repo::list_status_history(conn, id)?;
        status_history.reverse();
        items.push(ExportItem {
            uid: d.uid.clone(),
            domain_id: d.content.domain_id.clone(),
            card_type_key: d.card_type.key.clone(),
            card_type_domain_id: d.card_type.domain_id.clone(),
            subcategory,
            status: d.status.as_str().to_string(),
            created_at: d.created_at.clone(),
            updated_at: d.updated_at.clone(),
            archived_at: d.archived_at.clone(),
            content,
            citations: d
                .citations
                .iter()
                .map(|c| ExportCitation {
                    source: SourceInput {
                        kind: c.source.kind,
                        title: c.source.title.clone(),
                        author: c.source.author.clone(),
                        url: c.source.url.clone(),
                        publisher: c.source.publisher.clone(),
                        published_on: c.source.published_on.clone(),
                        reliability_notes: c.source.reliability_notes.clone(),
                    },
                    page: c.page.clone(),
                    timestamp_seconds: c.timestamp_seconds,
                    excerpt: c.excerpt.clone(),
                    captured_at: c.captured_at.clone(),
                    notes: c.notes.clone(),
                })
                .collect(),
            evidence: d
                .evidence
                .iter()
                .filter(|e| !e.corrected)
                .map(|e| ImportedEvidence {
                    kind: e.kind.clone(),
                    outcome: e.outcome,
                    notes: e.notes.clone(),
                    occurred_at: e.occurred_at.clone(),
                })
                .rev()
                .collect(),
            applications: d
                .applications
                .iter()
                .filter(|a| !a.corrected)
                .map(|a| ImportedApplication {
                    kind: a.kind.clone(),
                    description: a.description.clone(),
                    occurred_on: a.occurred_on.clone(),
                })
                .rev()
                .collect(),
            related_uids,
            topic_paths,
            collection_paths,
            versions,
            status_history: status_history
                .into_iter()
                .map(serde_json::to_value)
                .collect::<Result<_, _>>()?,
        });
    }
    let exported_at: String =
        conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |r| {
            r.get(0)
        })?;
    Ok(ExportFile {
        format: EXPORT_FORMAT.into(),
        version: EXPORT_VERSION,
        exported_at,
        card_types,
        items,
    })
}

#[cfg(test)]
#[path = "knowledge_import_tests.rs"]
mod tests;
