//! Guided sessions and exercise rounds: reads the library, asks the pure composer for the steps and
//! records the session as a Focus session, so its time counts like any other study time. Answers
//! are saved one by one with the existing review and practice commands.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::focus::{self, CompleteInput, FocusStartInput};
use super::knowledge::json;
use super::methodology::{ensure_domain, load_valid_registry};
use super::practice::{card_from_row, CARD_SELECT};
use super::review::{self, db_now, remember_offset};
use super::starter_pack::{self as sp, DomainPath, ModuleStatus, StarterSelection};
use crate::domain::answer_check::{self, Verdict};
use crate::domain::exercise::{accepts, Rng};
use crate::domain::exercise_format::{
    self as ef, Format, FormatDef, Material, Record, Step, Target, CATALOGUE,
};
use crate::domain::focus::StageRequest;
use crate::domain::goals::MeasureKind;
use crate::domain::lesson::{self, Ask, Available, Fresh, PromptInfo, Selection, UseContext};
use crate::domain::methodology::Registry;
use crate::domain::retrieval_prompt::{KnowledgeState, QuestionType};
use crate::domain::review_queue::Candidate;
use crate::domain::speaking;
use crate::error::{AppError, AppResult, Issue};

/// Marks the Focus sessions created here (their objective starts with it).
const GUIDED: &str = "Sesión guiada";
const MINUTES_MAX: u32 = 60;
const ROUND_MAX: usize = 20;
const ACCEPTED_MAX: usize = 60;

fn invalid(path: &str, msg: impl Into<String>) -> AppError {
    AppError::issues(vec![Issue::new(path, msg)])
}

// ---------- reading the library ----------

/// Active cards of a domain in path order, with their examples and translations.
fn load_pool(conn: &Connection, domain_id: &str) -> AppResult<Vec<Material>> {
    let mut pool: Vec<Material> = conn
        .prepare(&format!(
            "{CARD_SELECT} {} WHERE i.domain_id = ?1 AND i.archived_at IS NULL ORDER BY {}",
            sp::order_join(conn, domain_id)?,
            focus::PATH_ORDER
        ))?
        .query_map([domain_id], card_from_row)?
        .map(|r| {
            r.map(|card| Material {
                card,
                examples: vec![],
                met: false,
            })
        })
        .collect::<Result<_, _>>()?;
    let mut by_item: HashMap<i64, Vec<(String, String)>> = HashMap::new();
    for row in conn
        .prepare(
            "SELECT e.item_id, e.text, e.translation FROM knowledge_example e
             JOIN knowledge_item i ON i.id = e.item_id
             WHERE i.domain_id = ?1 AND e.archived_at IS NULL AND e.kind IN ('example', 'sentence', 'own')
             ORDER BY e.item_id, e.sort_order, e.id",
        )?
        .query_map([domain_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get(2)?))
        })?
    {
        let (id, text, translation) = row?;
        by_item.entry(id).or_default().push((text, translation));
    }
    let met: HashSet<i64> = conn
        .prepare("SELECT DISTINCT item_id FROM review_log")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for m in &mut pool {
        m.met = met.contains(&m.card.id);
        m.examples = by_item.remove(&m.card.id).unwrap_or_default();
        m.card.examples = m.examples.iter().map(|e| e.0.clone()).collect();
    }
    Ok(pool)
}

fn load_prompts(conn: &Connection, domain_id: &str) -> AppResult<HashMap<i64, PromptInfo>> {
    let rows = conn
        .prepare(
            "SELECT p.id, p.item_id, p.knowledge_state, p.question_type, p.template_key IS NOT NULL, p.user_edited,
                    p.prompt, p.answer, p.options_json, p.context_json
             FROM retrieval_prompt p JOIN knowledge_item i ON i.id = p.item_id
             WHERE i.domain_id = ?1 AND i.archived_at IS NULL AND p.archived_at IS NULL AND p.needs_review = 0",
        )?
        .query_map([domain_id], |r| {
            Ok((
                KnowledgeState::parse(&r.get::<_, String>(2)?),
                QuestionType::parse(&r.get::<_, String>(3)?),
                PromptInfo {
                    id: r.get(0)?,
                    item_id: r.get(1)?,
                    state: KnowledgeState::MeaningRecall,
                    question_type: QuestionType::FreeRecall,
                    from_template: r.get(4)?,
                    user_edited: r.get(5)?,
                    prompt: r.get(6)?,
                    answer: r.get(7)?,
                    options: json(r.get(8)?)?,
                    context: json(r.get(9)?)?,
                },
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(state, qt, p)| {
            Some((
                p.id,
                PromptInfo {
                    state: state?,
                    question_type: qt?,
                    ..p
                },
            ))
        })
        .collect())
}

/// Card → module of the path (cards outside the path are absent).
fn module_items(conn: &Connection, domain_id: &str) -> AppResult<Vec<(i64, String)>> {
    Ok(conn
        .prepare("SELECT item_id, module_key FROM starter_pack_item WHERE domain_id = ?1 ORDER BY card_order")?
        .query_map([domain_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?)
}

fn ask_of(c: &Candidate) -> Ask {
    Ask {
        prompt_id: c.prompt_id,
        item_id: c.item_id,
        state: c.state,
        est_seconds: c.est_seconds,
    }
}

/// The question that represents a state of a card: the generated one before the user's extra ones.
fn best<'a>(
    cands: impl Iterator<Item = &'a Candidate>,
    prompts: &HashMap<i64, PromptInfo>,
) -> Option<&'a Candidate> {
    cands
        .filter(|c| prompts.contains_key(&c.prompt_id))
        .min_by_key(|c| (!prompts[&c.prompt_id].from_template, c.prompt_id))
}

/// The questions the user (or the starter pack) wrote for a card, in order. Cards answered by
/// typing English keep the translation, which corrects itself.
fn own_questions<'a>(
    m: &Material,
    cands: impl Iterator<Item = &'a Candidate>,
    prompts: &HashMap<i64, PromptInfo>,
) -> Vec<&'a Candidate> {
    if ef::utterance(&m.card).is_some() {
        return vec![];
    }
    let mut out: Vec<&Candidate> = cands
        .filter(|c| c.state == KnowledgeState::MeaningRecall)
        .filter(|c| prompts.get(&c.prompt_id).is_some_and(|p| !p.from_template))
        .collect();
    out.sort_by_key(|c| c.prompt_id);
    out
}

