//! Starter pack ("Ruta de inicio"): bundled, versioned content per domain, ordered in modules.
//! Pure: parsing, validation, conversion to the `learn-os.knowledge` import format and the choice
//! of the next module. The pack carries no evidence: imported cards start without it.
use std::collections::{BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::historical_date::HistoricalDate;
use super::knowledge::{
    normalize, ExampleInput, ExampleKind, ItemInput, QuestionInput, QuestionKind, SourceInput,
    SourceKind,
};
use super::knowledge_import::{
    ExportCitation, ExportFile, ExportItem, EXPORT_FORMAT, EXPORT_VERSION,
};

pub const PACK_FORMAT: &str = "learn-os.starter-pack";
pub const PACK_FORMAT_VERSION: u32 = 1;
/// Prefix of the stable uid of every card created from a pack: `starter-<pack>-<card uid>`.
pub const UID_PREFIX: &str = "starter";
/// Root topic of the path. Top-level topic names are unique across domains, so each domain's
/// root is `Ruta de inicio · <Dominio>` (same root for every module of a pack).
pub const ROOT_TOPIC: &str = "Ruta de inicio";

/// Files of the bundled pack, one per domain (compiled into the binary).
pub const BUNDLED: &[(&str, &str)] = &[
    ("english", include_str!("../../starter-pack/english.json")),
    ("history", include_str!("../../starter-pack/history.json")),
    ("rhetoric", include_str!("../../starter-pack/rhetoric.json")),
    ("humor", include_str!("../../starter-pack/humor.json")),
    (
        "core-economics",
        include_str!("../../starter-pack/economics.json"),
    ),
    (
        "core-science",
        include_str!("../../starter-pack/science.json"),
    ),
    (
        "core-philosophy",
        include_str!("../../starter-pack/philosophy.json"),
    ),
    (
        "core-music-production",
        include_str!("../../starter-pack/music-production.json"),
    ),
];

/// Domains learnt by doing: their sessions are workshops of an hour.
const WORKSHOPS: &[&str] = &["core-music-production"];
/// Length of a workshop session.
pub const WORKSHOP_MINUTES: u32 = 60;

pub fn is_workshop(domain_id: &str) -> bool {
    WORKSHOPS.contains(&domain_id)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackFile {
    pub format: String,
    pub version: u32,
    pub pack_id: String,
    pub pack_version: String,
    pub domain_id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    pub modules: Vec<Module>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Module {
    pub key: String,
    pub order: u32,
    pub title: String,
    /// Orientative level (English), never a diagnosis.
    #[serde(default)]
    pub level: Option<String>,
    /// Block of the path the module belongs to: an era in History, a stage elsewhere.
    #[serde(default)]
    pub era: Option<String>,
    #[serde(default)]
    pub description: String,
    /// Keys of the domain's profile options this module is close to (`domain_option.key`).
    #[serde(default)]
    pub affinity: Vec<String>,
    /// Base module: recommended before the rest, whatever the profile says.
    #[serde(default)]
    pub base: bool,
    /// Topic path under the domain, starting at [`ROOT_TOPIC`].
    pub topic_path: Vec<String>,
    /// An hour of learning by doing, outside the app. Every module of the domain has one, or none.
    #[serde(default)]
    pub workshop: Option<Workshop>,
    pub cards: Vec<StarterCard>,
}

/// What is done in a workshop session: a video to watch and a practice to follow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Workshop {
    /// Key of its video in the catalog of documentaries.
    pub video: String,
    pub style: String,
    pub steps: Vec<String>,
    /// What there is when it ends.
    pub result: String,
    /// What to use when a device of the practice is missing.
    #[serde(default)]
    pub alternative: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StarterCard {
    pub uid: String,
    /// Card type key (domain type or generic).
    #[serde(rename = "type")]
    pub card_type: String,
    pub title: String,
    #[serde(default)]
    pub definition: String,
    #[serde(default)]
    pub explanation: String,
    #[serde(default)]
    pub context: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Values of the card type's own fields.
    #[serde(default)]
    pub fields: Map<String, Value>,
    /// History: stored in the type field `date`.
    #[serde(default)]
    pub date: Option<HistoricalDate>,
    #[serde(default)]
    pub examples: Vec<StarterExample>,
    #[serde(default)]
    pub questions: Vec<StarterQuestion>,
    #[serde(default)]
    pub sources: Vec<StarterSource>,
    /// Uids (within the pack) of related cards.
    #[serde(default)]
    pub related: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StarterExample {
    pub text: String,
    #[serde(default)]
    pub translation: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StarterQuestion {
    pub q: String,
    pub a: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StarterSource {
    pub title: String,
    pub url: String,
    #[serde(default = "default_source_kind")]
    pub kind: SourceKind,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub publisher: String,
}

fn default_source_kind() -> SourceKind {
    SourceKind::Website
}

pub fn parse_pack(text: &str) -> Result<PackFile, String> {
    let head: Value = serde_json::from_str(text).map_err(|e| format!("JSON no válido: {e}"))?;
    if head.get("format").and_then(Value::as_str) != Some(PACK_FORMAT) {
        return Err(format!("El archivo no tiene el formato «{PACK_FORMAT}»"));
    }
    match head.get("version").and_then(Value::as_u64) {
        Some(v) if v == u64::from(PACK_FORMAT_VERSION) => {}
        Some(v) => return Err(format!("Versión de paquete no soportada: {v}")),
        None => return Err("Falta la versión del formato".into()),
    }
    serde_json::from_value(head).map_err(|e| format!("Paquete no válido: {e}"))
}

pub fn full_uid(pack_id: &str, uid: &str) -> String {
    format!("{UID_PREFIX}-{pack_id}-{uid}")
}

fn is_key(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Card types that belong to no domain: for facts and ideas that fit none of the domain's own.
pub const GENERIC_TYPES: [&str; 2] = ["note", "idea"];

/// Structural problems of a pack file. `card_types` lists the type keys of the pack's domain
/// and `option_keys` the domain's profile options. Empty result = valid.
pub fn validate(
    pack: &PackFile,
    card_types: &BTreeSet<String>,
    option_keys: &BTreeSet<String>,
) -> Vec<String> {
    let mut out = vec![];
    if pack.format != PACK_FORMAT || pack.version != PACK_FORMAT_VERSION {
        out.push("formato o versión no soportados".into());
    }
    if !is_key(&pack.pack_id) {
        out.push(format!("packId no válido: «{}»", pack.pack_id));
    }
    if pack.modules.is_empty() {
        out.push("el paquete no tiene módulos".into());
    }
    let mut keys = HashSet::new();
    let mut uids = HashSet::new();
    for (n, m) in pack.modules.iter().enumerate() {
        let at = format!("módulo «{}»", m.key);
        if !is_key(&m.key) || !keys.insert(m.key.as_str()) {
            out.push(format!("{at}: clave no válida o repetida"));
        }
        if m.order as usize != n + 1 {
            out.push(format!("{at}: orden {} (se esperaba {})", m.order, n + 1));
        }
        if m.title.trim().is_empty() {
            out.push(format!("{at}: sin título"));
        }
        let root = pack.modules[0].topic_path.first();
        if !m
            .topic_path
            .first()
            .is_some_and(|r| r.starts_with(ROOT_TOPIC))
            || m.topic_path.first() != root
            || m.topic_path.len() < 2
            || m.topic_path.iter().any(|p| p.trim().is_empty())
        {
            out.push(format!(
                "{at}: el tema debe colgar de la misma raíz «{ROOT_TOPIC} · …» y tener un subtema"
            ));
        }
        if let Some(k) = m.affinity.iter().find(|k| !option_keys.contains(*k)) {
            out.push(format!("{at}: afinidad «{k}» no es una opción del dominio"));
        }
        if m.level.as_deref().is_some_and(|l| level_band(l).is_none()) {
            out.push(format!("{at}: nivel orientativo no válido"));
        }
        if m.cards.is_empty() {
            out.push(format!("{at}: sin tarjetas"));
        }
        if m.workshop.is_some() != pack.modules[0].workshop.is_some() {
            out.push(format!("{at}: o todos los módulos son talleres o ninguno"));
        }
        if m.workshop.as_ref().is_some_and(|w| {
            !(4..=6).contains(&w.steps.len())
                || w.steps
                    .iter()
                    .chain([&w.video, &w.style, &w.result])
                    .chain(&w.alternative)
                    .any(|t| t.trim().is_empty())
        }) {
            out.push(format!("{at}: taller incompleto"));
        }
        for c in &m.cards {
            let at = format!("tarjeta «{}»", c.uid);
            let uid = full_uid(&pack.pack_id, &c.uid);
            if !is_key(&c.uid) || uid.len() > 64 || !uids.insert(c.uid.as_str()) {
                out.push(format!("{at}: uid no válido o repetido"));
            }
            if c.title.trim().is_empty() {
                out.push(format!("{at}: sin título"));
            }
            if !card_types.contains(&c.card_type) && !GENERIC_TYPES.contains(&c.card_type.as_str())
            {
                out.push(format!(
                    "{at}: tipo «{}» no existe en el dominio",
                    c.card_type
                ));
            }
            if c.questions.iter().all(|q| q.q.trim().is_empty()) {
                out.push(format!("{at}: sin preguntas de recuperación"));
            }
            if let Some(d) = &c.date {
                for p in d.problems() {
                    out.push(format!("{at}: fecha no válida ({p})"));
                }
            }
            if c.sources
                .iter()
                .any(|s| s.title.trim().is_empty() || !s.url.starts_with("https://"))
            {
                out.push(format!("{at}: fuente sin título o sin URL https"));
            }
        }
    }
    for m in &pack.modules {
        for c in &m.cards {
            for r in &c.related {
                if !uids.contains(r.as_str()) || *r == c.uid {
                    out.push(format!(
                        "tarjeta «{}»: relación con «{r}» desconocida",
                        c.uid
                    ));
                }
            }
        }
    }
    out
}

/// Content quality rules of the `core` pack.
pub fn quality_problems(pack: &PackFile, raw_text: &str) -> Vec<String> {
    let mut out = vec![];
    if raw_text.contains("TODO(verify)") {
        out.push("el paquete contiene TODO(verify)".into());
    }
    let mut titles: HashMap<(String, &str), &str> = HashMap::new();
    let mut expressions: HashMap<(String, String), &str> = HashMap::new();
    for c in pack.modules.iter().flat_map(|m| &m.cards) {
        let at = format!("tarjeta «{}»", c.uid);
        if let Some(other) = titles.insert((normalize(&c.title), &c.card_type), &c.uid) {
            out.push(format!("{at}: mismo título y tipo que «{other}»"));
        }
        let field = |k: &str| c.fields.get(k).and_then(Value::as_str).map(normalize);
        if let (Some(text), Some(meaning)) = (field("english_text"), field("spanish_meaning")) {
            if let Some(other) = expressions.insert((text, meaning), &c.uid) {
                out.push(format!("{at}: enseña la misma expresión que «{other}»"));
            }
        }
        let asked: HashSet<String> = c.questions.iter().map(|q| normalize(&q.q)).collect();
        if asked.len() < c.questions.len() {
            out.push(format!("{at}: pregunta repetida"));
        }
        if c.definition.trim().is_empty() || c.explanation.trim().is_empty() {
            out.push(format!("{at}: falta definición o explicación"));
        }
        if c.examples.iter().all(|e| e.text.trim().is_empty()) {
            out.push(format!("{at}: sin ejemplos"));
        }
        let questions = c
            .questions
            .iter()
            .filter(|q| !q.q.trim().is_empty() && !q.a.trim().is_empty())
            .count();
        if questions < 2 {
            out.push(format!(
                "{at}: {questions} preguntas con respuesta (mínimo 2)"
            ));
        }
        if pack.domain_id == "history" && (c.date.is_none() || c.sources.is_empty()) {
            out.push(format!("{at}: Historia requiere fecha y fuente"));
        }
        // A fact needs a source; a piece of craft advice says that it is one.
        let generic = GENERIC_TYPES.contains(&c.card_type.as_str());
        if generic && c.sources.is_empty() {
            out.push(format!("{at}: un dato requiere fuente"));
        }
        if pack.domain_id == "humor"
            && !generic
            && !c.tags.iter().any(|t| t == "heurística práctica")
        {
            out.push(format!(
                "{at}: Humor debe llevar la etiqueta «heurística práctica»"
            ));
        }
    }
    out
}

fn card_item(pack: &PackFile, module: &Module, c: &StarterCard) -> ExportItem {
    let mut fields = c.fields.clone();
    if let Some(d) = &c.date {
        fields.insert(
            "date".into(),
            serde_json::to_value(d).unwrap_or(Value::Null),
        );
    }
    let content = ItemInput {
        title: c.title.clone(),
        domain_id: pack.domain_id.clone(),
        tags: c.tags.clone(),
        short_definition: c.definition.clone(),
        explanation: c.explanation.clone(),
        context: c.context.clone(),
        notes: c.notes.clone(),
        type_fields: fields,
        examples: c
            .examples
            .iter()
            .map(|e| ExampleInput {
                id: None,
                kind: ExampleKind::Example,
                text: e.text.clone(),
                translation: e.translation.clone(),
            })
            .collect(),
        questions: c
            .questions
            .iter()
            .map(|q| QuestionInput {
                id: None,
                kind: QuestionKind::Question,
                prompt: q.q.clone(),
                answer: q.a.clone(),
            })
            .collect(),
        ..ItemInput::default()
    };
    ExportItem {
        uid: full_uid(&pack.pack_id, &c.uid),
        domain_id: pack.domain_id.clone(),
        card_type_key: c.card_type.clone(),
        card_type_domain_id: (!GENERIC_TYPES.contains(&c.card_type.as_str()))
            .then(|| pack.domain_id.clone()),
        subcategory: None,
        status: "captured".into(),
        created_at: String::new(),
        updated_at: String::new(),
        archived_at: None,
        content,
        citations: c
            .sources
            .iter()
            .map(|s| ExportCitation {
                source: SourceInput {
                    kind: s.kind,
                    title: s.title.clone(),
                    author: s.author.clone(),
                    url: s.url.clone(),
                    publisher: s.publisher.clone(),
                    published_on: String::new(),
                    reliability_notes: String::new(),
                },
                page: String::new(),
                timestamp_seconds: None,
                excerpt: String::new(),
                captured_at: None,
                notes: String::new(),
            })
            .collect(),
        evidence: vec![],
        applications: vec![],
        related_uids: c
            .related
            .iter()
            .map(|r| full_uid(&pack.pack_id, r))
            .collect(),
        topic_paths: vec![module.topic_path.clone()],
        collection_paths: vec![],
        versions: vec![],
        status_history: vec![],
    }
}

/// Converts the chosen modules (all when `module_keys` is empty) into a `learn-os.knowledge` v1
/// file, in path order. Unknown keys are an error.
pub fn to_import_file(pack: &PackFile, module_keys: &[String]) -> Result<ExportFile, String> {
    if let Some(k) = module_keys
        .iter()
        .find(|k| !pack.modules.iter().any(|m| m.key == **k))
    {
        return Err(format!("El módulo «{k}» no existe"));
    }
    let items = pack
        .modules
        .iter()
        .filter(|m| module_keys.is_empty() || module_keys.contains(&m.key))
        .flat_map(|m| m.cards.iter().map(move |c| card_item(pack, m, c)))
        .collect();
    Ok(ExportFile {
        format: EXPORT_FORMAT.into(),
        version: EXPORT_VERSION,
        exported_at: String::new(),
        card_types: vec![],
        items,
    })
}

/// Order of each card in the path: full uid → (module key, module order, card order from 1).
pub fn path_positions(pack: &PackFile) -> HashMap<String, (String, u32, u32)> {
    pack.modules
        .iter()
        .flat_map(|m| {
            m.cards.iter().enumerate().map(move |(i, c)| {
                (
                    full_uid(&pack.pack_id, &c.uid),
                    (m.key.clone(), m.order, i as u32 + 1),
                )
            })
        })
        .collect()
}

/// What the path knows about one module in the user's library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModuleProgress {
    pub imported: bool,
    /// Some card added from the path has been studied.
    pub started: bool,
    /// Linked cards with no evidence yet.
    pub pending_new: u32,
}

/// The parts of the learning profile used to recommend a module.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProfileAffinity {
    /// Option key → (label, importance 1–5) for the options the user selected in this domain.
    pub options: HashMap<String, (String, u8)>,
    /// Current CEFR level declared for the domain (English), e.g. "B1".
    pub current_level: Option<String>,
    /// Target CEFR level declared for the domain (English).
    pub target_level: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    pub index: usize,
    /// in_progress | base | affinity | order
    pub rule: String,
    pub reason: String,
}

const CEFR: [&str; 6] = ["A1", "A2", "B1", "B2", "C1", "C2"];

fn cefr_rank(s: &str) -> Option<u8> {
    let s = s.trim().to_uppercase();
    CEFR.iter().position(|l| *l == s).map(|p| p as u8 + 1)
}

/// Orientative level band of a module: "A2–B1" → (2, 3); "B2" → (4, 4).
pub fn level_band(level: &str) -> Option<(u8, u8)> {
    let parts: Vec<&str> = level.split(['–', '-']).map(str::trim).collect();
    match parts.as_slice() {
        [one] => cefr_rank(one).map(|r| (r, r)),
        [a, b] => Some((cefr_rank(a)?, cefr_rank(b)?)).filter(|(a, b)| a <= b),
        _ => None,
    }
}

impl ProfileAffinity {
    fn current(&self) -> Option<u8> {
        self.current_level.as_deref().and_then(cefr_rank)
    }

    /// The declared current level, from B1, when the target is above it. Below B1 the first
    /// topics are still the way up.
    fn climbing_from(&self) -> Option<u8> {
        let target = self.target_level.as_deref().and_then(cefr_rank)?;
        self.current()
            .filter(|c| self.is_independent() && *c < target)
    }

    pub fn is_climbing(&self) -> bool {
        self.climbing_from().is_some()
    }

    /// Whether the declared level is at least B1: enough to work with whole sentences aloud.
    pub fn is_independent(&self) -> bool {
        self.current() >= cefr_rank("B1")
    }
}

/// English module that ends below the declared level or, with a higher target, that does not go
/// beyond it ("repaso opcional").
pub fn below_level(module: &Module, profile: &ProfileAffinity) -> bool {
    match (
        module.level.as_deref().and_then(level_band),
        profile.current(),
    ) {
        (Some((_, max)), Some(cur)) => max < cur || (profile.is_climbing() && max == cur),
        _ => false,
    }
}

/// Selected profile options this module is close to, most important first: (label, importance).
pub fn matched_options(module: &Module, profile: &ProfileAffinity) -> Vec<(String, u8)> {
    let mut out: Vec<(String, u8)> = module
        .affinity
        .iter()
        .filter_map(|k| profile.options.get(k).cloned())
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

/// Deterministic choice of the next module, by fixed steps (no aggregated score):
/// 1. the first module (path order) already started with cards still without evidence;
/// 2. otherwise, among the modules added but not started (or, if none, those not added) that are
///    not below the English level: base modules in order;
/// 3. then (English) the modules whose band contains the declared level, or else the lowest band left;
/// 4. then the highest importance among the module's matched profile options;
/// 5. then path order.
///
/// With an English target above the current level, the modules that start at the current level or
/// before and go beyond it come first in steps 1 to 3, whether they have been added or not.
pub fn next_module(
    modules: &[Module],
    progress: &[ModuleProgress],
    profile: &ProfileAffinity,
) -> Option<Recommendation> {
    let at = |i: usize| progress.get(i).cloned().unwrap_or_default();
    let pending = |i: &usize| at(*i).imported && at(*i).pending_new > 0;
    let climbing = profile.climbing_from();
    let dropped = |i: usize| climbing.is_some() && below_level(&modules[i], profile);
    if let Some(i) = (0..modules.len()).find(|i| at(*i).started && pending(i) && !dropped(*i)) {
        return Some(Recommendation {
            index: i,
            rule: "in_progress".into(),
            reason: format!(
                "Tema en curso: {} tarjetas pendientes de empezar",
                at(i).pending_new
            ),
        });
    }
    let fits = |keep: &dyn Fn(&usize) -> bool| -> Vec<usize> {
        (0..modules.len())
            .filter(|i| keep(i) && !below_level(&modules[*i], profile))
            .collect()
    };
    let band = |i: &usize| modules[*i].level.as_deref().and_then(level_band);
    let cur = profile.current();
    let at_level = |i: &usize| match (cur, band(i)) {
        (Some(c), Some((lo, hi))) => lo <= c && if climbing.is_some() { c < hi } else { c <= hi },
        _ => false,
    };
    let mut open = fits(&pending);
    if climbing.is_some() {
        let both = fits(&|i| pending(i) || !at(*i).imported);
        if both.iter().any(at_level) {
            open = both;
        }
    }
    if open.is_empty() {
        open = fits(&|i| !at(*i).imported);
    }
    if let Some(i) = open.iter().copied().find(|i| modules[*i].base) {
        return Some(Recommendation {
            index: i,
            rule: "base".into(),
            reason: "Tema base del camino: conviene empezar por aquí.".into(),
        });
    }
    // Level step (English): with a declared level, the modules whose band contains it;
    // otherwise (or if none does) the lowest band left. Modules without a level are always eligible.
    let lowest = open.iter().filter_map(band).map(|b| b.0).min();
    let use_current = open.iter().any(at_level);
    let band_ok = |i: &usize| match band(i) {
        None => true,
        Some(_) if use_current => at_level(i),
        Some(b) => Some(b.0) == lowest,
    };
    let best = open
        .iter()
        .copied()
        .filter(band_ok)
        .map(|i| {
            let top = matched_options(&modules[i], profile)
                .first()
                .map_or(0, |o| o.1);
            // With the same affinity, a topic of the declared level goes before one without level.
            (i, top, at_level(&i))
        })
        .max_by(|a, b| (a.1, a.2).cmp(&(b.1, b.2)).then_with(|| b.0.cmp(&a.0)))?;
    let i = best.0;
    let matched = matched_options(&modules[i], profile);
    let level_note = match (&profile.current_level, &modules[i].level) {
        (Some(cur), Some(l)) => {
            let target = match (&profile.target_level, climbing) {
                (Some(t), Some(_)) => format!(" y tu objetivo, {t}"),
                _ => String::new(),
            };
            format!(" Nivel orientativo {l}; tu nivel declarado es {cur}{target}.")
        }
        _ => String::new(),
    };
    Some(match matched.first() {
        Some((label, imp)) if best.1 > 0 => Recommendation {
            index: i,
            rule: "affinity".into(),
            reason: format!("Afín a tu interés {label} (importancia {imp}).{level_note}"),
        },
        _ => Recommendation {
            index: i,
            rule: "order".into(),
            reason: format!("Siguiente tema del camino.{level_note}"),
        },
    })
}

#[cfg(test)]
#[path = "starter_pack_tests.rs"]
mod tests;
