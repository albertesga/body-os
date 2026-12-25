//! Guided session: picks what fits in the chosen minutes and turns it into steps
//! (Conoce → Reconoce → Recuerda → Usa). Pure and deterministic for the same data and seed. Sizes
//! and seconds are product conventions; the daily limits come from the review settings.
use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::Value;

use super::exercise::Rng;
use super::exercise_format::{self as ef, Format, Material, Phase, Record, Step, Target};
use super::retrieval_prompt::{KnowledgeState, QuestionType};
use super::speaking::SpeakingTask;

/// (minutes, new cards at most) of the three sizes on offer.
pub const SIZES: [(u32, usize); 3] = [(5, 2), (12, 4), (20, 5)];
/// Seconds of meeting and recognising one new card.
const NEW_CARD_SECS: u32 = 45;
/// Seconds kept for the final production.
const USE_SECS: u32 = 75;
/// Minutes from which an English session writes besides speaking.
const LONG_SESSION: u32 = 20;
/// Seconds to read the model of a speaking task and look back at it.
const COMPARE_SECS: u32 = 45;
/// Scored questions about the same card in one session.
pub const MAX_PER_CARD: usize = 2;

pub fn new_cards_for(minutes: u32) -> usize {
    SIZES
        .iter()
        .rev()
        .find(|(m, _)| minutes >= *m)
        .map_or(SIZES[0].1, |s| s.1)
}

/// Seconds to speak in a task, by the length of the session (convention).
pub fn speaking_seconds(minutes: u32) -> u32 {
    match minutes {
        0..=7 => 45,
        8..=19 => 75,
        _ => 90,
    }
}

/// Seconds kept for the final production of a session.
fn use_secs(minutes: u32, speaks: bool) -> u32 {
    if !speaks {
        return USE_SECS;
    }
    let written = if minutes >= LONG_SESSION { USE_SECS } else { 0 };
    ef::PREPARE_SECS + speaking_seconds(minutes) + COMPARE_SECS + written
}

/// The offered size closest to the user's daily time.
pub fn default_minutes(daily: i64) -> u32 {
    SIZES
        .iter()
        .map(|s| s.0)
        .min_by_key(|m| (i64::from(*m) - daily).abs())
        .unwrap_or(SIZES[1].0)
}

/// A question that can be asked today.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub prompt_id: i64,
    pub item_id: i64,
    pub state: KnowledgeState,
    pub est_seconds: u32,
}

/// A card never asked before, with its first-day questions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fresh {
    pub item_id: i64,
    pub recognition: Option<Ask>,
    pub meaning: Option<Ask>,
}

#[derive(Debug, Clone, Default)]
pub struct Available {
    /// Due reviews in queue order, already within today's limits.
    pub due: Vec<Ask>,
    /// New questions of cards started on a previous day.
    pub deeper: Vec<Ask>,
    /// Cards not started, in path order.
    pub fresh: Vec<Fresh>,
    /// New questions still allowed today.
    pub new_room: usize,
    /// One question of each card already studied, for practice.
    pub known: Vec<Ask>,
    /// There is a backlog: no new questions today.
    pub new_paused: bool,
    /// The session will end with a speaking task, which takes longer than writing.
    pub speaks: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub fresh: Vec<Fresh>,
    pub asks: Vec<Ask>,
    /// How many of `asks` are due reviews.
    pub reviews: usize,
    /// Practice with cards already known: nothing changes their reviews.
    pub unscored: bool,
}