/// One question from memory of each card already studied, for practice that records nothing.
fn known_asks(cands: &[Candidate], prompts: &HashMap<i64, PromptInfo>) -> Vec<Ask> {
    let mut by_item: BTreeMap<i64, Vec<&Candidate>> = BTreeMap::new();
    for c in cands
        .iter()
        .filter(|c| c.state != KnowledgeState::Recognition)
    {
        by_item.entry(c.item_id).or_default().push(c);
    }
    by_item
        .into_values()
        .filter_map(|g| best(g.into_iter(), prompts).map(ask_of))
        .collect()
}

/// What can be asked today, with new cards in path order.
fn available(
    conn: &Connection,
    domain_id: &str,
    pool: &[Material],
    prompts: &HashMap<i64, PromptInfo>,
) -> AppResult<Available> {
    let c = review::lesson_candidates(conn, domain_id, db_now(conn)?)?;
    let modules: HashMap<i64, String> = module_items(conn, domain_id)?.into_iter().collect();
    let mut by_item: HashMap<i64, Vec<Candidate>> = HashMap::new();
    for x in c.fresh {
        by_item.entry(x.item_id).or_default().push(x);
    }
    let fresh = pool
        .iter()
        .filter_map(|m| {
            let list = by_item.get(&m.card.id)?;
            let pick =
                |s: KnowledgeState| best(list.iter().filter(|x| x.state == s), prompts).map(ask_of);
            // A different one of its own questions for each card, so that four new cards are not
            // asked the same thing.
            let own = own_questions(m, list.iter(), prompts);
            let own = (!own.is_empty()).then(|| ask_of(own[m.card.id as usize % own.len()]));
            let f = Fresh {
                item_id: m.card.id,
                recognition: pick(KnowledgeState::Recognition),
                meaning: own.or_else(|| pick(KnowledgeState::MeaningRecall)),
            };
            (f.recognition.is_some() || f.meaning.is_some()).then_some(f)
        })
        .collect();
    // One new question per state and card. The extra wordings of a card stay in "Repasar", except
    // its own questions, which come one per session.
    let asked_states: HashSet<(i64, String)> = conn
        .prepare("SELECT DISTINCT item_id, knowledge_state FROM review_log")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut groups: BTreeMap<(i64, &str), Vec<&Candidate>> = BTreeMap::new();
    for x in &c.deeper {
        groups
            .entry((x.item_id, x.state.as_str()))
            .or_default()
            .push(x);
    }
    let cards: HashMap<i64, &Material> = pool.iter().map(|m| (m.card.id, m)).collect();
    let deeper: Vec<Ask> = groups
        .into_iter()
        .filter_map(|((id, state), g)| {
            let own = cards
                .get(&id)
                .map_or_else(Vec::new, |m| own_questions(m, g.iter().copied(), prompts));
            if let Some(first) = own.first() {
                return Some(ask_of(first));
            }
            if asked_states.contains(&(id, state.to_string())) {
                return None;
            }
            best(g.into_iter(), prompts).map(ask_of)
        })
        .collect();
    let deeper = lesson::take_turns(deeper);
    let tasks = speaking::tasks(domain_id);
    let speaks = !tasks.is_empty() && {
        let next = pool.iter().find(|m| by_item.contains_key(&m.card.id));
        sp::profile_for(conn, domain_id)?.is_independent()
            || next.is_some_and(|n| {
                modules
                    .get(&n.card.id)
                    .is_some_and(|k| tasks.iter().any(|t| t.module == *k))
            })
    };
    Ok(Available {
        speaks,
        known: known_asks(&c.known, prompts),
        due: c.due.iter().map(ask_of).collect(),
        deeper,
        fresh,
        new_room: c.new_room as usize,
        new_paused: c.new_paused,
    })
}

