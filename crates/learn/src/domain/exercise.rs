//! Deterministic exercise generation and evaluation for the learning engines (no LLM).
//! Exercises are built from the user's cards and the method parameters of the registry. The
//! same method, cards and seed always produce the same exercise, so the answer never travels
//! to the UI before the attempt: it is recomputed when the attempt is submitted.
//!
//! Product conventions (not evidence-based values): rubric outcome rule (all criteria = success,
//! at least half = partial), ordering rule (all adjacent pairs = success, at least half =
//! partial) and the delayed-recall threshold of one calendar day (UTC).
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::historical_date::{iso_day_number, DateCertainty, HistoricalDate};
use super::knowledge_status::RetrievalOutcome;
use super::methodology::{
    Assessment, AssessmentKind, Interaction, PracticeMethod, TaskField, ANY_CONTENT,
};
use super::profile_rules::has_unsafe_chars;
use crate::error::Issue;

pub const RESPONSE_MAX: usize = 5_000;
pub const RESPONSES_MAX: usize = 20;

/// A card as the exercise engine sees it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CardData {
    pub id: i64,
    pub title: String,
    pub type_key: String,
    pub type_label: String,
    /// General fields by name (see `methodology::GENERAL_FIELDS`).
    pub general: BTreeMap<String, String>,
    pub type_fields: Map<String, Value>,
    /// Labels of the card type's own fields.
    pub type_field_labels: BTreeMap<String, String>,
    pub examples: Vec<String>,
    pub created_at: String,
}

fn general_label(name: &str) -> &'static str {
    match name {
        "title" => "Título",
        "short_definition" => "Definición breve",
        "explanation" => "Explicación",
        "own_explanation" => "Tu explicación",
        "context" => "Contexto",
        "notes" => "Notas",
        "personal_example" => "Ejemplo personal",
        "real_world_application" => "Aplicación real",
        _ => "Campo",
    }
}

fn value_text(v: &Value) -> Option<String> {
    let s = match v {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        Value::Array(a) => a
            .iter()
            .filter_map(|x| x.as_str().map(str::trim).filter(|s| !s.is_empty()))
            .collect::<Vec<_>>()
            .join("; "),
        Value::Object(_) => serde_json::from_value::<HistoricalDate>(v.clone())
            .ok()
            .map(|d| d.display.clone().unwrap_or_else(|| d.default_display()))?,
        _ => String::new(),
    };
    (!s.is_empty()).then_some(s)
}

impl CardData {
    /// Text of a field reference: a general field name or `t.<type field key>`.
    pub fn field(&self, r: &str) -> Option<String> {
        if r == "title" {
            let t = self.title.trim();
            return (!t.is_empty()).then(|| t.to_string());
        }
        match r.strip_prefix("t.") {
            Some(k) => self.type_fields.get(k).and_then(value_text),
            None => self
                .general
                .get(r)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        }
    }

    pub fn first(&self, refs: &[String]) -> Option<String> {
        refs.iter().find_map(|r| self.field(r))
    }

    pub fn field_label(&self, r: &str) -> String {
        match r.strip_prefix("t.") {
            Some(k) => self
                .type_field_labels
                .get(k)
                .cloned()
                .unwrap_or_else(|| k.to_string()),
            None => general_label(r).to_string(),
        }
    }

    pub fn list(&self, key: &str) -> Vec<String> {
        match self.type_fields.get(key) {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|x| x.as_str().map(str::trim).filter(|s| !s.is_empty()))
                .map(String::from)
                .collect(),
            _ => vec![],
        }
    }

    pub fn date(&self, field: &str) -> Option<HistoricalDate> {
        let key = field.strip_prefix("t.")?;
        serde_json::from_value(self.type_fields.get(key)?.clone()).ok()
    }

    pub fn is_interpretation(&self) -> bool {
        self.type_key == "interpretation"
    }
}

/// Whether a card's type is accepted by a method.
pub fn accepts(method: &PracticeMethod, type_key: &str) -> bool {
    method
        .content_types
        .iter()
        .any(|c| c == ANY_CONTENT || c == type_key)
}

