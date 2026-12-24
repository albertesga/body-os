//! Methodology registry: learning engines, practice methods, assessments, capability dimensions,
//! session templates and research references. The registry is data (seeded by migrations); this
//! module defines its types and the integrity rules every registry must satisfy.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// Engine used by every domain that has no engine of its own (custom domains).
pub const GENERIC_ENGINE: &str = "generic";
/// Content-type wildcard: any card of the domain. Only the generic engine may use it.
pub const ANY_CONTENT: &str = "*";
/// References whose evidence comes from school-age learners: citing methods must say so.
pub const SCHOOL_POPULATION_REFS: [&str; 3] = ["RUITENBURG-2026", "GRAHAM-2026", "OFSTED-2021"];
/// General card fields a method may read; type fields are written `t.<key>`.
pub const GENERAL_FIELDS: [&str; 8] = [
    "title",
    "short_definition",
    "explanation",
    "own_explanation",
    "context",
    "notes",
    "personal_example",
    "real_world_application",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum EvidenceStrength {
    Strong,
    Moderate,
    Limited,
    PracticalHeuristic,
    Experimental,
}

impl EvidenceStrength {
    /// Strengths a method may have without any reference.
    pub fn allows_no_reference(self) -> bool {
        matches!(self, Self::PracticalHeuristic | Self::Experimental)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "ReferenceVerification")]
pub enum Verification {
    Verified,
    MetadataOnly,
    Unverified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "MethodInteraction")]
