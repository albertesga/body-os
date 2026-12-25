//! Pure parsers for importing knowledge cards from Markdown, CSV and JSON.
//! Domains and card types are left as text here; the repository resolves them against the database.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::historical_date::{DateCertainty, DatePoint, DatePrecision, HistoricalDate};
use super::knowledge::{
    normalize, CitationInput, ExampleInput, ExampleKind, ItemInput, QuestionInput, QuestionKind,
    SourceInput, SourceKind,
};
use super::knowledge::{FieldDef, FieldKind, KnowledgeStatus};
use super::knowledge_status::{missing_for, EvidenceFacts, RetrievalOutcome, StatusRules};

pub const MAX_IMPORT_BYTES: u64 = 10 * 1024 * 1024;
pub const MAX_CARDS: usize = 5_000;
pub const EXPORT_FORMAT: &str = "learn-os.knowledge";
pub const EXPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum ImportFormat {
    Markdown,
    Csv,
    Json,
}

impl ImportFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Markdown => "markdown",
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedEvidence {
    pub kind: String,
    #[serde(default)]
    pub outcome: Option<RetrievalOutcome>,
    #[serde(default)]
    pub notes: String,
    pub occurred_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedApplication {
    pub kind: String,
    pub description: String,
    pub occurred_on: String,
}

/// A card read from a file, before resolving its domain and type.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RawCard {
    /// "línea 12", "fila 3", "elemento 2".
    pub position: String,
    pub raw_text: String,
    pub domain: String,
    pub card_type: String,
    /// Domain of the card type when it differs from the card's (JSON: generic types).
    pub card_type_domain: Option<Option<String>>,
    pub subcategory: Option<String>,
    pub declared_status: Option<String>,
    pub input: ItemInput,
    /// Sections or columns not mapped to a general field: resolved against the type's fields,
    /// otherwise kept in the notes.
    pub extra: Vec<(String, String)>,
    pub evidence: Vec<ImportedEvidence>,
    pub applications: Vec<ImportedApplication>,
    /// JSON only: stable id, used to rebuild relations between imported cards.
    pub uid: Option<String>,
    pub related_uids: Vec<String>,
    pub topic_paths: Vec<Vec<String>>,
    pub collection_paths: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "ImportError")]