// ---------- today ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SizePreview {
    pub minutes: u32,
    pub new_cards: usize,
    pub reviews: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct DomainToday {
    pub domain_id: String,
    pub name: String,
    pub module_key: Option<String>,
    pub module_title: Option<String>,
    /// Cards that starting would add to the library (0 = nothing is added).
    pub adds_cards: usize,
    pub sizes: Vec<SizePreview>,
    /// Active cards of the domain.
    pub cards: usize,
    /// Cards already studied, to practise when nothing else can be asked today.
    pub known: usize,
    /// Next session of a domain learnt by doing.
    pub workshop: Option<WorkshopNext>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct WorkshopNext {
    pub module_key: String,
    pub title: String,
    pub block: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Today {
    /// ready | rest | no_profile
    pub status: String,
    pub suggested_domain_id: Option<String>,
    pub reason: String,
    pub default_minutes: u32,
    pub spent_minutes: i64,
    pub new_paused: bool,
    pub domains: Vec<DomainToday>,
}

/// Next module of a domain and whether starting it adds its cards.
struct NextUp<'a> {
    module: Option<&'a ModuleStatus>,
    adds: bool,
}

fn target<'a>(
    path: Option<&'a DomainPath>,
    a: &Available,
    items: &[(i64, String)],
    climbing: bool,
) -> NextUp<'a> {
    let find = |key: &str| path.and_then(|p| p.modules.iter().find(|m| m.key == key));
    let next = path
        .and_then(|p| p.next.as_ref())
        .and_then(|n| find(&n.key))
        // The cards of a workshop come with its session, never before.
        .filter(|m| !m.imported && m.workshop.is_none());
    let adds = next.is_some() && !a.new_paused && a.new_room > 0;
    if let Some(f) = a.fresh.first() {
        let key = items.iter().find(|(id, _)| *id == f.item_id).map(|x| &x.1);
        // On the way to a higher level, the recommended topic goes before the waiting ones of the
        // path even if it is still to be added. The user's own cards never wait for it.
        if !(climbing && adds && key.is_some()) {
            return NextUp {
                module: key.and_then(|k| find(k)),
                adds: false,
            };
        }
    }
    NextUp { adds, module: next }
}

/// Stand-ins for the cards of a module that is not in the library yet (only to count them).
fn pretend(domain_id: &str, n: usize) -> Vec<Fresh> {
    let ask = |i: usize, state| Ask {
        prompt_id: 0,
        item_id: -(i as i64) - 1,
        state,
        est_seconds: 20,
    };
    let recognised = ["english", "rhetoric"].contains(&domain_id);
    (0..n)
        .map(|i| Fresh {
            item_id: -(i as i64) - 1,
            recognition: recognised.then(|| ask(i, KnowledgeState::Recognition)),
            meaning: Some(ask(i, KnowledgeState::MeaningRecall)),
        })
        .collect()
}

fn next_workshop(p: &DomainPath) -> Option<WorkshopNext> {
    let key = &p.next.as_ref()?.key;
    let m = p.modules.iter().find(|m| m.key == *key)?;
    m.workshop.as_ref()?;
    Some(WorkshopNext {
        module_key: m.key.clone(),
        title: m.title.clone(),
        block: m.era.clone().unwrap_or_default(),
    })
}