/// Chooses the content of a session. Cards started on other days get at most half of today's new
/// questions unless there are no new cards to fill the rest.
pub fn select(minutes: u32, a: &Available) -> Selection {
    let mut out = Selection::default();
    let mut left = (minutes * 60).saturating_sub(use_secs(minutes, a.speaks));
    let mut per_card: BTreeMap<i64, BTreeSet<&'static str>> = BTreeMap::new();
    let room = if a.new_paused { 0 } else { a.new_room };

    let deeper_max = room.div_ceil(2).min(a.deeper.len());
    let mut fresh_room = room - deeper_max;
    for f in &a.fresh {
        if out.fresh.len() >= new_cards_for(minutes) {
            break;
        }
        let mut f = f.clone();
        // Meaning first: it is the question that shows the card was learnt.
        if f.meaning.is_some() {
            if fresh_room == 0 {
                break;
            }
            fresh_room -= 1;
        }
        if f.recognition.is_some() {
            if fresh_room == 0 {
                f.recognition = None;
                if f.meaning.is_none() {
                    break;
                }
            } else {
                fresh_room -= 1;
            }
        }
        left = left.saturating_sub(NEW_CARD_SECS + f.meaning.as_ref().map_or(0, |m| m.est_seconds));
        out.fresh.push(f);
    }

    let mut take = |ask: &Ask, left: &mut u32| -> bool {
        let states = per_card.entry(ask.item_id).or_default();
        if states.len() >= MAX_PER_CARD || states.contains(ask.state.as_str()) {
            return false;
        }
        if *left < ask.est_seconds {
            return false;
        }
        states.insert(ask.state.as_str());
        *left -= ask.est_seconds;
        true
    };
    for ask in a.due.iter() {
        if take(ask, &mut left) {
            out.asks.push(ask.clone());
            out.reviews += 1;
        }
    }
    let deeper_room = deeper_max + fresh_room;
    let mut used = 0;
    for ask in &a.deeper {
        if used >= deeper_room {
            break;
        }
        if take(ask, &mut left) {
            out.asks.push(ask.clone());
            used += 1;
        }
    }
    out
}

/// New questions of cards of other days, one of each kind per round, so that a kind with many
/// waiting does not leave the others out. Older cards first.
pub fn take_turns(asks: Vec<Ask>) -> Vec<Ask> {
    let order = |s: KnowledgeState| KnowledgeState::ALL.iter().position(|x| *x == s);
    let mut by_state: BTreeMap<Option<usize>, Vec<Ask>> = BTreeMap::new();
    for a in asks {
        by_state.entry(order(a.state)).or_default().push(a);
    }
    let mut turns: Vec<(usize, Option<usize>, Ask)> = vec![];
    for (state, mut list) in by_state {
        list.sort_by_key(|a| a.item_id);
        turns.extend(list.into_iter().enumerate().map(|(i, a)| (i, state, a)));
    }
    turns.sort_by_key(|(i, state, _)| (*i, *state));
    turns.into_iter().map(|t| t.2).collect()
}

/// Practice when nothing else can be asked today: one question of each known card, as many as fit.
pub fn free_practice(minutes: u32, known: &[Ask], speaks: bool, seed: u32) -> Selection {
    let mut asks = known.to_vec();
    Rng::new(seed).shuffle(&mut asks);
    let mut left = (minutes * 60).saturating_sub(use_secs(minutes, speaks));
    let mut seen = BTreeSet::new();
    asks.retain(|a| {
        let fits = a.est_seconds <= left && seen.insert(a.item_id);
        if fits {
            left -= a.est_seconds;
        }
        fits
    });
    Selection {
        asks,
        unscored: true,
        ..Default::default()
    }
}

/// A stored question, as the composer needs it.
#[derive(Debug, Clone)]
pub struct PromptInfo {
    pub id: i64,
    pub item_id: i64,
    pub state: KnowledgeState,
    pub question_type: QuestionType,
    pub from_template: bool,
    pub user_edited: bool,
    pub prompt: String,
    pub answer: String,
    pub options: Vec<String>,
    pub context: Value,
}

/// Turns a stored question into the step that asks it, whatever its type.
pub fn ask_step(p: &PromptInfo, pool: &[Material], rng: &mut Rng) -> Option<Step> {
    let m = pool.iter().find(|m| m.card.id == p.item_id)?;
    // The user's own wording is always respected: free recall with self-assessment.
    let own_words = !p.from_template || p.user_edited;
    // Only real English is typed. "Past simple: verbos regulares" or the name of a battle are
    // recalled and compared by the user.
    let typed = ef::utterance(&m.card).is_some();
    let built = if own_words {
        None
    } else {
        match (p.state, p.question_type) {
            (KnowledgeState::Recognition, _) if normalized_eq(&p.answer, &m.card.title) => {
                ef::choose_by_description(m, pool, Phase::Recall, rng)
            }
            (KnowledgeState::Recognition, _) => ef::choose_meaning(m, pool, Phase::Recall, rng),
            (KnowledgeState::MeaningRecall | KnowledgeState::FormRecall, _) if !typed => None,
            (KnowledgeState::MeaningRecall, _) if m.card.field("t.spanish_meaning").is_some() => {
                ef::translate(m, Target::Meaning, Phase::Recall)
            }
            (KnowledgeState::FormRecall, _) => ef::translate(m, Target::Term, Phase::Recall),
            (_, QuestionType::Cloze) => gap_step(p, m),
            (_, QuestionType::TimelineReconstruction) => timeline_step(m, pool, rng),
            (KnowledgeState::ContextualUse, _) if m.card.type_key == "common_mistake" => {
                ef::fix(m, Phase::Recall)
            }
            _ => None,
        }
    };
    let mut s = built.unwrap_or_else(|| {
        let mut s = Step::new(Phase::Recall, Format::Recall, &[m]);
        s.question = if p.state == KnowledgeState::FormRecall {
            ef::mask(&p.prompt, &m.card.title)
        } else {
            p.prompt.clone()
        };
        s.detail = listed(p);
        s.answer = if p.answer.trim().is_empty() {
            ef::gloss(&m.card).unwrap_or_default()
        } else {
            p.answer.clone()
        };
        let more = m.card.field("explanation").unwrap_or_default();
        if !s.answer.contains(&more) {
            s.explanation = more;
        }
        s
    });
    s.record = Record::Review { prompt_id: p.id };
    Some(s)
}

