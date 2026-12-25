//! Question-level retrieval prompts (Phase 8). A card has several prompts; each one has its own
//! knowledge state, question type and scheduler. Prompts are generated deterministically (no LLM)
//! from data templates and the card's own fields.
//!
//! The separation of meaning recall and form recall follows [WEBB-2020] (they are analysed
//! separately); which template maps to which state or type is a product decision, not a result of
//! that study. FSRS only schedules declarative states: productive and applied states use the
//! skill scheduler or none, because there is no verified evidence that FSRS recall probabilities
//! describe performance skills [FSRS].
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use ts_rs::TS;

use super::exercise::{cloze_of, CardData, Rng};
use super::knowledge::normalize;

/// Minimum distractors for a multiple-choice prompt (product convention).
pub const MIN_DISTRACTORS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum KnowledgeState {
    Recognition,
    MeaningRecall,
    FormRecall,
    ContextualUse,
    WrittenProduction,
    SpokenProduction,
    DelayedApplication,
}

impl KnowledgeState {
    pub const ALL: [Self; 7] = [
        Self::Recognition,
        Self::MeaningRecall,
        Self::FormRecall,
        Self::ContextualUse,
        Self::WrittenProduction,
        Self::SpokenProduction,
        Self::DelayedApplication,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recognition => "recognition",
            Self::MeaningRecall => "meaning_recall",
            Self::FormRecall => "form_recall",
            Self::ContextualUse => "contextual_use",
            Self::WrittenProduction => "written_production",
            Self::SpokenProduction => "spoken_production",
            Self::DelayedApplication => "delayed_application",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.as_str() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Recognition => "Reconocimiento",
            Self::MeaningRecall => "Recuerdo de significado",
            Self::FormRecall => "Recuerdo de forma",
            Self::ContextualUse => "Uso en contexto",
            Self::WrittenProduction => "Producción escrita",
            Self::SpokenProduction => "Producción oral",
            Self::DelayedApplication => "Aplicación diferida",
        }
    }

    /// Declarative states: the only ones FSRS may schedule.
    pub fn is_declarative(self) -> bool {
        matches!(
            self,
            Self::Recognition | Self::MeaningRecall | Self::FormRecall | Self::ContextualUse
        )
    }

    pub fn default_scheduler(self) -> Scheduler {
        match self {
            s if s.is_declarative() => Scheduler::Fsrs,
            Self::DelayedApplication => Scheduler::None,
            _ => Scheduler::Skill,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum QuestionType {
    FreeRecall,
    ShortAnswer,
    MultipleChoice,
    Cloze,
    ReverseRecall,
    Explanation,
    Comparison,
    TimelineReconstruction,
    ArgumentReconstruction,
    ExampleCreation,
}

impl QuestionType {
    pub const ALL: [Self; 10] = [
        Self::FreeRecall,
        Self::ShortAnswer,
        Self::MultipleChoice,
        Self::Cloze,
        Self::ReverseRecall,
        Self::Explanation,
        Self::Comparison,
        Self::TimelineReconstruction,
        Self::ArgumentReconstruction,
        Self::ExampleCreation,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::FreeRecall => "free_recall",
            Self::ShortAnswer => "short_answer",
            Self::MultipleChoice => "multiple_choice",
            Self::Cloze => "cloze",
            Self::ReverseRecall => "reverse_recall",
            Self::Explanation => "explanation",
            Self::Comparison => "comparison",
            Self::TimelineReconstruction => "timeline_reconstruction",
            Self::ArgumentReconstruction => "argument_reconstruction",
            Self::ExampleCreation => "example_creation",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.as_str() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::FreeRecall => "Recuerdo libre",
            Self::ShortAnswer => "Respuesta corta",
            Self::MultipleChoice => "Opción múltiple",
            Self::Cloze => "Huecos",
            Self::ReverseRecall => "Recuerdo inverso",
            Self::Explanation => "Explicación",
            Self::Comparison => "Comparación",
            Self::TimelineReconstruction => "Reconstrucción de cronología",
            Self::ArgumentReconstruction => "Reconstrucción de argumento",
            Self::ExampleCreation => "Creación de ejemplos",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum Scheduler {
    Fsrs,
    Skill,
    None,
}

impl Scheduler {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fsrs => "fsrs",
            Self::Skill => "skill",
            Self::None => "none",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        [Self::Fsrs, Self::Skill, Self::None]
            .into_iter()
            .find(|v| v.as_str() == s)
    }
}

/// FSRS only for declarative states; any state may use `skill` or `none`.
pub fn scheduler_allowed(state: KnowledgeState, scheduler: Scheduler) -> bool {
    scheduler != Scheduler::Fsrs || state.is_declarative()
}

/// Message when a scheduler is not allowed for a state (Spanish, shown in the UI).
pub fn scheduler_problem(state: KnowledgeState, scheduler: Scheduler) -> Option<String> {
    (!scheduler_allowed(state, scheduler)).then(|| {
        format!(
            "«{}» se programa con el programador de habilidades: FSRS solo se usa con conocimiento declarativo, porque no hay evidencia verificada de que sus probabilidades de recuerdo valgan para el rendimiento",
            state.label()
        )
    })
}

/// A prompt template (data, see migration 0021).
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub key: String,
    pub domain_id: Option<String>,
    /// `None` = every card type of the domain.
    pub card_type_keys: Option<Vec<String>>,
    pub state: KnowledgeState,
    pub question_type: QuestionType,
    pub pattern: String,
    pub answer_refs: Vec<String>,
    pub requires: Vec<String>,
    pub scheduler: Scheduler,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PromptDraft {
    pub state: KnowledgeState,
    pub question_type: QuestionType,
    pub prompt: String,
    pub answer: String,
    pub options: Vec<String>,
    pub context: Value,
    pub scheduler: Scheduler,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Generated {
    pub template_key: String,
    /// `None` when the card lacks the data the template needs.
    pub draft: Option<PromptDraft>,
}

/// Templates that apply to a card: those of its domain and type; if the domain has none for the
/// type, the generic ones.
pub fn select_templates<'a>(
    templates: &'a [Template],
    domain_id: &str,
    type_key: &str,
) -> Vec<&'a Template> {
    let specific: Vec<&Template> = templates
        .iter()
        .filter(|t| t.domain_id.as_deref() == Some(domain_id))
        .filter(|t| {
            t.card_type_keys
                .as_ref()
                .is_none_or(|ks| ks.iter().any(|k| k == type_key))
        })
        .collect();
    if specific.is_empty() {
        templates.iter().filter(|t| t.domain_id.is_none()).collect()
    } else {
        specific
    }
}

fn mix(a: i64, b: i64) -> u64 {
    let mut x = (a as u64) ^ (b as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x
}

fn refs(spec: &str) -> Vec<String> {
    spec.split('|').map(str::to_string).collect()
}

/// Replaces `{ref}` placeholders; `None` if one cannot be resolved.
fn render(pattern: &str, card: &CardData, related_title: Option<&str>) -> Option<String> {
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let end = rest[start..].find('}')? + start;
        let key = &rest[start + 1..end];
        let value = if key == "related" {
            related_title.map(str::to_string)
        } else {
            card.first(&refs(key))
        }?;
        out.push_str(&value);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// The generic question in the words that fit the card type. The template keeps its key, so a
/// question that already has reviews is still the same one.
fn wording<'a>(t: &'a Template, card: &CardData) -> &'a str {
    match (t.key.as_str(), card.type_key.as_str()) {
        ("hi_short", "person") => "¿Quién fue «{title}»?",
        ("hi_short", "concept" | "interpretation") => "¿Qué es «{title}»?",
        ("hi_short", _) => "¿Qué fue «{title}»?",
        ("hu_explain", "technique" | "wordplay" | "joke" | "punchline" | "callback") => &t.pattern,
        ("hu_explain", _) => "Explica «{title}» con tus palabras",
        _ => &t.pattern,
    }
}

fn distractors(
    card: &CardData,
    all: &[CardData],
    answer_refs: &[String],
    correct: &str,
    wanted: usize,
) -> Option<Vec<String>> {
    let mut seen = BTreeSet::from([correct.to_lowercase()]);
    let mut pool: Vec<(u64, String)> = all
        .iter()
        .filter(|c| c.id != card.id && c.type_key == card.type_key)
        .filter_map(|c| {
            let text = c.first(answer_refs)?;
            Some((mix(card.id, c.id), text))
        })
        .collect();
    pool.sort();
    let picked: Vec<String> = pool
        .into_iter()
        .filter(|(_, t)| seen.insert(t.to_lowercase()))
        .map(|(_, t)| t)
        .take(wanted)
        .collect();
    (picked.len() >= wanted).then_some(picked)
}

fn date_display(c: &CardData) -> Option<String> {
    c.type_fields
        .get("date")
        .and_then(|v| {
            serde_json::from_value::<super::historical_date::HistoricalDate>(v.clone()).ok()
        })
        .map(|d| d.display.clone().unwrap_or_else(|| d.default_display()))
}

/// Generates the drafts for every applicable template of a card. `all` are the active cards of
/// the card's domain (including itself); `related_ids` the cards linked to it.
pub fn generate(
    card: &CardData,
    domain_id: &str,
    all: &[CardData],
    related_ids: &[i64],
    templates: &[Template],
) -> Vec<Generated> {
    let related: Vec<&CardData> = {
        let mut v: Vec<&CardData> = all
            .iter()
            .filter(|c| c.id != card.id && related_ids.contains(&c.id))
            .collect();
        v.sort_by(|a, b| a.title.cmp(&b.title).then(a.id.cmp(&b.id)));
        v
    };
    select_templates(templates, domain_id, &card.type_key)
        .into_iter()
        .map(|t| Generated {
            template_key: t.key.clone(),
            draft: draft_for(t, card, all, &related),
        })
        .collect()
}

fn draft_for(
    t: &Template,
    card: &CardData,
    all: &[CardData],
    related: &[&CardData],
) -> Option<PromptDraft> {
    let mut options = vec![];
    let mut context = json!({});
    let mut prompt_suffix: Option<String> = None;
    let mut answer_override: Option<String> = None;
    for req in &t.requires {
        if let Some(special) = req.strip_prefix('@') {
            let (name, n) = special.split_once(':').unwrap_or((special, ""));
            let n: usize = n.parse().unwrap_or(1);
            match name {
                "cloze" => {
                    let (sentence, answer) = cloze_of(card, &["title".to_string()])?;
                    context = json!({ "sentence": sentence });
                    answer_override = Some(answer);
                    prompt_suffix = Some(sentence);
                }
                "distractors" => {
                    let correct = card.first(&t.answer_refs)?;
                    let mut opts = distractors(card, all, &t.answer_refs, &correct, n)?;
                    opts.push(correct);
                    // Deterministic order, different per card.
                    Rng::new(card.id as u32).shuffle(&mut opts);
                    options = opts;
                }
                "timeline_peers" => {
                    card.type_fields.get("date")?;
                    let key = |c: &CardData| -> Option<i64> {
                        serde_json::from_value::<super::historical_date::HistoricalDate>(
                            c.type_fields.get("date")?.clone(),
                        )
                        .ok()
                        .map(|d| d.sort_key())
                    };
                    let mut peers: Vec<&CardData> = related
                        .iter()
                        .copied()
                        .filter(|c| key(c).is_some())
                        .collect();
                    let mut rest: Vec<&CardData> = all
                        .iter()
                        .filter(|c| {
                            c.id != card.id
                                && key(c).is_some()
                                && !peers.iter().any(|p| p.id == c.id)
                        })
                        .collect();
                    rest.sort_by_key(|c| mix(card.id, c.id));
                    peers.extend(rest);
                    peers.truncate(n);
                    if peers.len() < n {
                        return None;
                    }
                    let mut items: Vec<&CardData> = peers;
                    items.push(card);
                    items.sort_by_key(|c| (key(c), c.id));
                    context = json!({
                        "items": items.iter().map(|c| json!({
                            "id": c.id,
                            "title": c.title.trim(),
                            "date": date_display(c),
                        })).collect::<Vec<_>>()
                    });
                    answer_override = Some(
                        items
                            .iter()
                            .map(|c| match date_display(c) {
                                Some(d) => format!("{} ({d})", c.title.trim()),
                                None => c.title.trim().to_string(),
                            })
                            .collect::<Vec<_>>()
                            .join(" → "),
                    );
                }
                "related" => {
                    if related.len() < n {
                        return None;
                    }
                }
                _ => return None,
            }
        } else if card.first(&refs(req)).is_none() {
            return None;
        }
    }
    let pattern = wording(t, card);
    let mut prompt = render(pattern, card, related.first().map(|c| c.title.trim()))?;
    if let Some(s) = prompt_suffix {
        prompt = format!("{prompt}: {s}");
    }
    // When the question already names the card, a field that only repeats its title is no answer.
    let asks_title = t.pattern.contains("{title}");
    let title = normalize(&card.title);
    let answer = answer_override
        .or_else(|| {
            t.answer_refs
                .iter()
                .filter_map(|r| card.field(r))
                .find(|v| !asks_title || normalize(v) != title)
        })
        .unwrap_or_default();
    Some(PromptDraft {
        state: t.state,
        question_type: t.question_type,
        prompt,
        answer,
        options,
        context,
        scheduler: t.scheduler,
    })
}

#[cfg(test)]
#[path = "retrieval_prompt_tests.rs"]
mod tests;