pub struct ParseError {
    pub position: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parsed {
    pub cards: Vec<RawCard>,
    pub errors: Vec<ParseError>,
    pub warnings: Vec<String>,
}

fn err(position: impl Into<String>, message: impl Into<String>) -> ParseError {
    ParseError {
        position: position.into(),
        message: message.into(),
    }
}

fn split_list(s: &str, sep: char) -> Vec<String> {
    s.split(sep)
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(str::to_string)
        .collect()
}

fn source_kind(s: &str) -> Option<SourceKind> {
    Some(match normalize(s).as_str() {
        "book" | "libro" => SourceKind::Book,
        "video" => SourceKind::Video,
        "article" | "articulo" => SourceKind::Article,
        "website" | "web" | "pagina web" => SourceKind::Website,
        "podcast" => SourceKind::Podcast,
        "course" | "curso" => SourceKind::Course,
        "conversation" | "conversacion" => SourceKind::Conversation,
        "personal" => SourceKind::Personal,
        "other" | "otra" | "otro" => SourceKind::Other,
        _ => return None,
    })
}

/// "12:30", "1:02:03" or "750" → seconds.
pub fn parse_timestamp(s: &str) -> Option<i64> {
    let t = s.trim();
    if t.is_empty()
        || !t.chars().all(|c| c.is_ascii_digit() || c == ':')
        || t.split(':').count() > 3
    {
        return None;
    }
    t.split(':')
        .try_fold(0i64, |acc, p| p.parse::<i64>().ok().map(|n| acc * 60 + n))
}

/// Applies one general key/value (shared by Markdown metadata and CSV columns).
/// Returns false if the key is not a known general field.
fn apply_field(
    card: &mut RawCard,
    src: &mut SourceDraft,
    key: &str,
    value: &str,
    list_sep: char,
) -> Result<bool, String> {
    let v = value.trim();
    let i = &mut card.input;
    match normalize(key).replace(['-', ' '], "_").as_str() {
        "title" | "titulo" => i.title = v.to_string(),
        "domain" | "dominio" => card.domain = v.to_string(),
        "type" | "tipo" | "card_type" => card.card_type = v.to_string(),
        "subcategory" | "subcategoria" => card.subcategory = (!v.is_empty()).then(|| v.to_string()),
        "tags" | "etiquetas" => i.tags = split_list(v, list_sep),
        "status" | "estado" => card.declared_status = (!v.is_empty()).then(|| v.to_string()),
        "short_definition" | "definicion" | "definicion_breve" | "definition" => {
            i.short_definition = v.to_string()
        }
        "explanation" | "explicacion" => i.explanation = v.to_string(),
        "own_explanation" | "mi_explicacion" | "con_mis_palabras" => {
            i.own_explanation = v.to_string()
        }
        "context" | "contexto" => i.context = v.to_string(),
        "notes" | "notas" => i.notes = v.to_string(),
        "examples" | "ejemplos" => i.examples.extend(
            split_list(v, list_sep)
                .into_iter()
                .map(|t| example(ExampleKind::Example, t)),
        ),
        "questions" | "preguntas" => i.questions.extend(
            split_list(v, list_sep)
                .into_iter()
                .map(|t| question(QuestionKind::Question, t)),
        ),
        "related_concepts" | "conceptos_relacionados" => {
            i.related_concepts = split_list(v, list_sep)
        }
        "difficulty" | "dificultad" => i.difficulty = scale(v)?,
        "confidence" | "confianza" => i.confidence = scale(v)?,
        "next_review" | "next_review_at" | "proximo_repaso" => {
            i.next_review_at = (!v.is_empty()).then(|| v.to_string())
        }
        "source_type" | "tipo_fuente" | "fuente_tipo" => {
            if !v.is_empty() {
                src.kind = Some(
                    source_kind(v).ok_or_else(|| format!("Tipo de fuente desconocido: «{v}»"))?,
                );
            }
        }
        "source" | "source_title" | "fuente" | "titulo_fuente" => src.title = v.to_string(),
        "author" | "autor" | "source_author" => src.author = v.to_string(),
        "url" | "source_url" => src.url = v.to_string(),
        "page" | "pagina" => src.page = v.to_string(),
        "timestamp" | "minuto" => {
            if !v.is_empty() {
                src.timestamp = Some(
                    parse_timestamp(v)
                        .ok_or_else(|| format!("Marca de tiempo no válida: «{v}»"))?,
                );
            }
        }
        "excerpt" | "fragmento" => src.excerpt = v.to_string(),
        _ => return Ok(false),
    }
    Ok(true)
}

fn scale(v: &str) -> Result<Option<i64>, String> {
    if v.is_empty() {
        return Ok(None);
    }
    v.parse::<i64>()
        .map(Some)
        .map_err(|_| format!("Valor numérico no válido: «{v}»"))
}

fn example(kind: ExampleKind, text: String) -> ExampleInput {
    ExampleInput {
        id: None,
        kind,
        text,
        translation: String::new(),
    }
}

fn question(kind: QuestionKind, prompt: String) -> QuestionInput {
    QuestionInput {
        id: None,
        kind,
        prompt,
        answer: String::new(),
    }
}

#[derive(Default)]
struct SourceDraft {
    kind: Option<SourceKind>,
    title: String,
    author: String,
    url: String,
    page: String,
    timestamp: Option<i64>,
    excerpt: String,
}

impl SourceDraft {
    /// The file's source is preserved as a citation of the card.
    fn into_citation(self) -> Option<CitationInput> {
        let has_any = !self.title.is_empty() || !self.url.is_empty() || !self.author.is_empty();
        if !has_any {
            return None;
        }
        let kind = self.kind.unwrap_or(if self.url.is_empty() {
            SourceKind::Other
        } else {
            SourceKind::Website
        });
        let title = if self.title.is_empty() {
            self.url.clone()
        } else {
            self.title
        };
        let title = if title.is_empty() {
            self.author.clone()
        } else {
            title
        };
        Some(CitationInput {
            id: None,
            source_id: None,
            new_source: Some(SourceInput {
                kind,
                title,
                author: self.author,
                url: self.url,
                publisher: String::new(),
                published_on: String::new(),
                reliability_notes: String::new(),
            }),
            page: self.page,
            timestamp_seconds: self.timestamp,
            excerpt: self.excerpt,
            captured_at: None,
            notes: String::new(),
            excerpt_id: None,
            timestamp_id: None,
        })
    }
}

/// List items of a section: bullet lines (with continuation lines), or every non-empty line.
fn list_items(body: &str) -> Vec<String> {
    let lines: Vec<&str> = body.lines().collect();
    let is_bullet = |l: &str| {
        let t = l.trim_start();
        t.starts_with("- ")
            || t.starts_with("* ")
            || t.split_once(". ")
                .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    };
    if !lines.iter().any(|l| is_bullet(l)) {
        return lines
            .iter()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect();
    }
    let mut out: Vec<String> = vec![];
    for l in lines {
        if is_bullet(l) {
            let t = l.trim_start();
            let text = if t.starts_with("- ") || t.starts_with("* ") {
                &t[2..]
            } else {
                t.split_once(". ").map_or(t, |(_, r)| r)
            };
            out.push(text.trim().to_string());
        } else if let (Some(last), false) = (out.last_mut(), l.trim().is_empty()) {
            last.push(' ');
            last.push_str(l.trim());
        }
    }
    out.retain(|s| !s.is_empty());
    out
}

fn apply_section(card: &mut RawCard, heading: &str, body: &str) {
    let text = body.trim().to_string();
    if text.is_empty() {
        return;
    }
    let i = &mut card.input;
    match normalize(heading).as_str() {
        "definicion" | "definicion breve" | "definition" | "short definition" => {
            i.short_definition = text
        }
        "explicacion" | "explicacion detallada" | "explanation" => i.explanation = text,
        "mi explicacion" | "con mis palabras" | "explicacion propia" | "own explanation"
        | "in my own words" => i.own_explanation = text,
        "contexto" | "context" => i.context = text,
        "notas" | "notes" => {
            if i.notes.is_empty() {
                i.notes = text;
            } else {
                i.notes = format!("{}\n\n{text}", i.notes);
            }
        }
        "ejemplos" | "examples" | "frases de ejemplo" | "example sentences" => i.examples.extend(
            list_items(&text)
                .into_iter()
                .map(|t| example(ExampleKind::Example, t)),
        ),
        "contraejemplos" | "contraejemplo" | "counterexamples" | "counterexample" => {
            i.examples.extend(
                list_items(&text)
                    .into_iter()
                    .map(|t| example(ExampleKind::Counterexample, t)),
            )
        }
        "ejemplo propio" | "mi ejemplo" | "own example" => i.examples.extend(
            list_items(&text)
                .into_iter()
                .map(|t| example(ExampleKind::Own, t)),
        ),
        "preguntas" | "questions" => i.questions.extend(
            list_items(&text)
                .into_iter()
                .map(|t| question(QuestionKind::Question, t)),
        ),
        "tareas" | "tareas de practica" | "practice tasks" => i.questions.extend(
            list_items(&text)
                .into_iter()
                .map(|t| question(QuestionKind::PracticeTask, t)),
        ),
        "conceptos relacionados" | "related concepts" => i.related_concepts = list_items(&text),
        "habilidades relacionadas" | "related skills" => i.related_skills = list_items(&text),
        "ejemplo personal" | "personal example" => i.personal_example = text,
        "aplicacion real" | "aplicacion en el mundo real" | "real world application" => {
            i.real_world_application = text
        }
        "aplicacion en escritura" | "writing application" => i.writing_application = text,
        "aplicacion en conversacion" | "speaking application" => i.speaking_application = text,
        _ => card.extra.push((heading.trim().to_string(), text)),
    }
}

/// Markdown: each card starts with `# Title`, followed by `key: value` lines and `## Section` blocks.
pub fn parse_markdown(text: &str) -> Parsed {
    let mut parsed = Parsed::default();
    let lines: Vec<&str> = text.lines().collect();
    let starts: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.starts_with("# ") && !l.starts_with("##"))
        .map(|(n, _)| n)
        .collect();
    if starts.is_empty() {
        parsed.errors.push(err(
            "archivo",
            "No se encontró ninguna tarjeta (cada una empieza con «# Título»)",
        ));
        return parsed;
    }
    if lines[..starts[0]].iter().any(|l| !l.trim().is_empty()) {
        parsed
            .warnings
            .push("Se ignoró el texto anterior a la primera tarjeta".into());
    }
    for (k, &start) in starts.iter().enumerate() {
        let end = starts.get(k + 1).copied().unwrap_or(lines.len());
        let block = &lines[start..end];
        let position = format!("línea {}", start + 1);
        let mut card = RawCard {
            position: position.clone(),
            raw_text: block.join("\n"),
            ..Default::default()
        };
        card.input.title = block[0][2..].trim().to_string();
        let mut src = SourceDraft::default();
        let mut idx = 1;
        let mut preamble: Vec<&str> = vec![];
        let mut row_errors = vec![];
        // Metadata lines until the first section.
        while idx < block.len() && !block[idx].starts_with("## ") {
            let line = block[idx];
            match line.split_once(':') {
                Some((key, value)) if !key.trim().is_empty() && !key.trim().contains(' ') => {
                    let key = key.trim();
                    if let Some(field) = key
                        .strip_prefix("campo.")
                        .or_else(|| key.strip_prefix("field."))
                    {
                        card.extra
                            .push((field.to_string(), value.trim().to_string()));
                    } else {
                        match apply_field(&mut card, &mut src, key, value, ',') {
                            Ok(true) => {}
                            Ok(false) => preamble.push(line),
                            Err(e) => row_errors.push(format!("línea {}: {e}", start + idx + 1)),
                        }
                    }
                }
                _ => {
                    if !line.trim().is_empty() {
                        preamble.push(line);
                    }
                }
            }
            idx += 1;
        }
        if !preamble.is_empty() {
            apply_section(&mut card, "Notas", &preamble.join("\n"));
        }
        while idx < block.len() {
            let heading = block[idx][3..].to_string();
            idx += 1;
            let body_start = idx;
            while idx < block.len() && !block[idx].starts_with("## ") {
                idx += 1;
            }
            apply_section(&mut card, &heading, &block[body_start..idx].join("\n"));
        }
        card.input.citations.extend(src.into_citation());
        if card.input.title.is_empty() {
            row_errors.push("La tarjeta no tiene título".into());
        }
        if row_errors.is_empty() {
            parsed.cards.push(card);
        } else {
            parsed
                .errors
                .extend(row_errors.into_iter().map(|m| err(position.clone(), m)));
        }
    }
    parsed
}