/// Orders the asked card (first in `item_ids`) among others of the library.
pub fn timeline_step(m: &Material, pool: &[Material], rng: &mut Rng) -> Option<Step> {
    let mut s = ef::timeline(Some(m), pool, Phase::Recall, rng)?;
    s.item_ids.retain(|id| *id != m.card.id);
    s.item_ids.insert(0, m.card.id);
    Some(s)
}

/// Facts a stored question talks about ("Ordena estos hechos"), in an order that tells nothing.
fn listed(p: &PromptInfo) -> String {
    let mut titles: Vec<&str> = p
        .context
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|i| i.get("title")?.as_str())
        .collect();
    titles.sort_unstable();
    titles.join(" · ")
}

fn normalized_eq(a: &str, b: &str) -> bool {
    super::knowledge::normalize(a) == super::knowledge::normalize(b)
}

fn gap_step(p: &PromptInfo, m: &Material) -> Option<Step> {
    let sentence = p.context.get("sentence").and_then(Value::as_str)?;
    let mut s = Step::new(Phase::Recall, Format::Gap, &[m]);
    s.question = sentence.to_string();
    s.detail = ef::gloss(&m.card).unwrap_or_default();
    s.accepted = vec![p.answer.clone()];
    s.answer = p.answer.clone();
    s.explanation = m
        .examples
        .iter()
        .find(|(t, _)| sentence.replace("____", &p.answer) == *t)
        .map(|(_, tr)| tr.clone())
        .unwrap_or_default();
    Some(s)
}

/// Warm-up formats of the recognise phase, by domain. Custom domains get the generic ones. From B1,
/// whole sentences are said instead of ordered.
fn warm_ups(domain_id: &str, audio: bool, independent: bool) -> Vec<Format> {
    match domain_id {
        "english" if independent && audio => vec![Format::Say, Format::Listen, Format::Dictation],
        "english" if independent => vec![Format::Say, Format::Choice],
        "english" if audio => vec![Format::Listen, Format::OrderWords, Format::Dictation],
        "english" => vec![Format::OrderWords, Format::Choice],
        "history" => vec![
            Format::Century,
            Format::Who,
            Format::Before,
            Format::TrueFalse,
        ],
        "rhetoric" => vec![Format::Device, Format::TrueFalse],
        "humor" => vec![Format::Technique, Format::TrueFalse],
        _ => vec![Format::TrueFalse, Format::Choice],
    }
}

