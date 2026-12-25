//! Exercise formats: ways of asking about the user's own cards that correct themselves. A format
//! is code, not a methodology row: it presents a question the card already has, or works as a
//! warm-up that leaves no evidence. Pure and deterministic for a given seed.
use std::collections::BTreeSet;

use serde::Serialize;
use ts_rs::TS;

use super::answer_check::{canonical, meanings, wordings};
use super::exercise::{find_ci, CardData, Rng};
use super::historical_date::{DateCertainty, DatePrecision, HistoricalDate};
use super::knowledge::normalize;
use super::methodology::Criterion;
use super::retrieval_prompt::KnowledgeState;
use super::speaking::SpeakingTask;

/// Options of a closed question (convention).
pub const OPTIONS: usize = 4;
/// Cards of one matching board and of one timeline (convention).
pub const PAIRS: usize = 4;
/// Cards considered close to another one in the path (convention).
const NEAR: usize = 12;
const TEXT_MAX: usize = 110;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum Format {
    /// The card itself, before asking anything.
    Card,
    Match,
    Listen,
    Dictation,
    OrderWords,
    Translate,
    Century,
    Who,
    Before,
    Timeline,
    Device,
    TrueFalse,
    Minute,
    Technique,
    Punchlines,
    /// Choose the right meaning (or the right term for a description).
    Choice,
    /// Fill the gap of an example sentence.
    Gap,
    /// Write the right form of a common mistake.
    Fix,
    /// Free recall with self-assessment.
    Recall,
    /// Two own sentences or examples.
    Sentence,
    /// Say a whole sentence in English before seeing it.
    Say,
    /// Speaking task with time to prepare and a model answer afterwards.
    Speak,
}

impl Format {
    pub fn parse(s: &str) -> Option<Self> {
        CATALOGUE.iter().find(|d| d.key == s).map(|d| d.format)
    }
}

/// One entry of the "Practicar" gallery.
pub struct FormatDef {
    pub format: Format,
    pub key: &'static str,
    /// Domains it is made for; empty = any domain.
    pub domains: &'static [&'static str],
    /// Knowledge state it trains, if its result can count as evidence.
    pub state: Option<KnowledgeState>,
    pub needs: &'static str,
    pub audio: bool,
}

const fn def(
    format: Format,
    key: &'static str,
    domains: &'static [&'static str],
    state: Option<KnowledgeState>,
    needs: &'static str,
) -> FormatDef {
    FormatDef {
        format,
        key,
        domains,
        state,
        needs,
        audio: matches!(format, Format::Listen | Format::Dictation),
    }
}

const EN: &[&str] = &["english"];
const HI: &[&str] = &["history"];
const RH: &[&str] = &["rhetoric"];
const HU: &[&str] = &["humor"];

pub const CATALOGUE: &[FormatDef] = &[
    def(
        Format::Match,
        "match",
        &[],
        Some(KnowledgeState::Recognition),
        "Hacen falta al menos 4 tarjetas con definición",
    ),
    def(
        Format::Listen,
        "listen",
        EN,
        Some(KnowledgeState::Recognition),
        "Hacen falta al menos 4 expresiones con significado",
    ),
    def(
        Format::Dictation,
        "dictation",
        EN,
        None,
        "Hace falta una expresión con una frase de ejemplo de 4 a 12 palabras",
    ),
    def(
        Format::OrderWords,
        "order_words",
        EN,
        None,
        "Hace falta una expresión con una frase de ejemplo de 4 a 12 palabras",
    ),
    def(
        Format::Translate,
        "translate",
        EN,
        Some(KnowledgeState::MeaningRecall),
        "Hace falta una expresión con su significado en español",
    ),
    def(
        Format::Say,
        "say",
        EN,
        None,
        "Hace falta una expresión con una frase de ejemplo traducida de 4 a 12 palabras",
    ),
    def(
        Format::Speak,
        "speak",
        EN,
        Some(KnowledgeState::SpokenProduction),
        "",
    ),
    def(
        Format::Timeline,
        "timeline",
        HI,
        Some(KnowledgeState::ContextualUse),
        "Hacen falta al menos 3 tarjetas con fechas que no se solapen",
    ),
    def(
        Format::Century,
        "century",
        HI,
        None,
        "Hace falta una tarjeta con una fecha segura",
    ),
    def(
        Format::Who,
        "who",
        HI,
        None,
        "Hacen falta al menos 4 tarjetas con definición",
    ),
    def(
        Format::Before,
        "before",
        HI,
        None,
        "Hacen falta al menos 2 tarjetas con fechas que no se solapen",
    ),
    def(
        Format::Device,
        "device",
        RH,
        Some(KnowledgeState::Recognition),
        "Hacen falta al menos 4 recursos y uno con ejemplo",
    ),
    def(
        Format::TrueFalse,
        "true_false",
        &["rhetoric", "history"],
        None,
        "Hacen falta al menos 2 tarjetas del mismo tipo con definición",
    ),
    def(
        Format::Minute,
        "minute",
        RH,
        Some(KnowledgeState::SpokenProduction),
        "",
    ),
    def(
        Format::Technique,
        "technique",
        HU,
        Some(KnowledgeState::Recognition),
        "Hacen falta al menos 4 técnicas y una con ejemplo",
    ),
    def(
        Format::Punchlines,
        "punchlines",
        HU,
        Some(KnowledgeState::WrittenProduction),
        "Hace falta una tarjeta de técnica",
    ),
];

