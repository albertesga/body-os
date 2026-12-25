//! What was eaten: something outside the plan, a planned meal with changes, and corrections. A
//! record is never edited: correcting it cancels it and makes another one.

use body_os_domain::civil_date::CivilDate;
use body_os_food::db::tracking_repo::{self as repo, DraftRequest, LogInput, NoteInput};
use body_os_food::db::{planner_repo, preferences_repo, recipes_repo};
use body_os_food::domain::builder::{BuilderIngredient, MealDraft};
use body_os_food::domain::engine::quantity::QuantityUnit;
use body_os_food::domain::planner::check_servings;
use body_os_food::domain::recipes::catalog;
use body_os_food::domain::tracking::intake::{IntakeSource, LogItem, ValueKind};
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::dishes::{evaluate, DishEvaluation};
use super::foods::name_of;
use super::{check_today, hhmm_of, minutes_of, FoodUnit};
use crate::commands::AppState;
use crate::error::AppError;

/// What is logged.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum LogWhat {
    /// A planned meal: its day is the one of the plan.
    Planned {
        meal_id: u32,
    },
    Recipe {
        recipe_id: String,
    },
    Dish {
        dish_id: u32,
    },
    /// Foods on their own: they come in `items`.
    Foods,
}

/// A food of a record and the one of the plan it comes from.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct LogItemInput {
    pub ingredient: BuilderIngredient,
    /// Position in `planned`; `null` for one that was not there.
    pub planned: Option<u32>,
}

impl From<LogItemInput> for LogItem {
    fn from(i: LogItemInput) -> Self {
        Self {
            ingredient: i.ingredient,
            planned_position: i.planned.map(|p| p as usize),
        }
    }
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodLogInput {
    pub what: LogWhat,
    /// Ignored for a planned meal.
    pub date: String,
    pub start_min: u32,
    /// By eye, not weighed.
    pub estimated: bool,
    /// Of the recipe, the dish or the planned meal. Without `items`, everything goes with it.
    pub servings: Option<f64>,
    /// The foods as they were eaten; `null` when nothing else has changed.
    pub items: Option<Vec<LogItemInput>>,
    /// Only for foods on their own.
    pub name: Option<String>,
    pub note: Option<String>,
}

/// A food of the plan, to see what has changed.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct PlannedFood {
    pub name: String,
    pub amount: f64,
    pub unit: FoodUnit,
}

/// Everything needed to change a record before saving it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodLogDraft {
    pub name: String,
    /// `null` when it is not planned nor logged yet.
    pub date: Option<String>,
    pub start_min: Option<u32>,
    pub estimated: bool,
    pub servings: Option<f64>,
    pub draft: MealDraft,
    /// Position in `planned` of each ingredient of `draft`.
    pub links: Vec<Option<u32>>,
    /// The plan, the recipe or the dish it is compared with.
    pub planned: Vec<PlannedFood>,
    pub evaluation: DishEvaluation,
    /// It belongs to a planned meal, so its day does not change.
    pub from_plan: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct LoggedFood {
    pub date: String,
    /// Foods the user does not eat, with the reason. It has been logged anyway.
    pub warnings: Vec<String>,
}

/// Where a draft starts from.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum LogDraftOf {
    Planned { meal_id: u32 },
    Recipe { recipe_id: String },
    Dish { dish_id: u32 },
    Log { log_id: u32 },
}

fn draft_of(items: impl IntoIterator<Item = BuilderIngredient>) -> MealDraft {
    MealDraft {
        format: Default::default(),
        servings: 1.0,
        ingredients: items.into_iter().collect(),
        targets: vec![],
        margin_pct: 5.0,
    }
}

fn scaled(mut items: Vec<LogItem>, factor: f64) -> Vec<LogItem> {
    for i in &mut items {
        i.ingredient.quantity.amount *= factor;
    }
    items
}

/// The foods of `eaten` servings, for others.
fn resized(items: Vec<LogItem>, servings: f64, eaten: Option<f64>) -> EngineResult<Vec<LogItem>> {
    check_servings("servings", servings)?;
    match eaten.filter(|e| *e > 0.0) {
        Some(e) => Ok(scaled(items, servings / e)),
        None => Err(EngineError::validation(
            "servings",
            "Lo que comiste no va por raciones. Cambia sus ingredientes.",
        )),
    }
}