pub enum Interaction {
    Recall,
    Cloze,
    Choice,
    Ordering,
    Structured,
    MultiResponse,
    Oral,
    Log,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum AssessmentKind {
    SelfRating,
    AutoCheck,
    Rubric,
    ReferenceScales,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct EvidenceReference {
    pub id: String,
    pub authors: String,
    pub year: i64,
    pub title: String,
    pub venue: String,
    pub doi: String,
    pub url: String,
    pub study_type: String,
    pub population: String,
    pub summary: String,
    pub verification: Verification,
    pub verified_on: Option<String>,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ReferenceLink {
    pub reference_id: String,
    pub supports: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct CoreComponent {
    pub key: String,
    pub label: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Technique {
    pub key: String,
    pub label: String,
    pub description: String,
    pub evidence_strength: EvidenceStrength,
    pub evidence_statement: String,
    pub population_limitations: String,
    pub references: Vec<ReferenceLink>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "MethodEngine")]
pub struct Engine {
    pub id: String,
    pub domain_id: Option<String>,
    pub label: String,
    pub description: String,
    pub portfolio_card_types: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "MethodDimension")]
pub struct Dimension {
    pub key: String,
    pub engine_id: String,
    pub label: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Criterion {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "MethodAssessment")]
pub struct Assessment {
    pub key: String,
    pub engine_id: String,
    pub label: String,
    pub kind: AssessmentKind,
    pub description: String,
    pub criteria: Vec<Criterion>,
}

/// A field to fill in a structured exercise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct TaskField {
    pub key: String,
    pub label: String,
    /// `text`, `long_text` or `list`.
    pub kind: String,
}

/// Method parameters (`params_json`). Which ones apply depends on the interaction.
/// Numeric values are product conventions, not evidence-based values.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "learn/")]
pub struct MethodParams {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prompt_field: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answer_field: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub target_field: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model_fields: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<TaskField>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_items: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_items: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_responses: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub item_optional: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeatable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat_after_days: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub require_field: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_examples: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_type: Option<String>,
}

impl MethodParams {
    pub fn parse(v: &Value) -> Result<Self, String> {
        serde_json::from_value(v.clone()).map_err(|e| e.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PracticeMethod {
    pub key: String,
    pub engine_id: String,
    pub label: String,
    pub description: String,
    pub instructions: String,
    pub interaction: Interaction,
    pub content_types: Vec<String>,
    pub techniques: Vec<String>,
    pub dimension_key: String,
    pub assessment_key: String,
    pub review_compatible: bool,
    pub evidence_strength: EvidenceStrength,
    pub evidence_statement: String,
    pub population_limitations: String,
    pub implementation_notes: String,
    pub params: MethodParams,
    pub references: Vec<ReferenceLink>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct TemplateStep {
    pub method: String,
    pub minutes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SessionTemplate {
    pub key: String,
    pub engine_id: String,
    pub label: String,
    pub description: String,
    pub steps: Vec<TemplateStep>,
}

/// The whole registry as stored.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Registry {
    pub components: Vec<CoreComponent>,
    pub techniques: Vec<Technique>,
    pub engines: Vec<Engine>,
    pub dimensions: Vec<Dimension>,
    pub assessments: Vec<Assessment>,
    pub methods: Vec<PracticeMethod>,
    pub templates: Vec<SessionTemplate>,
    pub references: Vec<EvidenceReference>,
}

fn duplicates<'a>(keys: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen = BTreeSet::new();
    keys.filter(|k| !seen.insert(*k)).collect()
}

fn valid_field_ref(f: &str) -> bool {
    GENERAL_FIELDS.contains(&f)
        || f.strip_prefix("t.")
            .is_some_and(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
}

/// Checks the interaction-specific parameters of a method.
pub fn params_problems(interaction: Interaction, p: &MethodParams) -> Vec<String> {
    let mut out = Vec::new();
    let refs = p
        .prompt_field
        .iter()
        .chain(&p.answer_field)
        .chain(&p.target_field)
        .chain(&p.model_fields)
        .chain(p.date_field.iter())
        .chain(p.require_field.iter());
    for f in refs {
        if !valid_field_ref(f) {
            out.push(format!("campo desconocido «{f}»"));
        }
    }
    let field_keys = duplicates(p.fields.iter().map(|f| f.key.as_str()));
    if !field_keys.is_empty() {
        out.push(format!("campos repetidos: {field_keys:?}"));
    }
    if p.fields
        .iter()
        .any(|f| !["text", "long_text", "list"].contains(&f.kind.as_str()))
    {
        out.push("clase de campo no válida".into());
    }
    if let (Some(min), Some(max)) = (p.min_items, p.max_items) {
        if min > max || min == 0 {
            out.push("minItems/maxItems no válidos".into());
        }
    }
    match interaction {
        Interaction::Recall if p.prompt_field.is_empty() || p.answer_field.is_empty() => {
            out.push("recall necesita promptField y answerField".into())
        }
        Interaction::Cloze if p.target_field.is_empty() => {
            out.push("cloze necesita targetField".into())
        }
        Interaction::Choice
            if !matches!(
                p.mode.as_deref(),
                Some("collocation") | Some("item_from_example")
            ) || p.options.unwrap_or(0) < 2 =>
        {
            out.push("choice necesita mode válido y options >= 2".into())
        }
        Interaction::Ordering if p.date_field.is_none() || p.min_items.unwrap_or(0) < 2 => {
            out.push("ordering necesita dateField y minItems >= 2".into())
        }
        Interaction::Structured | Interaction::Log if p.fields.is_empty() => {
            out.push("la tarea necesita campos".into())
        }
        Interaction::MultiResponse if p.min_responses.unwrap_or(0) == 0 => {
            out.push("multi_response necesita minResponses >= 1".into())
        }
        Interaction::Oral if p.seconds.unwrap_or(0) == 0 => {
            out.push("oral necesita seconds > 0".into())
        }
        Interaction::Log if p.card_type.is_none() => out.push("log necesita cardType".into()),
        _ => {}
    }
    if p.repeatable && p.repeat_after_days.is_none() {
        out.push("repeatable necesita repeatAfterDays".into());
    }
    out
}

/// Integrity rules of the registry. `card_types` maps a domain id to the keys of its card types
/// (its own plus the generic ones). Returns a list of human-readable problems (empty = valid).
pub fn validate_registry(
    reg: &Registry,
    card_types: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<String> {
    let mut out = Vec::new();
    for (what, dups) in [
        (
            "técnicas",
            duplicates(reg.techniques.iter().map(|t| t.key.as_str())),
        ),
        (
            "motores",
            duplicates(reg.engines.iter().map(|e| e.id.as_str())),
        ),
        (
            "dimensiones",
            duplicates(reg.dimensions.iter().map(|d| d.key.as_str())),
        ),
        (
            "evaluaciones",
            duplicates(reg.assessments.iter().map(|a| a.key.as_str())),
        ),
        (
            "métodos",
            duplicates(reg.methods.iter().map(|m| m.key.as_str())),
        ),
        (
            "plantillas",
            duplicates(reg.templates.iter().map(|t| t.key.as_str())),
        ),
        (
            "referencias",
            duplicates(reg.references.iter().map(|r| r.id.as_str())),
        ),
    ] {
        if !dups.is_empty() {
            out.push(format!("{what} duplicadas: {dups:?}"));
        }
    }

    let refs: BTreeMap<&str, &EvidenceReference> =
        reg.references.iter().map(|r| (r.id.as_str(), r)).collect();
    let engines: BTreeMap<&str, &Engine> = reg.engines.iter().map(|e| (e.id.as_str(), e)).collect();
    let techniques: BTreeSet<&str> = reg.techniques.iter().map(|t| t.key.as_str()).collect();
    let dims: BTreeMap<&str, &str> = reg
        .dimensions
        .iter()
        .map(|d| (d.key.as_str(), d.engine_id.as_str()))
        .collect();
    let assessments: BTreeMap<&str, &str> = reg
        .assessments
        .iter()
        .map(|a| (a.key.as_str(), a.engine_id.as_str()))
        .collect();
    let methods: BTreeMap<&str, &str> = reg
        .methods
        .iter()
        .map(|m| (m.key.as_str(), m.engine_id.as_str()))
        .collect();
    let same_or_generic = |owner: &str, engine: &str| owner == engine || owner == GENERIC_ENGINE;

    if !engines.contains_key(GENERIC_ENGINE) {
        out.push("falta el motor genérico".into());
    }
    for e in &reg.engines {
        if e.id == GENERIC_ENGINE && e.domain_id.is_some() {
            out.push("el motor genérico no pertenece a un dominio".into());
        }
        for t in &e.portfolio_card_types {
            let known = e
                .domain_id
                .as_ref()
                .and_then(|d| card_types.get(d))
                .is_some_and(|s| s.contains(t));
            if !known {
                out.push(format!("{}: tipo de portafolio desconocido «{t}»", e.id));
            }
        }
    }
    for d in &reg.dimensions {
        if !engines.contains_key(d.engine_id.as_str()) {
            out.push(format!("dimensión {}: motor desconocido", d.key));
        }
    }
    for a in &reg.assessments {
        if !engines.contains_key(a.engine_id.as_str()) {
            out.push(format!("evaluación {}: motor desconocido", a.key));
        }
        if matches!(
            a.kind,
            AssessmentKind::Rubric | AssessmentKind::ReferenceScales
        ) && a.criteria.is_empty()
        {
            out.push(format!("evaluación {}: sin criterios", a.key));
        }
    }
    let check_links = |owner: &str, links: &[ReferenceLink], out: &mut Vec<String>| {
        for l in links {
            if !refs.contains_key(l.reference_id.as_str()) {
                out.push(format!(
                    "{owner}: referencia desconocida {}",
                    l.reference_id
                ));
            }
        }
    };
    for t in &reg.techniques {
        check_links(&t.key, &t.references, &mut out);
        if t.references.is_empty() && !t.evidence_strength.allows_no_reference() {
            out.push(format!("técnica {}: fuerza sin referencias", t.key));
        }
        if t.evidence_statement.trim().is_empty() {
            out.push(format!("técnica {}: falta declaración de evidencia", t.key));
        }
    }

    for m in &reg.methods {
        let who = format!("método {}", m.key);
        let Some(engine) = engines.get(m.engine_id.as_str()) else {
            out.push(format!("{who}: motor desconocido"));
            continue;
        };
        match dims.get(m.dimension_key.as_str()) {
            Some(owner) if same_or_generic(owner, &m.engine_id) => {}
            _ => out.push(format!("{who}: dimensión no válida")),
        }
        match assessments.get(m.assessment_key.as_str()) {
            Some(owner) if same_or_generic(owner, &m.engine_id) => {}
            _ => out.push(format!("{who}: evaluación no válida")),
        }
        if m.techniques.is_empty() {
            out.push(format!("{who}: sin técnicas"));
        }
        for t in &m.techniques {
            if !techniques.contains(t.as_str()) {
                out.push(format!("{who}: técnica desconocida {t}"));
            }
        }
        check_links(&who, &m.references, &mut out);
        if m.evidence_statement.trim().is_empty() {
            out.push(format!("{who}: falta declaración de evidencia"));
        }
        if m.references.is_empty() && !m.evidence_strength.allows_no_reference() {
            out.push(format!(
                "{who}: sin referencias debe ser heurística práctica o experimental"
            ));
        }
        let cites_school = m
            .references
            .iter()
            .any(|l| SCHOOL_POPULATION_REFS.contains(&l.reference_id.as_str()));
        if cites_school && !m.population_limitations.to_lowercase().contains("escolar") {
            out.push(format!("{who}: debe indicar la población escolar"));
        }
        // Content types.
        let wildcard = m.content_types.iter().any(|c| c == ANY_CONTENT);
        if wildcard && m.engine_id != GENERIC_ENGINE {
            out.push(format!("{who}: solo el motor genérico usa «*»"));
        }
        if m.content_types.is_empty() && m.interaction != Interaction::Log {
            out.push(format!("{who}: sin tipos de contenido"));
        }
        if let Some(domain) = &engine.domain_id {
            let known = card_types.get(domain);
            for c in &m.content_types {
                if !known.is_some_and(|s| s.contains(c)) {
                    out.push(format!("{who}: tipo de contenido desconocido «{c}»"));
                }
            }
            if let Some(ct) = &m.params.card_type {
                if !known.is_some_and(|s| s.contains(ct)) {
                    out.push(format!("{who}: cardType desconocido «{ct}»"));
                }
            }
        }
        for p in params_problems(m.interaction, &m.params) {
            out.push(format!("{who}: {p}"));
        }
    }

    for t in &reg.templates {
        if !engines.contains_key(t.engine_id.as_str()) {
            out.push(format!("plantilla {}: motor desconocido", t.key));
        }
        if t.steps.is_empty() {
            out.push(format!("plantilla {}: sin pasos", t.key));
        }
        for s in &t.steps {
            match methods.get(s.method.as_str()) {
                Some(owner) if same_or_generic(owner, &t.engine_id) => {}
                _ => out.push(format!(
                    "plantilla {}: método no válido {}",
                    t.key, s.method
                )),
            }
            if s.minutes <= 0 {
                out.push(format!("plantilla {}: minutos no válidos", t.key));
            }
        }
    }

    for r in &reg.references {
        if r.verification != Verification::Verified && r.summary.chars().any(|c| c.is_ascii_digit())
        {
            out.push(format!(
                "referencia {}: sin verificar no puede mostrar cifras",
                r.id
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference(id: &str) -> EvidenceReference {
        EvidenceReference {
            id: id.into(),
            authors: "A".into(),
            year: 2020,
            title: "T".into(),
            venue: String::new(),
            doi: String::new(),
            url: String::new(),
            study_type: "meta_analysis".into(),
            population: String::new(),
            summary: "Resumen".into(),
            verification: Verification::Verified,
            verified_on: None,
            notes: String::new(),
        }
    }

    fn method(key: &str) -> PracticeMethod {
        PracticeMethod {
            key: key.into(),
            engine_id: "english".into(),
            label: "M".into(),
            description: String::new(),
            instructions: String::new(),
            interaction: Interaction::Recall,
            content_types: vec!["word".into()],
            techniques: vec!["retrieval".into()],
            dimension_key: "en_receptive".into(),
            assessment_key: "self_recall".into(),
            review_compatible: true,
            evidence_strength: EvidenceStrength::Strong,
            evidence_statement: "Evidencia".into(),
            population_limitations: String::new(),
            implementation_notes: String::new(),
            params: MethodParams {
                prompt_field: vec!["title".into()],
                answer_field: vec!["t.spanish_meaning".into()],
                ..Default::default()
            },
            references: vec![ReferenceLink {
                reference_id: "WEBB-2020".into(),
                supports: String::new(),
            }],
        }
    }

    fn registry() -> (Registry, BTreeMap<String, BTreeSet<String>>) {
        let reg = Registry {
            components: vec![],
            techniques: vec![Technique {
                key: "retrieval".into(),
                label: "R".into(),
                description: String::new(),
                evidence_strength: EvidenceStrength::Strong,
                evidence_statement: "x".into(),
                population_limitations: String::new(),
                references: vec![ReferenceLink {
                    reference_id: "WEBB-2020".into(),
                    supports: String::new(),
                }],
            }],
            engines: vec![
                Engine {
                    id: GENERIC_ENGINE.into(),
                    domain_id: None,
                    label: "G".into(),
                    description: String::new(),
                    portfolio_card_types: vec![],
                },
                Engine {
                    id: "english".into(),
                    domain_id: Some("english".into()),
                    label: "E".into(),
                    description: String::new(),
                    portfolio_card_types: vec![],
                },
            ],
            dimensions: vec![Dimension {
                key: "en_receptive".into(),
                engine_id: "english".into(),
                label: "R".into(),
                description: String::new(),
            }],
            assessments: vec![Assessment {
                key: "self_recall".into(),
                engine_id: GENERIC_ENGINE.into(),
                label: "S".into(),
                kind: AssessmentKind::SelfRating,
                description: String::new(),
                criteria: vec![],
            }],
            methods: vec![method("en_meaning_recall")],
            templates: vec![SessionTemplate {
                key: "t".into(),
                engine_id: "english".into(),
                label: "T".into(),
                description: String::new(),
                steps: vec![TemplateStep {
                    method: "en_meaning_recall".into(),
                    minutes: 10,
                }],
            }],
            references: vec![reference("WEBB-2020"), reference("GRAHAM-2026")],
        };
        let mut types = BTreeMap::new();
        types.insert(
            "english".to_string(),
            ["word".to_string()].into_iter().collect(),
        );
        (reg, types)
    }

    #[test]
    fn valid_registry_has_no_problems() {
        let (reg, types) = registry();
        assert_eq!(validate_registry(&reg, &types), Vec::<String>::new());
    }

    #[test]
    fn method_without_reference_must_be_heuristic_or_experimental() {
        let (mut reg, types) = registry();
        reg.methods[0].references.clear();
        let p = validate_registry(&reg, &types);
        assert!(p.iter().any(|s| s.contains("heurística práctica")), "{p:?}");
        reg.methods[0].evidence_strength = EvidenceStrength::PracticalHeuristic;
        assert!(validate_registry(&reg, &types).is_empty());
        reg.methods[0].evidence_statement = "  ".into();
        assert!(!validate_registry(&reg, &types).is_empty());
    }

    #[test]
    fn duplicated_keys_are_reported() {
        let (mut reg, types) = registry();
        reg.methods.push(method("en_meaning_recall"));
        let p = validate_registry(&reg, &types);
        assert!(
            p.iter().any(|s| s.starts_with("métodos duplicadas")),
            "{p:?}"
        );
    }

    #[test]
    fn unknown_content_type_is_reported() {
        let (mut reg, types) = registry();
        reg.methods[0].content_types = vec!["spaceship".into()];
        let p = validate_registry(&reg, &types);
        assert!(p.iter().any(|s| s.contains("«spaceship»")), "{p:?}");
    }

    #[test]
    fn wildcard_is_only_for_generic_engine() {
        let (mut reg, types) = registry();
        reg.methods[0].content_types = vec![ANY_CONTENT.into()];
        let p = validate_registry(&reg, &types);
        assert!(p.iter().any(|s| s.contains("«*»")), "{p:?}");
    }

    #[test]
    fn school_population_must_be_stated() {
        let (mut reg, types) = registry();
        reg.methods[0].references.push(ReferenceLink {
            reference_id: "GRAHAM-2026".into(),
            supports: String::new(),
        });
        assert!(!validate_registry(&reg, &types).is_empty());
        reg.methods[0].population_limitations = "Alumnado escolar".into();
        assert!(validate_registry(&reg, &types).is_empty());
    }

    #[test]
    fn unverified_reference_cannot_show_figures() {
        let (mut reg, types) = registry();
        reg.references[1].verification = Verification::MetadataOnly;
        reg.references[1].summary = "43 estudios".into();
        let p = validate_registry(&reg, &types);
        assert!(p.iter().any(|s| s.contains("cifras")), "{p:?}");
    }

    #[test]
    fn dimension_from_another_engine_is_rejected() {
        let (mut reg, types) = registry();
        reg.dimensions[0].engine_id = "history".into();
        let p = validate_registry(&reg, &types);
        assert!(p.iter().any(|s| s.contains("dimensión no válida")), "{p:?}");
    }

    #[test]
    fn template_with_foreign_method_is_rejected() {
        let (mut reg, types) = registry();
        reg.templates[0].steps[0].method = "nope".into();
        assert!(!validate_registry(&reg, &types).is_empty());
    }

    #[test]
    fn params_are_checked_per_interaction() {
        let p = MethodParams::default();
        assert!(!params_problems(Interaction::Recall, &p).is_empty());
        assert!(!params_problems(Interaction::Ordering, &p).is_empty());
        assert!(!params_problems(Interaction::Oral, &p).is_empty());
        let ok = MethodParams {
            seconds: Some(60),
            ..Default::default()
        };
        assert!(params_problems(Interaction::Oral, &ok).is_empty());
        let bad_field = MethodParams {
            prompt_field: vec!["password".into()],
            answer_field: vec!["title".into()],
            ..Default::default()
        };
        assert!(!params_problems(Interaction::Recall, &bad_field).is_empty());
    }

    #[test]
    fn unknown_params_are_rejected() {
        assert!(MethodParams::parse(&serde_json::json!({"foo": 1})).is_err());
        assert!(MethodParams::parse(&serde_json::json!({"seconds": 60})).is_ok());
    }
}