/// A card with what the formats need beyond `CardData`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Material {
    pub card: CardData,
    /// (text, translation) of every example.
    pub examples: Vec<(String, String)>,
    /// The user has already been asked about it, or meets it in this session.
    pub met: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct StepOption {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Pair {
    pub item_id: i64,
    pub left: String,
    pub right: String,
    /// Recognition question this pair answers, when it can be recorded.
    pub prompt_id: Option<i64>,
}

/// How the result of a step is saved. `None` = warm-up, nothing is recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(export, export_to = "learn/")]
pub enum Record {
    None,
    /// `record_review` on this question.
    Review {
        prompt_id: i64,
    },
    /// `submit_practice_attempt` with this method, and `log_prompt_practice` if there is a question.
    Practice {
        method_key: String,
        item_ids: Vec<i64>,
        prompt_id: Option<i64>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum Phase {
    Meet,
    Recognise,
    Recall,
    Use,
}

/// What the answer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum Target {
    /// Answer in the user's language (meaning).
    Meaning,
    /// Answer with the term itself (form).
    Term,
}

/// What a speaking task adds to its question (situation in `detail`, model in `answer`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct TaskGuide {
    pub points: Vec<String>,
    /// Expressions to try. The first one is the card the attempt counts for, if there is one.
    pub useful: Vec<String>,
    pub follow_up: String,
    pub prepare_seconds: u32,
    /// Time of the optional second attempt.
    pub repeat_seconds: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Step {
    pub id: String,
    pub phase: Phase,
    pub format: Format,
    /// Cards of the step. When only one of them is being asked, it goes first.
    pub item_ids: Vec<i64>,
    pub question: String,
    /// Secondary line of the question (translation, definition, support card).
    pub detail: String,
    pub options: Vec<StepOption>,
    /// Ids of the right options; for ordering formats, in the right order.
    pub correct: Vec<String>,
    pub pairs: Vec<Pair>,
    pub accepted: Vec<String>,
    pub target: Option<Target>,
    /// Answer shown after the attempt.
    pub answer: String,
    pub explanation: String,
    pub hints: Vec<String>,
    /// English text read aloud by the system voice.
    pub speak: Option<String>,
    pub seconds: Option<u32>,
    pub min_responses: u32,
    pub criteria: Vec<Criterion>,
    pub task: Option<TaskGuide>,
    pub record: Record,
}

impl Step {
    pub fn new(phase: Phase, format: Format, items: &[&Material]) -> Self {
        Self {
            id: String::new(),
            phase,
            format,
            item_ids: items.iter().map(|m| m.card.id).collect(),
            question: String::new(),
            detail: String::new(),
            options: vec![],
            correct: vec![],
            pairs: vec![],
            accepted: vec![],
            target: None,
            answer: String::new(),
            explanation: String::new(),
            hints: vec![],
            speak: None,
            seconds: None,
            min_responses: 1,
            criteria: vec![],
            task: None,
            record: Record::None,
        }
    }
}

// ---------- text helpers ----------

/// First sentence, or whole words up to `max` characters.
pub fn clip(text: &str, max: usize) -> String {
    let t = text.trim();
    if t.chars().count() <= max {
        return t.to_string();
    }
    if let Some(i) = t.find(". ").filter(|i| t[..*i].chars().count() < max) {
        return t[..=i].to_string();
    }
    let mut out = String::new();
    for w in t.split_whitespace() {
        if out.chars().count() + w.chars().count() + 2 > max {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    format!("{}…", out.trim_end_matches([',', ';', ':', '.']))
}

/// Meaning of a card: Spanish meaning if the type has it, else its definition or explanation.
pub fn gloss(c: &CardData) -> Option<String> {
    ["t.spanish_meaning", "short_definition", "explanation"]
        .iter()
        .find_map(|r| c.field(r))
}

/// "I am agree → I agree" keeps the right form; any other text stays as it is.
fn right_form(text: &str) -> &str {
    text.rsplit('→').next().unwrap_or(text).trim()
}

fn term(c: &CardData) -> String {
    let text = c.field("t.english_text").unwrap_or_else(|| c.title.clone());
    right_form(&text).to_string()
}

/// What two cards cannot share if only one of them is the right answer.
fn meaning_keys(c: &CardData) -> BTreeSet<String> {
    match c.field("t.spanish_meaning") {
        Some(m) => meanings(&m).iter().map(|x| canonical(x)).collect(),
        None => gloss(c).iter().map(|g| canonical(g)).collect(),
    }
}

/// Cards about how English works: their title is a label ("Past simple: verbos regulares"), not
/// something anybody says.
const ABOUT_ENGLISH: [&str; 2] = ["grammar_rule", "pronunciation_pattern"];

/// The English a card teaches, ready to be said aloud, heard or typed. `None` if its title only
/// names a rule. A correction ("I am agree → I agree") keeps just the right form.
pub fn utterance(c: &CardData) -> Option<String> {
    if ABOUT_ENGLISH.contains(&c.type_key.as_str()) {
        return None;
    }
    let text = c.field("t.english_text")?;
    Some(right_form(&text).replace(" / ", ", "))
}

const GAP: &str = "____";

/// Hides the title (and its significant words) so a description never gives the answer away.
pub fn mask(text: &str, title: &str) -> String {
    let mut out = text.to_string();
    let mut hide = |needle: &str, whole_word: bool| {
        let mut from = 0;
        while let Some((s, e)) = find_ci(&out[from..], needle) {
            let (s, e) = (from + s, from + e);
            let before = out[..s].chars().next_back();
            let after = out[e..].chars().next();
            let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
            if !whole_word || (boundary(before) && boundary(after)) {
                out.replace_range(s..e, GAP);
                from = s + GAP.len();
            } else {
                from = e;
            }
        }
    };
    if title.trim().chars().count() > 2 {
        hide(title.trim(), true);
    }
    for w in title.split(|c: char| !c.is_alphanumeric()) {
        if w.chars().count() >= 4 {
            hide(w, true);
        }
    }
    out
}

/// The other cards that pass `keep`, the closest ones in the path first. The pool comes in path
/// order, so what is close is about the same topic or period and can really be mistaken for `t`.
/// The nearest ones are shuffled among themselves.
fn nearest<'a>(
    t: &Material,
    pool: &'a [Material],
    keep: impl Fn(&Material) -> bool,
    rng: &mut Rng,
) -> Vec<&'a Material> {
    let at = pool
        .iter()
        .position(|m| m.card.id == t.card.id)
        .unwrap_or(0);
    let mut out: Vec<(usize, &Material)> = pool
        .iter()
        .enumerate()
        .filter(|(_, m)| m.card.id != t.card.id && keep(m))
        .map(|(i, m)| (i.abs_diff(at), m))
        .collect();
    out.sort_by_key(|(d, _)| *d);
    let mut out: Vec<&Material> = out.into_iter().map(|(_, m)| m).collect();
    let near = out.len().min(NEAR);
    rng.shuffle(&mut out[..near]);
    out
}

/// Up to `n` other cards with a different `key`: same type first, and the closest ones in the path
/// before the rest.
fn distractors<'a>(
    t: &Material,
    pool: &'a [Material],
    n: usize,
    rng: &mut Rng,
    key: &dyn Fn(&CardData) -> Option<String>,
) -> Vec<&'a Material> {
    let mut seen: BTreeSet<String> = key(&t.card).iter().map(|k| normalize(k)).collect();
    // The same meaning under two titles would make two right answers.
    let own = meaning_keys(&t.card);
    let same = nearest(t, pool, |m| m.card.type_key == t.card.type_key, rng);
    let rest = nearest(t, pool, |m| m.card.type_key != t.card.type_key, rng);
    same.into_iter()
        .chain(rest)
        .filter(|m| meaning_keys(&m.card).is_disjoint(&own))
        .filter(|m| key(&m.card).is_some_and(|k| seen.insert(normalize(&k))))
        .take(n)
        .collect()
}