/// Foods of `servings` of a recipe.
fn recipe_items(conn: &Connection, id: &str, servings: f64) -> EngineResult<Vec<LogItem>> {
    check_servings("servings", servings)?;
    let draft = recipes_repo::builder_draft(conn, id, &[])?;
    let items = draft
        .ingredients
        .into_iter()
        .map(|ingredient| LogItem {
            ingredient,
            planned_position: None,
        })
        .collect();
    Ok(scaled(items, servings / draft.servings))
}

/// The amounts of the engine have as many decimals as the calculation: on the screen, one. A
/// quarter of a portion or 30 g written in kilos need more.
fn shown(items: Vec<LogItem>) -> Vec<LogItem> {
    items
        .into_iter()
        .map(|mut i| {
            let q = &mut i.ingredient.quantity;
            let steps = match q.unit {
                QuantityUnit::G | QuantityUnit::Ml | QuantityUnit::Mg => 10.0,
                QuantityUnit::Kg | QuantityUnit::Portion => 1000.0,
            };
            q.amount = ((q.amount * steps).round() / steps).max(1.0 / steps);
            i
        })
        .collect()
}

/// Servings of what was eaten: a record keeps the ones of the plan and its foods say how much of
/// them it was. `None` when some food is not as planned, so there is no servings to talk about.
fn eaten_servings(conn: &Connection, d: &repo::LogDraft) -> EngineResult<Option<f64>> {
    let Some(planned) = d.servings.filter(|_| d.items.len() == d.planned.len()) else {
        return Ok(None);
    };
    let lines = evaluate(
        conn,
        &draft_of(d.items.iter().map(|i| i.ingredient.clone())),
    )?
    .lines;
    let mut ratio: Option<f64> = None;
    for (item, line) in d.items.iter().zip(&lines) {
        let Some(p) = item.planned_position.and_then(|p| d.planned.get(p)) else {
            return Ok(None);
        };
        if p.food_id != line.food_id || p.edible <= 0.0 {
            return Ok(None);
        }
        let r = line.amount / p.edible;
        // A gram up or down is rounding.
        let same = |x: f64| (x * p.edible - line.amount).abs() <= (0.01 * line.amount).max(1.0);
        match ratio {
            Some(x) if !same(x) => return Ok(None),
            Some(_) => {}
            None => ratio = Some(r),
        }
    }
    Ok(ratio.map(|r| (planned * r * 100.0).round() / 100.0))
}

fn view(conn: &Connection, d: repo::LogDraft) -> EngineResult<FoodLogDraft> {
    let from_plan = d.plan_entry_id.is_some();
    let links = d
        .items
        .iter()
        .map(|i| i.planned_position.map(|p| p as u32))
        .collect();
    let draft = draft_of(shown(d.items).into_iter().map(|i| i.ingredient));
    let mut planned = vec![];
    for p in d.planned {
        planned.push(PlannedFood {
            name: name_of(conn, &p.food_id, &p.food_name)?,
            unit: super::dishes::unit_of(conn, &p.food_id)?,
            amount: p.edible,
        });
    }
    Ok(FoodLogDraft {
        name: d.label,
        date: d.date,
        start_min: d.time_hhmm.as_deref().map(minutes_of),
        estimated: d.value_kind == Some(ValueKind::Estimated),
        servings: d.servings,
        evaluation: evaluate(conn, &draft)?,
        draft,
        links,
        planned,
        from_plan,
    })
}

/// Why the user does not eat each food of a record.
fn warnings(conn: &Connection, items: &[LogItem]) -> EngineResult<Vec<String>> {
    let ctx = preferences_repo::load_context(conn)?;
    let mut out: Vec<String> = vec![];
    for i in items {
        let id = &i.ingredient.food_id;
        let v = preferences_repo::verdict(conn, &ctx, id)?;
        if let Some(b) = v.blocks.first() {
            let name = preferences_repo::food_facts(conn, id)?.name;
            let text = format!("{}: {}.", name_of(conn, id, &name)?, b.message);
            if !out.contains(&text) {
                out.push(text);
            }
        }
    }
    Ok(out)
}

/// The record to save, and its day.
struct Entry {
    input: LogInput,
    items: Vec<LogItem>,
    date: String,
}

