//! Dishes of the user: a list of foods with their amounts. The totals, the adjustments and the
//! proposals come from the engine, and nothing changes until the user accepts it.

use body_os_food::db::meals_repo::{self, MealDetail, SaveMealInput, MAX_TAGS};
use body_os_food::db::preferences_repo::EventInput;
use body_os_food::db::{
    calc_repo, dishes_repo as repo, foods_repo, preferences_repo, recipes_repo, shopping_repo,
};
use body_os_food::domain::builder::MealDraft;
use body_os_food::domain::composition::{Portion, PreparationState};
use body_os_food::domain::engine::meal::MealResult;
use body_os_food::domain::engine::totals::{find, Total, TotalStatus};
use body_os_food::domain::planner::check_servings;
use body_os_food::domain::preferences::learning::EventKind;
use body_os_food::domain::recipes::steps::parse_instructions;
use body_os_food::domain::recipes::{catalog, instructions};
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::foods::name_of;
use super::meals::{check_start, PlannedMeal};
use super::recipes::{from_meal, RecipeView};
use super::{check_today, id32, FoodUnit};
use crate::commands::AppState;
use crate::error::AppError;

/// A sum and the foods without the value, by name: with any of them the real amount is higher.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodSum {
    pub value: Option<f64>,
    pub missing: Vec<String>,
}

