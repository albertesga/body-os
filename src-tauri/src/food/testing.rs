//! App state with Comida ready, for the tests of this module and of the week.

use body_os_domain::profile::GoalId;
use body_os_food::db::fixtures::imported_copy;
use body_os_food::db::{open_in_memory, recipes_repo};
use body_os_food::domain::builder::{BuilderIngredient, MealDraft};
use body_os_food::domain::composition::PreparationState;
use body_os_food::domain::cooking::PrepTime;
use body_os_food::domain::engine::quantity::QuantityInput;
use body_os_food::domain::foods::{Allergen, DietaryPattern};
use body_os_food::domain::profile::{ActivityLevel, Goal};
use body_os_food::domain::recipes::catalog;

use super::{
    Dish, DishInput, FoodLogInput, FoodSetupInput, FoodStore, FoodUnit, LogItemInput, LogWhat,
    OwnFoodInput, OwnNutrient, PlanMealInput, PlannedMeal,
};
use body_os_domain::calendar::{EntryKind, NewCalendarEntry};
use body_os_domain::civil_date::CivilDate;

use crate::commands::AppState;
use crate::error::AppError;
use crate::plan::tests::state_with_profile;

/// Monday of the week every test plans.
pub(crate) const MONDAY: &str = "2026-12-14";
pub(crate) const TUESDAY: &str = "2026-12-15";

/// Profile of an adult of 1.78 m and 74.5 kg, and food data without setting anything up.
/// `foods` brings the thousands of foods the recipes need; without them it is faster.
pub(crate) fn new_state(foods: bool) -> AppState {
    let c = if foods {
        imported_copy()
    } else {
        open_in_memory()
    };
    state_with_profile(GoalId::Strength, 5400).with_food(FoodStore::from_connection(c))
}

pub(crate) fn answers() -> FoodSetupInput {
    FoodSetupInput {
        goal: Goal::WeightMaintenance,
        activity_level: ActivityLevel::SedentaryLight,
        energy_kcal: 2400.0,
        protein_g: 120.0,
        pattern: DietaryPattern::Omnivore,
        allergens: vec![],
        meal_times: vec!["08:30".into(), "14:00".into(), "21:00".into()],
        cooking_time: PrepTime::From20To40,
        repeat_meals: true,
    }
}

/// Set up, with three meals a day.
pub(crate) fn ready() -> AppState {
    let s = new_state(true);
    s.complete_food_setup(answers()).unwrap();
    s
}

pub(crate) fn allergic_to(allergens: Vec<Allergen>) -> FoodSetupInput {
    FoodSetupInput {
        allergens,
        ..answers()
    }
}

/// Plans a recipe: slot 0 is breakfast, 1 lunch and 2 dinner.
pub(crate) fn plan(
    s: &AppState,
    date: &str,
    slot: u32,
    recipe: &str,
    servings: f64,
) -> PlannedMeal {
    s.plan_recipe(PlanMealInput {
        date: date.into(),
        slot,
        recipe_id: recipe.into(),
        servings: Some(servings),
        start_min: None,
        replace_id: None,
    })
    .unwrap()
}

/// The food of an ingredient of the recipes, by its key.
pub(crate) fn food_id(s: &AppState, key: &str) -> String {
    let c = catalog().unwrap();
    s.food(|conn| Ok(recipes_repo::resolve(conn, c.def(key))?.unwrap()))
        .unwrap()
}

fn ingredient(id: &str, grams: f64) -> BuilderIngredient {
    BuilderIngredient {
        food_id: id.into(),
        quantity: QuantityInput::grams(grams),
        role: None,
        allocation: vec![],
        locked: false,
    }
}

/// Something eaten on Monday at eleven.
pub(crate) fn eating(what: LogWhat) -> FoodLogInput {
    FoodLogInput {
        what,
        date: MONDAY.into(),
        start_min: 11 * 60,
        estimated: false,
        servings: None,
        items: None,
        name: None,
        note: None,
    }
}

/// These foods on their own, in grams.
pub(crate) fn eating_foods(foods: &[(&str, f64)]) -> FoodLogInput {
    FoodLogInput {
        items: Some(
            foods
                .iter()
                .map(|(id, g)| LogItemInput {
                    ingredient: ingredient(id, *g),
                    planned: None,
                })
                .collect(),
        ),
        ..eating(LogWhat::Foods)
    }
}

/// One serving with these foods, in grams.
pub(crate) fn dish_of(foods: &[(&str, f64)]) -> MealDraft {
    MealDraft {
        format: Default::default(),
        servings: 1.0,
        ingredients: foods.iter().map(|(id, g)| ingredient(id, *g)).collect(),
        targets: vec![],
        margin_pct: 5.0,
    }
}

pub(crate) fn day(d: &str) -> CivilDate {
    CivilDate::parse(d).unwrap()
}

/// A food written from its label, per 100 g.
pub(crate) fn label(name: &str, values: &[(&str, f64)]) -> OwnFoodInput {
    OwnFoodInput {
        name: name.into(),
        brand: None,
        state: PreparationState::AsSold,
        unit: FoodUnit::G,
        serving_size: None,
        nutrients: values
            .iter()
            .map(|(c, v)| OwnNutrient {
                code: (*c).into(),
                value: Some(*v),
            })
            .collect(),
        note: None,
    }
}

/// A session of Cuerpo; returns its id.
pub(crate) fn train(s: &AppState, date: &str, kind: EntryKind) -> u32 {
    s.add_calendar_entry(
        NewCalendarEntry {
            date: date.into(),
            kind,
            routine_id: None,
            title: Some("Sesión".into()),
            planned_duration_s: None,
            note: None,
        },
        "2026-12-14T07:00:00Z",
    )
    .unwrap()
    .id
}

/// A dish of the user with these foods, in grams.
pub(crate) fn save(s: &AppState, name: &str, foods: &[(&str, f64)]) -> Result<Dish, AppError> {
    let input = DishInput {
        id: None,
        name: name.into(),
        draft: dish_of(foods),
        steps: String::new(),
        notes: String::new(),
        tags: vec![],
        recipe_id: None,
    };
    Ok(s.save_dish(input, MONDAY)?.dish)
}