/// Small deterministic PRNG (xorshift64*), enough for shuffling exercises.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(u64::from(seed) ^ 0x9E37_79B9_7F4A_7C15 | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }

    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i + 1);
            v.swap(i, j);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum DateFlag {
    Approximate,
    Uncertain,
    Disputed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ExerciseItem {
    pub id: i64,
    pub title: String,
    pub type_label: String,
    /// Shown before the attempt (never the answer of a retrieval exercise).
    pub summary: String,
    pub is_interpretation: bool,
    /// Competing interpretations recorded on an interpretation card.
    pub competing_interpretations: Vec<String>,
    pub date_flag: Option<DateFlag>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Exercise {
    pub method_key: String,
    pub interaction: Interaction,
    pub seed: u32,
    /// Selected cards, in canonical (selection) order: send them back with the attempt.
    pub item_ids: Vec<i64>,
    /// Cards in display order (shuffled for ordering exercises).
    pub items: Vec<ExerciseItem>,
    pub prompt: String,
    pub instructions: String,
    pub options: Vec<String>,
    pub fields: Vec<TaskField>,
    pub min_responses: Option<u32>,
    pub response_label: Option<String>,
    pub seconds: Option<u32>,
    pub repeatable: bool,
    pub repeat_after_days: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "status")]
#[ts(export, export_to = "learn/", rename = "GeneratedExercise")]
pub enum Generated {
    Ready(Exercise),
    Insufficient { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ModelEntry {
    pub item_id: i64,
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct OrderedEntry {
    pub id: i64,
    pub title: String,
    pub date: String,
}

/// What is revealed after the attempt.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "ExerciseFeedback")]
pub struct Feedback {
    pub answer: Option<String>,
    pub correct_option: Option<String>,
    pub correct_order: Vec<OrderedEntry>,
    pub model: Vec<ModelEntry>,
    pub examples: Vec<String>,
}

fn insufficient(reason: impl Into<String>) -> Generated {
    Generated::Insufficient {
        reason: reason.into(),
    }
}

fn summary_of(c: &CardData) -> String {
    c.field("short_definition").unwrap_or_default()
}

fn item_of(c: &CardData, with_summary: bool) -> ExerciseItem {
    ExerciseItem {
        id: c.id,
        title: c.title.clone(),
        type_label: c.type_label.clone(),
        summary: if with_summary {
            summary_of(c)
        } else {
            String::new()
        },
        is_interpretation: c.is_interpretation(),
        competing_interpretations: if c.is_interpretation() {
            c.list("competing_interpretations")
        } else {
            vec![]
        },
        date_flag: None,
    }
}

fn date_flag(d: &HistoricalDate) -> Option<DateFlag> {
    match d.certainty {
        DateCertainty::Certain => None,
        DateCertainty::Approximate => Some(DateFlag::Approximate),
        DateCertainty::Uncertain => Some(DateFlag::Uncertain),
        DateCertainty::Disputed => Some(DateFlag::Disputed),
    }
}

/// Position (byte range) of `needle` inside `hay`, ignoring letter case.
pub fn find_ci(hay: &str, needle: &str) -> Option<(usize, usize)> {
    let n: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    if n.is_empty() {
        return None;
    }
    for (start, _) in hay.char_indices() {
        let mut matched = 0;
        for (i, ch) in hay[start..].char_indices() {
            let lower: Vec<char> = ch.to_lowercase().collect();
            if n.len() < matched + lower.len() || n[matched..matched + lower.len()] != lower[..] {
                break;
            }
            matched += lower.len();
            if matched == n.len() {
                return Some((start, start + i + ch.len_utf8()));
            }
        }
    }
    None
}

pub(crate) fn cloze_of(c: &CardData, target: &[String]) -> Option<(String, String)> {
    let t = c.first(target)?;
    c.examples.iter().find_map(|ex| {
        let (s, e) = find_ci(ex, &t)?;
        Some((
            format!("{}____{}", &ex[..s], &ex[e..]),
            ex[s..e].to_string(),
        ))
    })
}

/// Pairs of collocation options for `target` (correct answer + distractors from other cards).
fn collocation_pool(target: &CardData, others: &[&CardData]) -> (Vec<String>, Vec<String>) {
    let own = target.list("collocations");
    let own_norm: BTreeSet<String> = own.iter().map(|s| s.to_lowercase()).collect();
    let mut seen = BTreeSet::new();
    let distractors = others
        .iter()
        .flat_map(|c| c.list("collocations"))
        .filter(|s| !own_norm.contains(&s.to_lowercase()) && seen.insert(s.to_lowercase()))
        .collect();
    (own, distractors)
}

/// Generates an exercise. `candidates` are the active cards of the domain accepted by the
/// method; `requested` optionally fixes which cards to use (in that order).
pub fn generate(
    method: &PracticeMethod,
    candidates: &[CardData],
    requested: &[i64],
    seed: u32,
) -> Generated {
    generate_scoped(method, candidates, requested, seed, None)
}

/// Like `generate`, but when no cards are requested the main cards are picked only among
/// `focus` (a Focus session's scope). Distractors still come from every candidate.
pub fn generate_scoped(
    method: &PracticeMethod,
    candidates: &[CardData],
    requested: &[i64],
    seed: u32,
    focus: Option<&[i64]>,
) -> Generated {
    let p = &method.params;
    // Two streams: card selection and option/display shuffling. Regenerating an exercise from
    // its own card ids (no selection) must give the same options and order.
    let mut rng = Rng::new(seed);
    let mut pick_rng = Rng::new(seed.rotate_left(16) ^ 0x5bd1_e995);
    let pool: Vec<&CardData> = candidates
        .iter()
        .filter(|c| accepts(method, &c.type_key))
        .collect();
    let mut chosen: Vec<&CardData> = Vec::new();
    for id in requested {
        match pool.iter().find(|c| c.id == *id) {
            Some(c) if !chosen.iter().any(|x| x.id == *id) => chosen.push(c),
            Some(_) => return insufficient("La misma tarjeta está repetida"),
            None => {
                return insufficient("Esa tarjeta no existe o no es compatible con este método")
            }
        }
    }
    let base = |items: Vec<ExerciseItem>, ids: Vec<i64>, prompt: String| Exercise {
        method_key: method.key.clone(),
        interaction: method.interaction,
        seed,
        item_ids: ids,
        items,
        prompt,
        instructions: method.instructions.clone(),
        options: vec![],
        fields: p.fields.clone(),
        min_responses: p.min_responses,
        response_label: p.response_label.clone(),
        seconds: p.seconds,
        repeatable: p.repeatable,
        repeat_after_days: p.repeat_after_days,
    };
    // Picks `n` eligible cards: the requested ones (checked) or a seeded shuffle of the pool.
    let mut pick = |eligible: &dyn Fn(&CardData) -> bool, n: usize| -> Option<Vec<&CardData>> {
        if !chosen.is_empty() {
            return chosen.iter().all(|c| eligible(c)).then(|| chosen.clone());
        }
        let mut e: Vec<&CardData> = pool
            .iter()
            .copied()
            .filter(|c| eligible(c) && focus.is_none_or(|f| f.contains(&c.id)))
            .collect();
        e.sort_by_key(|c| c.id);
        pick_rng.shuffle(&mut e);
        e.truncate(n);
        Some(e)
    };

    match method.interaction {
        Interaction::Recall => {
            let ok = |c: &CardData| {
                c.first(&p.prompt_field).is_some() && c.first(&p.answer_field).is_some()
            };
            let Some(sel) = pick(&ok, 1).filter(|s| !s.is_empty()) else {
                return insufficient(format!(
                    "Hace falta una tarjeta con «{}» y «{}» rellenos",
                    labels_of(&pool, &p.prompt_field),
                    labels_of(&pool, &p.answer_field)
                ));
            };
            let c = sel[0];
            let prompt = c.first(&p.prompt_field).unwrap_or_default();
            // The summary may be the answer: show only title and type.
            Generated::Ready(base(vec![item_of(c, false)], vec![c.id], prompt))
        }
        Interaction::Cloze => {
            let ok = |c: &CardData| cloze_of(c, &p.target_field).is_some();
            let Some(sel) = pick(&ok, 1).filter(|s| !s.is_empty()) else {
                return insufficient(
                    "Hace falta una tarjeta con una frase de ejemplo que contenga la expresión",
                );
            };
            let c = sel[0];
            let (prompt, _) = cloze_of(c, &p.target_field).unwrap_or_default();
            let mut it = item_of(c, false);
            it.title = String::new();
            Generated::Ready(base(vec![it], vec![c.id], prompt))
        }
        Interaction::Choice => {
            let n_opts = p.options.unwrap_or(4).max(2) as usize;
            match p.mode.as_deref() {
                Some("collocation") => {
                    let ok = |c: &CardData| {
                        let others: Vec<&CardData> =
                            pool.iter().copied().filter(|o| o.id != c.id).collect();
                        let (own, d) = collocation_pool(c, &others);
                        !own.is_empty() && !d.is_empty()
                    };
                    let Some(sel) = pick(&ok, 1).filter(|s| !s.is_empty()) else {
                        return insufficient("Hacen falta tarjetas con colocaciones (al menos dos tarjetas con colocaciones distintas)");
                    };
                    let c = sel[0];
                    let others: Vec<&CardData> =
                        pool.iter().copied().filter(|o| o.id != c.id).collect();
                    let (own, mut d) = collocation_pool(c, &others);
                    let correct = own[rng.below(own.len())].clone();
                    rng.shuffle(&mut d);
                    d.truncate(n_opts - 1);
                    let mut options = d;
                    options.push(correct);
                    rng.shuffle(&mut options);
                    let prompt = c
                        .first(&["t.english_text".into(), "title".into()])
                        .unwrap_or_default();
                    let mut ex = base(vec![item_of(c, false)], vec![c.id], prompt);
                    ex.options = options;
                    Generated::Ready(ex)
                }
                _ => {
                    let ok = |c: &CardData| !c.examples.is_empty();
                    let distinct_titles: BTreeSet<String> =
                        pool.iter().map(|c| c.title.trim().to_lowercase()).collect();
                    let Some(sel) =
                        pick(&ok, 1).filter(|s| !s.is_empty() && distinct_titles.len() >= 2)
                    else {
                        return insufficient("Hacen falta al menos dos tarjetas de este tipo, una de ellas con ejemplo");
                    };
                    let c = sel[0];
                    let example = c.examples[rng.below(c.examples.len())].clone();
                    let mut seen = BTreeSet::from([c.title.trim().to_lowercase()]);
                    let mut d: Vec<String> = pool
                        .iter()
                        .filter(|o| o.id != c.id && seen.insert(o.title.trim().to_lowercase()))
                        .map(|o| o.title.clone())
                        .collect();
                    d.sort();
                    rng.shuffle(&mut d);
                    d.truncate(n_opts - 1);
                    let mut options = d;
                    options.push(c.title.clone());
                    rng.shuffle(&mut options);
                    let mut it = item_of(c, false);
                    it.title = String::new();
                    let mut ex = base(vec![it], vec![c.id], example);
                    ex.options = options;
                    Generated::Ready(ex)
                }
            }
        }
        Interaction::Ordering => {
            let field = p.date_field.clone().unwrap_or_default();
            let min = p.min_items.unwrap_or(3) as usize;
            let max = p.max_items.unwrap_or(6) as usize;
            let ok = |c: &CardData| c.date(&field).is_some();
            let sel = pick(&ok, max).unwrap_or_default();
            if sel.len() < min {
                return insufficient(format!(
                    "Hacen falta al menos {min} tarjetas con fecha para ordenar"
                ));
            }
            let ids: Vec<i64> = sel.iter().map(|c| c.id).collect();
            let mut display: Vec<&CardData> = sel.clone();
            // Avoid presenting the solution: reshuffle a few times if already in order.
            for _ in 0..8 {
                rng.shuffle(&mut display);
                let order: Vec<i64> = display.iter().map(|c| c.id).collect();
                if order_outcome(&sel, &field, &order) != Some(RetrievalOutcome::Success) {
                    break;
                }
            }
            let items = display
                .iter()
                .map(|c| {
                    let mut it = item_of(c, false);
                    it.date_flag = c.date(&field).as_ref().and_then(date_flag);
                    it
                })
                .collect();
            Generated::Ready(base(items, ids, method.instructions.clone()))
        }
        Interaction::Structured | Interaction::MultiResponse | Interaction::Oral => {
            let min = p.min_items.unwrap_or(1) as usize;
            let max = p.max_items.unwrap_or(min as u32) as usize;
            let req = p.require_field.clone();
            let ok = move |c: &CardData| req.as_deref().is_none_or(|f| c.field(f).is_some());
            let sel = pick(&ok, max).unwrap_or_default();
            if sel.len() < min {
                if p.item_optional && chosen.is_empty() {
                    return Generated::Ready(base(vec![], vec![], method.instructions.clone()));
                }
                let what = match &p.require_field {
                    Some(f) => format!(" con «{}»", labels_of(&pool, std::slice::from_ref(f))),
                    None => String::new(),
                };
                return insufficient(if min > 1 {
                    format!("Hacen falta al menos {min} tarjetas compatibles{what}")
                } else {
                    format!("Hace falta una tarjeta compatible{what}")
                });
            }
            let prompt = match sel.as_slice() {
                [one] => one
                    .first(&p.prompt_field)
                    .unwrap_or_else(|| one.title.clone()),
                many => many
                    .iter()
                    .map(|c| c.title.as_str())
                    .collect::<Vec<_>>()
                    .join(" · "),
            };
            let items = sel.iter().map(|c| item_of(c, true)).collect();
            Generated::Ready(base(items, sel.iter().map(|c| c.id).collect(), prompt))
        }
        Interaction::Log => Generated::Ready(base(vec![], vec![], method.instructions.clone())),
    }
}

fn labels_of(pool: &[&CardData], refs: &[String]) -> String {
    refs.iter()
        .map(|r| {
            pool.first()
                .map(|c| c.field_label(r))
                .unwrap_or_else(|| match r.strip_prefix("t.") {
                    Some(k) => k.replace('_', " "),
                    None => general_label(r).to_string(),
                })
        })
        .collect::<Vec<_>>()
        .join(" o ")
}

/// Outcome of an ordering: adjacent pairs in non-decreasing chronological order (overlapping
/// ranges and ties count as correct). `None` if `order` is not a permutation of the cards.
pub fn order_outcome(cards: &[&CardData], field: &str, order: &[i64]) -> Option<RetrievalOutcome> {
    let ids: BTreeSet<i64> = cards.iter().map(|c| c.id).collect();
    let given: BTreeSet<i64> = order.iter().copied().collect();
    if order.len() != cards.len() || ids != given {
        return None;
    }
    let date = |id: i64| {
        cards
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.date(field))
    };
    let pairs = order.len().saturating_sub(1);
    if pairs == 0 {
        return Some(RetrievalOutcome::Success);
    }
    let ok = order
        .windows(2)
        .filter(|w| match (date(w[0]), date(w[1])) {
            (Some(a), Some(b)) => {
                let b_end = b.end.map_or(b.start.sort_key(), |e| e.sort_key());
                a.start.sort_key() <= b_end
            }
            _ => false,
        })
        .count();
    Some(if ok == pairs {
        RetrievalOutcome::Success
    } else if ok * 2 >= pairs {
        RetrievalOutcome::Partial
    } else {
        RetrievalOutcome::Fail
    })
}

/// Rubric rule (product convention): all criteria met = success, at least half = partial.
pub fn rubric_outcome(met: usize, total: usize) -> RetrievalOutcome {
    if total == 0 || met == total {
        RetrievalOutcome::Success
    } else if met * 2 >= total {
        RetrievalOutcome::Partial
    } else {
        RetrievalOutcome::Fail
    }
}

/// Feedback revealed after the attempt, recomputed from the same inputs as the exercise.
pub fn feedback(method: &PracticeMethod, ex: &Exercise, cards: &[CardData]) -> Feedback {
    let p = &method.params;
    let card = |id: i64| cards.iter().find(|c| c.id == id);
    let mut fb = Feedback::default();
    for id in &ex.item_ids {
        let Some(c) = card(*id) else { continue };
        for r in &p.model_fields {
            if let Some(v) = c.field(r) {
                fb.model.push(ModelEntry {
                    item_id: c.id,
                    label: c.field_label(r),
                    value: v,
                });
            }
        }
        if p.show_examples {
            fb.examples.extend(c.examples.iter().cloned());
        }
        if c.is_interpretation() {
            let competing = c.list("competing_interpretations");
            if !competing.is_empty() {
                fb.model.push(ModelEntry {
                    item_id: c.id,
                    label: "Interpretaciones en disputa".into(),
                    value: competing.join("; "),
                });
            }
        }
    }
    let first = ex.item_ids.first().and_then(|id| card(*id));
    match method.interaction {
        Interaction::Recall => {
            fb.answer = first.and_then(|c| c.first(&p.answer_field));
            if let Some(own) = first.and_then(|c| c.field("own_explanation")) {
                fb.model.push(ModelEntry {
                    item_id: first.map_or(0, |c| c.id),
                    label: "Tu explicación guardada".into(),
                    value: own,
                });
            }
        }
        Interaction::Cloze => {
            fb.answer = first
                .and_then(|c| cloze_of(c, &p.target_field))
                .map(|(_, a)| a);
            fb.examples = first.map(|c| c.examples.clone()).unwrap_or_default();
        }
        Interaction::Choice => {
            fb.correct_option = match p.mode.as_deref() {
                Some("collocation") => first
                    .map(|c| c.list("collocations"))
                    .and_then(|own| ex.options.iter().find(|o| own.contains(o)).cloned()),
                _ => first.map(|c| c.title.clone()),
            };
            fb.answer = fb.correct_option.clone();
        }
        Interaction::Ordering => {
            let field = p.date_field.clone().unwrap_or_default();
            let mut sel: Vec<&CardData> = ex.item_ids.iter().filter_map(|id| card(*id)).collect();
            sel.sort_by_key(|c| (c.date(&field).map_or(i64::MAX, |d| d.sort_key()), c.id));
            fb.correct_order = sel
                .iter()
                .map(|c| OrderedEntry {
                    id: c.id,
                    title: c.title.clone(),
                    date: c.field(&field).unwrap_or_default(),
                })
                .collect();
        }
        _ => {}
    }
    fb
}

/// What the user submits for an exercise.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct AttemptAnswer {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub self_outcome: Option<RetrievalOutcome>,
    #[serde(default)]
    pub choice: Option<String>,
    #[serde(default)]
    pub order: Vec<i64>,
    #[serde(default)]
    pub fields: Map<String, Value>,
    #[serde(default)]
    pub responses: Vec<String>,
    /// Rubric criterion key → met.
    #[serde(default)]
    pub rubric: BTreeMap<String, bool>,
    #[serde(default)]
    pub notes: String,
}

fn text_ok(s: &str) -> bool {
    s.chars().count() <= RESPONSE_MAX && !has_unsafe_chars(s)
}

/// Validates an answer and computes its outcome.
pub fn evaluate(
    method: &PracticeMethod,
    assessment: &Assessment,
    ex: &Exercise,
    cards: &[CardData],
    a: &AttemptAnswer,
) -> Result<Option<RetrievalOutcome>, Vec<Issue>> {
    let mut issues = Vec::new();
    if !text_ok(&a.text) {
        issues.push(Issue::new(
            "answer.text",
            "Respuesta no válida o demasiado larga",
        ));
    }
    if !text_ok(&a.notes) {
        issues.push(Issue::new("answer.notes", "Notas no válidas"));
    }
    if a.responses.len() > RESPONSES_MAX || a.responses.iter().any(|r| !text_ok(r)) {
        issues.push(Issue::new("answer.responses", "Respuestas no válidas"));
    }
    // An attempt cannot be edited or deleted: what its method does not use is limited too.
    if a.choice.as_deref().is_some_and(|c| !text_ok(c)) {
        issues.push(Issue::new("answer.choice", "Opción no válida"));
    }
    if a.order.len() > RESPONSES_MAX {
        issues.push(Issue::new("answer.order", "Orden no válido"));
    }
    if a.rubric
        .keys()
        .any(|k| !assessment.criteria.iter().any(|c| c.key == *k))
    {
        issues.push(Issue::new("answer.rubric", "Criterio desconocido"));
    }
    let allowed: BTreeMap<&str, &str> = method
        .params
        .fields
        .iter()
        .map(|f| (f.key.as_str(), f.kind.as_str()))
        .collect();
    for (k, v) in &a.fields {
        let ok = match (allowed.get(k.as_str()), v) {
            (Some(&"list"), Value::Array(items)) => {
                items.len() <= RESPONSES_MAX
                    && items.iter().all(|x| x.as_str().is_some_and(text_ok))
            }
            (Some(_), Value::String(s)) => text_ok(s),
            _ => false,
        };
        if !ok {
            issues.push(Issue::new(format!("answer.fields.{k}"), "Campo no válido"));
        }
    }
    if method.interaction == Interaction::MultiResponse
        && a.responses.iter().all(|r| r.trim().is_empty())
    {
        issues.push(Issue::new(
            "answer.responses",
            "Escribe al menos una respuesta",
        ));
    }
    let filled = a.fields.values().any(|v| value_text(v).is_some());
    if matches!(
        method.interaction,
        Interaction::Structured | Interaction::Log
    ) && !filled
    {
        issues.push(Issue::new("answer.fields", "Completa al menos un apartado"));
    }

    let outcome = match assessment.kind {
        AssessmentKind::SelfRating => match a.self_outcome {
            Some(o) => Some(o),
            None => {
                issues.push(Issue::new(
                    "answer.selfOutcome",
                    "Indica si acertaste, fue parcial o fallaste",
                ));
                None
            }
        },
        AssessmentKind::AutoCheck => match method.interaction {
            Interaction::Choice => {
                let fb = feedback(method, ex, cards);
                match &a.choice {
                    Some(c) if ex.options.contains(c) => {
                        Some(if Some(c) == fb.correct_option.as_ref() {
                            RetrievalOutcome::Success
                        } else {
                            RetrievalOutcome::Fail
                        })
                    }
                    _ => {
                        issues.push(Issue::new("answer.choice", "Elige una de las opciones"));
                        None
                    }
                }
            }
            Interaction::Ordering => {
                let field = method.params.date_field.clone().unwrap_or_default();
                let sel: Vec<&CardData> = ex
                    .item_ids
                    .iter()
                    .filter_map(|id| cards.iter().find(|c| c.id == *id))
                    .collect();
                match order_outcome(&sel, &field, &a.order) {
                    Some(o) => Some(o),
                    None => {
                        issues.push(Issue::new(
                            "answer.order",
                            "El orden no contiene las tarjetas del ejercicio",
                        ));
                        None
                    }
                }
            }
            _ => None,
        },
        AssessmentKind::Rubric | AssessmentKind::ReferenceScales => {
            let keys: BTreeSet<&str> = assessment.criteria.iter().map(|c| c.key.as_str()).collect();
            if keys.iter().any(|k| !a.rubric.contains_key(*k)) {
                issues.push(Issue::new(
                    "answer.rubric",
                    "Revisa todos los criterios de la rúbrica",
                ));
            }
            let met = a.rubric.values().filter(|v| **v).count();
            Some(rubric_outcome(met, keys.len()))
        }
    };
    if issues.is_empty() {
        Ok(outcome)
    } else {
        Err(issues)
    }
}

/// Delayed recall (product convention): at least one calendar day (UTC) after the previous
/// attempt of the same method on the same card or, without one, after the card was created.
pub fn is_delayed(
    previous: Option<&str>,
    card_created_at: &str,
    occurred_at: &str,
) -> Option<bool> {
    let reference = previous.unwrap_or(card_created_at);
    Some(iso_day_number(occurred_at)? - iso_day_number(reference)? >= 1)
}

/// Whole days between two ISO timestamps (for task repetition).
pub fn days_between(earlier: &str, later: &str) -> Option<i64> {
    Some(iso_day_number(later)? - iso_day_number(earlier)?)
}

#[cfg(test)]
#[path = "exercise_tests.rs"]
mod tests;