pub fn today(conn: &Connection, utc_offset: Option<i32>) -> AppResult<Today> {
    remember_offset(conn, utc_offset)?;
    let plan = super::planning::get_plan(conn, None, false, utc_offset)?;
    let daily: i64 = conn.query_row(
        "SELECT daily_minutes FROM learning_budget WHERE id = 1",
        [],
        |r| r.get(0),
    )?;
    let selected: Vec<(String, String)> = conn
        .prepare(
            "SELECT d.id, d.name FROM user_domain_config c JOIN learning_domain d ON d.id = c.domain_id
             WHERE c.is_selected = 1 AND d.archived_at IS NULL
             ORDER BY c.priority_rank IS NULL, c.priority_rank, d.sort_order, d.id",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let path = sp::get_path(conn)?;
    let (day, ..) = super::calendar::today_string(conn, utc_offset)?;
    let planned = super::study_week::blocks(conn, &day, &day)?;
    let mut domains = vec![];
    let mut new_paused = false;
    for (id, name) in selected {
        let pool = load_pool(conn, &id)?;
        let prompts = load_prompts(conn, &id)?;
        let mut a = available(conn, &id, &pool, &prompts)?;
        let climbing = sp::profile_for(conn, &id)?.is_climbing();
        new_paused |= a.new_paused;
        let items = module_items(conn, &id)?;
        let dp = path.domains.iter().find(|p| p.domain_id == id);
        let t = target(dp, &a, &items, climbing);
        let adds_cards = if t.adds {
            t.module.map_or(0, |m| m.card_count)
        } else {
            0
        };
        if adds_cards > 0 {
            a.fresh = pretend(&id, adds_cards);
        }
        // The three on offer, and how long the ones planned for today last.
        let lengths: BTreeSet<u32> = planned
            .iter()
            .filter(|b| b.domain_id.as_ref() == Some(&id))
            .map(|b| {
                b.minutes
                    .clamp(crate::domain::focus::MIN_MINUTES, MINUTES_MAX)
            })
            .chain(lesson::SIZES.iter().map(|s| s.0))
            .collect();
        let sizes = lengths
            .into_iter()
            .map(|minutes| {
                let s = lesson::select(minutes, &a);
                SizePreview {
                    minutes,
                    new_cards: s.fresh.len(),
                    reviews: s.asks.len(),
                }
            })
            .collect();
        domains.push(DomainToday {
            module_key: t.module.map(|m| m.key.clone()),
            module_title: t.module.map(|m| m.title.clone()),
            adds_cards,
            sizes,
            cards: pool.len(),
            known: a.known.len(),
            workshop: dp.and_then(next_workshop),
            domain_id: id,
            name,
        });
    }
    let first = plan.blocks.first();
    let has = |id: &str| domains.iter().any(|d| d.domain_id == id);
    let suggested = first
        .map(|b| b.domain_id.clone())
        .filter(|id| has(id))
        .or_else(|| domains.first().map(|d| d.domain_id.clone()));
    // The topic is already on screen: its reason only says what is left of it.
    let left = suggested.as_ref().and_then(|id| {
        let d = path.domains.iter().find(|p| p.domain_id == *id)?;
        let key = &d.next.as_ref()?.key;
        d.modules.iter().find(|m| m.key == *key)
    });
    let reason = first
        .and_then(|b| b.reasons.first())
        .map(|r| match (r.rule.as_str(), left) {
            ("starter_path", Some(m)) => {
                format!(
                    "Te quedan {} tarjetas de este tema por empezar.",
                    m.pending_new
                )
            }
            _ => r.text.clone(),
        })
        .or_else(|| plan.notes.first().cloned())
        .unwrap_or_default();
    Ok(Today {
        status: plan.status,
        suggested_domain_id: suggested,
        reason,
        default_minutes: lesson::default_minutes(daily),
        spent_minutes: super::planning::spent_today(conn, utc_offset)?,
        new_paused,
        domains,
    })
}

// ---------- starting ----------

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct LessonInput {
    pub domain_id: String,
    #[serde(default)]
    pub module_key: Option<String>,
    pub minutes: u32,
    pub seed: u32,
    /// The system has a local English voice.
    #[serde(default)]
    pub audio: bool,
    #[serde(default)]
    pub utc_offset_minutes: Option<i32>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct LessonRun {
    pub session_id: i64,
    pub domain_id: String,
    pub domain_name: String,
    pub title: String,
    pub minutes: u32,
    pub added_cards: usize,
    /// Why there are no new cards, when that is the case.
    pub note: Option<String>,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ModuleAdded {
    pub created: usize,
    pub linked: usize,
}

/// Adds a module of the path to the library: new cards are created and the user's own duplicates
/// are linked without touching them. One transaction. Does nothing if it was already added.
pub fn add_module(
    conn: &mut Connection,
    domain_id: &str,
    module_key: &str,
) -> AppResult<ModuleAdded> {
    sp::module_cards(domain_id, module_key)?;
    let already: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM starter_pack_import WHERE domain_id = ?1 AND module_key = ?2)",
        params![domain_id, module_key],
        |r| r.get(0),
    )?;
    if already {
        return Ok(ModuleAdded {
            created: 0,
            linked: 0,
        });
    }
    let pending = sp::prepare(
        conn,
        &StarterSelection {
            domain_id: Some(domain_id.into()),
            module_keys: vec![module_key.into()],
        },
    )?;
    let s = sp::commit(conn, &pending, &[])?;
    Ok(ModuleAdded {
        created: s.created,
        linked: s.skipped_duplicate,
    })
}

/// Adds every module of the user's domains that is not in the library yet, in one transaction.
/// Same rules as adding one: nothing counts as learned and the user's own cards are not touched.
pub fn add_all_modules(conn: &mut Connection) -> AppResult<ModuleAdded> {
    let selection = sp::missing(conn)?;
    let Some(pending) = sp::prepare_many(conn, &selection)? else {
        return Ok(ModuleAdded {
            created: 0,
            linked: 0,
        });
    };
    let s = sp::commit(conn, &pending, &[])?;
    Ok(ModuleAdded {
        created: s.created,
        linked: s.skipped_duplicate,
    })
}

fn accepts_fn(reg: &Registry) -> impl Fn(&str, &str) -> bool + '_ {
    |method, type_key| {
        reg.methods
            .iter()
            .find(|m| m.key == method)
            .is_some_and(|m| accepts(m, type_key))
    }
}

/// `ge_example_rubric` for three endings of one premise.
const PUNCHLINE_LABELS: [(&str, &str); 3] = [
    ("original", "Los remates son míos, no copiados"),
    ("correct", "Al menos uno usa la técnica"),
    ("varied", "Son distintos entre sí"),
];

/// Fills in the rubric of the steps saved with a method that uses one.
fn add_criteria(reg: &Registry, steps: &mut [Step]) {
    for s in steps {
        if let Record::Practice { method_key, .. } = &s.record {
            let three_endings = s.format == Format::Punchlines;
            s.criteria = reg
                .methods
                .iter()
                .find(|m| &m.key == method_key)
                .and_then(|m| reg.assessments.iter().find(|a| a.key == m.assessment_key))
                .map(|a| a.criteria.clone())
                .unwrap_or_default();
            if three_endings {
                // Same rubric, in the words of this exercise.
                for c in &mut s.criteria {
                    if let Some((_, label)) = PUNCHLINE_LABELS.iter().find(|x| x.0 == c.key) {
                        c.label = (*label).to_string();
                    }
                }
            }
        }
    }
}

/// The generated question of a productive state of each card.
fn production_prompts(
    prompts: &HashMap<i64, PromptInfo>,
    state: KnowledgeState,
) -> HashMap<i64, i64> {
    let mut out: HashMap<i64, i64> = HashMap::new();
    for p in prompts
        .values()
        .filter(|p| p.state == state && p.from_template)
    {
        out.entry(p.item_id)
            .and_modify(|x| *x = (*x).min(p.id))
            .or_insert(p.id);
    }
    out
}

