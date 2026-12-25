//! App state with Comida ready, for the tests of this module and of the week.

use body_os_domain::profile::GoalId;
use body_os_food::db::fixtures::imported_copy;
use body_os_food::db::open_in_memory;
use body_os_food::domain::cooking::PrepTime;
use body_os_food::domain::foods::{Allergen, DietaryPattern};
use body_os_food::domain::profile::{ActivityLevel, Goal};

use super::{FoodSetupInput, FoodStore, PlanMealInput, PlannedMeal};
use crate::commands::AppState;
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