fn options_from(texts: Vec<(i64, String)>, rng: &mut Rng) -> Vec<StepOption> {
    let mut out: Vec<StepOption> = texts
        .into_iter()
        .map(|(id, text)| StepOption {
            id: id.to_string(),
            text,
        })
        .collect();
    rng.shuffle(&mut out);
    out
}

fn full_explanation(c: &CardData) -> String {
    c.field("explanation").unwrap_or_default()
}

// ---------- closed formats ----------

/// Matching board with the target cards, completed with others when there are fewer than four.
pub fn match_board(
    targets: &[&Material],
    pool: &[Material],
    phase: Phase,
    rng: &mut Rng,
) -> Option<Step> {
    let mut chosen: Vec<&Material> = vec![];
    let (mut terms, mut taken) = (BTreeSet::new(), BTreeSet::new());
    // The same type first: a date next to a definition gives the pair away.
    let others = targets.first().map_or_else(Vec::new, |t| {
        let mut same = nearest(t, pool, |m| m.card.type_key == t.card.type_key, rng);
        same.extend(nearest(
            t,
            pool,
            |m| m.card.type_key != t.card.type_key,
            rng,
        ));
        same
    });
    for m in targets.iter().copied().chain(others) {
        if chosen.len() == PAIRS {
            break;
        }
        let keys = meaning_keys(&m.card);
        if keys.is_empty()
            || chosen.iter().any(|c| c.card.id == m.card.id)
            || terms.contains(&normalize(&m.card.title))
            || !keys.is_disjoint(&taken)
        {
            continue;
        }
        terms.insert(normalize(&m.card.title));
        taken.extend(keys);
        chosen.push(m);
    }
    if chosen.len() < PAIRS {
        return None;
    }
    let mut s = Step::new(phase, Format::Match, &chosen);
    s.pairs = chosen
        .iter()
        .map(|m| Pair {
            item_id: m.card.id,
            left: m.card.title.clone(),
            right: mask(
                &clip(&gloss(&m.card).unwrap_or_default(), TEXT_MAX),
                &m.card.title,
            ),
            prompt_id: None,
        })
        .collect();
    // Right column in another order (the left one keeps the order of `pairs`).
    let mut right: Vec<(i64, String)> = s
        .pairs
        .iter()
        .map(|p| (p.item_id, p.right.clone()))
        .collect();
    for _ in 0..8 {
        rng.shuffle(&mut right);
        if right
            .iter()
            .zip(&s.pairs)
            .filter(|(a, b)| a.0 == b.item_id)
            .count()
            <= 1
        {
            break;
        }
    }
    s.options = right
        .into_iter()
        .map(|(id, text)| StepOption {
            id: id.to_string(),
            text,
        })
        .collect();
    Some(s)
}