/// CSV (RFC 4180, UTF-8) with a header row. `title` is required; lists use `|`;
/// `field:<key>` columns fill card-type fields; unknown columns are kept in the notes.
pub fn parse_csv(text: &str) -> Parsed {
    let mut parsed = Parsed::default();
    let first = text.lines().next().unwrap_or("");
    let delimiter = if first.matches(';').count() > first.matches(',').count() {
        b';'
    } else {
        b','
    };
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let headers: Vec<String> = match reader.headers() {
        Ok(h) => h.iter().map(str::to_string).collect(),
        Err(e) => {
            parsed
                .errors
                .push(err("fila 1", format!("Cabecera no válida: {e}")));
            return parsed;
        }
    };
    if !headers
        .iter()
        .any(|h| matches!(normalize(h).as_str(), "title" | "titulo"))
    {
        parsed
            .errors
            .push(err("fila 1", "Falta la columna obligatoria «title»"));
        return parsed;
    }
    for (n, record) in reader.records().enumerate() {
        let position = format!("fila {}", n + 2);
        let record = match record {
            Ok(r) => r,
            Err(e) => {
                parsed
                    .errors
                    .push(err(position, format!("Fila no válida: {e}")));
                continue;
            }
        };
        let mut card = RawCard {
            position: position.clone(),
            raw_text: record.iter().collect::<Vec<_>>().join(","),
            ..Default::default()
        };
        let mut src = SourceDraft::default();
        let mut unknown: Vec<String> = vec![];
        let mut row_errors = vec![];
        for (h, value) in headers.iter().zip(record.iter()) {
            if value.is_empty() {
                continue;
            }
            if let Some(key) = h
                .strip_prefix("field:")
                .or_else(|| h.strip_prefix("campo:"))
            {
                card.extra.push((key.trim().to_string(), value.to_string()));
                continue;
            }
            match apply_field(&mut card, &mut src, h, value, '|') {
                Ok(true) => {}
                Ok(false) => unknown.push(format!("{h}: {value}")),
                Err(e) => row_errors.push(e),
            }
        }
        if !unknown.is_empty() {
            apply_section(&mut card, "Notas", &unknown.join("\n"));
        }
        card.input.citations.extend(src.into_citation());
        if card.input.title.trim().is_empty() {
            row_errors.push("La fila no tiene título".into());
        }
        if row_errors.is_empty() {
            parsed.cards.push(card);
        } else {
            parsed
                .errors
                .extend(row_errors.into_iter().map(|m| err(position.clone(), m)));
        }
    }
    parsed
}

