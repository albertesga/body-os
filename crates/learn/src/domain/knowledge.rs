//! Knowledge cards: types, card-type field definitions and deterministic validation.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::historical_date::HistoricalDate;
use super::profile_rules::has_unsafe_chars;
use crate::error::Issue;

pub const TITLE_MAX: usize = 300;
pub const TEXT_MAX: usize = 20_000;
pub const SHORT_TEXT_MAX: usize = 1_000;
pub const LIST_MAX: usize = 100;
pub const TAGS_MAX: usize = 30;
pub const TAG_MAX: usize = 50;
pub const FIELDS_MAX: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum FieldKind {
    Text,
    LongText,
    List,
    Url,
    HistoricalDate,
    Rating,
    Choice,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct FieldDef {
    pub key: String,
    pub label: String,
    pub kind: FieldKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// A retired field is hidden from the editor but its stored values are kept.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct CardType {
    pub id: i64,
    /// `None` = available in every domain.
    pub domain_id: Option<String>,
    pub key: String,
    pub label: String,
    pub fields: Vec<FieldDef>,
    pub is_builtin: bool,
    pub archived: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum KnowledgeStatus {
    Captured,
    NeedsOrganization,
    Understanding,
    Practiced,
    Retrieved,
    Applied,
    Consolidating,
    Consolidated,
}

impl KnowledgeStatus {
    pub const ALL: [KnowledgeStatus; 8] = [
        Self::Captured,
        Self::NeedsOrganization,
        Self::Understanding,
        Self::Practiced,
        Self::Retrieved,
        Self::Applied,
        Self::Consolidating,
        Self::Consolidated,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Captured => "captured",
            Self::NeedsOrganization => "needs_organization",
            Self::Understanding => "understanding",
            Self::Practiced => "practiced",
            Self::Retrieved => "retrieved",
            Self::Applied => "applied",
            Self::Consolidating => "consolidating",
            Self::Consolidated => "consolidated",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.as_str() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Captured => "Capturado",
            Self::NeedsOrganization => "Necesita organización",
            Self::Understanding => "En comprensión",
            Self::Practiced => "Practicado",
            Self::Retrieved => "Recuperado",
            Self::Applied => "Aplicado",
            Self::Consolidating => "Consolidando",
            Self::Consolidated => "Consolidado",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum ExampleKind {
    Example,
    Counterexample,
    Sentence,
    Own,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum QuestionKind {
    Question,
    PracticeTask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum SourceKind {
    Book,
    Video,
    Article,
    Website,
    Podcast,
    Course,
    Conversation,
    Personal,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ExampleInput {
    #[serde(default)]
    pub id: Option<i64>,
    pub kind: ExampleKind,
    pub text: String,
    #[serde(default)]
    pub translation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct QuestionInput {
    #[serde(default)]
    pub id: Option<i64>,
    pub kind: QuestionKind,
    pub prompt: String,
    #[serde(default)]
    pub answer: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SourceInput {
    pub kind: SourceKind,
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub publisher: String,
    #[serde(default)]
    pub published_on: String,
    #[serde(default)]
    pub reliability_notes: String,
}

/// A citation either keeps an existing one (`id`), or links an existing source (`source_id`)
/// or a new source (`new_source`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct CitationInput {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub source_id: Option<i64>,
    #[serde(default)]
    pub new_source: Option<SourceInput>,
    #[serde(default)]
    pub page: String,
    #[serde(default)]
    pub timestamp_seconds: Option<i64>,
    #[serde(default)]
    pub excerpt: String,
    #[serde(default)]
    pub captured_at: Option<String>,
    #[serde(default)]
    pub notes: String,
    /// Optional excerpt of the same source this link points to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excerpt_id: Option<i64>,
    /// Optional video timestamp of the same source this link points to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp_id: Option<i64>,
}

/// Everything the user edits on a card. Also the payload stored in each version snapshot.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "learn/")]
pub struct ItemInput {
    pub title: String,
    pub domain_id: String,
    pub card_type_id: i64,
    pub subcategory_option_id: Option<i64>,
    pub tags: Vec<String>,
    pub short_definition: String,
    pub explanation: String,
    pub own_explanation: String,
    pub context: String,
    pub notes: String,
    pub related_concepts: Vec<String>,
    pub type_fields: Map<String, Value>,
    pub personal_example: String,
    pub real_world_application: String,
    pub writing_application: String,
    pub speaking_application: String,
    pub related_skills: Vec<String>,
    pub difficulty: Option<i64>,
    pub confidence: Option<i64>,
    pub next_review_at: Option<String>,
    pub examples: Vec<ExampleInput>,
    pub questions: Vec<QuestionInput>,
    pub citations: Vec<CitationInput>,
    pub related_item_ids: Vec<i64>,
    pub topic_ids: Vec<i64>,
    pub collection_ids: Vec<i64>,
}

/// Normalized form used for case- and accent-insensitive comparisons (tags, names, duplicates).
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for ch in s.trim().chars().flat_map(char::to_lowercase) {
        let mapped = match ch {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        };
        if mapped.is_whitespace() {
            space = true;
        } else {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(mapped);
        }
    }
    out
}

/// Accepts `YYYY-MM-DD` or an RFC 3339 UTC timestamp (`YYYY-MM-DDTHH:MM:SS[.fff]Z`).
pub fn is_iso_date_or_datetime(s: &str) -> bool {
    let b = s.as_bytes();
    let digits =
        |r: std::ops::Range<usize>| r.clone().all(|i| b.get(i).is_some_and(u8::is_ascii_digit));
    if b.len() < 10
        || !digits(0..4)
        || b[4] != b'-'
        || !digits(5..7)
        || b[7] != b'-'
        || !digits(8..10)
    {
        return false;
    }
    let month: u32 = s[5..7].parse().unwrap_or(0);
    let day: u32 = s[8..10].parse().unwrap_or(0);
    let year: i32 = s[0..4].parse().unwrap_or(0);
    if !(1..=12).contains(&month)
        || day == 0
        || day > super::historical_date::days_in_month(year, month as u8) as u32
    {
        return false;
    }
    if b.len() == 10 {
        return true;
    }
    b.len() >= 20
        && b[10] == b'T'
        && digits(11..13)
        && b[13] == b':'
        && digits(14..16)
        && b[16] == b':'
        && digits(17..19)
        && s.ends_with('Z')
        && (b.len() == 20 || (b[19] == b'.' && digits(20..b.len() - 1)))
}

#[derive(Default)]
pub(crate) struct Checker {
    pub(crate) issues: Vec<Issue>,
}

impl Checker {
    pub(crate) fn err(&mut self, path: impl Into<String>, msg: impl Into<String>) {
        self.issues.push(Issue::new(path, msg));
    }

    pub(crate) fn text(&mut self, path: &str, label: &str, value: &str, max: usize) {
        if value.chars().count() > max {
            self.err(path, format!("{label}: máximo {max} caracteres"));
        } else if has_unsafe_chars(value) {
            self.err(path, format!("{label}: contiene caracteres no permitidos"));
        }
    }

    pub(crate) fn list(&mut self, path: &str, label: &str, values: &[String]) {
        if values.len() > LIST_MAX {
            self.err(path, format!("{label}: máximo {LIST_MAX} elementos"));
        }
        for (i, v) in values.iter().enumerate() {
            self.text(&format!("{path}.{i}"), label, v, SHORT_TEXT_MAX);
        }
    }

    fn scale(&mut self, path: &str, label: &str, value: Option<i64>) {
        if let Some(v) = value {
            if !(1..=5).contains(&v) {
                self.err(path, format!("{label} debe estar entre 1 y 5"));
            }
        }
    }
}

/// Context the validator needs from the database.
pub struct ItemContext<'a> {
    pub card_type: &'a CardType,
    pub domain_exists: bool,
    /// `Some(true)` if the subcategory belongs to the item's domain.
    pub subcategory_in_domain: Option<bool>,
}

/// Validates a card against its type. Returns all problems found.
pub fn validate_item(input: &ItemInput, ctx: &ItemContext) -> Vec<Issue> {
    let mut c = Checker::default();
    let title = input.title.trim();
    if title.is_empty() {
        c.err("title", "El título es obligatorio");
    } else {
        c.text("title", "Título", title, TITLE_MAX);
    }
    if !ctx.domain_exists {
        c.err("domainId", "El dominio no existe");
    }
    if let Some(dom) = &ctx.card_type.domain_id {
        if *dom != input.domain_id {
            c.err(
                "cardTypeId",
                "El tipo de tarjeta no pertenece a este dominio",
            );
        }
    }
    if ctx.subcategory_in_domain == Some(false) {
        c.err(
            "subcategoryOptionId",
            "La subcategoría no pertenece al dominio",
        );
    }
    for (path, label, v) in [
        (
            "shortDefinition",
            "Definición breve",
            &input.short_definition,
        ),
        ("explanation", "Explicación", &input.explanation),
        (
            "ownExplanation",
            "Explicación propia",
            &input.own_explanation,
        ),
        ("context", "Contexto", &input.context),
        ("notes", "Notas", &input.notes),
        (
            "personalExample",
            "Ejemplo personal",
            &input.personal_example,
        ),
        (
            "realWorldApplication",
            "Aplicación real",
            &input.real_world_application,
        ),
        (
            "writingApplication",
            "Aplicación en escritura",
            &input.writing_application,
        ),
        (
            "speakingApplication",
            "Aplicación en conversación",
            &input.speaking_application,
        ),
    ] {
        c.text(path, label, v, TEXT_MAX);
    }
    c.list(
        "relatedConcepts",
        "Conceptos relacionados",
        &input.related_concepts,
    );
    c.list(
        "relatedSkills",
        "Habilidades relacionadas",
        &input.related_skills,
    );
    c.scale("difficulty", "La dificultad", input.difficulty);
    c.scale("confidence", "La confianza", input.confidence);
    if let Some(d) = &input.next_review_at {
        if !is_iso_date_or_datetime(d) {
            c.err("nextReviewAt", "Fecha de próximo repaso no válida");
        }
    }

    if input.tags.len() > TAGS_MAX {
        c.err("tags", format!("Máximo {TAGS_MAX} etiquetas"));
    }
    for (i, t) in input.tags.iter().enumerate() {
        let t = t.trim();
        if t.is_empty() || t.chars().count() > TAG_MAX {
            c.err(
                format!("tags.{i}"),
                format!("Cada etiqueta debe tener entre 1 y {TAG_MAX} caracteres"),
            );
        } else if has_unsafe_chars(t) {
            c.err(format!("tags.{i}"), "Etiqueta con caracteres no permitidos");
        }
    }

    if input.examples.len() > LIST_MAX {
        c.err("examples", format!("Máximo {LIST_MAX} ejemplos"));
    }
    for (i, e) in input.examples.iter().enumerate() {
        if e.text.trim().is_empty() {
            c.err(
                format!("examples.{i}.text"),
                "El ejemplo no puede estar vacío",
            );
        }
        c.text(&format!("examples.{i}.text"), "Ejemplo", &e.text, TEXT_MAX);
        c.text(
            &format!("examples.{i}.translation"),
            "Traducción",
            &e.translation,
            TEXT_MAX,
        );
    }
    if input.questions.len() > LIST_MAX {
        c.err("questions", format!("Máximo {LIST_MAX} preguntas"));
    }
    for (i, q) in input.questions.iter().enumerate() {
        if q.prompt.trim().is_empty() {
            c.err(
                format!("questions.{i}.prompt"),
                "La pregunta no puede estar vacía",
            );
        }
        c.text(
            &format!("questions.{i}.prompt"),
            "Pregunta",
            &q.prompt,
            TEXT_MAX,
        );
        c.text(
            &format!("questions.{i}.answer"),
            "Respuesta",
            &q.answer,
            TEXT_MAX,
        );
    }
    for (field, label, n) in [
        ("citations", "fuentes", input.citations.len()),
        (
            "relatedItemIds",
            "tarjetas relacionadas",
            input.related_item_ids.len(),
        ),
        ("topicIds", "temas", input.topic_ids.len()),
        ("collectionIds", "colecciones", input.collection_ids.len()),
    ] {
        if n > LIST_MAX {
            c.err(field, format!("Máximo {LIST_MAX} {label}"));
        }
    }
    for (i, cit) in input.citations.iter().enumerate() {
        validate_citation(&mut c, &format!("citations.{i}"), cit);
    }
    validate_type_fields(&mut c, &input.type_fields, ctx.card_type);
    c.issues
}

fn validate_citation(c: &mut Checker, path: &str, cit: &CitationInput) {
    if cit.id.is_none() && cit.source_id.is_none() && cit.new_source.is_none() {
        c.err(format!("{path}.source"), "Indica una fuente");
    }
    if let Some(s) = &cit.new_source {
        validate_source(c, &format!("{path}.newSource"), s);
    }
    c.text(&format!("{path}.page"), "Página", &cit.page, 50);
    c.text(
        &format!("{path}.excerpt"),
        "Fragmento",
        &cit.excerpt,
        TEXT_MAX,
    );
    c.text(&format!("{path}.notes"), "Notas", &cit.notes, TEXT_MAX);
    if let Some(t) = cit.timestamp_seconds {
        if !(0..=1_000_000).contains(&t) {
            c.err(
                format!("{path}.timestampSeconds"),
                "Marca de tiempo no válida",
            );
        }
    }
    if let Some(d) = &cit.captured_at {
        if !is_iso_date_or_datetime(d) {
            c.err(format!("{path}.capturedAt"), "Fecha de captura no válida");
        }
    }
}

pub fn source_issues(path: &str, s: &SourceInput) -> Vec<Issue> {
    let mut c = Checker::default();
    validate_source(&mut c, path, s);
    c.issues
}

pub(crate) fn validate_source(c: &mut Checker, path: &str, s: &SourceInput) {
    if s.title.trim().is_empty() {
        c.err(format!("{path}.title"), "La fuente necesita un título");
    }
    c.text(
        &format!("{path}.title"),
        "Título de la fuente",
        &s.title,
        TITLE_MAX,
    );
    c.text(
        &format!("{path}.author"),
        "Autor",
        &s.author,
        SHORT_TEXT_MAX,
    );
    c.text(
        &format!("{path}.publisher"),
        "Editorial o canal",
        &s.publisher,
        SHORT_TEXT_MAX,
    );
    c.text(
        &format!("{path}.publishedOn"),
        "Fecha de publicación",
        &s.published_on,
        50,
    );
    c.text(
        &format!("{path}.reliabilityNotes"),
        "Notas de fiabilidad",
        &s.reliability_notes,
        TEXT_MAX,
    );
    if !s.url.is_empty() && !is_web_url(&s.url) {
        c.err(
            format!("{path}.url"),
            "La URL debe empezar por http:// o https://",
        );
    }
    c.text(&format!("{path}.url"), "URL", &s.url, 2_000);
}

pub fn is_web_url(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://"))
        && s.len() > 8
        && !s.chars().any(char::is_whitespace)
}

fn validate_type_fields(c: &mut Checker, values: &Map<String, Value>, ty: &CardType) {
    for (key, value) in values {
        let path = format!("typeFields.{key}");
        let Some(def) = ty.fields.iter().find(|f| f.key == *key) else {
            c.err(
                path,
                format!("El campo «{key}» no existe en el tipo «{}»", ty.label),
            );
            continue;
        };
        if value.is_null() {
            continue;
        }
        let label = def.label.as_str();
        match def.kind {
            FieldKind::Text | FieldKind::LongText | FieldKind::Url => match value.as_str() {
                Some(s) => {
                    let max = if def.kind == FieldKind::LongText {
                        TEXT_MAX
                    } else {
                        2_000
                    };
                    c.text(&path, label, s, max);
                    if def.kind == FieldKind::Url && !s.is_empty() && !is_web_url(s) {
                        c.err(
                            &path,
                            format!("{label}: la URL debe empezar por http:// o https://"),
                        );
                    }
                }
                None => c.err(&path, format!("{label}: debe ser texto")),
            },
            FieldKind::List => match value.as_array() {
                Some(arr) if arr.iter().all(Value::is_string) => {
                    let items: Vec<String> = arr
                        .iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect();
                    c.list(&path, label, &items);
                }
                _ => c.err(&path, format!("{label}: debe ser una lista de textos")),
            },
            FieldKind::Rating => match value.as_i64() {
                Some(v) if (1..=5).contains(&v) => {}
                _ => c.err(&path, format!("{label}: debe estar entre 1 y 5")),
            },
            FieldKind::Choice => match value.as_str() {
                Some("") => {}
                Some(s) if def.options.iter().any(|o| o == s) => {}
                _ => c.err(&path, format!("{label}: valor no permitido")),
            },
            FieldKind::HistoricalDate => {
                match serde_json::from_value::<HistoricalDate>(value.clone()) {
                    Ok(d) => {
                        for msg in d.problems() {
                            c.err(&path, format!("{label}: {msg}"));
                        }
                    }
                    Err(_) => c.err(
                        &path,
                        format!("{label}: fecha histórica con formato no válido"),
                    ),
                }
            }
        }
    }
}

/// Input to create or edit a custom card type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct CardTypeInput {
    #[serde(default)]
    pub domain_id: Option<String>,
    pub label: String,
    #[serde(default)]
    pub fields: Vec<FieldDef>,
}

/// Validates a custom card type. On edit (`previous`), fields can be added, relabeled or retired,
/// but never removed or change kind, so stored values stay interpretable.
pub fn validate_card_type(input: &CardTypeInput, previous: Option<&CardType>) -> Vec<Issue> {
    let mut c = Checker::default();
    let label = input.label.trim();
    if label.is_empty() || label.chars().count() > 60 {
        c.err(
            "label",
            "El nombre del tipo debe tener entre 1 y 60 caracteres",
        );
    } else if has_unsafe_chars(label) {
        c.err("label", "El nombre contiene caracteres no permitidos");
    }
    if input.fields.len() > FIELDS_MAX {
        c.err("fields", format!("Máximo {FIELDS_MAX} campos"));
    }
    let mut seen_keys = std::collections::HashSet::new();
    let mut seen_labels = std::collections::HashSet::new();
    for (i, f) in input.fields.iter().enumerate() {
        let path = format!("fields.{i}");
        if f.label.trim().is_empty() || f.label.chars().count() > 60 || has_unsafe_chars(&f.label) {
            c.err(
                format!("{path}.label"),
                "Cada campo necesita un nombre de 1 a 60 caracteres",
            );
        }
        if f.key.is_empty()
            || f.key.len() > 60
            || !f
                .key
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
        {
            c.err(format!("{path}.key"), "Clave de campo no válida");
        }
        if !seen_keys.insert(f.key.clone()) {
            c.err(format!("{path}.key"), "Clave de campo repetida");
        }
        if !f.archived && !seen_labels.insert(normalize(&f.label)) {
            c.err(
                format!("{path}.label"),
                format!("Campo repetido: «{}»", f.label.trim()),
            );
        }
        if f.kind == FieldKind::Choice
            && (f.options.is_empty() || f.options.iter().any(|o| o.trim().is_empty()))
        {
            c.err(
                format!("{path}.options"),
                "Un campo de opciones necesita opciones no vacías",
            );
        }
    }
    if let Some(prev) = previous {
        if prev.is_builtin {
            c.err("id", "Los tipos iniciales no se pueden editar");
        }
        if prev.domain_id != input.domain_id {
            c.err(
                "domainId",
                "No se puede cambiar el dominio de un tipo existente",
            );
        }
        for old in &prev.fields {
            match input.fields.iter().find(|f| f.key == old.key) {
                None => c.err(
                    "fields",
                    format!("El campo «{}» no se puede quitar: retíralo", old.label),
                ),
                Some(f) if f.kind != old.kind => c.err(
                    "fields",
                    format!("El campo «{}» no puede cambiar de clase", old.label),
                ),
                _ => {}
            }
        }
    }
    c.issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn english_type() -> CardType {
        CardType {
            id: 5,
            domain_id: Some("english".into()),
            key: "phrasal_verb".into(),
            label: "Phrasal verb".into(),
            fields: vec![
                FieldDef {
                    key: "spanish_meaning".into(),
                    label: "Significado".into(),
                    kind: FieldKind::Text,
                    options: vec![],
                    archived: false,
                },
                FieldDef {
                    key: "register".into(),
                    label: "Registro".into(),
                    kind: FieldKind::Choice,
                    options: vec!["formal".into(), "informal".into()],
                    archived: false,
                },
                FieldDef {
                    key: "collocations".into(),
                    label: "Colocaciones".into(),
                    kind: FieldKind::List,
                    options: vec![],
                    archived: false,
                },
                FieldDef {
                    key: "old".into(),
                    label: "Retirado".into(),
                    kind: FieldKind::LongText,
                    options: vec![],
                    archived: true,
                },
            ],
            is_builtin: true,
            archived: false,
        }
    }

    fn history_type() -> CardType {
        CardType {
            id: 20,
            domain_id: Some("history".into()),
            key: "event".into(),
            label: "Acontecimiento".into(),
            fields: vec![
                FieldDef {
                    key: "date".into(),
                    label: "Fecha".into(),
                    kind: FieldKind::HistoricalDate,
                    options: vec![],
                    archived: false,
                },
                FieldDef {
                    key: "rating".into(),
                    label: "Valoración".into(),
                    kind: FieldKind::Rating,
                    options: vec![],
                    archived: false,
                },
            ],
            is_builtin: true,
            archived: false,
        }
    }

    fn ctx(ty: &CardType) -> ItemContext<'_> {
        ItemContext {
            card_type: ty,
            domain_exists: true,
            subcategory_in_domain: None,
        }
    }

    fn base(domain: &str) -> ItemInput {
        ItemInput {
            title: "Break the ice".into(),
            domain_id: domain.into(),
            card_type_id: 5,
            ..Default::default()
        }
    }

    fn paths(issues: &[Issue]) -> Vec<String> {
        issues.iter().map(|i| i.path.clone()).collect()
    }

    #[test]
    fn minimal_card_is_valid() {
        let ty = english_type();
        assert!(validate_item(&base("english"), &ctx(&ty)).is_empty());
    }

    #[test]
    fn title_required_and_ranges_checked() {
        let ty = english_type();
        let mut i = base("english");
        i.title = "   ".into();
        i.difficulty = Some(7);
        i.confidence = Some(0);
        let p = paths(&validate_item(&i, &ctx(&ty)));
        assert!(p.contains(&"title".to_string()));
        assert!(p.contains(&"difficulty".to_string()));
        assert!(p.contains(&"confidence".to_string()));
    }

    #[test]
    fn type_must_match_domain() {
        let ty = english_type();
        let p = paths(&validate_item(&base("history"), &ctx(&ty)));
        assert_eq!(p, vec!["cardTypeId"]);
    }

    #[test]
    fn choice_list_and_unknown_fields_are_checked() {
        let ty = english_type();
        let mut i = base("english");
        i.type_fields = json!({
            "spanish_meaning": "romper el hielo",
            "register": "slang",
            "collocations": ["ice-breaker", 3],
            "nope": "x"
        })
        .as_object()
        .unwrap()
        .clone();
        let p = paths(&validate_item(&i, &ctx(&ty)));
        assert!(p.contains(&"typeFields.register".to_string()));
        assert!(p.contains(&"typeFields.collocations".to_string()));
        assert!(p.contains(&"typeFields.nope".to_string()));
        assert!(!p.contains(&"typeFields.spanish_meaning".to_string()));
    }

    #[test]
    fn retired_field_values_are_kept_valid() {
        let ty = english_type();
        let mut i = base("english");
        i.type_fields.insert("old".into(), json!("valor anterior"));
        i.type_fields.insert("register".into(), json!("informal"));
        assert!(validate_item(&i, &ctx(&ty)).is_empty());
    }

    #[test]
    fn historical_date_and_rating_validated() {
        let ty = history_type();
        let mut i = base("history");
        i.card_type_id = 20;
        i.type_fields.insert(
            "date".into(),
            json!({"start": {"year": -490}, "precision": "year", "certainty": "approximate"}),
        );
        i.type_fields.insert("rating".into(), json!(4));
        assert!(validate_item(&i, &ctx(&ty)).is_empty());
        i.type_fields.insert(
            "date".into(),
            json!({"start": {"year": 1460}, "end": {"year": 1450}, "precision": "year", "certainty": "disputed"}),
        );
        i.type_fields.insert("rating".into(), json!(9));
        let p = paths(&validate_item(&i, &ctx(&ty)));
        assert_eq!(p, vec!["typeFields.date", "typeFields.rating"]);
    }

    #[test]
    fn citations_need_a_source_and_valid_url() {
        let ty = english_type();
        let mut i = base("english");
        i.citations = vec![
            CitationInput {
                id: None,
                source_id: None,
                new_source: None,
                page: String::new(),
                timestamp_seconds: None,
                excerpt: String::new(),
                captured_at: None,
                notes: String::new(),
                excerpt_id: None,
                timestamp_id: None,
            },
            CitationInput {
                id: None,
                source_id: None,
                new_source: Some(SourceInput {
                    kind: SourceKind::Video,
                    title: "Charla".into(),
                    author: String::new(),
                    url: "javascript:alert(1)".into(),
                    publisher: String::new(),
                    published_on: String::new(),
                    reliability_notes: String::new(),
                }),
                page: String::new(),
                timestamp_seconds: Some(750),
                excerpt: String::new(),
                captured_at: Some("2026-12-10".into()),
                notes: String::new(),
                excerpt_id: None,
                timestamp_id: None,
            },
        ];
        let p = paths(&validate_item(&i, &ctx(&ty)));
        assert_eq!(p, vec!["citations.0.source", "citations.1.newSource.url"]);
    }

    #[test]
    fn normalize_ignores_case_accents_and_spacing() {
        assert_eq!(normalize("  Break the  ICE "), "break the ice");
        assert_eq!(normalize("Maratón"), normalize("maraton"));
    }

    #[test]
    fn iso_dates() {
        assert!(is_iso_date_or_datetime("2026-12-10"));
        assert!(is_iso_date_or_datetime("2026-12-10T10:00:00Z"));
        assert!(is_iso_date_or_datetime("2026-12-10T10:00:00.123Z"));
        assert!(!is_iso_date_or_datetime("2026-02-30"));
        assert!(!is_iso_date_or_datetime("10/12/2026"));
        assert!(!is_iso_date_or_datetime("2026-12-10T10:00:00+01:00"));
    }

    #[test]
    fn custom_type_rules() {
        let input = CardTypeInput {
            domain_id: Some("filosofia".into()),
            label: "Argumento filosófico".into(),
            fields: vec![
                FieldDef {
                    key: "premises".into(),
                    label: "Premisas".into(),
                    kind: FieldKind::List,
                    options: vec![],
                    archived: false,
                },
                FieldDef {
                    key: "objections".into(),
                    label: "Objeciones".into(),
                    kind: FieldKind::LongText,
                    options: vec![],
                    archived: false,
                },
            ],
        };
        assert!(validate_card_type(&input, None).is_empty());

        let prev = CardType {
            id: 99,
            domain_id: input.domain_id.clone(),
            key: "argumento-filosofico".into(),
            label: input.label.clone(),
            fields: input.fields.clone(),
            is_builtin: false,
            archived: false,
        };
        // Retiring is allowed; removing or changing kind is not.
        let mut retire = input.clone();
        retire.fields[1].archived = true;
        assert!(validate_card_type(&retire, Some(&prev)).is_empty());
        let mut removed = input.clone();
        removed.fields.pop();
        assert_eq!(validate_card_type(&removed, Some(&prev)).len(), 1);
        let mut rekind = input.clone();
        rekind.fields[0].kind = FieldKind::Text;
        assert_eq!(validate_card_type(&rekind, Some(&prev)).len(), 1);

        let mut builtin = prev.clone();
        builtin.is_builtin = true;
        assert!(!validate_card_type(&input, Some(&builtin)).is_empty());
    }
}
