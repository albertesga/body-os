//! Methodology registry repository: loads the seeded registry, validates it and serves the view
//! of one domain (its engine, or the generic engine for domains without one).
use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use ts_rs::TS;

use super::knowledge::json;
use crate::domain::methodology::{
    validate_registry, Assessment, CoreComponent, Dimension, Engine, EvidenceReference,
    MethodParams, PracticeMethod, ReferenceLink, Registry, SessionTemplate, Technique, ANY_CONTENT,
    GENERIC_ENGINE,
};
use crate::error::{AppError, AppResult};

fn enum_from<T: serde::de::DeserializeOwned>(s: String) -> rusqlite::Result<T> {
    json(serde_json::Value::String(s).to_string())
}

fn links(
    conn: &Connection,
    table: &str,
    key_col: &str,
) -> AppResult<BTreeMap<String, Vec<ReferenceLink>>> {
    let mut map: BTreeMap<String, Vec<ReferenceLink>> = BTreeMap::new();
    let sql = format!("SELECT {key_col}, reference_id, supports FROM {table} ORDER BY rowid");
    let rows = conn
        .prepare(&sql)?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                ReferenceLink {
                    reference_id: r.get(1)?,
                    supports: r.get(2)?,
                },
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (k, l) in rows {
        map.entry(k).or_default().push(l);
    }
    Ok(map)
}

