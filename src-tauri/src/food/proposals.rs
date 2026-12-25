//! Proposals for a dish: amounts closer to a target, a food changed for a similar one, and new
//! dishes. The engine does the maths and nothing is saved here: the user accepts or not.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use body_os_food::db::recipe_week_repo::meal_type_of;
use body_os_food::db::{generator_repo, meals_repo, planner_repo, preferences_repo, shopping_repo};
use body_os_food::domain::builder::targets::{actual, DeviationStatus};
use body_os_food::domain::builder::{MealDraft, MealTarget, TargetMetric, TargetPriority};
use body_os_food::domain::engine::quantity::{QuantityInput, QuantityUnit};
use body_os_food::domain::engine::CulinaryRole;
use body_os_food::domain::generator::microlp_solver::MicroLpSolver;
use body_os_food::domain::generator::problem::metric_es;
use body_os_food::domain::generator::{
    generate, optimize, Candidate, Conflict, GenTarget, GenerationRequest, Level, LimitWithLevel,
    Mode, OptimizeAction, OptimizeRequest,
};
use body_os_food::domain::meals::{MealType, NutrientValues};
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::dishes::{evaluate, DishEvaluation, DishLine, FoodSums};
use super::foods::{hit, name_of};
use super::FoodUnit;
use crate::commands::AppState;
use crate::error::AppError;

/// One calculation at a time: they take the processor for a few seconds.
static BUSY: AtomicBool = AtomicBool::new(false);

struct Busy;