// ---------- JSON (export format) ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportCitation {
    pub source: SourceInput,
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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportItem {
    pub uid: String,
    pub domain_id: String,
    pub card_type_key: String,
    #[serde(default)]
    pub card_type_domain_id: Option<String>,
    #[serde(default)]
    pub subcategory: Option<String>,
    pub status: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub archived_at: Option<String>,
    pub content: ItemInput,
    #[serde(default)]
    pub citations: Vec<ExportCitation>,
    #[serde(default)]
    pub evidence: Vec<ImportedEvidence>,
    #[serde(default)]
    pub applications: Vec<ImportedApplication>,
    #[serde(default)]
    pub related_uids: Vec<String>,
    #[serde(default)]
    pub topic_paths: Vec<Vec<String>>,
    #[serde(default)]
    pub collection_paths: Vec<Vec<String>>,
    /// Full history, kept for reference (re-imported as part of the original record).
    #[serde(default)]
    pub versions: Vec<Value>,
    #[serde(default)]
    pub status_history: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportCardType {
    pub domain_id: Option<String>,
    pub key: String,
    pub label: String,
    pub fields: Vec<super::knowledge::FieldDef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportFile {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub exported_at: String,
    #[serde(default)]
    pub card_types: Vec<ExportCardType>,
    pub items: Vec<ExportItem>,
}

pub fn parse_json(text: &str) -> Result<(ExportFile, Parsed), String> {
    let head: Map<String, Value> =
        serde_json::from_str(text).map_err(|e| format!("JSON no válido: {e}"))?;
    if head.get("format").and_then(Value::as_str) != Some(EXPORT_FORMAT) {
        return Err(format!("El archivo no tiene el formato «{EXPORT_FORMAT}»"));
    }
    match head.get("version").and_then(Value::as_u64) {
        Some(v) if v == u64::from(EXPORT_VERSION) => {}
        Some(v) => {
            return Err(format!(
                "Versión de formato no soportada: {v} (se admite la {EXPORT_VERSION})"
            ))
        }
        None => return Err("Falta la versión del formato".into()),
    }
    let mut parsed = Parsed::default();
    let items = head
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut file = ExportFile {
        format: EXPORT_FORMAT.into(),
        version: EXPORT_VERSION,
        exported_at: head
            .get("exportedAt")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        card_types: head
            .get("cardTypes")
            .map(|v| serde_json::from_value(v.clone()))
            .transpose()
            .map_err(|e| format!("Tipos de tarjeta no válidos: {e}"))?
            .unwrap_or_default(),
        items: vec![],
    };
    for (n, raw) in items.into_iter().enumerate() {
        let position = format!("elemento {}", n + 1);
        match serde_json::from_value::<ExportItem>(raw.clone()) {
            Ok(item) => {
                let mut input = item.content.clone();
                // Ids are local to the exporting database.
                input.examples.iter_mut().for_each(|e| e.id = None);
                input.questions.iter_mut().for_each(|q| q.id = None);
                input.related_item_ids.clear();
                input.topic_ids.clear();
                input.collection_ids.clear();
                input.subcategory_option_id = None;
                input.citations = item
                    .citations
                    .iter()
                    .map(|c| CitationInput {
                        id: None,
                        source_id: None,
                        new_source: Some(c.source.clone()),
                        page: c.page.clone(),
                        timestamp_seconds: c.timestamp_seconds,
                        excerpt: c.excerpt.clone(),
                        captured_at: c.captured_at.clone(),
                        notes: c.notes.clone(),
                        excerpt_id: None,
                        timestamp_id: None,
                    })
                    .collect();
                parsed.cards.push(RawCard {
                    position,
                    raw_text: serde_json::to_string_pretty(&raw).unwrap_or_default(),
                    domain: item.domain_id.clone(),
                    card_type: item.card_type_key.clone(),
                    card_type_domain: Some(item.card_type_domain_id.clone()),
                    subcategory: item.subcategory.clone(),
                    declared_status: Some(item.status.clone()),
                    input,
                    extra: vec![],
                    evidence: item.evidence.clone(),
                    applications: item.applications.clone(),
                    uid: Some(item.uid.clone()),
                    related_uids: item.related_uids.clone(),
                    topic_paths: item.topic_paths.clone(),
                    collection_paths: item.collection_paths.clone(),
                });
                file.items.push(item);
            }
            Err(e) => parsed
                .errors
                .push(err(position, format!("Tarjeta no válida: {e}"))),
        }
    }
    if parsed.cards.len() + parsed.errors.len() > MAX_CARDS {
        return Err(format!(
            "Demasiadas tarjetas en un archivo (máximo {MAX_CARDS})"
        ));
    }
    Ok((file, parsed))
}

/// Decodes file bytes as UTF-8 text (an initial BOM is removed).
pub fn decode_text(bytes: &[u8]) -> Result<&str, String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let text =
        std::str::from_utf8(bytes).map_err(|_| "El archivo no es texto UTF-8".to_string())?;
    if text.contains('\0') {
        return Err("El archivo contiene datos binarios".into());
    }
    Ok(text)
}

pub fn parse(format: ImportFormat, text: &str) -> Result<Parsed, String> {
    let parsed = match format {
        ImportFormat::Markdown => parse_markdown(text),
        ImportFormat::Csv => parse_csv(text),
        ImportFormat::Json => parse_json(text)?.1,
    };
    if parsed.cards.len() + parsed.errors.len() > MAX_CARDS {
        return Err(format!(
            "Demasiadas tarjetas en un archivo (máximo {MAX_CARDS})"
        ));
    }
    Ok(parsed)
}

/// Key used for duplicate detection.
pub fn duplicate_key(title: &str) -> String {
    let n = normalize(title);
    n.trim_end_matches(|c: char| c.is_ascii_punctuation() || c == '…')
        .trim()
        .to_string()
}

/// Status given to an imported card. The declared status is kept only if the dated evidence in the
/// file meets the same rules as manual changes; otherwise the highest supported status below it is
/// used. Declaring a status is never enough; the evidence (dates declared by whoever exported it)
/// is stored with origin "import".
pub fn import_status(
    declared: Option<KnowledgeStatus>,
    facts: &EvidenceFacts,
    rules: &StatusRules,
) -> (KnowledgeStatus, Option<String>) {
    let Some(declared) = declared else {
        return (KnowledgeStatus::Captured, None);
    };
    if missing_for(declared, facts, rules).is_empty() {
        return (declared, None);
    }
    let fallback = KnowledgeStatus::ALL
        .into_iter()
        .filter(|s| *s < declared && *s != KnowledgeStatus::NeedsOrganization)
        .filter(|s| missing_for(*s, facts, rules).is_empty())
        .max()
        .unwrap_or(KnowledgeStatus::Captured);
    (
        fallback,
        Some(format!(
            "El estado «{}» no está respaldado por la evidencia del archivo; se importa como «{}»",
            declared.label(),
            fallback.label()
        )),
    )
}

/// Accepts a status by key ("consolidated") or Spanish label ("Consolidado").
pub fn parse_status(s: &str) -> Option<KnowledgeStatus> {
    let n = normalize(s).replace([' ', '-'], "_");
    KnowledgeStatus::parse(&n).or_else(|| {
        KnowledgeStatus::ALL
            .into_iter()
            .find(|k| normalize(k.label()).replace([' ', '-'], "_") == n)
    })
}

fn text_list(text: &str) -> Vec<String> {
    if text.lines().filter(|l| !l.trim().is_empty()).count() > 1 {
        return list_items(text);
    }
    let sep = if text.contains('|') { '|' } else { ',' };
    let one = list_items(text).into_iter().next().unwrap_or_default();
    split_list(&one, sep)
}

/// "1492", "1492-10-12", "490 a.C.", "c. 1450", "-490" → a historical date.
pub fn parse_simple_date(text: &str) -> Option<HistoricalDate> {
    let mut t = text.trim().to_lowercase();
    let mut certainty = DateCertainty::Certain;
    for p in ["c. ", "c.", "ca. ", "circa ", "hacia "] {
        if let Some(rest) = t.strip_prefix(p) {
            t = rest.trim().to_string();
            certainty = DateCertainty::Approximate;
            break;
        }
    }
    let mut bce = false;
    for suf in ["a.c.", "a. c.", "ac", "bce", "bc"] {
        if let Some(rest) = t.strip_suffix(suf) {
            t = rest.trim().to_string();
            bce = true;
            break;
        }
    }
    let neg = t.starts_with('-');
    let body = t.trim_start_matches('-');
    let parts: Vec<&str> = body.split('-').collect();
    let nums: Option<Vec<i64>> = parts.iter().map(|p| p.parse::<i64>().ok()).collect();
    let nums = nums?;
    let year = i32::try_from(nums[0]).ok()?;
    let year = if neg || bce { -year } else { year };
    let (month, day, precision) = match nums.len() {
        1 => (None, None, DatePrecision::Year),
        2 => (
            Some(u8::try_from(nums[1]).ok()?),
            None,
            DatePrecision::Month,
        ),
        3 => (
            Some(u8::try_from(nums[1]).ok()?),
            Some(u8::try_from(nums[2]).ok()?),
            DatePrecision::Day,
        ),
        _ => return None,
    };
    let d = HistoricalDate {
        start: DatePoint { year, month, day },
        end: None,
        precision,
        certainty,
        display: None,
        notes: None,
    };
    d.problems().is_empty().then_some(d)
}

/// Converts text from a file into the stored value of a card-type field.
pub fn field_value(def: &FieldDef, text: &str) -> Result<Value, String> {
    let t = text.trim();
    let bad = |what: &str| format!("{}: {what} «{t}»", def.label);
    Ok(match def.kind {
        FieldKind::Text | FieldKind::LongText | FieldKind::Url => Value::String(t.to_string()),
        FieldKind::List => Value::Array(text_list(t).into_iter().map(Value::String).collect()),
        FieldKind::Rating => match t.parse::<i64>() {
            Ok(n) if (1..=5).contains(&n) => Value::from(n),
            _ => return Err(bad("valoración no válida (1–5)")),
        },
        FieldKind::Choice => match def.options.iter().find(|o| normalize(o) == normalize(t)) {
            Some(o) => Value::String(o.clone()),
            None => return Err(bad("opción no reconocida")),
        },
        FieldKind::HistoricalDate => {
            let parsed = serde_json::from_str::<HistoricalDate>(t)
                .ok()
                .or_else(|| parse_simple_date(t));
            match parsed {
                Some(d) => serde_json::to_value(d).map_err(|e| e.to_string())?,
                None => return Err(bad("fecha no reconocida")),
            }
        }
    })
}

/// A field by key, by label, or by the first words of its label when only one field matches
/// ("Fecha" → "Fecha o rango").
fn find_field<'a>(fields: &'a [FieldDef], key: &str) -> Option<&'a FieldDef> {
    let n = normalize(key);
    if let Some(f) = fields
        .iter()
        .find(|f| f.key == key.trim() || normalize(&f.label) == n)
    {
        return Some(f);
    }
    let prefix = format!("{n} ");
    let mut hits = fields
        .iter()
        .filter(|f| normalize(&f.label).starts_with(&prefix));
    match (hits.next(), hits.next()) {
        (Some(f), None) if !n.is_empty() => Some(f),
        _ => None,
    }
}