impl FoodSum {
    pub(super) fn of(total: &Total, factor: f64, names: &[String]) -> Self {
        let mut missing: Vec<String> = total
            .missing_in
            .iter()
            .filter_map(|k| names.get(*k).cloned())
            .collect();
        missing.dedup();
        Self {
            value: match total.status {
                TotalStatus::Empty => Some(0.0),
                _ => total.value.map(|v| v * factor),
            },
            missing,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodSums {
    pub energy_kcal: FoodSum,
    pub protein_g: FoodSum,
    pub carbs_g: FoodSum,
    pub fat_g: FoodSum,
    pub fiber_g: FoodSum,
}

impl FoodSums {
    /// `factor` over the totals of the whole dish: 1 / servings gives one serving.
    pub(super) fn of(r: &MealResult, factor: f64, names: &[String]) -> Self {
        let empty = || FoodSum {
            value: None,
            missing: names.to_vec(),
        };
        let code =
            |c: &str| find(&r.total, c).map_or_else(empty, |t| FoodSum::of(t, factor, names));
        Self {
            energy_kcal: code("energy_kcal"),
            protein_g: FoodSum::of(&r.energy.protein.grams, factor, names),
            carbs_g: FoodSum::of(&r.energy.carbohydrate.grams, factor, names),
            fat_g: FoodSum::of(&r.energy.fat.grams, factor, names),
            fiber_g: code("fiber"),
        }
    }

    fn zero() -> Self {
        let z = || FoodSum {
            value: Some(0.0),
            missing: vec![],
        };
        Self {
            energy_kcal: z(),
            protein_g: z(),
            carbs_g: z(),
            fat_g: z(),
            fiber_g: z(),
        }
    }
}

/// One ingredient of a draft, in its order.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct DishLine {
    pub food_id: String,
    pub name: String,
    pub state: PreparationState,
    /// Unit of `amount`: the one the food is measured in.
    pub unit: FoodUnit,
    /// Edible amount of the whole dish.
    pub amount: f64,
    /// Of the whole dish.
    pub energy_kcal: Option<f64>,
    /// Household measures the source gives for this food.
    pub portions: Vec<Portion>,
    /// Why the user does not eat it; `null` when it can be used.
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct DishEvaluation {
    pub per_serving: FoodSums,
    pub lines: Vec<DishLine>,
}

/// The unit a food is measured in.
pub(super) fn unit_of(conn: &Connection, id: &str) -> EngineResult<FoodUnit> {
    Ok(shopping_repo::load_food_info(conn, id)?.basis.into())
}

pub(super) fn evaluate(conn: &Connection, draft: &MealDraft) -> EngineResult<DishEvaluation> {
    if draft.ingredients.is_empty() {
        return Ok(DishEvaluation {
            per_serving: FoodSums::zero(),
            lines: vec![],
        });
    }
    let e = meals_repo::evaluate(conn, draft)?;
    view_of(conn, &e.result)
}

pub(super) fn view_of(conn: &Connection, r: &MealResult) -> EngineResult<DishEvaluation> {
    let ctx = preferences_repo::load_context(conn)?;
    let mut lines = Vec::with_capacity(r.ingredients.len());
    for i in &r.ingredients {
        let verdict = preferences_repo::verdict(conn, &ctx, &i.food.id)?;
        lines.push(DishLine {
            name: name_of(conn, &i.food.id, &i.food.name)?,
            state: i.food.preparation_state,
            unit: i.food.basis.into(),
            amount: i.edible_as_weighed,
            energy_kcal: i.value("energy_kcal"),
            portions: calc_repo::load_calc_food(conn, &i.food.id)?.portions,
            blocked: verdict.blocks.first().map(|b| b.message.clone()),
            food_id: i.food.id.clone(),
        });
    }
    let names: Vec<String> = lines.iter().map(|l| l.name.clone()).collect();
    Ok(DishEvaluation {
        per_serving: FoodSums::of(r, 1.0 / r.servings, &names),
        lines,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct DishCard {
    pub id: u32,
    pub name: String,
    pub servings: f64,
    pub ingredient_count: u32,
    /// Per serving.
    pub energy_kcal: Option<f64>,
    pub protein_g: Option<f64>,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub archived: bool,
    /// Name of the recipe it comes from.
    pub adapted_from: Option<String>,
}

impl TryFrom<repo::DishSummary> for DishCard {
    type Error = AppError;
    fn try_from(d: repo::DishSummary) -> Result<Self, AppError> {
        Ok(Self {
            id: id32(d.meal.id)?,
            name: d.meal.name,
            servings: d.meal.servings,
            ingredient_count: d.meal.ingredient_count as u32,
            energy_kcal: d.meal.energy_kcal_per_serving,
            protein_g: d.meal.protein_g_per_serving,
            tags: d.meal.tags,
            favorite: d.meal.favorite,
            archived: d.archived,
            adapted_from: d.adapted_from,
        })
    }
}

/// A dish to edit. Without `id` it is only a draft: nothing has been saved yet.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct Dish {
    pub id: Option<u32>,
    pub name: String,
    pub draft: MealDraft,
    /// One step per line, without numbers.
    pub steps: String,
    pub notes: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub archived: bool,
    /// Recipe it comes from: `recipe_id` is sent back when it is saved for the first time.
    pub recipe_id: Option<String>,
    pub adapted_from: Option<String>,
    pub evaluation: DishEvaluation,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct DishInput {
    /// `null` for a new dish. With it, a new version is saved.
    pub id: Option<u32>,
    pub name: String,
    pub draft: MealDraft,
    pub steps: String,
    pub notes: String,
    pub tags: Vec<String>,
    /// Only for a new one.
    pub recipe_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct SavedDish {
    pub dish: Dish,
    /// Pending meals that keep the previous version until the user updates them.
    pub outdated_meals: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct DishOption {
    pub dish: DishCard,
    /// The ones closest to the target of that meal.
    pub servings: f64,
    pub energy_kcal: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct PlanDishInput {
    pub date: String,
    pub slot: u32,
    pub dish_id: u32,
    /// `null` for the ones closest to the target.
    pub servings: Option<f64>,
    /// `null` for the usual hour of that meal, or the one of the meal it replaces.
    pub start_min: Option<u32>,
    pub replace_id: Option<u32>,
}

fn dish(conn: &Connection, m: MealDetail) -> EngineResult<Dish> {
    let evaluation = evaluate(conn, &m.version.draft)?;
    let from = repo::adapted_from(conn, m.id)?;
    let archived = m.tags.iter().any(|t| t == repo::ARCHIVED_TAG);
    Ok(Dish {
        id: Some(u32::try_from(m.id).map_err(|_| EngineError::State("id".into()))?),
        name: m.name,
        draft: m.version.draft,
        steps: parse_instructions(m.instructions.as_deref().unwrap_or("")).join("\n"),
        notes: m.notes.unwrap_or_default(),
        tags: m
            .tags
            .into_iter()
            .filter(|t| t != repo::ARCHIVED_TAG)
            .collect(),
        favorite: m.favorite,
        archived,
        recipe_id: None,
        adapted_from: from.map(|(_, name)| name),
        evaluation,
    })
}

fn get(conn: &Connection, id: u32) -> EngineResult<Dish> {
    dish(conn, meals_repo::get_meal(conn, i64::from(id), None)?)
}

/// A copy of a recipe, ready to change. A food the user does not eat is marked, not removed.
fn adapt(conn: &Connection, recipe_id: &str) -> EngineResult<Dish> {
    let c = catalog()?;
    let r = c.recipe(recipe_id)?;
    let mut draft = recipes_repo::builder_draft(conn, recipe_id, &[])?;
    // The recipe keeps the data of its sources; the dish of the user, what they have corrected.
    for i in &mut draft.ingredients {
        i.food_id = foods_repo::current(conn, &i.food_id)?;
    }
    Ok(Dish {
        id: None,
        name: r.name.clone(),
        evaluation: evaluate(conn, &draft)?,
        draft,
        steps: parse_instructions(&instructions(r, &[])).join("\n"),
        notes: String::new(),
        tags: vec![],
        favorite: false,
        archived: false,
        recipe_id: Some(r.id.clone()),
        adapted_from: Some(r.name.clone()),
    })
}

fn text(s: String) -> Option<String> {
    Some(s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Numbered, as the engine keeps them.
fn numbered(steps: &str) -> Option<String> {
    let lines = parse_instructions(steps);
    text(
        lines
            .iter()
            .enumerate()
            .map(|(i, l)| format!("{}. {l}", i + 1))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// What a change says about the tastes: a food taken off, or another one in its place. The engine
/// only keeps it when the suggestions are on.
fn observe(conn: &mut Connection, before: &MealDraft, after: &MealDraft) -> EngineResult<()> {
    let ids = |d: &MealDraft| -> Vec<String> {
        d.ingredients.iter().map(|i| i.food_id.clone()).collect()
    };
    let (old, new) = (ids(before), ids(after));
    for (k, food_id) in old.iter().enumerate().filter(|(_, id)| !new.contains(id)) {
        let other = new
            .get(k)
            .filter(|id| old.len() == new.len() && !old.contains(id));
        let kind = if other.is_some() {
            EventKind::FoodReplaced
        } else {
            EventKind::FoodRemoved
        };
        preferences_repo::record_event(
            conn,
            EventInput {
                kind,
                food_id: food_id.clone(),
                other_food_id: other.cloned(),
            },
        )?;
    }
    Ok(())
}

impl AppState {
    pub fn list_dishes(&self) -> Result<Vec<DishCard>, AppError> {
        self.food(|c| repo::list(c))?
            .into_iter()
            .map(DishCard::try_from)
            .collect()
    }

    /// One dish, or a copy of a recipe to change it.
    pub fn get_dish(&self, id: Option<u32>, recipe_id: Option<&str>) -> Result<Dish, AppError> {
        self.require_food()?;
        self.food(|c| match (id, recipe_id) {
            (Some(id), None) => get(c, id),
            (None, Some(r)) => adapt(c, r),
            _ => Err(EngineError::validation(
                "id",
                "Indica un plato o una receta.",
            )),
        })
    }

    pub fn evaluate_dish(&self, draft: &MealDraft) -> Result<DishEvaluation, AppError> {
        self.food(|c| evaluate(c, draft))
    }

    pub fn save_dish(&self, input: DishInput, today: &str) -> Result<SavedDish, AppError> {
        self.require_food()?;
        self.food(|c| {
            // One is kept for the mark of the archived ones.
            if input.tags.len() >= MAX_TAGS {
                return Err(EngineError::validation(
                    "tags",
                    format!("Como máximo {} etiquetas.", MAX_TAGS - 1),
                ));
            }
            let before = match input.id {
                Some(id) => Some(meals_repo::get_meal(c, id.into(), None)?.version.draft),
                None => None,
            };
            let after = input.draft.clone();
            let id = repo::save(
                c,
                SaveMealInput {
                    meal_id: input.id.map(i64::from),
                    name: input.name,
                    draft: input.draft,
                    notes: text(input.notes),
                    instructions: numbered(&input.steps),
                    tags: input.tags,
                },
                input.recipe_id.as_deref(),
            )?;
            if let Some(before) = before {
                observe(c, &before, &after)?;
            }
            Ok(SavedDish {
                outdated_meals: repo::outdated_entries(c, id, today)?.len() as u32,
                dish: dish(c, meals_repo::get_meal(c, id, None)?)?,
            })
        })
    }

    /// Moves the pending meals of a dish to its last version. The recorded ones never change.
    pub fn update_dish_meals(&self, id: u32, today: &str) -> Result<u32, AppError> {
        self.require_food()?;
        self.food(|c| repo::update_entries(c, i64::from(id), today))
    }

    pub fn duplicate_dish(&self, id: u32) -> Result<Dish, AppError> {
        self.require_food()?;
        self.food(|c| {
            let copy = meals_repo::duplicate_meal(c, i64::from(id))?.id;
            repo::set_archived(c, copy, false)?;
            dish(c, meals_repo::get_meal(c, copy, None)?)
        })
    }

    pub fn mark_dish(
        &self,
        id: u32,
        favorite: Option<bool>,
        archived: Option<bool>,
    ) -> Result<(), AppError> {
        self.require_food()?;
        self.food(|c| {
            if let Some(f) = favorite {
                meals_repo::set_favorite(c, i64::from(id), f)?;
            }
            match archived {
                Some(a) => repo::set_archived(c, i64::from(id), a),
                None => Ok(()),
            }
        })
    }

    pub fn list_dish_options(&self, slot: u32) -> Result<Vec<DishOption>, AppError> {
        self.require_food()?;
        self.food(|c| repo::options(c, slot as usize))?
            .into_iter()
            .map(|o| {
                Ok(DishOption {
                    dish: o.dish.try_into()?,
                    servings: o.servings,
                    energy_kcal: o.energy_kcal,
                })
            })
            .collect()
    }

    pub fn plan_dish(&self, input: PlanDishInput) -> Result<PlannedMeal, AppError> {
        self.require_food()?;
        let time_hhmm = input.start_min.map(check_start).transpose()?;
        let id = self.food(|c| {
            repo::plan(
                c,
                repo::PlanDishInput {
                    date: input.date,
                    slot_position: input.slot as usize,
                    meal_id: i64::from(input.dish_id),
                    servings: input.servings,
                    time_hhmm,
                    replace_entry_id: input.replace_id.map(i64::from),
                },
            )
        })?;
        self.meal(id)
    }

    /// The dish as a recipe, to read it or cook it without planning it.
    pub fn get_dish_recipe(&self, id: u32, servings: f64) -> Result<RecipeView, AppError> {
        self.food(|c| {
            let servings = check_servings("servings", servings)?;
            from_meal(c, meals_repo::get_meal(c, i64::from(id), None)?, servings)
        })
    }
}

#[tauri::command(async)]
pub fn food_list_dishes(state: State<'_, AppState>) -> Result<Vec<DishCard>, AppError> {
    state.list_dishes()
}

#[tauri::command(async)]
pub fn food_get_dish(
    state: State<'_, AppState>,
    id: Option<u32>,
    recipe_id: Option<String>,
) -> Result<Dish, AppError> {
    state.get_dish(id, recipe_id.as_deref())
}

#[tauri::command(async)]
pub fn food_evaluate_dish(
    state: State<'_, AppState>,
    draft: MealDraft,
) -> Result<DishEvaluation, AppError> {
    state.evaluate_dish(&draft)
}

#[tauri::command(async)]
pub fn food_save_dish(
    state: State<'_, AppState>,
    dish: DishInput,
    today: String,
) -> Result<SavedDish, AppError> {
    check_today(&today)?;
    state.save_dish(dish, &today)
}

#[tauri::command(async)]
pub fn food_update_dish_meals(
    state: State<'_, AppState>,
    id: u32,
    today: String,
) -> Result<u32, AppError> {
    check_today(&today)?;
    state.update_dish_meals(id, &today)
}

#[tauri::command(async)]
pub fn food_duplicate_dish(state: State<'_, AppState>, id: u32) -> Result<Dish, AppError> {
    state.duplicate_dish(id)
}

/// Only what is sent changes.
#[tauri::command(async)]
pub fn food_mark_dish(
    state: State<'_, AppState>,
    id: u32,
    favorite: Option<bool>,
    archived: Option<bool>,
) -> Result<(), AppError> {
    state.mark_dish(id, favorite, archived)
}

#[tauri::command(async)]
pub fn food_list_dish_options(
    state: State<'_, AppState>,
    slot: u32,
) -> Result<Vec<DishOption>, AppError> {
    state.list_dish_options(slot)
}

#[tauri::command(async)]
pub fn food_plan_dish(
    state: State<'_, AppState>,
    meal: PlanDishInput,
) -> Result<PlannedMeal, AppError> {
    state.plan_dish(meal)
}

#[tauri::command(async)]
pub fn food_get_dish_recipe(
    state: State<'_, AppState>,
    id: u32,
    servings: f64,
) -> Result<RecipeView, AppError> {
    state.get_dish_recipe(id, servings)
}

#[cfg(test)]
mod tests {
    use body_os_food::domain::foods::Allergen;

    use super::super::testing::{
        allergic_to, dish_of, food_id, plan, ready, save, MONDAY, TUESDAY,
    };
    use super::*;

    #[test]
    fn a_draft_shows_its_totals_without_being_saved() {
        let s = ready();
        let (oats, chicken) = (
            food_id(&s, "rolled-oats"),
            food_id(&s, "chicken-breast-roasted"),
        );
        let less = s
            .evaluate_dish(&dish_of(&[(&oats, 60.0), (&chicken, 150.0)]))
            .unwrap();
        let more = s
            .evaluate_dish(&dish_of(&[(&oats, 80.0), (&chicken, 150.0)]))
            .unwrap();
        assert!(more.per_serving.energy_kcal.value > less.per_serving.energy_kcal.value);
        assert_eq!(more.lines.len(), 2);
        assert!(more
            .lines
            .iter()
            .all(|l| l.blocked.is_none() && !l.name.is_empty()));
        assert!(s.list_dishes().unwrap().is_empty());
        let empty = s.evaluate_dish(&dish_of(&[])).unwrap();
        assert_eq!(empty.per_serving.energy_kcal.value, Some(0.0));
        assert!(s.evaluate_dish(&dish_of(&[(&oats, 0.0)])).is_err());
    }

    #[test]
    fn the_food_without_a_value_is_named() {
        let s = ready();
        let own = s
            .save_own_food(
                super::super::OwnFoodInput {
                    name: "Salsa de casa".into(),
                    brand: None,
                    state: PreparationState::AsSold,
                    unit: FoodUnit::G,
                    serving_size: None,
                    nutrients: vec![super::super::OwnNutrient {
                        code: "energy_kcal".into(),
                        value: Some(80.0),
                    }],
                    note: None,
                },
                None,
            )
            .unwrap();
        let oats = food_id(&s, "rolled-oats");
        let e = s
            .evaluate_dish(&dish_of(&[(&oats, 80.0), (&own.food.id, 20.0)]))
            .unwrap();
        assert!(e.per_serving.energy_kcal.missing.is_empty());
        assert_eq!(e.per_serving.fiber_g.missing, ["Salsa de casa"]);
        assert!(e.per_serving.fiber_g.value.is_some());
    }

    #[test]
    fn a_dish_with_something_excluded_is_not_saved() {
        let s = ready();
        let almonds = food_id(&s, "almonds");
        s.complete_food_setup(allergic_to(vec![Allergen::TreeNuts]))
            .unwrap();
        let e = s.evaluate_dish(&dish_of(&[(&almonds, 30.0)])).unwrap();
        assert!(e.lines[0].blocked.is_some());
        assert!(save(&s, "Almendras", &[(&almonds, 30.0)]).is_err());
        assert!(s.list_dishes().unwrap().is_empty());
    }

    /// Changing the salmon of a recipe: the recipe stays and the dish says where it comes from.
    #[test]
    fn a_recipe_is_adapted_without_changing_it() {
        let s = ready();
        let recipe = || {
            s.get_recipe(Some("salmon-teriyaki-plate".into()), None, None)
                .unwrap()
        };
        let before = recipe();
        let copy = s.get_dish(None, Some("salmon-teriyaki-plate")).unwrap();
        assert!(copy.id.is_none() && !copy.steps.is_empty());
        let tofu = food_id(&s, "tofu-firm");
        let salmon = copy
            .evaluation
            .lines
            .iter()
            .position(|l| l.name.to_lowercase().contains("salmón"))
            .unwrap();
        let mut draft = copy.draft.clone();
        draft.ingredients[salmon].food_id = tofu.clone();
        let saved = s
            .save_dish(
                DishInput {
                    id: None,
                    name: "Tofu teriyaki".into(),
                    draft,
                    steps: copy.steps.clone(),
                    notes: String::new(),
                    tags: vec!["Cena".into(), "archivado".into()],
                    recipe_id: copy.recipe_id.clone(),
                },
                MONDAY,
            )
            .unwrap()
            .dish;
        assert_eq!(saved.adapted_from.as_deref(), Some(before.name.as_str()));
        assert_eq!(
            saved.tags,
            ["cena"],
            "the mark of the archived ones is not a tag"
        );
        assert!(!saved.archived);
        assert_eq!(saved.steps, copy.steps);
        assert_eq!(recipe(), before);
        // Planned, it is cooked with its own foods; and the recipe with the ones of the recipe.
        let mine = s.plan_dish(planned(saved.id.unwrap(), 2)).unwrap();
        assert!(mine.recipe_id.is_none() && mine.photo.is_none());
        let cooked = s.get_recipe(None, Some(mine.id), None).unwrap();
        assert!(cooked
            .ingredients
            .iter()
            .any(|i| i.name.to_lowercase().contains("tofu")));
        assert!(!cooked.steps.is_empty());
        let own = plan(&s, TUESDAY, 2, "salmon-teriyaki-plate", 1.0);
        let cooked = s.get_recipe(None, Some(own.id), None).unwrap();
        assert!(cooked
            .ingredients
            .iter()
            .any(|i| i.name.to_lowercase().contains("salmón")));
        // The copy made to plan the recipe is not a dish of the user.
        assert_eq!(s.list_dishes().unwrap().len(), 1);
    }

    fn planned(dish_id: u32, slot: u32) -> PlanDishInput {
        PlanDishInput {
            date: MONDAY.into(),
            slot,
            dish_id,
            servings: Some(1.0),
            start_min: None,
            replace_id: None,
        }
    }

    #[test]
    fn a_new_version_leaves_what_was_eaten_and_can_reach_what_is_pending() {
        let s = ready();
        let oats = food_id(&s, "rolled-oats");
        let d = save(&s, "Avena", &[(&oats, 60.0)]).unwrap();
        let id = d.id.unwrap();
        let eaten = s.plan_dish(planned(id, 1)).unwrap();
        s.log_meal(eaten.id).unwrap();
        let pending = s.plan_dish(planned(id, 2)).unwrap();
        let r = s
            .save_dish(
                DishInput {
                    id: Some(id),
                    name: d.name,
                    draft: dish_of(&[(&oats, 120.0)]),
                    steps: "Cuécelo 12 min.\nEscúrrelo.".into(),
                    notes: String::new(),
                    tags: vec![],
                    recipe_id: None,
                },
                MONDAY,
            )
            .unwrap();
        assert_eq!(r.outdated_meals, 1);
        let day = || s.get_food_day(MONDAY).unwrap();
        let energy = |id: u32| {
            day()
                .meals
                .iter()
                .find(|m| m.id == id)
                .unwrap()
                .energy_kcal
                .unwrap()
        };
        assert!((energy(pending.id) - energy(eaten.id)).abs() < 1e-6);
        assert_eq!(s.update_dish_meals(id, MONDAY).unwrap(), 1);
        assert!((energy(pending.id) - 2.0 * energy(eaten.id)).abs() < 1e-6);
        let cook = s.get_recipe(None, Some(pending.id), None).unwrap();
        assert_eq!(cook.steps.len(), 2);
        assert_eq!(cook.steps[0].timer_min, Some(12));
        assert_eq!(
            s.get_dish_recipe(id, 2.0).unwrap().ingredients[0].amount,
            240.0
        );
    }

    #[test]
    fn a_dish_taken_out_of_the_week_can_go_back_as_it_was() {
        let s = ready();
        let oats = food_id(&s, "rolled-oats");
        let id = save(&s, "Avena", &[(&oats, 60.0)]).unwrap().id.unwrap();
        let mut input = planned(id, 1);
        input.servings = Some(1.5);
        input.start_min = Some(855);
        let m = s.plan_dish(input).unwrap();
        assert_eq!((m.dish_id, m.recipe_id.as_deref()), (Some(id), None));
        s.remove_meal(m.id).unwrap();
        let mut back = planned(m.dish_id.unwrap(), m.slot);
        back.servings = Some(m.servings);
        back.start_min = Some(m.start_min);
        let back = s.plan_dish(back).unwrap();
        assert_eq!(
            (back.date, back.start_min, back.servings, back.name),
            (m.date, 855, 1.5, m.name)
        );
        // One of the recipes is planned by its own id.
        let recipe = plan(&s, MONDAY, 0, "overnight-oats-kiwi", 1.0);
        assert_eq!(recipe.dish_id, None);
    }

    #[test]
    fn an_archived_dish_stays_in_the_week_and_is_not_offered() {
        let s = ready();
        let oats = food_id(&s, "rolled-oats");
        let id = save(&s, "Avena", &[(&oats, 60.0)]).unwrap().id.unwrap();
        assert_eq!(s.list_dish_options(1).unwrap().len(), 1);
        let meal = s.plan_dish(planned(id, 1)).unwrap();
        s.mark_dish(id, Some(true), Some(true)).unwrap();
        assert!(s.list_dish_options(1).unwrap().is_empty());
        assert!(s.plan_dish(planned(id, 2)).is_err());
        assert_eq!(s.get_food_day(MONDAY).unwrap().meals[0].id, meal.id);
        let copy = s.duplicate_dish(id).unwrap();
        assert!(!copy.archived);
        s.mark_dish(id, None, Some(false)).unwrap();
        let all = s.list_dishes().unwrap();
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|d| d.id == id && d.favorite && !d.archived));
        assert!(s.mark_dish(999, None, Some(true)).is_err());
        assert!(s.get_dish(None, None).is_err());
    }
}