fn recognise(
    sel: &Selection,
    ctx: &UseContext,
    pool: &[Material],
    minutes: u32,
    audio: bool,
    rng: &mut Rng,
) -> Vec<Step> {
    let targets: Vec<&Material> = sel
        .fresh
        .iter()
        .filter_map(|f| pool.iter().find(|m| m.card.id == f.item_id))
        .collect();
    if targets.is_empty() {
        return vec![];
    }
    let prompts: HashMap<i64, i64> = sel
        .fresh
        .iter()
        .filter_map(|f| f.recognition.as_ref().map(|r| (f.item_id, r.prompt_id)))
        .collect();
    let mut out = vec![];
    let mut on_board = BTreeSet::new();
    if let Some(mut b) = ef::match_board(&targets, pool, Phase::Recognise, rng) {
        for p in &mut b.pairs {
            p.prompt_id = prompts.get(&p.item_id).copied();
            on_board.insert(p.item_id);
        }
        out.push(b);
    }
    // New cards that did not fit on the board are asked one by one.
    for t in targets.iter().filter(|t| !on_board.contains(&t.card.id)) {
        if let Some(mut s) = ef::choose_meaning(t, pool, Phase::Recognise, rng) {
            if let Some(id) = prompts.get(&t.card.id) {
                s.record = Record::Review { prompt_id: *id };
            }
            out.push(s);
        }
    }
    let extra = match minutes {
        0..=5 => 1,
        6..=14 => 2,
        _ => 3,
    };
    let mut formats = warm_ups(ctx.domain_id, audio, ctx.independent);
    rng.shuffle(&mut formats);
    // Speaking is the scarcest practice: it is never the one left out.
    formats.sort_by_key(|f| *f != Format::Say);
    let mut order = targets.clone();
    rng.shuffle(&mut order);
    let mut added = 0;
    for (i, f) in formats.iter().enumerate() {
        if added == extra {
            break;
        }
        // Starts at a different card each time so the warm-ups do not repeat the same one.
        let step = (0..order.len())
            .map(|k| order[(i + k) % order.len()])
            .find_map(|t| ef::build(*f, t, pool, rng));
        if let Some(mut s) = step {
            s.phase = Phase::Recognise;
            s.record = Record::None;
            out.push(s);
            added += 1;
        }
    }
    out
}

/// Reorders so that the same card is never asked twice in a row, whenever that is possible.
pub fn spread<T>(items: Vec<T>, key: impl Fn(&T) -> i64) -> Vec<T> {
    let mut rest = items;
    let mut out: Vec<T> = Vec::with_capacity(rest.len());
    while !rest.is_empty() {
        let last = out.last().map(&key);
        // The card with most questions left goes first when it would otherwise end up together.
        let mut counts: BTreeMap<i64, usize> = BTreeMap::new();
        for r in &rest {
            *counts.entry(key(r)).or_default() += 1;
        }
        let crowded = counts
            .iter()
            .find(|(k, n)| **n * 2 > rest.len() && Some(**k) != last)
            .map(|(k, _)| *k);
        let i = rest
            .iter()
            .position(|r| crowded.map_or(Some(key(r)) != last, |k| key(r) == k))
            .unwrap_or(0);
        out.push(rest.remove(i));
    }
    out
}

/// What the final production uses.
pub struct UseContext<'a> {
    pub domain_id: &'a str,
    /// Whether a method accepts a card type.
    pub accepts: &'a dyn Fn(&str, &str) -> bool,
    /// Production question (`written_production`) of a card.
    pub written_prompt: &'a dyn Fn(i64) -> Option<i64>,
    /// Spoken question (`spoken_production`) of a card.
    pub spoken_prompt: &'a dyn Fn(i64) -> Option<i64>,
    /// Module of the path a card belongs to.
    pub module_of: &'a dyn Fn(i64) -> Option<&'a str>,
    pub tasks: &'a [SpeakingTask],
    /// Declared level of B1 or more (English).
    pub independent: bool,
}

/// A speaking task about what the session is about: the topic of the new cards, else one of the
/// reviewed ones and else, from B1, any.
fn pick_task<'a>(sel: &Selection, ctx: &UseContext<'a>, rng: &mut Rng) -> Option<&'a SpeakingTask> {
    let items = sel
        .fresh
        .iter()
        .map(|f| f.item_id)
        .chain(sel.asks.iter().map(|a| a.item_id));
    let mut options: Vec<&SpeakingTask> = vec![];
    for id in items {
        let Some(key) = (ctx.module_of)(id) else {
            continue;
        };
        options = ctx.tasks.iter().filter(|t| t.module == key).collect();
        if !options.is_empty() {
            break;
        }
    }
    if options.is_empty() && ctx.independent {
        options = ctx.tasks.iter().collect();
    }
    (!options.is_empty()).then(|| options[rng.below(options.len())])
}