/// Term → choose its meaning.
pub fn choose_meaning(
    t: &Material,
    pool: &[Material],
    phase: Phase,
    rng: &mut Rng,
) -> Option<Step> {
    let own = gloss(&t.card)?;
    let others = distractors(t, pool, OPTIONS - 1, rng, &|c| gloss(c));
    if others.len() < OPTIONS - 1 {
        return None;
    }
    let mut s = Step::new(phase, Format::Choice, &[t]);
    s.target = Some(Target::Meaning);
    s.question = t.card.title.clone();
    s.options = options_from(
        std::iter::once(t)
            .chain(others)
            .map(|m| {
                let g = gloss(&m.card).unwrap_or_default();
                (m.card.id, mask(&clip(&g, TEXT_MAX), &m.card.title))
            })
            .collect(),
        rng,
    );
    s.correct = vec![t.card.id.to_string()];
    s.answer = own;
    s.explanation = full_explanation(&t.card);
    Some(s)
}

fn title_of(c: &CardData) -> Option<String> {
    Some(c.title.clone())
}

/// What an example is an instance of: a joke belongs to its technique; any other card, to itself.
fn example_of(c: &CardData) -> Option<String> {
    match c.type_key.as_str() {
        "joke" => c.field("t.technique"),
        _ => title_of(c),
    }
}

/// Text (a description or an example) → choose the card it belongs to.
fn choose_term(
    t: &Material,
    pool: &[Material],
    phase: Phase,
    format: Format,
    question: String,
    label: &dyn Fn(&CardData) -> Option<String>,
    rng: &mut Rng,
) -> Option<Step> {
    let answer = label(&t.card)?;
    let others = distractors(t, pool, OPTIONS - 1, rng, label);
    if others.len() < OPTIONS - 1 {
        return None;
    }
    let mut s = Step::new(phase, format, &[t]);
    s.target = Some(Target::Term);
    s.question = question;
    s.options = options_from(
        std::iter::once(t)
            .chain(others)
            .filter_map(|m| Some((m.card.id, label(&m.card)?)))
            .collect(),
        rng,
    );
    s.correct = vec![t.card.id.to_string()];
    s.answer = answer;
    s.explanation = gloss(&t.card).unwrap_or_default();
    Some(s)
}

/// Description → choose the term.
pub fn choose_by_description(
    t: &Material,
    pool: &[Material],
    phase: Phase,
    rng: &mut Rng,
) -> Option<Step> {
    let q = mask(&clip(&gloss(&t.card)?, 200), &t.card.title);
    choose_term(t, pool, phase, Format::Choice, q, &title_of, rng)
}

/// Example → which device or technique is it. The cases of a debate topic do not illustrate one.
pub fn choose_by_example(
    t: &Material,
    pool: &[Material],
    phase: Phase,
    format: Format,
    rng: &mut Rng,
) -> Option<Step> {
    if t.card.type_key == "debate_topic" {
        return None;
    }
    let example = &t.examples.first()?.0;
    // The title of a joke gives nothing away.
    let q = match t.card.type_key.as_str() {
        "joke" => example.clone(),
        _ => mask(example, &t.card.title),
    };
    choose_term(t, pool, phase, format, q, &example_of, rng)
}

/// Heard term → choose its meaning. The text stays hidden until the attempt.
pub fn listen(t: &Material, pool: &[Material], phase: Phase, rng: &mut Rng) -> Option<Step> {
    let heard = utterance(&t.card)?;
    let mut s = choose_meaning(t, pool, phase, rng)?;
    s.format = Format::Listen;
    s.speak = Some(heard);
    s.answer = format!("{}: {}", term(&t.card), s.answer);
    s.question = String::new();
    Some(s)
}