fn entry(conn: &Connection, input: FoodLogInput) -> EngineResult<Entry> {
    let own: Option<Vec<LogItem>> = input
        .items
        .map(|v| v.into_iter().map(LogItem::from).collect());
    let mut log = LogInput {
        source: IntakeSource::Built,
        value_kind: if input.estimated {
            ValueKind::Estimated
        } else {
            ValueKind::Consumed
        },
        date: Some(input.date.clone()),
        time_hhmm: Some(hhmm_of(input.start_min)),
        slot_position: None,
        plan_entry_id: None,
        meal_id: None,
        servings: None,
        meal_version_id: None,
        label: None,
        items: None,
        note: input.note,
        save_as_meal: None,
    };
    let mut date = input.date;
    let items = match input.what {
        LogWhat::Planned { meal_id } => {
            let id = i64::from(meal_id);
            let plan = planner_repo::entry_ref(conn, id)?;
            date = plan.date;
            log.source = IntakeSource::Plan;
            log.plan_entry_id = Some(id);
            match own {
                Some(items) => items,
                None => {
                    let servings = input.servings.unwrap_or(plan.servings);
                    check_servings("servings", servings)?;
                    let d = repo::get_log_draft(
                        conn,
                        DraftRequest {
                            plan_entry_id: Some(id),
                            meal_id: None,
                            servings: None,
                        },
                    )?;
                    scaled(d.items, servings / plan.servings)
                }
            }
        }
        LogWhat::Dish { dish_id } => {
            let id = i64::from(dish_id);
            log.source = IntakeSource::SavedMeal;
            log.meal_id = Some(id);
            log.servings = Some(input.servings.unwrap_or(1.0));
            match own {
                Some(items) => items,
                None => {
                    repo::get_log_draft(
                        conn,
                        DraftRequest {
                            plan_entry_id: None,
                            meal_id: Some(id),
                            servings: log.servings,
                        },
                    )?
                    .items
                }
            }
        }
        LogWhat::Recipe { recipe_id } => {
            log.label = Some(catalog()?.recipe(&recipe_id)?.name.clone());
            match own {
                Some(items) => items,
                None => recipe_items(conn, &recipe_id, input.servings.unwrap_or(1.0))?,
            }
        }
        LogWhat::Foods => {
            log.label = input.name.filter(|n| !n.trim().is_empty());
            let items = own.unwrap_or_default();
            // One food without a name is logged with its own.
            if items.len() == 1 && log.label.is_none() {
                log.source = IntakeSource::Food;
            }
            items
        }
    };
    // Links only make sense next to a plan or a dish.
    let compared = matches!(log.source, IntakeSource::Plan | IntakeSource::SavedMeal);
    let items: Vec<LogItem> = items
        .into_iter()
        .map(|mut i| {
            if !compared {
                i.planned_position = None;
            }
            i
        })
        .collect();
    if let (IntakeSource::Food, [one]) = (log.source, items.as_slice()) {
        log.label = Some(short_name(conn, one)?);
    }
    log.items = Some(items.clone());
    Ok(Entry {
        input: log,
        items,
        date,
    })
}

fn short_name(conn: &Connection, item: &LogItem) -> EngineResult<String> {
    let id = &item.ingredient.food_id;
    name_of(conn, id, &preferences_repo::food_facts(conn, id)?.name)
}

fn not_future(date: &str, today: CivilDate) -> EngineResult<()> {
    match CivilDate::parse(date) {
        Some(d) if d <= today => Ok(()),
        Some(_) => Err(EngineError::validation(
            "date",
            "Todavía no ha llegado ese día.",
        )),
        None => Err(EngineError::validation("date", "La fecha no es válida.")),
    }
}