/// Moves `extra` entries into the card type's fields; the rest goes to the notes with its heading.
/// Returns warnings for values that could not be converted (also kept in the notes).
pub fn apply_extra(
    input: &mut ItemInput,
    fields: &[FieldDef],
    extra: &[(String, String)],
) -> Vec<String> {
    let mut warnings = vec![];
    let mut leftovers: Vec<String> = vec![];
    for (key, text) in extra {
        let def = find_field(fields, key);
        match def {
            Some(def) => match field_value(def, text) {
                Ok(v) => {
                    input.type_fields.insert(def.key.clone(), v);
                }
                Err(w) => {
                    warnings.push(format!("{w}; se guarda en notas"));
                    leftovers.push(format!("{}:\n{}", def.label, text.trim()));
                }
            },
            None => leftovers.push(format!("{}:\n{}", key.trim(), text.trim())),
        }
    }
    if !leftovers.is_empty() {
        let extra_notes = leftovers.join("\n\n");
        input.notes = if input.notes.trim().is_empty() {
            extra_notes
        } else {
            format!("{}\n\n{extra_notes}", input.notes)
        };
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    const MD: &str = "Notas sueltas\n\n# Break the ice\ndominio: english\ntipo: idiom\netiquetas: social, work\nestado: consolidated\nfuente: Charla TED\ntipo_fuente: video\nminuto: 12:30\ncampo.spanish_meaning: romper el hielo\n\n## Definición\nIniciar una conversación.\n\n## Ejemplos\n- He told a joke\n  to break the ice.\n- Second one\n\n## Curiosidades\nAlgo curioso.\n\n# Maratón\ndominio: Historia\ntipo: Acontecimiento\n\n## Causas\n- Persas\n";

    #[test]
    fn markdown_two_cards_with_sections_metadata_and_unknown_sections() {
        let p = parse_markdown(MD);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(p.warnings.len(), 1);
        assert_eq!(p.cards.len(), 2);
        let c = &p.cards[0];
        assert_eq!(c.position, "línea 3");
        assert_eq!(c.input.title, "Break the ice");
        assert_eq!(
            (c.domain.as_str(), c.card_type.as_str()),
            ("english", "idiom")
        );
        assert_eq!(c.input.tags, vec!["social", "work"]);
        assert_eq!(c.declared_status.as_deref(), Some("consolidated"));
        assert_eq!(c.input.short_definition, "Iniciar una conversación.");
        assert_eq!(c.input.examples.len(), 2);
        assert_eq!(c.input.examples[0].text, "He told a joke to break the ice.");
        assert!(c
            .extra
            .contains(&("spanish_meaning".into(), "romper el hielo".into())));
        assert!(c
            .extra
            .contains(&("Curiosidades".into(), "Algo curioso.".into())));
        let cit = c.input.citations[0].clone();
        assert_eq!(cit.timestamp_seconds, Some(750));
        assert_eq!(cit.new_source.unwrap().kind, SourceKind::Video);
        assert!(c.raw_text.starts_with("# Break the ice"));
        assert_eq!(
            p.cards[1].extra,
            vec![("Causas".to_string(), "- Persas".to_string())]
        );
    }

    #[test]
    fn markdown_without_cards_or_bad_metadata() {
        assert_eq!(parse_markdown("solo texto").errors.len(), 1);
        let p = parse_markdown("# A\nminuto: abc\n");
        assert_eq!(p.cards.len(), 0);
        assert_eq!(p.errors[0].position, "línea 1");
    }

    #[test]
    fn csv_with_errors_type_fields_lists_and_unknown_columns() {
        let csv = "title,domain,type,field:spanish_meaning,tags,examples,color\n\
                   break the ice,english,idiom,romper el hielo,social|work,\"One, two\"|Three,azul\n\
                   ,english,idiom,,,,\n\
                   \"Call it a day\",english,idiom,dar por terminado,,,\n";
        let p = parse_csv(csv);
        assert_eq!(p.cards.len(), 2);
        assert_eq!(p.errors, vec![err("fila 3", "La fila no tiene título")]);
        let c = &p.cards[0];
        assert_eq!(
            c.extra,
            vec![("spanish_meaning".to_string(), "romper el hielo".to_string())]
        );
        assert_eq!(c.input.tags, vec!["social", "work"]);
        assert_eq!(
            c.input
                .examples
                .iter()
                .map(|e| e.text.as_str())
                .collect::<Vec<_>>(),
            vec!["One, two", "Three"]
        );
        assert_eq!(c.input.notes, "color: azul");
    }

    #[test]
    fn csv_semicolon_and_missing_title_column() {
        let p = parse_csv("titulo;dominio\nHola;english\n");
        assert_eq!(p.cards[0].input.title, "Hola");
        assert_eq!(parse_csv("name,domain\nx,y\n").errors.len(), 1);
    }

    #[test]
    fn json_version_checks() {
        assert!(
            parse_json("{\"format\":\"learn-os.knowledge\",\"version\":2,\"items\":[]}")
                .unwrap_err()
                .contains("no soportada")
        );
        assert!(parse_json("{\"format\":\"otro\",\"version\":1}").is_err());
        assert!(parse_json("no json").is_err());
        let (_, p) = parse_json(
            "{\"format\":\"learn-os.knowledge\",\"version\":1,\"items\":[{\"bad\":true}]}",
        )
        .unwrap();
        assert_eq!(p.errors.len(), 1);
    }

    #[test]
    fn decoding_and_keys() {
        assert_eq!(decode_text(b"\xEF\xBB\xBFhola").unwrap(), "hola");
        assert!(decode_text(&[0xff, 0xfe]).is_err());
        assert_eq!(
            duplicate_key("  Break the  Ice! "),
            duplicate_key("break the ice")
        );
        assert_eq!(parse_timestamp("1:02:03"), Some(3723));
        assert_eq!(parse_timestamp("1:2:3:4"), None);
    }

    #[test]
    fn imported_status_never_exceeds_evidence() {
        let rules = StatusRules::default();
        let none = EvidenceFacts::default();
        let (s, w) = import_status(Some(KnowledgeStatus::Consolidated), &none, &rules);
        assert_eq!(s, KnowledgeStatus::Captured);
        assert!(w.is_some());
        let own = EvidenceFacts {
            has_own_explanation: true,
            ..Default::default()
        };
        assert_eq!(
            import_status(Some(KnowledgeStatus::Consolidated), &own, &rules).0,
            KnowledgeStatus::Understanding
        );
        assert_eq!(
            import_status(None, &own, &rules),
            (KnowledgeStatus::Captured, None)
        );
        assert_eq!(
            import_status(Some(KnowledgeStatus::NeedsOrganization), &none, &rules),
            (KnowledgeStatus::NeedsOrganization, None)
        );
        assert_eq!(
            parse_status("Consolidado"),
            Some(KnowledgeStatus::Consolidated)
        );
        assert_eq!(
            parse_status("needs-organization"),
            Some(KnowledgeStatus::NeedsOrganization)
        );
    }

    #[test]
    fn extra_values_go_to_type_fields_or_notes() {
        let fields = vec![
            FieldDef {
                key: "date".into(),
                label: "Fecha".into(),
                kind: FieldKind::HistoricalDate,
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
                key: "causes".into(),
                label: "Causas".into(),
                kind: FieldKind::List,
                options: vec![],
                archived: false,
            },
        ];
        let mut i = ItemInput::default();
        let w = apply_extra(
            &mut i,
            &fields,
            &[
                ("Fecha".into(), "490 a.C.".into()),
                ("register".into(), "Muy raro".into()),
                ("Causas".into(), "- Persas\n- Atenas".into()),
                ("Curiosidades".into(), "Algo".into()),
            ],
        );
        assert_eq!(w.len(), 1);
        assert_eq!(i.type_fields["date"]["start"]["year"], -490);
        assert_eq!(
            i.type_fields["causes"],
            serde_json::json!(["Persas", "Atenas"])
        );
        assert!(i.notes.contains("Curiosidades:\nAlgo") && i.notes.contains("Registro:\nMuy raro"));
        assert_eq!(
            parse_simple_date("c. 1450").unwrap().certainty,
            DateCertainty::Approximate
        );
        assert!(parse_simple_date("1492-02-30").is_none());
    }
}