pub fn true_false(t: &Material, pool: &[Material], phase: Phase, rng: &mut Rng) -> Option<Step> {
    let own = gloss(&t.card)?;
    let other = distractors(t, pool, 1, rng, &|c| gloss(c))
        .into_iter()
        .find(|m| m.card.type_key == t.card.type_key)?;
    let truth = rng.below(2) == 0;
    let shown = if truth {
        own.clone()
    } else {
        gloss(&other.card)?
    };
    let mut s = Step::new(phase, Format::TrueFalse, &[t]);
    s.question = t.card.title.clone();
    s.detail = mask(&clip(&shown, 200), &t.card.title);
    s.options = [("true", "Verdadero"), ("false", "Falso")]
        .iter()
        .map(|(id, text)| StepOption {
            id: id.to_string(),
            text: text.to_string(),
        })
        .collect();
    s.correct = vec![truth.to_string()];
    // The real definition always stays as the last thing read.
    s.answer = own;
    s.explanation = if truth {
        String::new()
    } else {
        format!("Eso describe «{}».", other.card.title)
    };
    Some(s)
}

// ---------- sentences ----------

/// The first example of 4 to 12 words made of a single sentence.
fn sentence(m: &Material) -> Option<&(String, String)> {
    m.examples.iter().find(|(t, _)| {
        let n = t.split_whitespace().count();
        let breaks = t.trim_end_matches(['.', '!', '?', '»', '"']);
        (4..=12).contains(&n) && !breaks.contains(['.', '!', '?', '—', '/', '…'])
    })
}

pub fn dictation(t: &Material, phase: Phase) -> Option<Step> {
    let (text, translation) = sentence(t)?;
    let mut s = Step::new(phase, Format::Dictation, &[t]);
    s.speak = Some(text.clone());
    s.accepted = vec![text.clone()];
    s.answer = text.clone();
    s.explanation = translation.clone();
    s.hints = vec![format!("{} palabras", text.split_whitespace().count())];
    Some(s)
}

pub fn order_words(t: &Material, phase: Phase, rng: &mut Rng) -> Option<Step> {
    let (text, translation) = sentence(t)?;
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut s = Step::new(phase, Format::OrderWords, &[t]);
    s.question = if translation.is_empty() {
        gloss(&t.card).unwrap_or_default()
    } else {
        translation.clone()
    };
    s.correct = (0..words.len()).map(|i| i.to_string()).collect();
    s.options = words
        .iter()
        .enumerate()
        .map(|(i, w)| StepOption {
            id: i.to_string(),
            text: (*w).to_string(),
        })
        .collect();
    for _ in 0..8 {
        rng.shuffle(&mut s.options);
        if s.options.iter().map(|o| &o.id).ne(s.correct.iter()) {
            break;
        }
    }
    s.answer = text.clone();
    s.accepted = vec![text.clone()];
    Some(s)
}

/// Spanish sentence → say it in English before seeing it. The user compares.
pub fn say(t: &Material, phase: Phase) -> Option<Step> {
    let (text, translation) = sentence(t)?;
    if translation.is_empty() {
        return None;
    }
    let mut s = Step::new(phase, Format::Say, &[t]);
    s.question = translation.clone();
    s.answer = text.clone();
    s.speak = Some(text.clone());
    Some(s)
}

/// Written answer, checked by `answer_check`.
pub fn translate(t: &Material, target: Target, phase: Phase) -> Option<Step> {
    let g = gloss(&t.card)?;
    let mut s = Step::new(phase, Format::Translate, &[t]);
    s.target = Some(target);
    match target {
        Target::Meaning => {
            s.question = term(&t.card);
            s.accepted = meanings(&g);
            s.answer = g;
            s.speak = utterance(&t.card);
        }
        Target::Term => {
            s.question = mask(&clip(&g, 200), &term(&t.card));
            s.accepted = wordings(right_form(&t.card.title));
            s.accepted.extend(wordings(&term(&t.card)));
            s.answer = term(&t.card);
        }
    }
    s.explanation = full_explanation(&t.card);
    Some(s)
}

/// "I am agree → I agree": shows the mistake and asks for the right form.
pub fn fix(t: &Material, phase: Phase) -> Option<Step> {
    let (wrong, _) = t.card.title.split_once('→')?;
    let right = right_form(&t.card.title);
    if wrong.trim().is_empty() || right.is_empty() {
        return None;
    }
    let mut s = Step::new(phase, Format::Fix, &[t]);
    s.question = wrong.trim().to_string();
    s.accepted = wordings(right);
    s.answer = right.to_string();
    s.explanation = full_explanation(&t.card);
    Some(s)
}

// ---------- dates ----------

pub fn date_of(c: &CardData) -> Option<HistoricalDate> {
    c.date("t.date")
}