impl AppState {
    pub fn get_food_log_draft(
        &self,
        of: LogDraftOf,
        servings: Option<f64>,
    ) -> Result<FoodLogDraft, AppError> {
        self.require_food()?;
        self.food(|c| match of {
            LogDraftOf::Planned { meal_id } => {
                let d = repo::get_log_draft(
                    c,
                    DraftRequest {
                        plan_entry_id: Some(meal_id.into()),
                        meal_id: None,
                        servings: None,
                    },
                )?;
                let factor = match servings {
                    Some(s) => {
                        check_servings("servings", s)?;
                        s / d.servings.unwrap_or(1.0)
                    }
                    None => 1.0,
                };
                let items = scaled(d.items, factor);
                view(c, repo::LogDraft { items, ..d })
            }
            LogDraftOf::Dish { dish_id } => view(
                c,
                repo::get_log_draft(
                    c,
                    DraftRequest {
                        plan_entry_id: None,
                        meal_id: Some(dish_id.into()),
                        servings,
                    },
                )?,
            ),
            LogDraftOf::Recipe { recipe_id } => {
                let servings = servings.unwrap_or(1.0);
                let items = shown(recipe_items(c, &recipe_id, servings)?);
                let draft = draft_of(items.into_iter().map(|i| i.ingredient));
                Ok(FoodLogDraft {
                    name: catalog()?.recipe(&recipe_id)?.name.clone(),
                    date: None,
                    start_min: None,
                    estimated: false,
                    servings: Some(servings),
                    links: vec![None; draft.ingredients.len()],
                    planned: vec![],
                    evaluation: evaluate(c, &draft)?,
                    draft,
                    from_plan: false,
                })
            }
            LogDraftOf::Log { log_id } => {
                let d = repo::get_intake_draft(c, log_id.into())?;
                let eaten = eaten_servings(c, &d)?;
                let items = match servings {
                    Some(s) => resized(d.items, s, eaten)?,
                    None => d.items,
                };
                view(
                    c,
                    repo::LogDraft {
                        items,
                        servings: servings.or(eaten),
                        ..d
                    },
                )
            }
        })
    }

    pub fn log_food(&self, input: FoodLogInput, today: CivilDate) -> Result<LoggedFood, AppError> {
        self.require_food()?;
        self.food(|c| {
            let e = entry(c, input)?;
            not_future(&e.date, today)?;
            let warnings = warnings(c, &e.items)?;
            repo::log_intake(c, e.input)?;
            Ok(LoggedFood {
                date: e.date,
                warnings,
            })
        })
    }

    /// Cancels the record and saves another one of the same thing. What is not sent stays as it was.
    pub fn correct_food_log(
        &self,
        id: u32,
        change: LogChange,
        today: CivilDate,
    ) -> Result<LoggedFood, AppError> {
        self.require_food()?;
        self.food(|c| {
            let id = i64::from(id);
            let old = repo::get_intake_draft(c, id)?;
            let date = match (&old.plan_entry_id, change.date) {
                (None, Some(d)) => d,
                _ => old.date.clone().unwrap_or_default(),
            };
            not_future(&date, today)?;
            let mut servings = old.servings;
            let items = match (change.items, change.servings) {
                (Some(items), _) => items.into_iter().map(LogItem::from).collect(),
                (None, Some(s)) => {
                    let eaten = eaten_servings(c, &old)?;
                    if old.source == IntakeSource::SavedMeal {
                        servings = Some(s);
                    }
                    resized(old.items, s, eaten)?
                }
                (None, None) => old.items,
            };
            let warnings = warnings(c, &items)?;
            // One food says its own name; with another next to it, it is a meal without a name.
            let (source, label) = match (old.source, items.as_slice()) {
                (IntakeSource::Food, [one]) => (IntakeSource::Food, Some(short_name(c, one)?)),
                (IntakeSource::Food, _) => (IntakeSource::Built, None),
                (other, _) => (other, Some(old.label)),
            };
            repo::correct_intake(
                c,
                id,
                LogInput {
                    source,
                    value_kind: if change.estimated {
                        ValueKind::Estimated
                    } else {
                        ValueKind::Consumed
                    },
                    date: Some(date.clone()),
                    time_hhmm: Some(hhmm_of(change.start_min)),
                    slot_position: old.slot_position,
                    plan_entry_id: old.plan_entry_id,
                    meal_id: old.meal_id,
                    servings,
                    meal_version_id: old.version_id,
                    label,
                    items: Some(items),
                    note: change.note,
                    save_as_meal: None,
                },
            )?;
            Ok(LoggedFood { date, warnings })
        })
    }

    /// Cancels it without deleting it. If it came from the plan, the meal is pending again.
    pub fn void_food_log(&self, id: u32) -> Result<(), AppError> {
        self.require_food()?;
        self.food(|c| repo::void_intake(c, id.into(), None))
    }

    pub fn add_food_note(&self, note: FoodNoteInput) -> Result<(), AppError> {
        self.require_food()?;
        self.food(|c| {
            repo::add_note(
                c,
                NoteInput {
                    entry_id: note.log_id.map(i64::from),
                    date: note.date,
                    text: note.text,
                },
            )
        })?;
        Ok(())
    }
}