/// The task and how it is saved: an oral attempt with the first card of `session` that the method
/// accepts (better one of the topic of the task), or with none.
pub fn speak_step(
    task: &SpeakingTask,
    session: &[&Material],
    seconds: u32,
    ctx: &UseContext,
) -> Step {
    let of_topic = |m: &&Material| (ctx.module_of)(m.card.id) == Some(task.module.as_str());
    let (topic, rest): (Vec<&Material>, Vec<&Material>) =
        session.iter().copied().partition(of_topic);
    let card = topic
        .into_iter()
        .chain(rest)
        .find(|m| (ctx.accepts)(SPEAKING, &m.card.type_key));
    let mut s = ef::speak(task, card, seconds, Phase::Use);
    s.record = Record::Practice {
        method_key: SPEAKING.into(),
        item_ids: s.item_ids.clone(),
        prompt_id: card.and_then(|m| (ctx.spoken_prompt)(m.card.id)),
    };
    s
}

const EXAMPLES: &str = "ge_example_generation";
const SPEAKING: &str = "en_speaking";

/// One task for the gallery, of a topic with cards already studied if there is one, to try with a
/// known card of that topic.
pub fn speaking_round(pool: &[Material], ctx: &UseContext, rng: &mut Rng) -> Option<Step> {
    let known: Vec<(&str, &Material)> = pool
        .iter()
        .filter(|m| m.met)
        .filter_map(|m| Some(((ctx.module_of)(m.card.id)?, m)))
        .collect();
    let studied = |t: &SpeakingTask| known.iter().any(|(k, _)| *k == t.module);
    let mut options: Vec<&SpeakingTask> = ctx.tasks.iter().filter(|t| studied(t)).collect();
    if options.is_empty() {
        options = ctx.tasks.iter().collect();
    }
    if options.is_empty() {
        return None;
    }
    let task = options[rng.below(options.len())];
    let mut cards: Vec<&Material> = known
        .iter()
        .filter(|(k, _)| *k == task.module)
        .map(|(_, m)| *m)
        .collect();
    rng.shuffle(&mut cards);
    Some(speak_step(task, &cards, speaking_seconds(SIZES[1].0), ctx))
}

/// The final production. In English it is spoken whenever there is a task for the session; a long
/// one writes too.
fn use_steps(
    sel: &Selection,
    minutes: u32,
    pool: &[Material],
    ctx: &UseContext,
    rng: &mut Rng,
) -> Vec<Step> {
    let Some(task) = pick_task(sel, ctx, rng) else {
        return use_step(sel, pool, ctx, rng).into_iter().collect();
    };
    let session: Vec<&Material> = sel
        .fresh
        .iter()
        .map(|f| f.item_id)
        .chain(sel.asks.iter().map(|a| a.item_id))
        .filter_map(|id| pool.iter().find(|m| m.card.id == id))
        .collect();
    let mut out = vec![];
    if minutes >= LONG_SESSION {
        out.extend(use_step(sel, pool, ctx, rng));
    }
    out.push(speak_step(task, &session, speaking_seconds(minutes), ctx));
    out
}

fn use_step(sel: &Selection, pool: &[Material], ctx: &UseContext, rng: &mut Rng) -> Option<Step> {
    let mut ids: Vec<i64> = sel.fresh.iter().map(|f| f.item_id).collect();
    let mut others: Vec<i64> = sel.asks.iter().map(|a| a.item_id).collect();
    rng.shuffle(&mut ids);
    rng.shuffle(&mut others);
    ids.extend(others);
    let session: Vec<&Material> = ids
        .iter()
        .filter_map(|id| pool.iter().find(|m| m.card.id == *id))
        .collect();
    let first = session.first().copied()?;
    let practice = |method: &str, items: Vec<i64>, prompt_id: Option<i64>| Record::Practice {
        method_key: method.to_string(),
        item_ids: items,
        prompt_id,
    };
    match ctx.domain_id {
        "history" => {
            // Only facts the user already knows: the attempt counts as evidence of every one.
            let accepted: Vec<Material> = pool
                .iter()
                .filter(|m| m.met && (ctx.accepts)("hi_timeline", &m.card.type_key))
                .cloned()
                .collect();
            let anchor = accepted
                .iter()
                .find(|m| ids.contains(&m.card.id) && has_span(m));
            if let Some(mut s) = ef::timeline(anchor, &accepted, Phase::Use, rng) {
                s.record = practice("hi_timeline", s.item_ids.clone(), None);
                return Some(s);
            }
        }
        "rhetoric" => return Some(minute_step(&session, pool, ctx.accepts, rng)),
        "humor" => {
            if let Some(t) = prefer_known(&session, pool, |m| m.card.type_key == "technique", rng) {
                return Some(punchlines_step(t, ctx, rng));
            }
        }
        "english" => {
            let vocab = session
                .iter()
                .copied()
                .find(|m| (ctx.accepts)("en_productive_vocab", &m.card.type_key));
            if let Some(m) = vocab {
                let mut s = ef::own_sentences(m, Phase::Use);
                s.record = practice(
                    "en_productive_vocab",
                    vec![m.card.id],
                    (ctx.written_prompt)(m.card.id),
                );
                return Some(s);
            }
        }
        _ => {}
    }
    let mut s = ef::own_sentences(first, Phase::Use);
    s.record = practice(
        EXAMPLES,
        vec![first.card.id],
        (ctx.written_prompt)(first.card.id),
    );
    Some(s)
}