/// Years a date may cover, or `None` when it is disputed. Centuries and decades cover their whole
/// span; approximate dates get ten years of margin (convention).
pub fn span(d: &HistoricalDate) -> Option<(i32, i32)> {
    if d.certainty == DateCertainty::Disputed {
        return None;
    }
    let widen = |y: i32| match d.precision {
        DatePrecision::Century if y > 0 => ((y - 1) / 100 * 100 + 1, (y - 1) / 100 * 100 + 100),
        DatePrecision::Century => {
            let c = (-y - 1) / 100;
            (-(c * 100 + 100), -(c * 100 + 1))
        }
        DatePrecision::Decade => (y.div_euclid(10) * 10, y.div_euclid(10) * 10 + 9),
        _ => (y, y),
    };
    let (mut from, mut to) = widen(d.start.year);
    if let Some(e) = &d.end {
        to = to.max(widen(e.year).1);
    }
    if d.certainty != DateCertainty::Certain && d.precision != DatePrecision::Century {
        from -= 10;
        to += 10;
    }
    Some((from, to))
}

fn overlap(a: (i32, i32), b: (i32, i32)) -> bool {
    a.0 <= b.1 && b.0 <= a.1
}

/// Century number: 5 = siglo V, −5 = siglo V a. C.
pub fn century_of(year: i32) -> i32 {
    if year > 0 {
        (year - 1) / 100 + 1
    } else {
        -((-year - 1) / 100 + 1)
    }
}

fn roman(mut n: i32) -> String {
    let mut out = String::new();
    for (v, s) in [
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while n >= v {
            out.push_str(s);
            n -= v;
        }
    }
    out
}

pub fn century_label(c: i32) -> String {
    if c < 0 {
        format!("Siglo {} a. C.", roman(-c))
    } else {
        format!("Siglo {}", roman(c))
    }
}

fn display(d: &HistoricalDate) -> String {
    d.display.clone().unwrap_or_else(|| d.default_display())
}

/// The century of a card whose whole possible span falls in one.
fn single_century(c: &CardData) -> Option<i32> {
    let (from, to) = span(&date_of(c)?)?;
    let n = century_of(from);
    (n == century_of(to) && n.abs() <= 40).then_some(n)
}

/// "Revoluciones de 1848" or "Renacimiento del siglo XII" say their own date.
fn tells_date(text: &str) -> bool {
    let t = normalize(text);
    let words: Vec<&str> = t
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let year = |w: &&str| w.len() >= 3 && w.chars().all(|c| c.is_ascii_digit());
    let roman = |w: &str| w.chars().all(|c| "ivxlcdm".contains(c));
    words.iter().any(year)
        || words
            .windows(2)
            .any(|w| w[0].starts_with("siglo") && roman(w[1]))
}

pub fn century(t: &Material, phase: Phase, rng: &mut Rng) -> Option<Step> {
    if tells_date(&t.card.title) {
        return None;
    }
    let c = single_century(&t.card)?;
    let step = |c: i32, by: i32| {
        // There is no century 0.
        (0..by.abs()).fold(c, |x, _| match (x, by.signum()) {
            (-1, 1) => 1,
            (1, -1) => -1,
            (x, s) => x + s,
        })
    };
    // Four neighbouring centuries around the right one, shown as a scale.
    let before = rng.below(OPTIONS) as i32;
    let mut all: Vec<i32> = (0..OPTIONS as i32).map(|i| step(c, i - before)).collect();
    // Never offer centuries that have not started.
    while all.last().is_some_and(|x| *x > 21) {
        all.pop();
        all.insert(0, step(all[0], -1));
    }
    let mut s = Step::new(phase, Format::Century, &[t]);
    s.question = t.card.title.clone();
    s.detail = gloss(&t.card)
        .map(|g| clip(&g, 160))
        .filter(|g| !tells_date(g))
        .unwrap_or_default();
    s.options = all
        .iter()
        .map(|x| StepOption {
            id: x.to_string(),
            text: century_label(*x),
        })
        .collect();
    s.correct = vec![c.to_string()];
    let d = date_of(&t.card)?;
    s.answer = format!("{} ({})", century_label(c), display(&d));
    Some(s)
}

/// Cards whose dates cannot be confused with each other, in chronological order. The ones the user
/// already knows are used before the rest.
fn separated<'a>(
    first: Option<&'a Material>,
    pool: &'a [Material],
    n: usize,
    rng: &mut Rng,
) -> Vec<&'a Material> {
    let mut others: Vec<&Material> = pool.iter().collect();
    rng.shuffle(&mut others);
    others.sort_by_key(|m| !m.met);
    let mut out: Vec<(&Material, (i32, i32))> = vec![];
    for m in first.into_iter().chain(others) {
        if out.len() == n {
            break;
        }
        let Some(sp) = date_of(&m.card).as_ref().and_then(span) else {
            continue;
        };
        if out
            .iter()
            .any(|(o, s)| o.card.id == m.card.id || overlap(*s, sp))
        {
            continue;
        }
        out.push((m, sp));
    }
    out.sort_by_key(|(_, s)| s.0);
    out.into_iter().map(|(m, _)| m).collect()
}

fn dated(m: &Material) -> String {
    date_of(&m.card).map_or_else(
        || m.card.title.clone(),
        |d| format!("{} ({})", m.card.title, display(&d)),
    )
}