/// Loads the whole registry as stored (no validation).
pub fn load_registry(conn: &Connection) -> AppResult<Registry> {
    let components = conn
        .prepare("SELECT key, label, description FROM learning_core_component ORDER BY sort_order")?
        .query_map([], |r| {
            Ok(CoreComponent {
                key: r.get(0)?,
                label: r.get(1)?,
                description: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut tech_links = links(conn, "technique_reference", "technique_key")?;
    let techniques = conn
        .prepare(
            "SELECT key, label, description, evidence_strength, evidence_statement, population_limitations
             FROM learning_technique ORDER BY sort_order",
        )?
        .query_map([], |r| {
            Ok(Technique {
                key: r.get(0)?,
                label: r.get(1)?,
                description: r.get(2)?,
                evidence_strength: enum_from(r.get(3)?)?,
                evidence_statement: r.get(4)?,
                population_limitations: r.get(5)?,
                references: vec![],
            })
        })?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|mut t| {
            t.references = tech_links.remove(&t.key).unwrap_or_default();
            t
        })
        .collect();

    let engines = conn
        .prepare(
            "SELECT id, domain_id, label, description, portfolio_card_types_json
             FROM learning_engine ORDER BY sort_order",
        )?
        .query_map([], |r| {
            Ok(Engine {
                id: r.get(0)?,
                domain_id: r.get(1)?,
                label: r.get(2)?,
                description: r.get(3)?,
                portfolio_card_types: json(r.get(4)?)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let dimensions = conn
        .prepare("SELECT key, engine_id, label, description FROM capability_dimension ORDER BY sort_order")?
        .query_map([], |r| {
            Ok(Dimension {
                key: r.get(0)?,
                engine_id: r.get(1)?,
                label: r.get(2)?,
                description: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let assessments = conn
        .prepare(
            "SELECT key, engine_id, label, kind, description, criteria_json
             FROM assessment_method ORDER BY sort_order",
        )?
        .query_map([], |r| {
            Ok(Assessment {
                key: r.get(0)?,
                engine_id: r.get(1)?,
                label: r.get(2)?,
                kind: enum_from(r.get(3)?)?,
                description: r.get(4)?,
                criteria: json(r.get(5)?)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut method_links = links(conn, "method_reference", "method_key")?;
    let raw = conn
        .prepare(
            "SELECT key, engine_id, label, description, instructions, interaction, content_types_json,
                    techniques_json, dimension_key, assessment_key, review_compatible, evidence_strength,
                    evidence_statement, population_limitations, implementation_notes, params_json
             FROM practice_method ORDER BY sort_order",
        )?
        .query_map([], |r| {
            Ok((
                PracticeMethod {
                    key: r.get(0)?,
                    engine_id: r.get(1)?,
                    label: r.get(2)?,
                    description: r.get(3)?,
                    instructions: r.get(4)?,
                    interaction: enum_from(r.get(5)?)?,
                    content_types: json(r.get(6)?)?,
                    techniques: json(r.get(7)?)?,
                    dimension_key: r.get(8)?,
                    assessment_key: r.get(9)?,
                    review_compatible: r.get(10)?,
                    evidence_strength: enum_from(r.get(11)?)?,
                    evidence_statement: r.get(12)?,
                    population_limitations: r.get(13)?,
                    implementation_notes: r.get(14)?,
                    params: MethodParams::default(),
                    references: vec![],
                },
                r.get::<_, String>(15)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut methods = Vec::with_capacity(raw.len());
    for (mut m, params) in raw {
        let v: serde_json::Value = serde_json::from_str(&params)?;
        m.params = MethodParams::parse(&v)
            .map_err(|e| AppError::Internal(format!("params de {}: {e}", m.key)))?;
        m.references = method_links.remove(&m.key).unwrap_or_default();
        methods.push(m);
    }

    let templates = conn
        .prepare(
            "SELECT key, engine_id, label, description, steps_json FROM session_template ORDER BY sort_order",
        )?
        .query_map([], |r| {
            Ok(SessionTemplate {
                key: r.get(0)?,
                engine_id: r.get(1)?,
                label: r.get(2)?,
                description: r.get(3)?,
                steps: json(r.get(4)?)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Registry {
        components,
        techniques,
        engines,
        dimensions,
        assessments,
        methods,
        templates,
        references: list_references(conn)?,
    })
}

pub fn list_references(conn: &Connection) -> AppResult<Vec<EvidenceReference>> {
    let rows = conn
        .prepare(
            "SELECT id, authors, year, title, venue, doi, url, study_type, population, summary,
                    verification, verified_on, notes
             FROM evidence_reference ORDER BY id",
        )?
        .query_map([], |r| {
            Ok(EvidenceReference {
                id: r.get(0)?,
                authors: r.get(1)?,
                year: r.get(2)?,
                title: r.get(3)?,
                venue: r.get(4)?,
                doi: r.get(5)?,
                url: r.get(6)?,
                study_type: r.get(7)?,
                population: r.get(8)?,
                summary: r.get(9)?,
                verification: enum_from(r.get(10)?)?,
                verified_on: r.get(11)?,
                notes: r.get(12)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Card-type keys and labels per domain (own types plus generic ones), active only.
fn card_types(conn: &Connection) -> AppResult<BTreeMap<String, BTreeMap<String, String>>> {
    let domains: Vec<String> = conn
        .prepare("SELECT id FROM learning_domain")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let rows: Vec<(Option<String>, String, String)> = conn
        .prepare("SELECT domain_id, key, label FROM knowledge_card_type WHERE archived_at IS NULL")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut map: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for d in &domains {
        let entry = map.entry(d.clone()).or_default();
        for (dom, key, label) in &rows {
            if dom.is_none() || dom.as_deref() == Some(d) {
                entry.insert(key.clone(), label.clone());
            }
        }
    }
    Ok(map)
}

/// Loads and validates the registry. An invalid registry is an internal error.
pub fn load_valid_registry(conn: &Connection) -> AppResult<Registry> {
    let reg = load_registry(conn)?;
    let types: BTreeMap<String, BTreeSet<String>> = card_types(conn)?
        .into_iter()
        .map(|(d, m)| (d, m.into_keys().collect()))
        .collect();
    let problems = validate_registry(&reg, &types);
    if !problems.is_empty() {
        eprintln!("[learn-os] registro de metodologías no válido: {problems:?}");
        return Err(AppError::Internal(
            "El registro de metodologías no es válido".into(),
        ));
    }
    Ok(reg)
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ContentTypeLabel {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct MethodView {
    #[serde(flatten)]
    pub method: PracticeMethod,
    pub content_type_labels: Vec<ContentTypeLabel>,
}

/// The registry as seen from one domain.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct DomainRegistry {
    pub domain_id: String,
    pub engine: Engine,
    pub is_generic: bool,
    pub components: Vec<CoreComponent>,
    pub techniques: Vec<Technique>,
    /// Methods of the domain's engine.
    pub methods: Vec<MethodView>,
    /// Methods of the shared generic engine (empty when the domain already uses it).
    pub core_methods: Vec<MethodView>,
    pub templates: Vec<SessionTemplate>,
    pub assessments: Vec<Assessment>,
    pub dimensions: Vec<Dimension>,
    /// References cited by the techniques and methods above.
    pub references: Vec<EvidenceReference>,
}

pub fn engine_for_domain(reg: &Registry, domain_id: &str) -> AppResult<Engine> {
    reg.engines
        .iter()
        .find(|e| e.domain_id.as_deref() == Some(domain_id))
        .or_else(|| reg.engines.iter().find(|e| e.id == GENERIC_ENGINE))
        .cloned()
        .ok_or_else(|| AppError::Internal("falta el motor genérico".into()))
}

pub fn ensure_domain(conn: &Connection, domain_id: &str) -> AppResult<()> {
    conn.query_row(
        "SELECT 1 FROM learning_domain WHERE id = ?1",
        [domain_id],
        |_| Ok(()),
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("El dominio no existe".into()))
}

pub fn registry_for_domain(conn: &Connection, domain_id: &str) -> AppResult<DomainRegistry> {
    ensure_domain(conn, domain_id)?;
    let reg = load_valid_registry(conn)?;
    let labels = card_types(conn)?.remove(domain_id).unwrap_or_default();
    let engine = engine_for_domain(&reg, domain_id)?;
    let is_generic = engine.id == GENERIC_ENGINE;
    let view = |m: &PracticeMethod| MethodView {
        content_type_labels: m
            .content_types
            .iter()
            .map(|k| ContentTypeLabel {
                key: k.clone(),
                label: if k == ANY_CONTENT {
                    "Cualquier tarjeta".into()
                } else {
                    labels.get(k).cloned().unwrap_or_else(|| k.clone())
                },
            })
            .collect(),
        method: m.clone(),
    };
    let methods: Vec<MethodView> = reg
        .methods
        .iter()
        .filter(|m| m.engine_id == engine.id)
        .map(view)
        .collect();
    let core_methods: Vec<MethodView> = if is_generic {
        vec![]
    } else {
        reg.methods
            .iter()
            .filter(|m| m.engine_id == GENERIC_ENGINE)
            .map(view)
            .collect()
    };
    let in_scope = |owner: &str| owner == engine.id || owner == GENERIC_ENGINE;
    let mut cited: BTreeSet<String> = BTreeSet::new();
    for l in methods
        .iter()
        .chain(&core_methods)
        .flat_map(|m| &m.method.references)
        .chain(reg.techniques.iter().flat_map(|t| &t.references))
    {
        cited.insert(l.reference_id.clone());
    }
    Ok(DomainRegistry {
        domain_id: domain_id.to_string(),
        is_generic,
        components: reg.components.clone(),
        techniques: reg.techniques.clone(),
        methods,
        core_methods,
        templates: reg
            .templates
            .iter()
            .filter(|t| in_scope(&t.engine_id))
            .cloned()
            .collect(),
        assessments: reg
            .assessments
            .iter()
            .filter(|a| in_scope(&a.engine_id))
            .cloned()
            .collect(),
        dimensions: reg
            .dimensions
            .iter()
            .filter(|d| in_scope(&d.engine_id))
            .cloned()
            .collect(),
        references: reg
            .references
            .into_iter()
            .filter(|r| cited.contains(&r.id))
            .collect(),
        engine,
    })
}

#[cfg(test)]
#[path = "methodology_tests.rs"]
mod tests;
