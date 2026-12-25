//! Planned meals. They live in the food database and are read next to the islands of the
//! week, never copied into them.

use body_os_domain::civil_date::CivilDate;
use body_os_domain::week::DAY_MIN;
use body_os_domain::ValidationError;
use body_os_food::db::{planner_repo, recipe_week_repo};
use body_os_food::domain::planner::totals::PlanMetric;
use body_os_food::domain::planner::{EntryOrigin, EntryStatus};
use body_os_food::domain::recipes::{catalog, RecipeKind};
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use time::OffsetDateTime;
use ts_rs::TS;

use super::recipes::{photo_file, RecipeCard};
use super::{hhmm_of, id32, minutes_of};
use crate::commands::{now_utc, AppState};
use crate::error::AppError;

/// Room a meal takes in the week. Product default: the hour is the one of the meal, and this
/// only keeps other things from being placed on top of it.
pub(crate) const MEAL_MIN: u32 = 30;
/// Alternatives offered for a meal.
const MAX_OPTIONS: usize = 24;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PlannedMeal {
    pub id: u32,
    /// Local civil date `YYYY-MM-DD`.
    pub date: String,
    /// Minutes from local midnight.
    pub start_min: u32,
    pub duration_min: u32,
    /// Position of its meal of the day (breakfast, lunch…); it does not change when moved.
    pub slot: u32,
    pub slot_name: String,
    pub name: String,
    pub recipe_id: Option<String>,
    /// The user's own dish, when it is not one of the recipes.
    pub dish_id: Option<u32>,
    /// File in `/recipe-photos/`.
    pub photo: Option<String>,
    pub kind: Option<RecipeKind>,
    pub servings: f64,
    pub energy_kcal: Option<f64>,
    pub protein_g: Option<f64>,
    pub status: EntryStatus,
    /// Proposed by the app: "Otra propuesta" can change it.
    pub generated: bool,
    /// Foods of the meal that the user does not eat: an allergy, their way of eating or an exclusion.
    pub blocked_foods: Vec<String>,
    /// Foods whose allergens the user has not confirmed yet.
    pub unconfirmed_foods: Vec<String>,
}

impl PlannedMeal {
    pub(crate) fn end_min(&self) -> u32 {
        self.start_min + self.duration_min
    }

    /// It takes its time unless it was skipped.
    pub(crate) fn takes_time(&self) -> bool {
        self.status != EntryStatus::Skipped
    }
}