impl Busy {
    fn take() -> Result<Self, AppError> {
        if BUSY.swap(true, Ordering::AcqRel) {
            return Err(EngineError::validation(
                "request",
                "Todavía se está calculando lo anterior.",
            )
            .into());
        }
        Ok(Self)
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

/// Similar foods offered for one ingredient.
const MAX_SWAPS: usize = 8;
/// Dishes in a proposal.
const MAX_DISHES: usize = 3;
/// Foods of a proposed dish. Product default: what fits in a plate without turning it into a list.
const MAX_FOODS: usize = 6;
/// Room of the energy of a proposed dish, in percentage of the target of its meal. Product default.
const ENERGY_MARGIN_PCT: f64 = 10.0;

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "snake_case", tag = "kind")]
#[ts(export, export_to = "food/")]
pub enum DishAdjustment {
    /// Closer to the target of a meal of the day.
    Meal {
        slot: u32,
    },
    MoreProtein,
    MoreFiber,
    LessEnergy,
    /// Another food in the place of one, with the amount of its option.
    Swap {
        position: u32,
        food_id: String,
        amount: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum LineChange {
    Same,
    More,
    Less,
    Swapped,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct ProposedLine {
    pub name: String,
    /// The food it replaces.
    pub previous_name: Option<String>,
    /// As the user wrote it: `g`, `ml` or a portion.
    pub before: f64,
    pub after: f64,
    pub unit: QuantityUnit,
    pub portion: Option<String>,
    pub locked: bool,
    pub change: LineChange,
}

/// A target the proposal does not reach.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct TargetGap {
    pub metric: TargetMetric,
    pub target: f64,
    pub actual: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct DishProposal {
    /// The dish if it is accepted; `null` when it cannot be done.
    pub draft: Option<MealDraft>,
    pub lines: Vec<ProposedLine>,
    /// Per serving.
    pub before: FoodSums,
    pub after: Option<FoodSums>,
    /// What it still does not reach, or what stops it.
    pub gaps: Vec<TargetGap>,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct SwapOption {
    pub food_id: String,
    pub name: String,
    /// The one with the same energy or, without it, the same amount.
    pub amount: f64,
    pub unit: FoodUnit,
    pub at_home: bool,
    /// How the serving changes.
    pub energy_kcal: Option<f64>,
    pub protein_g: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum DishPriority {
    Balanced,
    HighProtein,
    HighFiber,
    Cheap,
    FewIngredients,
    AtHome,
}

impl From<DishPriority> for Mode {
    fn from(p: DishPriority) -> Self {
        match p {
            DishPriority::Balanced => Self::Balanced,
            DishPriority::HighProtein => Self::HighProtein,
            DishPriority::HighFiber => Self::HighFiber,
            DishPriority::Cheap => Self::Budget,
            DishPriority::FewIngredients => Self::MinIngredients,
            DishPriority::AtHome => Self::Pantry,
        }
    }
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct DishWish {
    pub slot: u32,
    pub priority: DishPriority,
    /// Foods it has to have.
    pub food_ids: Vec<String>,
    pub max_minutes: Option<f64>,
    /// In the currency of the prices of the user.
    pub max_cost: Option<f64>,
    /// 0 the first time; each one after it tries other foods.
    pub round: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct ProposedDish {
    pub name: String,
    pub draft: MealDraft,
    pub evaluation: DishEvaluation,
    /// With the minutes the user wrote; `null` when some food has none.
    pub minutes: Option<u32>,
    /// With the prices of the user; `null` when some food has none.
    pub cost: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct DishProposals {
    pub dishes: Vec<ProposedDish>,
    /// Of the costs and of the limit.
    pub currency: String,
    /// Why there is none, or what could not be taken into account.
    pub reasons: Vec<String>,
}

fn targets_of(v: &NutrientValues) -> Vec<(TargetMetric, f64)> {
    [
        (TargetMetric::EnergyKcal, v.energy_kcal),
        (TargetMetric::ProteinG, v.protein_g),
        (TargetMetric::CarbohydrateG, v.carbs_g),
        (TargetMetric::FatG, v.fat_g),
        (TargetMetric::FiberG, v.fiber_g),
        (TargetMetric::VegetablesG, v.vegetables_g),
        (TargetMetric::FruitG, v.fruit_g),
    ]
    .into_iter()
    .filter_map(|(m, v)| v.filter(|v| *v > 0.0).map(|v| (m, v)))
    .collect()
}

fn slot_targets(conn: &Connection, slot: u32) -> EngineResult<Vec<(TargetMetric, f64)>> {
    let slots = planner_repo::slots(conn)?;
    let s = slots
        .iter()
        .find(|s| s.position == slot as usize)
        .ok_or_else(|| EngineError::validation("slot", "Esa comida del día no existe."))?;
    let targets = targets_of(&s.targets);
    if targets.is_empty() {
        return Err(EngineError::validation(
            "slot",
            "Esa comida no tiene objetivo: ponle uno en Nutrición.",
        ));
    }
    Ok(targets)
}

/// Whole grams (or ml): nobody weighs tenths. What was locked is not touched.
fn rounded(mut d: MealDraft) -> MealDraft {
    for i in &mut d.ingredients {
        if !i.locked && matches!(i.quantity.unit, QuantityUnit::G | QuantityUnit::Ml) {
            i.quantity.amount = i.quantity.amount.round().max(1.0);
        }
    }
    d
}

fn lines_of(
    conn: &Connection,
    before: &MealDraft,
    after: &MealDraft,
) -> EngineResult<Vec<ProposedLine>> {
    let names = |id: &str| -> EngineResult<String> {
        let record = body_os_food::db::calc_repo::load_calc_food(conn, id)?.name;
        name_of(conn, id, &record)
    };
    before
        .ingredients
        .iter()
        .zip(&after.ingredients)
        .map(|(b, a)| {
            let swapped = b.food_id != a.food_id;
            let (x, y) = (b.quantity.amount, a.quantity.amount);
            Ok(ProposedLine {
                name: names(&a.food_id)?,
                previous_name: swapped.then(|| names(&b.food_id)).transpose()?,
                before: x,
                after: y,
                unit: a.quantity.unit,
                portion: a.quantity.portion_label.clone(),
                locked: b.locked,
                change: if swapped {
                    LineChange::Swapped
                } else if (x - y).abs() < 1e-6 {
                    LineChange::Same
                } else if y > x {
                    LineChange::More
                } else {
                    LineChange::Less
                },
            })
        })
        .collect()
}

/// Targets outside their margin once the amounts have been rounded.
fn gaps(conn: &Connection, d: &MealDraft, targets: &[MealTarget]) -> EngineResult<Vec<TargetGap>> {
    let mut probe = d.clone();
    probe.targets = targets.to_vec();
    Ok(meals_repo::evaluate(conn, &probe)?
        .targets
        .deviations
        .into_iter()
        .filter(|x| matches!(x.status, DeviationStatus::Below | DeviationStatus::Above))
        .filter_map(|x| {
            Some(TargetGap {
                metric: x.metric,
                target: x.target,
                actual: x.actual?,
            })
        })
        .collect())
}

fn said(g: &TargetGap) -> String {
    let u = g.metric.unit();
    format!(
        "{}: con estos ingredientes se queda en {:.0} {u} por ración y se pedían {:.0} {u}.",
        metric_es(g.metric),
        g.actual,
        g.target
    )
}

fn impossible(before: FoodSums, reasons: Vec<String>, gaps: Vec<TargetGap>) -> DishProposal {
    DishProposal {
        draft: None,
        lines: vec![],
        before,
        after: None,
        gaps,
        reasons,
    }
}

fn messages(conflicts: Vec<Conflict>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for c in conflicts {
        if !out.contains(&c.message) {
            out.push(c.message);
        }
    }
    out
}

/// What is needed to calculate an adjustment without holding the database.
struct Plan {
    request: OptimizeRequest,
    foods: HashMap<String, Candidate>,
    /// What the user asked for: all of it, or the one figure of the action.
    asked: Vec<MealTarget>,
    /// The action is about one figure: without reaching it there is nothing to propose.
    strict: bool,
}

fn plan(conn: &Connection, draft: &MealDraft, a: &DishAdjustment) -> EngineResult<Plan> {
    let mut draft = draft.clone();
    let now = meals_repo::evaluate(conn, &draft)?.result;
    let figure = |m: TargetMetric| {
        actual(&now, m).0.ok_or_else(|| {
            EngineError::validation(
                "draft",
                format!(
                    "Falta el dato de {} de algún ingrediente.",
                    metric_es(m).to_lowercase()
                ),
            )
        })
    };
    let target = |metric, value| MealTarget {
        metric,
        value,
        priority: TargetPriority::Preference,
    };
    let (action, value, asked, strict) = match a {
        DishAdjustment::Meal { slot } => {
            let t: Vec<MealTarget> = slot_targets(conn, *slot)?
                .into_iter()
                .map(|(m, v)| target(m, v))
                .collect();
            draft.targets = t.clone();
            (OptimizeAction::Rebalance, None, t, false)
        }
        // How much more or less is a product default, said on screen before accepting it.
        DishAdjustment::MoreProtein => {
            let v = figure(TargetMetric::ProteinG)? + 10.0;
            let t = vec![target(TargetMetric::ProteinG, v)];
            (OptimizeAction::IncreaseProtein, Some(v), t, true)
        }
        DishAdjustment::MoreFiber => {
            let v = figure(TargetMetric::FiberG)? + 5.0;
            let t = vec![target(TargetMetric::FiberG, v)];
            (OptimizeAction::AddFiber, Some(v), t, true)
        }
        DishAdjustment::LessEnergy => {
            let v = figure(TargetMetric::EnergyKcal)? * 0.85;
            let t = vec![target(TargetMetric::EnergyKcal, v)];
            (OptimizeAction::ReduceEnergy, Some(v), t, true)
        }
        DishAdjustment::Swap { .. } => return Err(EngineError::State("cambio".into())),
    };
    if draft.adjustable().is_empty() {
        return Err(EngineError::validation(
            "draft",
            "Todos los ingredientes tienen candado: quita alguno para ajustar el plato.",
        ));
    }
    let request = OptimizeRequest {
        draft,
        action,
        value,
        extra_food_ids: vec![],
    };
    Ok(Plan {
        foods: generator_repo::optimize_candidates(conn, &request)?,
        request,
        asked,
        strict,
    })
}

fn swap(
    conn: &Connection,
    draft: &MealDraft,
    position: usize,
    food_id: &str,
    amount: f64,
) -> EngineResult<DishProposal> {
    let before = evaluate(conn, draft)?.per_serving;
    let old = draft
        .ingredients
        .get(position)
        .ok_or_else(|| EngineError::validation("position", "Ese ingrediente ya no está."))?;
    if old.locked {
        return Err(EngineError::validation(
            "position",
            "Ese ingrediente tiene candado: quítaselo para cambiarlo.",
        ));
    }
    if !amount.is_finite() || amount <= 0.0 {
        return Err(EngineError::validation(
            "amount",
            "La cantidad debe ser mayor que 0.",
        ));
    }
    let food = hit(conn, food_id)?;
    if let Some(why) = food.blocked {
        return Ok(impossible(
            before,
            vec![format!("{}: {why}.", food.name)],
            vec![],
        ));
    }
    let mut after = draft.clone();
    let i = &mut after.ingredients[position];
    i.food_id = food.id;
    i.quantity = QuantityInput {
        unit: match food.unit {
            FoodUnit::G => QuantityUnit::G,
            FoodUnit::Ml => QuantityUnit::Ml,
        },
        ..QuantityInput::grams(amount)
    };
    i.allocation = vec![];
    let after = rounded(after);
    Ok(DishProposal {
        lines: lines_of(conn, draft, &after)?,
        after: Some(evaluate(conn, &after)?.per_serving),
        draft: Some(after),
        before,
        gaps: vec![],
        reasons: vec![],
    })
}

/// The foods that make a dish that one: its proteins and carbohydrates or, without them, the
/// heaviest one. The ones the user asked for stay in every proposal.
fn main_foods(draft: &MealDraft, asked: &[String]) -> Vec<String> {
    let free: Vec<_> = draft
        .ingredients
        .iter()
        .filter(|i| !asked.contains(&i.food_id))
        .collect();
    let main: Vec<String> = free
        .iter()
        .filter(|i| {
            matches!(
                i.role,
                Some(CulinaryRole::Protein | CulinaryRole::Carbohydrate)
            )
        })
        .map(|i| i.food_id.clone())
        .collect();
    if !main.is_empty() {
        return main;
    }
    free.iter()
        .max_by(|a, b| a.quantity.amount.total_cmp(&b.quantity.amount))
        .map(|i| i.food_id.clone())
        .into_iter()
        .collect()
}

/// A name to start with: the heaviest food of each kind, the protein first.
fn dish_name(draft: &MealDraft, lines: &[DishLine]) -> String {
    const ORDER: [CulinaryRole; 5] = [
        CulinaryRole::Protein,
        CulinaryRole::LegumeMixed,
        CulinaryRole::Carbohydrate,
        CulinaryRole::Vegetable,
        CulinaryRole::Fruit,
    ];
    let names: Vec<String> = ORDER
        .iter()
        .filter_map(|role| {
            draft
                .ingredients
                .iter()
                .zip(lines)
                .filter(|(i, _)| i.role == Some(*role))
                .map(|(_, l)| l)
                .max_by(|a, b| a.amount.total_cmp(&b.amount))
        })
        .take(3)
        .enumerate()
        .map(|(k, l)| {
            // Without the detail after the comma: "Pollo, pechuga, asado" is "Pollo".
            let short = l.name.split(',').next().unwrap_or(&l.name).trim();
            if k == 0 {
                short.to_string()
            } else {
                short.to_lowercase()
            }
        })
        .collect();
    match names.as_slice() {
        [] => "Plato nuevo".into(),
        [one] => one.clone(),
        [first, rest @ ..] => format!("{first} con {}", rest.join(" y ")),
    }
}

/// A main meal has something of each; the rest are free.
fn structure(t: MealType) -> Vec<CulinaryRole> {
    match t {
        MealType::MainMeal | MealType::Dinner | MealType::Other => vec![
            CulinaryRole::Protein,
            CulinaryRole::Carbohydrate,
            CulinaryRole::Vegetable,
        ],
        _ => vec![],
    }
}

fn limit(v: Option<f64>) -> Option<LimitWithLevel> {
    v.map(|value| LimitWithLevel {
        value,
        level: Level::Hard,
    })
}

impl AppState {
    /// The database is free while the engine calculates.
    pub fn adjust_dish(
        &self,
        draft: &MealDraft,
        adjustment: &DishAdjustment,
    ) -> Result<DishProposal, AppError> {
        self.require_food()?;
        if draft.ingredients.is_empty() {
            return Err(EngineError::validation("draft", "Añade antes algún ingrediente.").into());
        }
        if let DishAdjustment::Swap {
            position,
            food_id,
            amount,
        } = adjustment
        {
            return self.food(|c| swap(c, draft, *position as usize, food_id, *amount));
        }
        let _busy = Busy::take()?;
        let p = self.food(|c| plan(c, draft, adjustment))?;
        let r = optimize(&p.request, &p.foods, &MicroLpSolver).map_err(AppError::from)?;
        self.food(|c| {
            let before = evaluate(c, draft)?.per_serving;
            let Some(proposed) = r.proposed else {
                let mut reasons = messages(r.conflicts);
                if reasons.is_empty() {
                    reasons.push("Con estos ingredientes no hay un ajuste fiable.".into());
                }
                return Ok(impossible(before, reasons, vec![]));
            };
            let mut after = rounded(proposed);
            // The target belongs to the meal of the day, not to the dish.
            after.targets = draft.targets.clone();
            let gaps = gaps(c, &after, &p.asked)?;
            if p.strict && !gaps.is_empty() {
                return Ok(impossible(before, gaps.iter().map(said).collect(), gaps));
            }
            let lines = lines_of(c, draft, &after)?;
            if lines.iter().all(|l| l.change == LineChange::Same) {
                let reasons = if gaps.is_empty() {
                    vec!["Ya está todo lo cerca que se puede.".into()]
                } else {
                    gaps.iter().map(said).collect()
                };
                return Ok(impossible(before, reasons, gaps));
            }
            Ok(DishProposal {
                after: Some(evaluate(c, &after)?.per_serving),
                reasons: gaps.iter().map(said).collect(),
                draft: Some(after),
                lines,
                before,
                gaps,
            })
        })
    }

    /// Foods like one of the ingredients, the most similar first and only the ones they eat.
    pub fn list_dish_swaps(
        &self,
        draft: &MealDraft,
        position: u32,
    ) -> Result<Vec<SwapOption>, AppError> {
        self.require_food()?;
        self.food(|c| {
            let r =
                preferences_repo::suggest_substitutions(c, draft, position as usize, MAX_SWAPS)?;
            r.alternatives
                .into_iter()
                .filter(|a| a.verdict.allowed)
                .map(|a| {
                    let x = a.equal_energy.unwrap_or(a.same_amount);
                    let diff = |m| x.deltas.iter().find(|d| d.metric == m).and_then(|d| d.diff);
                    Ok(SwapOption {
                        name: name_of(c, &a.food.id, &a.food.name)?,
                        food_id: a.food.id,
                        amount: x.amount.round().max(1.0),
                        unit: a.food.basis.into(),
                        at_home: a.verdict.in_pantry,
                        energy_kcal: diff(TargetMetric::EnergyKcal),
                        protein_g: diff(TargetMetric::ProteinG),
                    })
                })
                .collect()
        })
    }

    pub fn propose_dishes(&self, wish: &DishWish) -> Result<DishProposals, AppError> {
        self.require_food()?;
        let _busy = Busy::take()?;
        let (mut request, candidates, currency) = self.food(|c| {
            let slot = wish.slot as usize;
            let meal = meal_type_of(c, slot)?;
            let request = GenerationRequest {
                targets: slot_targets(c, wish.slot)?
                    .into_iter()
                    .map(|(metric, value)| GenTarget {
                        metric,
                        value,
                        level: if metric == TargetMetric::EnergyKcal {
                            Level::Hard
                        } else {
                            Level::Preferred
                        },
                    })
                    .collect(),
                candidates: vec![],
                excluded: vec![],
                max_ingredients: Some(MAX_FOODS.max(wish.food_ids.len())),
                structure: structure(meal),
                max_prep_minutes: limit(wish.max_minutes),
                max_cost: limit(wish.max_cost),
                format: Default::default(),
                mode: wish.priority.into(),
                weights: None,
                margin_pct: ENERGY_MARGIN_PCT,
                alternatives: 1,
                min_difference: 2,
                time_limit_s: 2.0,
            };
            request.validate()?;
            if wish.food_ids.len() > MAX_FOODS {
                return Err(EngineError::validation(
                    "food_ids",
                    format!("Elige como máximo {MAX_FOODS} ingredientes."),
                ));
            }
            let candidates = generator_repo::dish_candidates(c, meal, &wish.food_ids, wish.round)?;
            Ok((request, candidates, shopping_repo::currency(c)?))
        })?;
        // A food they asked for and cannot have: it is said, not left out in silence.
        if let Some(c) = candidates
            .iter()
            .find(|c| c.input.required && !c.verdict.allowed)
        {
            let why = c.verdict.blocks.first().map_or("", |b| b.message.as_str());
            return Ok(DishProposals {
                dishes: vec![],
                currency,
                reasons: vec![format!("{}: {why}.", c.food.name)],
            });
        }
        // One at a time, each without the main foods of the ones before: three times the same
        // dish with another garnish is not three proposals.
        let mut solutions = vec![];
        let mut conflicts = vec![];
        while solutions.len() < MAX_DISHES {
            let mut r = generate(&request, &candidates, &MicroLpSolver);
            let Some(s) = r.solutions.pop() else {
                if solutions.is_empty() {
                    conflicts = r.conflicts;
                }
                break;
            };
            let main = main_foods(&s.draft, &wish.food_ids);
            solutions.push(s);
            if main.is_empty() {
                break;
            }
            request.excluded.extend(main);
        }
        self.food(|c| {
            let mut dishes = vec![];
            for s in solutions {
                let mut draft = rounded(s.draft);
                draft.targets = vec![];
                let evaluation = evaluate(c, &draft)?;
                dishes.push(ProposedDish {
                    name: dish_name(&draft, &evaluation.lines),
                    minutes: s.prep_minutes.filter(|_| !s.prep_partial),
                    cost: s.cost.filter(|_| !s.cost_partial),
                    draft,
                    evaluation,
                });
            }
            let mut reasons = messages(conflicts);
            let no_minutes = candidates.iter().all(|c| c.prep_minutes.is_none());
            let no_prices = candidates.iter().all(|c| c.price_per_kg.is_none());
            if wish.max_minutes.is_some() && no_minutes {
                reasons.push(
                    "El límite de minutos no se ha podido aplicar: ningún alimento los tiene escritos."
                        .into(),
                );
            }
            if (wish.max_cost.is_some() || wish.priority == DishPriority::Cheap) && no_prices {
                reasons.push(
                    "El gasto no se ha podido tener en cuenta: no hay precios escritos, o son de alimentos que se pesan ya cocinados.".into(),
                );
            }
            if dishes.is_empty() && reasons.is_empty() {
                reasons.push("Ningún plato cumple lo que pides.".into());
            }
            // Some food without the figure: what is known fits, and the total may not.
            if wish.max_minutes.is_some()
                && !no_minutes
                && dishes.iter().any(|d| d.minutes.is_none())
            {
                reasons.push(
                    "Algún alimento no tiene minutos escritos: ese plato puede pasarse del límite."
                        .into(),
                );
            }
            if wish.max_cost.is_some() && !no_prices && dishes.iter().any(|d| d.cost.is_none()) {
                reasons.push(
                    "Algún alimento no tiene precio: ese plato puede pasarse del gasto.".into(),
                );
            }
            Ok(DishProposals {
                dishes,
                currency,
                reasons,
            })
        })
    }
}

#[tauri::command(async)]
pub fn food_adjust_dish(
    state: State<'_, AppState>,
    draft: MealDraft,
    adjustment: DishAdjustment,
) -> Result<DishProposal, AppError> {
    state.adjust_dish(&draft, &adjustment)
}

#[tauri::command(async)]
pub fn food_list_dish_swaps(
    state: State<'_, AppState>,
    draft: MealDraft,
    position: u32,
) -> Result<Vec<SwapOption>, AppError> {
    state.list_dish_swaps(&draft, position)
}

#[tauri::command(async)]
pub fn food_propose_dishes(
    state: State<'_, AppState>,
    wish: DishWish,
) -> Result<DishProposals, AppError> {
    state.propose_dishes(&wish)
}

#[cfg(test)]
mod tests {
    use body_os_food::domain::foods::Allergen;

    use super::super::testing::{allergic_to, dish_of, food_id, ready, MONDAY};
    use super::*;
    use body_os_food::domain::shopping::cost::PricePer;

    /// They share the flag of one calculation at a time.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn meal(s: &AppState) -> MealDraft {
        dish_of(&[
            (&food_id(s, "chicken-breast-roasted"), 100.0),
            (&food_id(s, "white-rice-cooked"), 100.0),
            (&food_id(s, "broccoli-cooked"), 100.0),
            (&food_id(s, "olive-oil"), 5.0),
        ])
    }

    #[test]
    fn an_adjustment_respects_the_lock_and_changes_nothing_by_itself() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let s = ready();
        let mut d = meal(&s);
        d.ingredients[0].locked = true;
        let p = s
            .adjust_dish(&d, &DishAdjustment::Meal { slot: 2 })
            .unwrap();
        let after = p.draft.unwrap();
        assert_eq!(after.ingredients[0].quantity.amount, 100.0);
        assert_eq!(p.lines[0].change, LineChange::Same);
        assert!(p.lines.iter().any(|l| l.change == LineChange::More));
        assert!(after
            .ingredients
            .iter()
            .all(|i| i.quantity.amount.fract() == 0.0));
        assert!(after.targets.is_empty());
        // Closer to the 2400 kcal of the day shared among its meals.
        let (b, a) = (
            p.before.energy_kcal.value.unwrap(),
            p.after.unwrap().energy_kcal.value.unwrap(),
        );
        assert!(a > b, "{b} {a}");
        assert!(s.list_dishes().unwrap().is_empty());
        for i in &mut d.ingredients {
            i.locked = true;
        }
        assert!(s.adjust_dish(&d, &DishAdjustment::MoreProtein).is_err());
        assert!(s
            .adjust_dish(&dish_of(&[]), &DishAdjustment::MoreProtein)
            .is_err());
        assert!(s
            .adjust_dish(&d, &DishAdjustment::Meal { slot: 9 })
            .is_err());
    }

    #[test]
    fn what_cannot_be_reached_is_said() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let s = ready();
        let more = s
            .adjust_dish(&meal(&s), &DishAdjustment::MoreProtein)
            .unwrap();
        assert!(more.draft.is_some(), "{:?}", more.reasons);
        // Oil alone has no protein to give.
        let oil = dish_of(&[(&food_id(&s, "olive-oil"), 10.0)]);
        let p = s.adjust_dish(&oil, &DishAdjustment::MoreProtein).unwrap();
        assert!(p.draft.is_none() && p.after.is_none());
        assert!(p.reasons[0].contains("Proteína"), "{:?}", p.reasons);
    }

    #[test]
    fn a_similar_food_takes_the_place_of_one_only() {
        let s = ready();
        let d = meal(&s);
        let options = s.list_dish_swaps(&d, 0).unwrap();
        assert!(!options.is_empty() && options.len() <= MAX_SWAPS);
        let o = &options[0];
        let change = |amount| DishAdjustment::Swap {
            position: 0,
            food_id: o.food_id.clone(),
            amount,
        };
        let p = s.adjust_dish(&d, &change(o.amount)).unwrap();
        let after = p.draft.unwrap();
        assert_eq!(after.ingredients[0].food_id, o.food_id);
        assert_eq!(after.ingredients[1..], d.ingredients[1..]);
        assert_eq!(p.lines[0].change, LineChange::Swapped);
        assert!(p.lines[0].previous_name.is_some());
        assert!(s.adjust_dish(&d, &change(-1.0)).is_err());
        // Something they do not eat is not put in.
        s.complete_food_setup(allergic_to(vec![Allergen::Fish]))
            .unwrap();
        let salmon = DishAdjustment::Swap {
            position: 0,
            food_id: food_id(&s, "salmon-cooked"),
            amount: 100.0,
        };
        let p = s.adjust_dish(&d, &salmon).unwrap();
        assert!(
            p.draft.is_none() && p.reasons[0].contains("pescado"),
            "{:?}",
            p.reasons
        );
        assert!(s
            .list_dish_swaps(&d, 0)
            .unwrap()
            .iter()
            .all(|o| !o.name.to_lowercase().contains("salmón")));
    }

    fn wish(slot: u32, priority: DishPriority) -> DishWish {
        DishWish {
            slot,
            priority,
            food_ids: vec![],
            max_minutes: None,
            max_cost: None,
            round: 0,
        }
    }

    #[test]
    fn new_dishes_fit_the_meal_and_have_what_was_asked() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let s = ready();
        let chickpeas = food_id(&s, "chickpeas-cooked");
        let mut w = wish(1, DishPriority::Balanced);
        w.food_ids = vec![chickpeas.clone()];
        let r = s.propose_dishes(&w).unwrap();
        assert!(
            !r.dishes.is_empty() && r.dishes.len() <= MAX_DISHES,
            "{:?}",
            r.reasons
        );
        for d in &r.dishes {
            assert!(
                d.draft.ingredients.iter().any(|i| i.food_id == chickpeas),
                "{}",
                d.name
            );
            assert!(d.draft.ingredients.len() <= MAX_FOODS);
            assert!(d.minutes.is_none() && d.cost.is_none(), "nobody wrote them");
        }
        let names: std::collections::HashSet<_> = r.dishes.iter().map(|d| &d.name).collect();
        assert_eq!(names.len(), r.dishes.len(), "{names:?}");
        w.round = 1;
        let again = s.propose_dishes(&w).unwrap();
        assert!(!again.dishes.is_empty());
        assert!(again.dishes.iter().all(|d| !names.contains(&d.name)));
        // What a kilo costs says nothing of what is weighed already cooked.
        s.add_food_price(&chickpeas, 3.0, PricePer::Kg, None, MONDAY)
            .unwrap();
        w.max_cost = Some(5.0);
        let r = s.propose_dishes(&w).unwrap();
        assert!(r.reasons.iter().any(|x| x.contains("ya cocinados")));
        // With the price of one food only, the limit is not said to be met.
        let oil = food_id(&s, "olive-oil");
        s.add_food_price(&oil, 9.0, PricePer::Kg, None, MONDAY)
            .unwrap();
        let r = s.propose_dishes(&w).unwrap();
        assert!(r.dishes.iter().all(|d| d.cost.is_none()));
        assert!(r.reasons.iter().any(|x| x.contains("no tiene precio")));
        assert!(s.list_dishes().unwrap().is_empty());
    }

    #[test]
    fn what_stops_a_proposal_is_said() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let s = ready();
        let salmon = food_id(&s, "salmon-cooked");
        s.complete_food_setup(allergic_to(vec![Allergen::Fish]))
            .unwrap();
        let mut w = wish(2, DishPriority::Balanced);
        w.food_ids = vec![salmon];
        let r = s.propose_dishes(&w).unwrap();
        assert!(
            r.dishes.is_empty() && r.reasons[0].contains("pescado"),
            "{:?}",
            r.reasons
        );
        assert!(s.propose_dishes(&wish(9, DishPriority::Balanced)).is_err());
        w.food_ids = vec!["x".into(); 7];
        assert!(s.propose_dishes(&w).is_err());
        w.food_ids = vec![];
        w.max_cost = Some(-1.0);
        assert!(s.propose_dishes(&w).is_err());
    }
}