pub fn before(t: &Material, pool: &[Material], phase: Phase, rng: &mut Rng) -> Option<Step> {
    date_of(&t.card).as_ref().and_then(span)?;
    let two = separated(Some(t), pool, 2, rng);
    let [a, b] = two.as_slice() else { return None };
    let mut s = Step::new(phase, Format::Before, &[a, b]);
    s.options = options_from(
        vec![
            (a.card.id, a.card.title.clone()),
            (b.card.id, b.card.title.clone()),
        ],
        rng,
    );
    s.correct = vec![a.card.id.to_string()];
    s.answer = format!("{}, antes que {}", dated(a), dated(b));
    Some(s)
}

pub fn timeline(
    t: Option<&Material>,
    pool: &[Material],
    phase: Phase,
    rng: &mut Rng,
) -> Option<Step> {
    let row = separated(t, pool, PAIRS, rng);
    // A card without a clear date cannot be the one that is asked.
    if row.len() < 3 || t.is_some_and(|t| row.iter().all(|m| m.card.id != t.card.id)) {
        return None;
    }
    let mut s = Step::new(phase, Format::Timeline, &row);
    s.correct = row.iter().map(|m| m.card.id.to_string()).collect();
    for _ in 0..8 {
        s.options = options_from(
            row.iter()
                .map(|m| (m.card.id, m.card.title.clone()))
                .collect(),
            rng,
        );
        if s.options.iter().map(|o| &o.id).ne(s.correct.iter()) {
            break;
        }
    }
    s.answer = row.iter().map(|m| dated(m)).collect::<Vec<_>>().join(" → ");
    Some(s)
}

/// Hints from vague to precise; the options are other cards of the same type.
pub fn who(t: &Material, pool: &[Material], phase: Phase, rng: &mut Rng) -> Option<Step> {
    let c = &t.card;
    let definition = gloss(c)?;
    let mut hints = vec![match single_century(c) {
        Some(n) => format!("{} · s{}", c.type_label, &century_label(n)[1..]),
        None => c.type_label.clone(),
    }];
    hints.extend(c.field("t.location").map(|l| format!("Lugar: {l}")));
    hints.extend(c.field("t.significance"));
    hints.push(definition.clone());
    let mut seen = BTreeSet::new();
    let hints: Vec<String> = hints
        .into_iter()
        .map(|h| mask(&clip(&h, 200), &c.title))
        .filter(|h| seen.insert(h.clone()))
        .collect();
    let mut s = choose_term(t, pool, phase, Format::Who, String::new(), &title_of, rng)?;
    s.hints = hints;
    s.explanation = clip(&definition, 240);
    s.answer = dated(t);
    Some(s)
}

// ---------- open formats ----------

/// Neutral, everyday theses for the one-minute argument.
pub const THESES: [&str; 12] = [
    "Las reuniones deberían durar como máximo 25 minutos.",
    "Aprender a cocinar debería ser asignatura obligatoria.",
    "Es mejor vivir cerca del trabajo que en una casa más grande.",
    "Leer un libro malo hasta el final es perder el tiempo.",
    "Los museos deberían abrir de noche.",
    "Viajar solo enseña más que viajar en grupo.",
    "El correo electrónico es mejor que el teléfono para trabajar.",
    "Toda ciudad necesita una calle sin coches.",
    "Conviene cambiar de afición cada pocos años.",
    "Pedir ayuda pronto ahorra más tiempo que intentarlo a solas.",
    "Las segundas partes casi nunca hacen falta.",
    "Un paseo diario vale más que una hora de gimnasio a la semana.",
];

/// Everyday premises for the punchline exercise.
pub const PREMISES: [&str; 12] = [
    "En el ascensor todos miramos los números como si fueran una película.",
    "Tengo una silla en casa que solo sirve para dejar ropa.",
    "Los grupos de WhatsApp de vecinos nunca empiezan con buenas noticias.",
    "Nadie sabe despedirse por teléfono a la primera.",
    "He leído las condiciones de uso. Es mentira, claro.",
    "El técnico siempre llega entre las ocho y las tres.",
    "Mi reloj me felicita por ponerme de pie.",
    "En los hoteles todos creemos saber usar la ducha.",
    "La pizza llega antes que cualquier otra ayuda.",
    "Todos tenemos un cajón con cables de aparatos que ya no existen.",
    "En el súper elijo siempre la cola más lenta.",
    "Mi planta de interior ha visto más series que yo.",
];

/// One minute defending a thesis: the debate topic of the session if there is one, or an everyday
/// one. `support` is something to try while speaking.
pub fn minute(
    topic: Option<&Material>,
    support: Option<&Material>,
    phase: Phase,
    rng: &mut Rng,
) -> Step {
    let items: Vec<&Material> = support.into_iter().chain(topic).collect();
    let mut s = Step::new(phase, Format::Minute, &items);
    s.question = topic.map_or_else(
        || THESES[rng.below(THESES.len())].to_string(),
        |t| t.card.title.clone(),
    );
    s.detail = support
        .map(|m| {
            let g = clip(&gloss(&m.card).unwrap_or_default(), 160);
            format!("Prueba «{}»: {g}", m.card.title)
        })
        .unwrap_or_default();
    s.seconds = Some(60);
    s
}