fn planned(e: planner_repo::EntryView) -> Result<PlannedMeal, AppError> {
    let value = |m: PlanMetric| e.values.metrics.get(m as usize).and_then(|t| t.value);
    let start_min = minutes_of(&e.time_hhmm).min(DAY_MIN - 1);
    Ok(PlannedMeal {
        id: id32(e.id)?,
        start_min,
        duration_min: MEAL_MIN.min(DAY_MIN - start_min),
        slot: e.slot_position as u32,
        photo: photo_file(e.recipe_id.as_deref()),
        kind: e
            .recipe_id
            .as_deref()
            .and_then(|id| catalog().ok()?.recipe(id).ok())
            .map(|r| r.kind),
        energy_kcal: value(PlanMetric::EnergyKcal),
        protein_g: value(PlanMetric::ProteinG),
        dish_id: e.recipe_id.is_none().then(|| id32(e.meal_id)).transpose()?,
        date: e.date,
        slot_name: e.slot_name,
        name: e.meal_name,
        recipe_id: e.recipe_id,
        servings: e.servings,
        status: e.status,
        generated: e.origin == EntryOrigin::Generated,
        blocked_foods: e.foods.blocked,
        unconfirmed_foods: e.foods.unconfirmed,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct MealWeekResult {
    pub created: u32,
    pub replaced: u32,
    /// Meals of the day without any recipe that fits.
    pub empty: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MealOption {
    pub recipe: RecipeCard,
    /// The ones closest to the target of that meal.
    pub servings: f64,
    pub energy_kcal: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct PlanMealInput {
    pub date: String,
    pub slot: u32,
    pub recipe_id: String,
    /// `null` for the ones closest to the target.
    pub servings: Option<f64>,
    /// `null` for the usual hour of that meal, or the one of the meal it replaces.
    pub start_min: Option<u32>,
    pub replace_id: Option<u32>,
}

/// Hour of a meal that ends before midnight.
pub(super) fn check_start(start_min: u32) -> Result<String, AppError> {
    if start_min > DAY_MIN - MEAL_MIN {
        return Err(ValidationError::new("start_min", "La hora no es válida.").into());
    }
    Ok(hhmm_of(start_min))
}

/// Seed of a new proposal: it only has to be different from the previous one.
fn seed() -> u64 {
    OffsetDateTime::now_utc().unix_timestamp_nanos() as u64 / 1_000_000
}

impl AppState {
    /// Meals from `from` to `to`, both included, by day and hour.
    pub(crate) fn planned_meals(
        &self,
        from: CivilDate,
        to: CivilDate,
    ) -> Result<Vec<PlannedMeal>, AppError> {
        let plan = self.food(|c| planner_repo::get_plan(c, &from.to_string(), &to.to_string()))?;
        let mut meals = plan
            .days
            .into_iter()
            .flat_map(|d| d.entries)
            .map(planned)
            .collect::<Result<Vec<_>, _>>()?;
        meals.sort_by(|a, b| {
            (&a.date, a.start_min, a.slot, a.id).cmp(&(&b.date, b.start_min, b.slot, b.id))
        });
        Ok(meals)
    }

    pub(super) fn meal(&self, id: i64) -> Result<PlannedMeal, AppError> {
        let entry = self.food(|c| planner_repo::entry_ref(c, id))?;
        let day = CivilDate::parse_field(&entry.date, "date")?;
        let id = id32(id)?;
        self.planned_meals(day, day)?
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(AppError::internal)
    }

    /// Fills the empty meals of the week from today on. With `replace`, also the pending ones
    /// the app proposed.
    pub fn fill_meal_week(
        &self,
        date: &str,
        today: &str,
        replace: bool,
        seed: u64,
    ) -> Result<MealWeekResult, AppError> {
        self.require_food()?;
        let r = self.food(|c| recipe_week_repo::plan_recipe_week(c, date, today, replace, seed))?;
        Ok(MealWeekResult {
            created: r.created as u32,
            replaced: r.replaced as u32,
            empty: r.empty_slots.len() as u32,
        })
    }

    /// Recipes that fit a meal of the day, the most suitable first.
    pub fn list_meal_options(&self, slot: u32) -> Result<Vec<MealOption>, AppError> {
        self.require_food()?;
        self.food(|c| {
            Ok(
                recipe_week_repo::recipe_options(c, slot as usize, MAX_OPTIONS)?
                    .into_iter()
                    .map(|o| MealOption {
                        recipe: o.recipe.into(),
                        servings: o.servings,
                        energy_kcal: o.energy_kcal,
                    })
                    .collect(),
            )
        })
    }

    pub fn plan_recipe(&self, input: PlanMealInput) -> Result<PlannedMeal, AppError> {
        self.require_food()?;
        let time_hhmm = input.start_min.map(check_start).transpose()?;
        let id = self.food(|c| {
            recipe_week_repo::plan_recipe(
                c,
                recipe_week_repo::PlanRecipeInput {
                    date: input.date,
                    slot_position: input.slot as usize,
                    recipe_id: input.recipe_id,
                    servings: input.servings,
                    time_hhmm,
                    replace_entry_id: input.replace_id.map(i64::from),
                },
            )
        })?;
        self.meal(id)
    }

    /// Another day or hour. It keeps its meal of the day, its recipe and its servings.
    pub fn move_meal(&self, id: u32, date: &str, start_min: u32) -> Result<PlannedMeal, AppError> {
        let time = check_start(start_min)?;
        self.change_meal(id, |c, id| {
            planner_repo::reschedule_entry(c, id, date, &time)
        })
    }

    pub fn update_meal(
        &self,
        id: u32,
        servings: Option<f64>,
        skipped: Option<bool>,
    ) -> Result<PlannedMeal, AppError> {
        self.change_meal(id, |c, id| {
            planner_repo::update_entry(
                c,
                id,
                planner_repo::UpdateEntryInput {
                    servings,
                    time_hhmm: None,
                    skipped,
                },
            )
        })
    }

    pub fn remove_meal(&self, id: u32) -> Result<(), AppError> {
        self.require_food()?;
        let store = self.food_store()?;
        let removed = store.with(|c| planner_repo::remove_entry(c, i64::from(id)))?;
        store.choices().keep_removed(removed);
        Ok(())
    }

    /// Brings back a meal that was just removed, exactly as it was.
    pub fn restore_meal(&self, id: u32) -> Result<PlannedMeal, AppError> {
        self.require_food()?;
        let id = i64::from(id);
        let store = self.food_store()?;
        let meal = store
            .choices()
            .removed(id)
            .ok_or_else(|| AppError::stale("Esa comida ya no se puede recuperar."))?;
        store.with(|c| planner_repo::restore_entry(c, &meal))?;
        store.choices().drop_removed(id);
        self.meal(id)
    }

    /// Records it as eaten: a copy of its foods and values that does not change afterwards.
    pub fn log_meal(&self, id: u32) -> Result<PlannedMeal, AppError> {
        self.change_meal(id, |c, id| planner_repo::complete_entry(c, id).map(|_| ()))
    }

    /// Cancels the record without deleting it: the meal is pending again.
    pub fn undo_meal_log(&self, id: u32) -> Result<PlannedMeal, AppError> {
        self.change_meal(id, |c, id| planner_repo::undo_completion(c, id, None))
    }

    fn change_meal(
        &self,
        id: u32,
        f: impl FnOnce(&mut Connection, i64) -> EngineResult<()>,
    ) -> Result<PlannedMeal, AppError> {
        self.require_food()?;
        let id = i64::from(id);
        self.food(|c| f(c, id))?;
        self.meal(id)
    }

    /// Everything that chooses or saves food needs Comida set up by an adult.
    pub(super) fn require_food(&self) -> Result<(), AppError> {
        if self.food_ready()? {
            Ok(())
        } else {
            Err(EngineError::validation("setup", "Configura antes Comida.").into())
        }
    }
}

#[tauri::command(async)]
pub fn fill_meal_week(
    state: State<'_, AppState>,
    date: String,
    today: String,
    replace: bool,
) -> Result<MealWeekResult, AppError> {
    CivilDate::parse_local_today(&today, &now_utc())?;
    // The first proposal is always the same one; another one has to be different.
    state.fill_meal_week(&date, &today, replace, if replace { seed() } else { 0 })
}

#[tauri::command(async)]
pub fn list_meal_options(
    state: State<'_, AppState>,
    slot: u32,
) -> Result<Vec<MealOption>, AppError> {
    state.list_meal_options(slot)
}

#[tauri::command(async)]
pub fn plan_recipe(
    state: State<'_, AppState>,
    meal: PlanMealInput,
) -> Result<PlannedMeal, AppError> {
    state.plan_recipe(meal)
}

#[tauri::command(async)]
pub fn move_meal(
    state: State<'_, AppState>,
    id: u32,
    date: String,
    start_min: u32,
) -> Result<PlannedMeal, AppError> {
    state.move_meal(id, &date, start_min)
}

#[tauri::command(async)]
pub fn update_meal(
    state: State<'_, AppState>,
    id: u32,
    servings: Option<f64>,
    skipped: Option<bool>,
) -> Result<PlannedMeal, AppError> {
    state.update_meal(id, servings, skipped)
}

#[tauri::command(async)]
pub fn remove_meal(state: State<'_, AppState>, id: u32) -> Result<(), AppError> {
    state.remove_meal(id)
}

#[tauri::command(async)]
pub fn restore_meal(state: State<'_, AppState>, id: u32) -> Result<PlannedMeal, AppError> {
    state.restore_meal(id)
}

#[tauri::command(async)]
pub fn log_meal(state: State<'_, AppState>, id: u32) -> Result<PlannedMeal, AppError> {
    state.log_meal(id)
}

#[tauri::command(async)]
pub fn undo_meal_log(state: State<'_, AppState>, id: u32) -> Result<PlannedMeal, AppError> {
    state.undo_meal_log(id)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{food_id, plan, ready, save, MONDAY, TUESDAY};
    use super::super::PlanDishInput;
    use super::*;

    const WEDNESDAY: &str = "2026-12-16";

    fn week(s: &AppState) -> Vec<PlannedMeal> {
        let d = CivilDate::parse(MONDAY).unwrap();
        s.planned_meals(d, d.add_days(6)).unwrap()
    }

    #[test]
    fn filling_the_week_starts_today_and_respects_what_there_is() {
        let s = ready();
        let own = plan(&s, "2026-12-18", 2, "lentil-stew", 1.0);
        let r = s.fill_meal_week(MONDAY, WEDNESDAY, false, 0).unwrap();
        // Three meals from Wednesday to Sunday, minus the one already chosen.
        assert_eq!((r.created, r.replaced, r.empty), (14, 0, 0));
        let meals = week(&s);
        assert_eq!(meals.len(), 15);
        assert!(meals.iter().all(|m| m.date.as_str() >= WEDNESDAY));
        assert!(meals.iter().filter(|m| m.id != own.id).all(|m| m.generated));
        // Nothing left to fill.
        assert_eq!(
            s.fill_meal_week(MONDAY, WEDNESDAY, false, 0)
                .unwrap()
                .created,
            0
        );
        // Another proposal changes only its own ones.
        let r = s.fill_meal_week(MONDAY, WEDNESDAY, true, 7).unwrap();
        assert_eq!((r.created, r.replaced), (14, 14));
        let again = week(&s);
        assert!(again.iter().any(|m| m.id == own.id));
        let names = |v: &[PlannedMeal]| v.iter().map(|m| m.name.clone()).collect::<Vec<_>>();
        assert_ne!(names(&meals), names(&again));
        assert!(s.fill_meal_week("2026-12-07", WEDNESDAY, false, 0).is_err());
    }

    #[test]
    fn moving_a_meal_keeps_its_recipe_and_its_place_in_the_day() {
        let s = ready();
        let m = plan(&s, MONDAY, 2, "salmon-teriyaki-plate", 1.5);
        assert_eq!((m.start_min, m.duration_min), (21 * 60, MEAL_MIN));
        let moved = s.move_meal(m.id, TUESDAY, 20 * 60 + 30).unwrap();
        assert_eq!(
            (moved.date.as_str(), moved.start_min, moved.slot),
            (TUESDAY, 1230, 2)
        );
        assert_eq!((moved.slot_name.as_str(), moved.servings), ("Cena", 1.5));
        assert_eq!(moved.recipe_id, m.recipe_id);
        for (day, at) in [(TUESDAY, 1440), (TUESDAY, 1425), ("2026-02-30", 600)] {
            assert!(s.move_meal(m.id, day, at).is_err(), "{day} {at}");
        }
        assert!(s.move_meal(9999, MONDAY, 600).is_err());
        // Eaten: it stays where it was.
        s.log_meal(m.id).unwrap();
        assert!(s.move_meal(m.id, MONDAY, 600).is_err());
        assert_eq!(week(&s)[0].date, TUESDAY);
    }

    #[test]
    fn eaten_can_be_undone_and_skipped_takes_no_time() {
        let s = ready();
        let m = plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        let eaten = s.log_meal(m.id).unwrap();
        assert_eq!(eaten.status, EntryStatus::Completed);
        assert!(s.remove_meal(m.id).is_err());
        assert!(s.log_meal(m.id).is_err());
        let back = s.undo_meal_log(m.id).unwrap();
        assert_eq!(back.status, EntryStatus::Planned);
        assert!(s.undo_meal_log(m.id).is_err());
        let skipped = s.update_meal(m.id, None, Some(true)).unwrap();
        assert!(!skipped.takes_time());
        let more = s.update_meal(m.id, Some(2.0), Some(false)).unwrap();
        assert!((more.energy_kcal.unwrap() - m.energy_kcal.unwrap() * 2.0).abs() < 1e-6);
        assert!(s.update_meal(m.id, Some(0.0), None).is_err());
        s.remove_meal(m.id).unwrap();
        assert!(week(&s).is_empty());
    }

    #[test]
    fn a_removed_meal_comes_back_as_it_was() {
        let s = ready();
        let oats = food_id(&s, "rolled-oats");
        let dish = save(&s, "Avena", &[(&oats, 100.0)]).unwrap().id.unwrap();
        let m = s
            .plan_dish(PlanDishInput {
                date: MONDAY.into(),
                slot: 1,
                dish_id: dish,
                servings: Some(1.5),
                start_min: Some(855),
                replace_id: None,
            })
            .unwrap();
        let m = s.update_meal(m.id, None, Some(true)).unwrap();
        s.remove_meal(m.id).unwrap();
        // Archived since then: it was already on the plan, so it comes back all the same.
        s.mark_dish(dish, None, Some(true)).unwrap();
        assert_eq!(s.restore_meal(m.id).unwrap(), m);
        assert_eq!(week(&s), std::slice::from_ref(&m));
        assert!(s.restore_meal(m.id).is_err(), "only once");
        assert!(s.restore_meal(9999).is_err());
        // After changing all the data, what was removed before means nothing.
        s.remove_meal(m.id).unwrap();
        s.food_store().unwrap().choices().forget();
        assert!(s.restore_meal(m.id).is_err());
    }

    /// What the user does not eat is told apart from what is only waiting to be confirmed.
    #[test]
    fn a_planned_meal_says_what_is_wrong_with_it() {
        use super::super::testing::allergic_to;
        use body_os_food::domain::foods::Allergen;
        let s = ready();
        plan(&s, MONDAY, 2, "salmon-teriyaki-plate", 1.0);
        let m = &week(&s)[0];
        assert!(m.blocked_foods.is_empty() && m.unconfirmed_foods.is_empty());
        s.complete_food_setup(allergic_to(vec![Allergen::Fish]))
            .unwrap();
        let m = &week(&s)[0];
        assert_eq!(m.blocked_foods.len(), 1, "{:?}", m.blocked_foods);
        assert!(m.blocked_foods[0].to_lowercase().contains("salmón"));
        assert!(!m.unconfirmed_foods.is_empty());
        assert!(!m.unconfirmed_foods.contains(&m.blocked_foods[0]));
    }

    #[test]
    fn changing_a_meal_keeps_its_hour() {
        let s = ready();
        let m = plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        s.move_meal(m.id, MONDAY, 13 * 60).unwrap();
        let options = s.list_meal_options(1).unwrap();
        assert!(!options.is_empty() && options.len() <= MAX_OPTIONS);
        let new = s
            .plan_recipe(PlanMealInput {
                date: MONDAY.into(),
                slot: 1,
                recipe_id: options[0].recipe.id.clone(),
                servings: None,
                start_min: None,
                replace_id: Some(m.id),
            })
            .unwrap();
        assert_eq!((new.start_min, new.servings), (780, options[0].servings));
        assert!(!new.generated);
        assert_eq!(week(&s).len(), 1);
        assert!(s.list_meal_options(9).is_err());
    }
}