pub fn start(conn: &mut Connection, input: &LessonInput) -> AppResult<LessonRun> {
    ensure_domain(conn, &input.domain_id)?;
    if !(crate::domain::focus::MIN_MINUTES..=MINUTES_MAX).contains(&input.minutes) {
        return Err(invalid("minutes", "Elige entre 5 y 60 minutos"));
    }
    remember_offset(conn, input.utc_offset_minutes)?;
    close_abandoned(conn)?;
    if focus::open_session_id(conn)?.is_some() {
        return Err(AppError::Conflict(
            "Tienes una sesión a medida abierta: síguela o termínala antes de empezar otra".into(),
        ));
    }
    let domain = input.domain_id.as_str();
    let mut added = 0;
    if let Some(key) = &input.module_key {
        added = add_module(conn, domain, key)?.created;
    }
    let mut pool = load_pool(conn, domain)?;
    let mut prompts = load_prompts(conn, domain)?;
    let mut a = available(conn, domain, &pool, &prompts)?;
    let level = sp::profile_for(conn, domain)?;
    let climbing = level.is_climbing();
    let mut items = module_items(conn, domain)?;
    let path = sp::get_path(conn)?;
    let dp = path.domains.iter().find(|p| p.domain_id == domain);
    let mut title = match &input.module_key {
        Some(k) => dp
            .and_then(|p| p.modules.iter().find(|m| &m.key == k))
            .map(|m| m.title.clone()),
        None => {
            let t = target(dp, &a, &items, climbing);
            if let (true, Some(m)) = (t.adds, t.module) {
                added = add_module(conn, domain, &m.key)?.created;
                pool = load_pool(conn, domain)?;
                prompts = load_prompts(conn, domain)?;
                a = available(conn, domain, &pool, &prompts)?;
                items = module_items(conn, domain)?;
            }
            t.module.map(|m| m.title.clone())
        }
    };
    let module: Option<HashSet<i64>> = input.module_key.as_ref().map(|k| {
        items
            .iter()
            .filter(|(_, m)| m == k)
            .map(|(id, _)| *id)
            .collect()
    });
    if let Some(k) = &input.module_key {
        a.speaks = level.is_independent() || speaking::tasks(domain).iter().any(|t| t.module == *k);
    }
    if let Some(m) = &module {
        a.fresh.retain(|f| m.contains(&f.item_id));
        a.due.sort_by_key(|x| !m.contains(&x.item_id));
        a.deeper.sort_by_key(|x| !m.contains(&x.item_id));
    }
    let mut sel: Selection = lesson::select(input.minutes, &a);
    let note = if a.new_paused {
        Some("Hoy sin tarjetas nuevas: con los repasos que tocan ya hay bastante.".to_string())
    } else if sel.fresh.is_empty() && !a.fresh.is_empty() {
        Some("Ya has llegado al máximo de preguntas nuevas de hoy.".to_string())
    } else {
        None
    };
    if sel.fresh.is_empty() && sel.asks.is_empty() {
        // A chosen topic is practised on its own, unless none of its cards has been studied.
        let mut known = a.known.clone();
        if let Some(m) = &module {
            known.retain(|x| m.contains(&x.item_id));
        }
        if known.is_empty() {
            known = a.known.clone();
        }
        sel = lesson::free_practice(input.minutes, &known, a.speaks, input.seed);
    }
    // What this session presents counts as known in its own exercises.
    let shown: HashSet<i64> = sel.fresh.iter().map(|f| f.item_id).collect();
    for m in &mut pool {
        m.met |= shown.contains(&m.card.id);
    }
    let reg = load_valid_registry(conn)?;
    let written = production_prompts(&prompts, KnowledgeState::WrittenProduction);
    let spoken = production_prompts(&prompts, KnowledgeState::SpokenProduction);
    let modules: HashMap<i64, String> = items.into_iter().collect();
    let accepts = accepts_fn(&reg);
    let mut steps = lesson::compose(
        &sel,
        input.minutes,
        input.audio,
        &pool,
        &prompts,
        &UseContext {
            domain_id: domain,
            accepts: &accepts,
            written_prompt: &|id| written.get(&id).copied(),
            spoken_prompt: &|id| spoken.get(&id).copied(),
            module_of: &|id| modules.get(&id).map(String::as_str),
            tasks: speaking::tasks(domain),
            independent: level.is_independent(),
        },
        input.seed,
    );
    if steps.is_empty() {
        // Studying nothing is better than showing cards that today's limits leave for tomorrow.
        return Err(AppError::validation(
            if pool.is_empty() && title.is_none() {
                "Todavía no hay tarjetas en este dominio: añade una o elige otro"
            } else if a.new_paused {
                "Hoy ya hay bastantes repasos de otros temas, y de este no toca ninguno. Cuando bajen volverán sus tarjetas nuevas"
            } else {
                "Ya has llegado al máximo de preguntas nuevas de hoy. Este tema te espera mañana"
            },
        ));
    }
    add_criteria(&reg, &mut steps);
    let title = title.take().unwrap_or_else(|| "Repaso".into());
    let session = focus::start_session(
        conn,
        &FocusStartInput {
            domain_id: domain.into(),
            origin: "domain".into(),
            topic_id: None,
            item_id: None,
            objective: format!("{GUIDED} · {title}"),
            planned_minutes: input.minutes,
            stages: vec![StageRequest {
                stage: "retrieval".into(),
                method_key: None,
                minutes: None,
            }],
        },
    )?;
    let domain_name = conn.query_row(
        "SELECT name FROM learning_domain WHERE id = ?1",
        [domain],
        |r| r.get(0),
    )?;
    Ok(LessonRun {
        session_id: session.id,
        domain_id: domain.into(),
        domain_name,
        title,
        minutes: input.minutes,
        added_cards: added,
        note,
        steps,
    })
}

// ---------- finishing ----------