/// What changes in a record.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct LogChange {
    /// Ignored when it comes from the plan.
    pub date: Option<String>,
    pub start_min: u32,
    pub estimated: bool,
    pub servings: Option<f64>,
    pub items: Option<Vec<LogItemInput>>,
    pub note: Option<String>,
}

/// A note of a record or of a whole day.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodNoteInput {
    pub log_id: Option<u32>,
    pub date: Option<String>,
    pub text: String,
}

#[tauri::command(async)]
pub fn food_get_log_draft(
    state: State<'_, AppState>,
    of: LogDraftOf,
    servings: Option<f64>,
) -> Result<FoodLogDraft, AppError> {
    state.get_food_log_draft(of, servings)
}

#[tauri::command(async)]
pub fn food_log(
    state: State<'_, AppState>,
    log: FoodLogInput,
    today: String,
) -> Result<LoggedFood, AppError> {
    state.log_food(log, check_today(&today)?)
}

#[tauri::command(async)]
pub fn food_correct_log(
    state: State<'_, AppState>,
    id: u32,
    change: LogChange,
    today: String,
) -> Result<LoggedFood, AppError> {
    state.correct_food_log(id, change, check_today(&today)?)
}

#[tauri::command(async)]
pub fn food_void_log(state: State<'_, AppState>, id: u32) -> Result<(), AppError> {
    state.void_food_log(id)
}

#[tauri::command(async)]
pub fn food_add_note(state: State<'_, AppState>, note: FoodNoteInput) -> Result<(), AppError> {
    state.add_food_note(note)
}

#[cfg(test)]
mod tests {

    use body_os_food::domain::foods::Allergen;
    use body_os_food::domain::planner::EntryStatus;

    use super::super::testing::{
        allergic_to, dish_of, eating as input, eating_foods as foods, food_id, plan, ready, save,
        MONDAY, TUESDAY,
    };
    use super::super::DishInput;
    use super::*;

    fn day(d: &str) -> CivilDate {
        CivilDate::parse(d).unwrap()
    }

    fn eaten(s: &AppState) -> f64 {
        s.get_food_day(MONDAY).unwrap().energy_kcal.eaten.unwrap()
    }

    fn logs(s: &AppState, date: &str) -> Vec<repo::LogDraft> {
        s.food(|c| {
            repo::load_intake(c, date, date)?
                .iter()
                .map(|f| repo::get_intake_draft(c, f.id))
                .collect()
        })
        .unwrap()
    }

    fn last(s: &AppState) -> u32 {
        logs(s, MONDAY).last().unwrap().intake_id.unwrap() as u32
    }

    #[test]
    fn a_food_outside_the_plan_adds_up_and_leaves_the_plan_alone() {
        let s = ready();
        plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        let banana = food_id(&s, "banana");
        let r = s.log_food(foods(&[(&banana, 120.0)]), day(MONDAY)).unwrap();
        assert_eq!(r.date, MONDAY);
        assert!(r.warnings.is_empty());
        let d = s.get_food_day(MONDAY).unwrap();
        assert!(d.energy_kcal.eaten.unwrap() > 80.0);
        assert_eq!(d.meals[0].status, EntryStatus::Planned);
        let log = &logs(&s, MONDAY)[0];
        assert_eq!(
            (log.source, log.label.as_str()),
            (IntakeSource::Food, "Plátano")
        );
        // Not a day that has not come, nor something without foods.
        assert!(s
            .log_food(
                FoodLogInput {
                    date: TUESDAY.into(),
                    ..foods(&[(&banana, 120.0)])
                },
                day(MONDAY)
            )
            .is_err());
        assert!(s.log_food(foods(&[]), day(MONDAY)).is_err());
        assert!(s.log_food(foods(&[(&banana, -1.0)]), day(MONDAY)).is_err());
        let late = FoodLogInput {
            start_min: 24 * 60,
            ..foods(&[(&banana, 120.0)])
        };
        assert!(s.log_food(late, day(MONDAY)).is_err());
    }