fn has_span(m: &Material) -> bool {
    ef::date_of(&m.card).as_ref().and_then(ef::span).is_some()
}

/// A card to use in the final production: one of the session, else one already known, else any.
fn prefer_known<'a>(
    session: &[&'a Material],
    pool: &'a [Material],
    keep: impl Fn(&Material) -> bool,
    rng: &mut Rng,
) -> Option<&'a Material> {
    if let Some(m) = session.iter().copied().find(|m| keep(m)) {
        return Some(m);
    }
    let mut others: Vec<&Material> = pool.iter().filter(|m| keep(m)).collect();
    rng.shuffle(&mut others);
    others.sort_by_key(|m| !m.met);
    others.first().copied()
}

/// The minute about a debate topic of the session, or an everyday thesis, with a device to try.
pub fn minute_step(
    session: &[&Material],
    pool: &[Material],
    accepts: &dyn Fn(&str, &str) -> bool,
    rng: &mut Rng,
) -> Step {
    let usable = |m: &Material| accepts("rh_one_minute", &m.card.type_key);
    let is_topic = |m: &Material| m.card.type_key == "debate_topic";
    let topic = session.iter().copied().find(|m| usable(m) && is_topic(m));
    let support = prefer_known(session, pool, |m| usable(m) && !is_topic(m), rng);
    let mut s = ef::minute(topic, support, Phase::Use, rng);
    s.record = Record::Practice {
        method_key: "rh_one_minute".into(),
        item_ids: s.item_ids.clone(),
        prompt_id: None,
    };
    s
}

pub fn punchlines_step(t: &Material, ctx: &UseContext, rng: &mut Rng) -> Step {
    let mut s = ef::punchlines(t, Phase::Use, rng);
    s.record = Record::Practice {
        method_key: EXAMPLES.into(),
        item_ids: vec![t.card.id],
        prompt_id: (ctx.written_prompt)(t.card.id),
    };
    s
}

/// All the steps of a session, numbered.
pub fn compose(
    sel: &Selection,
    minutes: u32,
    audio: bool,
    pool: &[Material],
    prompts: &HashMap<i64, PromptInfo>,
    ctx: &UseContext,
    seed: u32,
) -> Vec<Step> {
    let mut rng = Rng::new(seed);
    let mut steps: Vec<Step> = sel
        .fresh
        .iter()
        .filter_map(|f| pool.iter().find(|m| m.card.id == f.item_id))
        .map(ef::card_step)
        .collect();
    steps.extend(recognise(sel, ctx, pool, minutes, audio, &mut rng));

    let mut asks: Vec<&Ask> = sel
        .asks
        .iter()
        .chain(sel.fresh.iter().filter_map(|f| f.meaning.as_ref()))
        .collect();
    rng.shuffle(&mut asks);
    for a in spread(asks, |a| a.item_id) {
        if let Some(s) = prompts
            .get(&a.prompt_id)
            .and_then(|p| ask_step(p, pool, &mut rng))
        {
            steps.push(s);
        }
    }
    if !steps.is_empty() {
        steps.extend(use_steps(sel, minutes, pool, ctx, &mut rng));
    }
    for (i, s) in steps.iter_mut().enumerate() {
        s.id = format!("s{i}");
        if sel.unscored {
            match &mut s.record {
                Record::Review { .. } => s.record = Record::None,
                Record::Practice { prompt_id, .. } => *prompt_id = None,
                Record::None => {}
            }
        }
    }
    steps
}

#[cfg(test)]
#[path = "lesson_tests.rs"]
mod tests;