pub fn punchlines(t: &Material, phase: Phase, rng: &mut Rng) -> Step {
    let mut s = Step::new(phase, Format::Punchlines, &[t]);
    s.question = PREMISES[rng.below(PREMISES.len())].to_string();
    s.detail = format!(
        "Prueba «{}» en al menos uno: {}",
        t.card.title,
        clip(&gloss(&t.card).unwrap_or_default(), 160)
    );
    s.min_responses = 3;
    s
}

/// Two sentences or examples of the user's own: the rubric asks for different contexts.
pub fn own_sentences(t: &Material, phase: Phase) -> Step {
    let mut s = Step::new(phase, Format::Sentence, &[t]);
    s.question = t.card.title.clone();
    s.detail = clip(&gloss(&t.card).unwrap_or_default(), 160);
    s.answer = t
        .examples
        .first()
        .map(|(e, _)| e.clone())
        .unwrap_or_default();
    s.min_responses = 2;
    s
}

/// Seconds to prepare a speaking task (convention).
pub const PREPARE_SECS: u32 = 30;
/// Expressions shown in a speaking task.
const USEFUL: usize = 4;

/// Speaking task. `card` is something of the session to use while speaking.
pub fn speak(task: &SpeakingTask, card: Option<&Material>, seconds: u32, phase: Phase) -> Step {
    let items: Vec<&Material> = card.into_iter().collect();
    let mut s = Step::new(phase, Format::Speak, &items);
    s.question = task.prompt.clone();
    s.detail = task.situation.clone();
    s.answer = task.model.clone();
    s.speak = Some(task.model.clone());
    s.seconds = Some(seconds);
    let mut seen = BTreeSet::new();
    s.task = Some(TaskGuide {
        points: task.points.clone(),
        useful: card
            .map(|m| term(&m.card))
            .into_iter()
            .chain(task.useful.iter().cloned())
            .filter(|u| seen.insert(normalize(u)))
            .take(USEFUL)
            .collect(),
        follow_up: task.follow_up.clone(),
        prepare_seconds: PREPARE_SECS,
        repeat_seconds: seconds * 2 / 3,
    });
    s
}

pub fn card_step(t: &Material) -> Step {
    let mut s = Step::new(Phase::Meet, Format::Card, &[t]);
    s.question = t.card.title.clone();
    s.detail = date_of(&t.card).map(|d| display(&d)).unwrap_or_default();
    s.answer = gloss(&t.card).unwrap_or_default();
    s.explanation = full_explanation(&t.card);
    if let Some((e, tr)) = t.examples.first() {
        s.hints = vec![e.clone()];
        if !tr.is_empty() {
            s.hints.push(tr.clone());
        }
    }
    s.speak = utterance(&t.card).or_else(|| {
        // A rule is heard in its example.
        t.card.field("t.english_text")?;
        sentence(t).map(|(e, _)| e.clone())
    });
    s
}

/// One question of a gallery format about `t` (or around it). `None` if the data is not enough.
pub fn build(f: Format, t: &Material, pool: &[Material], rng: &mut Rng) -> Option<Step> {
    let p = match f {
        Format::Translate | Format::Timeline => Phase::Recall,
        Format::Minute | Format::Punchlines | Format::Speak => Phase::Use,
        _ => Phase::Recognise,
    };
    match f {
        Format::Match => match_board(&[t], pool, p, rng),
        Format::Listen => listen(t, pool, p, rng),
        Format::Dictation => {
            t.card.field("t.english_text")?;
            dictation(t, p)
        }
        Format::OrderWords => {
            t.card.field("t.english_text")?;
            order_words(t, p, rng)
        }
        Format::Say => {
            t.card.field("t.english_text")?;
            say(t, p)
        }
        Format::Translate => {
            t.card.field("t.spanish_meaning")?;
            utterance(&t.card)?;
            let target = if rng.below(2) == 0 {
                Target::Meaning
            } else {
                Target::Term
            };
            translate(t, target, p)
        }
        Format::Century => century(t, p, rng),
        Format::Who => who(t, pool, p, rng),
        Format::Before => before(t, pool, p, rng),
        Format::Timeline => {
            date_of(&t.card).as_ref().and_then(span)?;
            timeline(Some(t), pool, p, rng)
        }
        Format::Device | Format::Technique => choose_by_example(t, pool, p, f, rng),
        Format::TrueFalse => true_false(t, pool, p, rng),
        Format::Minute => Some(minute(None, None, p, rng)),
        Format::Punchlines => (t.card.type_key == "technique").then(|| punchlines(t, p, rng)),
        Format::Choice => choose_meaning(t, pool, p, rng),
        // A speaking task comes from the bundled content, not from a card.
        Format::Card
        | Format::Gap
        | Format::Fix
        | Format::Recall
        | Format::Sentence
        | Format::Speak => None,
    }
}

#[cfg(test)]
#[path = "exercise_format_tests.rs"]
mod tests;