pub(crate) fn is_guided(conn: &Connection, id: i64) -> AppResult<bool> {
    Ok(conn
        .query_row(
            "SELECT objective LIKE ?2 || '%' FROM focus_session WHERE id = ?1",
            params![id, GUIDED],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(false))
}

/// Completes a guided session left open by an unexpected exit, with its time up to the last
/// answer. Sessions the user configured are never closed here.
pub fn close_abandoned(conn: &mut Connection) -> AppResult<bool> {
    let Some(id) = focus::open_session_id(conn)? else {
        return Ok(false);
    };
    if !is_guided(conn, id)? {
        return Ok(false);
    }
    close_open(conn)?;
    Ok(true)
}

/// Completes whatever session is open, with its time up to the last activity.
pub fn close_open(conn: &mut Connection) -> AppResult<()> {
    if let Some(id) = focus::open_session_id(conn)? {
        focus::pause_at_last_activity(conn, id)?;
        complete(conn, id)?;
    }
    Ok(())
}

fn complete(conn: &mut Connection, id: i64) -> AppResult<()> {
    focus::complete_session(
        conn,
        &CompleteInput {
            session_id: id,
            difficulties: String::new(),
            reflection: String::new(),
            confidence: None,
        },
    )?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct NextReview {
    pub title: String,
    pub due_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct GoalProgress {
    pub title: String,
    pub current: i64,
    pub target: i64,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct LessonSummary {
    pub minutes: i64,
    /// Questions answered without seeing the answer, and how many were right.
    pub asked: i64,
    pub recalled: i64,
    /// Of them, the ones about cards met in this same session.
    pub new_asked: i64,
    pub new_recalled: i64,
    pub new_cards: Vec<String>,
    pub next_review: Option<NextReview>,
    pub goal: Option<GoalProgress>,
}

pub fn finish(
    conn: &mut Connection,
    session_id: i64,
    utc_offset: Option<i32>,
) -> AppResult<LessonSummary> {
    if !is_guided(conn, session_id)? {
        return Err(AppError::NotFound("La sesión guiada no existe".into()));
    }
    if focus::open_session_id(conn)? == Some(session_id) {
        complete(conn, session_id)?;
    }
    let (domain, seconds, started): (String, i64, String) = conn.query_row(
        "SELECT domain_id, ifnull(active_seconds, 0), started_at FROM focus_session WHERE id = ?1",
        [session_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    // Ordering facts that are on screen is not recalling them. A right answer that the user marked
    // as hard afterwards was still right.
    let (asked, recalled, new_asked, new_recalled) = conn.query_row(
        "SELECT count(*), ifnull(sum(ok), 0), ifnull(sum(new), 0), ifnull(sum(ok AND new), 0) FROM (
           SELECT l.outcome = 'success' OR (l.outcome = 'partial' AND EXISTS (
                    SELECT 1 FROM review_log o WHERE o.id = l.voids_id AND o.outcome = 'success')) AS ok,
                  NOT EXISTS (SELECT 1 FROM review_log p WHERE p.item_id = l.item_id
                    AND ifnull(p.focus_session_id, 0) <> ?1 AND p.reviewed_at < l.reviewed_at) AS new
           FROM review_log l
           WHERE l.focus_session_id = ?1 AND l.knowledge_state <> 'recognition'
             AND l.question_type <> 'timeline_reconstruction'
             AND NOT EXISTS (SELECT 1 FROM review_log v WHERE v.voids_id = l.id))",
        [session_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let new_cards = conn
        .prepare(
            "SELECT i.title FROM knowledge_item i
             JOIN (SELECT item_id, min(id) AS first FROM review_log GROUP BY item_id) f ON f.item_id = i.id
             JOIN review_log l ON l.id = f.first
             WHERE l.focus_session_id = ?1 ORDER BY f.first",
        )?
        .query_map([session_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let next_review = conn
        .query_row(
            "SELECT i.title, s.due_at FROM review_schedule s
             JOIN retrieval_prompt p ON p.id = s.prompt_id
             JOIN knowledge_item i ON i.id = p.item_id
             WHERE p.id IN (SELECT prompt_id FROM review_log WHERE focus_session_id = ?1)
             ORDER BY s.due_at, p.id LIMIT 1",
            [session_id],
            |r| {
                Ok(NextReview {
                    title: r.get(0)?,
                    due_at: r.get(1)?,
                })
            },
        )
        .optional()?;
    // Only a goal this session moved, also when it has just been reached.
    let mut goal = None;
    for g in super::goals::list_goals(conn, Some(&domain), Some("active"), utc_offset)? {
        if g.measure_kind != MeasureKind::ManualChecks
            && super::goals::gained_since(conn, &g, &started)?
        {
            goal = Some(GoalProgress {
                title: g.title,
                current: g.progress.current,
                target: g.progress.target,
                unit: g.unit,
            });
            break;
        }
    }
    Ok(LessonSummary {
        minutes: (seconds + 30) / 60,
        asked,
        recalled,
        new_asked,
        new_recalled,
        new_cards,
        next_review,
        goal,
    })
}

// ---------- answers ----------

pub fn check_answer(
    conn: &Connection,
    item_id: i64,
    accepted: &[String],
    given: &str,
) -> AppResult<Verdict> {
    if given.chars().count() > answer_check::GIVEN_MAX {
        return Err(invalid("given", "La respuesta es demasiado larga"));
    }
    if accepted.is_empty()
        || accepted.len() > ACCEPTED_MAX
        || accepted.iter().any(|a| a.len() > 5_000)
    {
        return Err(invalid("accepted", "Respuesta esperada no válida"));
    }
    let rows: Vec<(String, Option<String>)> = conn
        .prepare(
            "SELECT o.title, json_extract(o.type_fields_json, '$.spanish_meaning')
             FROM knowledge_item i JOIN knowledge_item o ON o.domain_id = i.domain_id AND o.id <> i.id
             WHERE i.id = ?1 AND o.archived_at IS NULL",
        )?
        .query_map([item_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let others: Vec<String> = rows
        .iter()
        .flat_map(|(title, meaning)| {
            let mut v = answer_check::wordings(title);
            v.extend(meaning.iter().flat_map(|m| answer_check::meanings(m)));
            v
        })
        .collect();
    Ok(answer_check::check(accepted, given, &others))
}

// ---------- gallery ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct FormatStatus {
    pub key: String,
    pub domain_id: String,
    pub audio: bool,
    pub available: bool,
    /// What is missing, when it is not available.
    pub missing: Option<String>,
}

fn applies(d: &FormatDef, domain_id: &str) -> bool {
    d.domains.is_empty() || d.domains.contains(&domain_id)
}

/// Every format of each domain of the profile and whether the user's cards are enough for it.
pub fn list_formats(conn: &Connection) -> AppResult<Vec<FormatStatus>> {
    let domains: Vec<String> = conn
        .prepare(
            "SELECT d.id FROM learning_domain d LEFT JOIN user_domain_config c ON c.domain_id = d.id
             WHERE d.archived_at IS NULL AND ifnull(c.is_selected, 0) = 1
             ORDER BY c.priority_rank IS NULL, c.priority_rank, d.sort_order, d.id",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut out = vec![];
    for domain in domains {
        let pool = load_pool(conn, &domain)?;
        // Formats made for the domain first, then the generic ones.
        let (own, any): (Vec<_>, Vec<_>) = CATALOGUE
            .iter()
            .filter(|d| applies(d, &domain))
            .partition(|d| !d.domains.is_empty());
        for d in own.into_iter().chain(any) {
            let mut rng = Rng::new(1);
            let ok = matches!(d.format, Format::Minute | Format::Speak)
                || pool
                    .iter()
                    .any(|m| ef::build(d.format, m, &pool, &mut rng).is_some());
            out.push(FormatStatus {
                key: d.key.into(),
                domain_id: domain.clone(),
                audio: d.audio,
                available: ok,
                missing: (!ok).then(|| d.needs.to_string()),
            });
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct RoundInput {
    pub format: String,
    pub domain_id: String,
    #[serde(default)]
    pub count: Option<usize>,
    pub seed: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Round {
    pub format: String,
    pub domain_id: String,
    pub steps: Vec<Step>,
}

fn default_count(f: Format) -> usize {
    match f {
        Format::Match => 2,
        Format::Timeline => 3,
        Format::Minute | Format::Punchlines | Format::Speak => 1,
        _ => 8,
    }
}

/// Questions that can be recorded today, by card and state. New ones count against the limit.
struct Recordable {
    due: HashMap<(i64, KnowledgeState), i64>,
    new: HashMap<(i64, KnowledgeState), i64>,
    room: usize,
}

impl Recordable {
    /// Whether `take` would give a question that passes `wanted`.
    fn has(&self, item_id: i64, state: KnowledgeState, wanted: impl Fn(i64) -> bool) -> bool {
        let new = self.new.get(&(item_id, state)).filter(|_| self.room > 0);
        self.due
            .get(&(item_id, state))
            .or(new)
            .is_some_and(|id| wanted(*id))
    }

    fn take(&mut self, item_id: i64, state: KnowledgeState) -> Option<i64> {
        if let Some(id) = self.due.remove(&(item_id, state)) {
            return Some(id);
        }
        if self.room == 0 {
            return None;
        }
        let id = self.new.remove(&(item_id, state))?;
        self.room -= 1;
        Some(id)
    }
}

pub fn compose_round(conn: &Connection, input: &RoundInput) -> AppResult<Round> {
    ensure_domain(conn, &input.domain_id)?;
    let def = CATALOGUE
        .iter()
        .find(|d| d.key == input.format)
        .filter(|d| applies(d, &input.domain_id))
        .ok_or_else(|| AppError::NotFound("Ese ejercicio no existe en este dominio".into()))?;
    let count = input
        .count
        .unwrap_or_else(|| default_count(def.format))
        .clamp(1, ROUND_MAX);
    let pool = load_pool(conn, &input.domain_id)?;
    let prompts = load_prompts(conn, &input.domain_id)?;
    let a = available(conn, &input.domain_id, &pool, &prompts)?;
    let mut rec = Recordable {
        due: a
            .due
            .iter()
            .map(|x| ((x.item_id, x.state), x.prompt_id))
            .collect(),
        // A card never met in a session is only a warm-up here: its first question comes after
        // reading it.
        new: a
            .deeper
            .iter()
            .map(|x| ((x.item_id, x.state), x.prompt_id))
            .collect(),
        room: if a.new_paused { 0 } else { a.new_room },
    };
    let reg = load_valid_registry(conn)?;
    let accepts = accepts_fn(&reg);
    let written = production_prompts(&prompts, KnowledgeState::WrittenProduction);
    let spoken = production_prompts(&prompts, KnowledgeState::SpokenProduction);
    let modules: HashMap<i64, String> = module_items(conn, &input.domain_id)?.into_iter().collect();
    let ctx = UseContext {
        domain_id: &input.domain_id,
        accepts: &accepts,
        written_prompt: &|id| written.get(&id).copied(),
        spoken_prompt: &|id| spoken.get(&id).copied(),
        module_of: &|id| modules.get(&id).map(String::as_str),
        tasks: speaking::tasks(&input.domain_id),
        independent: true,
    };
    let mut rng = Rng::new(input.seed);
    // Cards already started first (due ones before), then the rest.
    let fresh: HashSet<i64> = a.fresh.iter().map(|f| f.item_id).collect();
    let due: HashSet<i64> = a.due.iter().map(|x| x.item_id).collect();
    let mut order: Vec<&Material> = pool.iter().collect();
    rng.shuffle(&mut order);
    order.sort_by_key(|m| (!due.contains(&m.card.id), fresh.contains(&m.card.id)));

    let mut steps: Vec<Step> = vec![];
    let mut used: HashSet<i64> = HashSet::new();
    if def.format == Format::Minute {
        steps.push(lesson::minute_step(&[], &pool, &accepts, &mut rng));
    }
    if def.format == Format::Speak {
        steps.extend(lesson::speaking_round(&pool, &ctx, &mut rng));
    }
    for m in order {
        if steps.len() >= count {
            break;
        }
        if used.contains(&m.card.id) {
            continue;
        }
        let step = match def.format {
            Format::Minute | Format::Speak => None,
            Format::Punchlines if m.card.type_key == "technique" => {
                Some(lesson::punchlines_step(m, &ctx, &mut rng))
            }
            Format::Match => {
                // Each board brings four cards that the round has not used yet.
                let rest: Vec<Material> = pool
                    .iter()
                    .filter(|x| !used.contains(&x.card.id))
                    .cloned()
                    .collect();
                ef::build(def.format, m, &rest, &mut rng)
            }
            Format::Timeline => {
                let rest: Vec<Material> = pool
                    .iter()
                    .filter(|x| {
                        !used.contains(&x.card.id) && accepts("hi_timeline", &x.card.type_key)
                    })
                    .cloned()
                    .collect();
                accepts("hi_timeline", &m.card.type_key)
                    .then(|| ef::build(def.format, m, &rest, &mut rng))
                    .flatten()
            }
            f => ef::build(f, m, &pool, &mut rng),
        };
        let Some(mut s) = step else { continue };
        if matches!(def.format, Format::Match | Format::Timeline) {
            used.extend(&s.item_ids);
        } else {
            used.insert(m.card.id);
        }
        let known = s
            .item_ids
            .iter()
            .all(|id| pool.iter().any(|x| x.card.id == *id && x.met));
        record_round_step(def, m, &mut s, known, &mut rec, &prompts, &accepts);
        steps.push(s);
    }
    if steps.is_empty() {
        return Err(AppError::validation(def.needs));
    }
    for (i, s) in steps.iter_mut().enumerate() {
        s.id = format!("r{i}");
    }
    add_criteria(&reg, &mut steps);
    Ok(Round {
        format: input.format.clone(),
        domain_id: input.domain_id.clone(),
        steps,
    })
}

/// Chooses how each step is saved: a review of the question of that state, a practice attempt of
/// the equivalent method, or nothing (warm-up). `known`: the user has already met all its cards.
fn record_round_step(
    def: &FormatDef,
    m: &Material,
    s: &mut Step,
    known: bool,
    rec: &mut Recordable,
    prompts: &HashMap<i64, PromptInfo>,
    accepts: &dyn Fn(&str, &str) -> bool,
) {
    match def.format {
        Format::Match => {
            for p in &mut s.pairs {
                p.prompt_id = rec.take(p.item_id, KnowledgeState::Recognition);
            }
        }
        Format::Listen | Format::Device | Format::Technique => {
            if let Some(prompt_id) = rec.take(m.card.id, KnowledgeState::Recognition) {
                s.record = Record::Review { prompt_id };
            }
        }
        Format::Translate => {
            let (state, method) = match s.target {
                Some(Target::Term) => (KnowledgeState::FormRecall, "en_form_recall"),
                _ => (KnowledgeState::MeaningRecall, "en_meaning_recall"),
            };
            if let Some(prompt_id) = rec.take(m.card.id, state) {
                s.record = Record::Review { prompt_id };
            } else if accepts(method, &m.card.type_key) {
                s.record = Record::Practice {
                    method_key: method.into(),
                    item_ids: vec![m.card.id],
                    prompt_id: None,
                };
            }
        }
        Format::Timeline => {
            // The question of one of its cards, if any is waiting today; it goes first.
            let asked = s.item_ids.iter().copied().find(|id| {
                rec.has(*id, KnowledgeState::ContextualUse, |p| {
                    prompts
                        .get(&p)
                        .is_some_and(|p| p.question_type == QuestionType::TimelineReconstruction)
                })
            });
            if let Some((id, prompt_id)) =
                asked.and_then(|id| Some((id, rec.take(id, KnowledgeState::ContextualUse)?)))
            {
                s.item_ids.retain(|x| *x != id);
                s.item_ids.insert(0, id);
                s.record = Record::Review { prompt_id };
                return;
            }
            // The attempt is evidence of every card on it: with one never studied it is a warm-up.
            if known {
                s.record = Record::Practice {
                    method_key: "hi_timeline".into(),
                    item_ids: s.item_ids.clone(),
                    prompt_id: None,
                };
            }
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "lesson_tests.rs"]
mod tests;