    #[test]
    fn a_recipe_and_a_dish_are_logged_by_servings() {
        let s = ready();
        let recipe = || LogWhat::Recipe {
            recipe_id: "lentil-stew".into(),
        };
        s.log_food(input(recipe()), day(MONDAY)).unwrap();
        let one = eaten(&s);
        s.log_food(
            FoodLogInput {
                servings: Some(2.0),
                ..input(recipe())
            },
            day(MONDAY),
        )
        .unwrap();
        assert!((eaten(&s) - 3.0 * one).abs() < 0.01 * one);
        assert!(s.list_dishes().unwrap().is_empty());
        let id = save(&s, "Avena", &[(&food_id(&s, "rolled-oats"), 60.0)])
            .unwrap()
            .id
            .unwrap();
        s.log_food(input(LogWhat::Dish { dish_id: id }), day(MONDAY))
            .unwrap();
        assert_eq!(logs(&s, MONDAY)[2].label, "Avena");
        let zero = FoodLogInput {
            servings: Some(0.0),
            ..input(recipe())
        };
        assert!(s.log_food(zero, day(MONDAY)).is_err());
    }

    #[test]
    fn an_allergy_warns_and_it_is_logged_anyway() {
        let s = ready();
        s.complete_food_setup(allergic_to(vec![Allergen::TreeNuts]))
            .unwrap();
        let almonds = food_id(&s, "almonds");
        let r = s.log_food(foods(&[(&almonds, 20.0)]), day(MONDAY)).unwrap();
        assert_eq!(r.warnings.len(), 1);
        assert!(eaten(&s) > 0.0);
    }

    /// Rounding is for the decimals of the calculation, not for what the user measures.
    #[test]
    fn a_part_of_a_portion_is_logged_as_it_is() {
        let s = ready();
        let egg = food_id(&s, "egg-raw");
        let portion = s.get_food_sheet(&egg).unwrap().portions[0].label.clone();
        let mut draft = dish_of(&[(&egg, 1.0), (&egg, 0.0333), (&egg, 33.3333)]);
        let q = &mut draft.ingredients[0].quantity;
        (q.amount, q.unit, q.portion_label) = (0.25, QuantityUnit::Portion, Some(portion));
        draft.ingredients[1].quantity.unit = QuantityUnit::Kg;
        let dish = s
            .save_dish(
                DishInput {
                    id: None,
                    name: "Huevo".into(),
                    draft,
                    steps: String::new(),
                    notes: String::new(),
                    tags: vec![],
                    recipe_id: None,
                },
                MONDAY,
            )
            .unwrap()
            .dish;
        let what = LogDraftOf::Dish {
            dish_id: dish.id.unwrap(),
        };
        let d = s.get_food_log_draft(what, None).unwrap();
        let amounts = d.draft.ingredients.iter().map(|i| i.quantity.amount);
        assert_eq!(amounts.collect::<Vec<_>>(), [0.25, 0.033, 33.3]);
    }

    #[test]
    fn a_planned_meal_is_changed_before_logging_it() {
        let s = ready();
        let m = plan(&s, MONDAY, 2, "salmon-teriyaki-plate", 1.0);
        let d = s
            .get_food_log_draft(LogDraftOf::Planned { meal_id: m.id }, None)
            .unwrap();
        assert_eq!(d.start_min, Some(21 * 60));
        assert_eq!(d.planned.len(), d.draft.ingredients.len());
        let mut items: Vec<LogItemInput> = d
            .draft
            .ingredients
            .iter()
            .zip(&d.links)
            .map(|(i, p)| LogItemInput {
                ingredient: i.clone(),
                planned: *p,
            })
            .collect();
        items[0].ingredient.quantity.amount *= 0.5;
        let what = LogWhat::Planned { meal_id: m.id };
        s.log_food(
            FoodLogInput {
                items: Some(items),
                start_min: 21 * 60,
                ..input(what.clone())
            },
            day(MONDAY),
        )
        .unwrap();
        let d = s.get_food_day(MONDAY).unwrap();
        assert_eq!(d.meals[0].status, EntryStatus::Completed);
        assert!(d.energy_kcal.eaten.unwrap() < m.energy_kcal.unwrap());
        // Once.
        assert!(s.log_food(input(what), day(MONDAY)).is_err());
        let tomorrow = plan(&s, TUESDAY, 2, "lentil-stew", 1.0);
        assert!(s
            .log_food(
                input(LogWhat::Planned {
                    meal_id: tomorrow.id
                }),
                day(MONDAY)
            )
            .is_err());
    }

    fn change(servings: Option<f64>) -> LogChange {
        LogChange {
            date: None,
            start_min: 21 * 60,
            estimated: false,
            servings,
            items: None,
            note: None,
        }
    }

    #[test]
    fn correcting_keeps_the_old_one_without_counting_it() {
        let s = ready();
        let m = plan(&s, MONDAY, 2, "lentil-stew", 2.0);
        s.log_meal(m.id).unwrap();
        let two = eaten(&s);
        let first = last(&s);
        s.correct_food_log(first, change(Some(1.0)), day(TUESDAY))
            .unwrap();
        assert!((eaten(&s) * 2.0 - two).abs() < 0.01 * two);
        // The servings are the ones eaten, not the ones of the plan, however often it changes.
        let draft = |servings| {
            let log_id = last(&s);
            s.get_food_log_draft(LogDraftOf::Log { log_id }, servings)
                .unwrap()
        };
        assert_eq!(draft(None).servings, Some(1.0));
        assert!(draft(None).from_plan);
        let more = draft(Some(3.0)).evaluation.per_serving.energy_kcal.value;
        assert!((more.unwrap() - 1.5 * two).abs() < 0.02 * two);
        s.correct_food_log(last(&s), change(Some(2.0)), day(TUESDAY))
            .unwrap();
        assert!((eaten(&s) - two).abs() < 0.01 * two);
        s.correct_food_log(last(&s), change(Some(1.0)), day(TUESDAY))
            .unwrap();
        let all: u32 = s
            .food(|c| Ok(c.query_row("SELECT COUNT(*) FROM intake_entry", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(all, 4);
        assert!(s
            .correct_food_log(first, change(None), day(TUESDAY))
            .is_err());
        // By eye, and the same amounts.
        let one = eaten(&s);
        s.correct_food_log(
            last(&s),
            LogChange {
                estimated: true,
                ..change(None)
            },
            day(TUESDAY),
        )
        .unwrap();
        assert!((eaten(&s) - one).abs() < 1e-6);
        assert_eq!(logs(&s, MONDAY)[0].value_kind, Some(ValueKind::Estimated));
        // Cancelled, the meal is pending again.
        s.void_food_log(last(&s)).unwrap();
        let d = s.get_food_day(MONDAY).unwrap();
        assert_eq!(d.meals[0].status, EntryStatus::Planned);
        assert_eq!(d.energy_kcal.eaten, Some(0.0));
        assert!(s.void_food_log(first).is_err());
    }

    #[test]
    fn a_record_moves_to_another_day_but_not_to_one_to_come() {
        let s = ready();
        let banana = food_id(&s, "banana");
        s.log_food(foods(&[(&banana, 100.0)]), day(TUESDAY))
            .unwrap();
        let to = |d: &str| LogChange {
            date: Some(d.into()),
            ..change(None)
        };
        assert!(s
            .correct_food_log(last(&s), to("2026-12-16"), day(TUESDAY))
            .is_err());
        s.correct_food_log(last(&s), to(TUESDAY), day(TUESDAY))
            .unwrap();
        assert!(logs(&s, MONDAY).is_empty());
        assert_eq!(logs(&s, TUESDAY).len(), 1);
        // Something that was missing next to it.
        let moved = logs(&s, TUESDAY)[0].intake_id.unwrap() as u32;
        let oats = food_id(&s, "rolled-oats");
        let both = LogChange {
            items: foods(&[(&banana, 100.0), (&oats, 40.0)]).items,
            ..change(None)
        };
        s.correct_food_log(
            moved,
            LogChange {
                date: Some(TUESDAY.into()),
                ..both
            },
            day(TUESDAY),
        )
        .unwrap();
        let now = logs(&s, TUESDAY);
        assert_eq!((now.len(), now[0].items.len()), (1, 2));
        assert_eq!(now[0].source, IntakeSource::Built);
        let note = |text: &str| FoodNoteInput {
            log_id: None,
            date: Some(MONDAY.into()),
            text: text.into(),
        };
        s.add_food_note(note("Comí fuera")).unwrap();
        let of_day = |s: &AppState| logs(s, TUESDAY)[0].intake_id.unwrap() as u32;
        // The note of a record goes on with its correction.
        s.add_food_note(FoodNoteInput {
            log_id: Some(of_day(&s)),
            date: None,
            text: "Con pan".into(),
        })
        .unwrap();
        s.correct_food_log(of_day(&s), change(None), day(TUESDAY))
            .unwrap();
        let kept = &s.get_food_day_detail(TUESDAY).unwrap().eaten[0].notes;
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].text, "Con pan");
        assert!(s.add_food_note(note(" ")).is_err());
    }
}
