//! What the food of a week costs, only with the prices the user writes. It is always an
//! estimate: a price that is missing is said, never counted as zero.

use body_os_domain::civil_date::CivilDate;
use body_os_food::db::dishes_repo;
use body_os_food::db::shopping_repo::{self as repo, PlanScope, PriceInput, PriceRow, PriceView};
use body_os_food::domain::shopping::cost::{cost_of, CostSum, Price, PricePer};
use body_os_food::error::AppResult as EngineResult;
use body_os_food::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::foods::name_of;
use super::id32;
use crate::commands::AppState;
use crate::error::AppError;

/// Dishes compared at once by the engine.
const COMPARE: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodPrice {
    pub price: f64,
    pub per: PricePer,
    pub currency: String,
    /// Where the user got it from.
    pub note: Option<String>,
    pub recorded_on: Option<String>,
}

impl From<Price> for FoodPrice {
    fn from(p: Price) -> Self {
        Self {
            price: p.value,
            per: p.per,
            currency: p.currency,
            note: p.source_note,
            recorded_on: p.recorded_on,
        }
    }
}

impl From<PriceView> for FoodPrice {
    fn from(p: PriceView) -> Self {
        Self {
            price: p.value,
            per: p.per,
            currency: p.currency,
            note: p.source_note,
            recorded_on: p.recorded_on,
        }
    }
}

impl From<PriceRow> for FoodPrice {
    fn from(p: PriceRow) -> Self {
        Self {
            price: p.price,
            per: p.per,
            currency: p.currency,
            note: p.source_note,
            recorded_on: Some(p.recorded_on),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodCost {
    /// Of what has a price; `null` when nothing has one or the currencies are different.
    pub value: Option<f64>,
    pub currency: Option<String>,
    /// Uses with a cost and all of them: with fewer, the total is partial.
    pub priced: u32,
    pub total: u32,
    /// Foods without a price that applies, each one once.
    pub missing: u32,
    pub mixed_currency: bool,
}

impl From<&CostSum> for FoodCost {
    fn from(c: &CostSum) -> Self {
        Self {
            value: (c.priced > 0 && !c.mixed_currency).then_some(c.value),
            currency: c.currency.clone(),
            priced: c.priced as u32,
            total: c.total as u32,
            missing: c.missing.len() as u32,
            mixed_currency: c.mixed_currency,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct MealCost {
    pub meal_id: u32,
    pub slot_name: String,
    pub name: String,
    pub cost: FoodCost,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct DayCost {
    pub date: String,
    pub cost: FoodCost,
    pub meals: Vec<MealCost>,
}

/// A dish of the week or of the user, to compare it with the others.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct DishCost {
    pub name: String,
    pub cost: FoodCost,
    /// Only with every price and every value.
    pub per_serving: Option<f64>,
    pub per_10g_protein: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct UnpricedFood {
    pub id: String,
    pub name: String,
    /// It has a price that does not apply: per kilo as bought, and it is weighed already cooked.
    pub has_price: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct WeekCosts {
    /// Monday, `YYYY-MM-DD`.
    pub week_start: String,
    /// The one of new prices.
    pub currency: String,
    /// What is left to buy.
    pub shopping: FoodCost,
    /// Meals of the week, eaten or not, without the skipped ones.
    pub meals: FoodCost,
    pub days: Vec<DayCost>,
    pub dishes: Vec<DishCost>,
    /// Foods of the week without a price.
    pub missing: Vec<UnpricedFood>,
}

fn missing(conn: &Connection, scope: &PlanScope) -> EngineResult<Vec<UnpricedFood>> {
    let entries = repo::select_all_entries(conn, scope)?;
    let mut cache = repo::InfoCache::default();
    let uses = repo::entry_uses(conn, &entries, &mut cache)?;
    let mut out: Vec<UnpricedFood> = vec![];
    for (id, u) in uses {
        let price = repo::current_price(conn, &id)?;
        if out.iter().any(|f| f.id == id) || cost_of(u.measure, u.qty, price.as_ref()).is_some() {
            continue;
        }
        let name = name_of(conn, &id, &cache.get(conn, &id)?.name)?;
        out.push(UnpricedFood {
            id,
            name,
            has_price: price.is_some(),
        });
    }
    out.sort_by_key(|f| f.name.to_lowercase());
    Ok(out)
}

impl AppState {
    pub fn get_week_costs(&self, date: &str) -> Result<WeekCosts, AppError> {
        self.require_food()?;
        let week_start = CivilDate::parse_field(date, "date")?
            .week_start()
            .to_string();
        let scope = || PlanScope::Week {
            date: week_start.clone(),
        };
        let (plan, shopping, dishes, missing) = self.food(|c| {
            let plan = repo::plan_cost_all(c, scope())?;
            let shopping = match repo::week_list(c, &week_start)? {
                Some(id) => repo::get_list(c, id)?.cost,
                None => CostSum::default(),
            };
            let mut ids: Vec<i64> = vec![];
            for e in repo::select_all_entries(c, &scope())? {
                ids.push(e.meal_id);
            }
            ids.extend(
                dishes_repo::list(c)?
                    .into_iter()
                    .filter(|d| !d.archived)
                    .map(|d| d.meal.id),
            );
            let mut seen = std::collections::HashSet::new();
            ids.retain(|id| seen.insert(*id));
            let mut dishes = vec![];
            for some in ids.chunks(COMPARE) {
                dishes.extend(repo::compare_meals(c, some)?);
            }
            Ok((plan, shopping, dishes, missing(c, &scope())?))
        })?;
        Ok(WeekCosts {
            currency: plan.currency,
            shopping: (&shopping).into(),
            meals: (&plan.total).into(),
            days: plan
                .days
                .into_iter()
                .map(|d| {
                    Ok(DayCost {
                        date: d.date,
                        cost: (&d.cost).into(),
                        meals: d
                            .entries
                            .into_iter()
                            .map(|e| {
                                Ok(MealCost {
                                    meal_id: id32(e.entry_id)?,
                                    slot_name: e.slot_name,
                                    name: e.meal_name,
                                    cost: (&e.cost).into(),
                                })
                            })
                            .collect::<Result<_, AppError>>()?,
                    })
                })
                .collect::<Result<_, AppError>>()?,
            dishes: dishes
                .into_iter()
                .map(|d| DishCost {
                    name: d.meal_name,
                    cost: (&d.cost).into(),
                    per_serving: d.per_serving,
                    per_10g_protein: d.per_10g_protein,
                })
                .collect(),
            missing,
            week_start,
        })
    }

    pub fn list_food_prices(&self, food_id: &str) -> Result<Vec<FoodPrice>, AppError> {
        self.food(|c| {
            Ok(repo::list_prices(c, Some(food_id))?
                .into_iter()
                .map(FoodPrice::from)
                .collect())
        })
    }

    /// The last one is the one that counts; the others stay in the history.
    pub fn add_food_price(
        &self,
        food_id: &str,
        price: f64,
        per: PricePer,
        note: Option<String>,
        date: &str,
    ) -> Result<Vec<FoodPrice>, AppError> {
        self.require_food()?;
        self.food(|c| {
            repo::add_price(
                c,
                PriceInput {
                    food_id: food_id.to_string(),
                    price,
                    per,
                    currency: None,
                    source_note: note,
                    recorded_on: Some(date.to_string()),
                },
            )
        })?;
        self.list_food_prices(food_id)
    }
}

#[tauri::command(async)]
pub fn food_get_costs(state: State<'_, AppState>, date: String) -> Result<WeekCosts, AppError> {
    state.get_week_costs(&date)
}

#[tauri::command(async)]
pub fn food_list_prices(
    state: State<'_, AppState>,
    food_id: String,
) -> Result<Vec<FoodPrice>, AppError> {
    state.list_food_prices(&food_id)
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct NewPrice {
    pub food_id: String,
    pub price: f64,
    pub per: PricePer,
    pub note: Option<String>,
    /// Today for the user.
    pub date: String,
}

#[tauri::command(async)]
pub fn food_add_price(
    state: State<'_, AppState>,
    price: NewPrice,
) -> Result<Vec<FoodPrice>, AppError> {
    super::check_today(&price.date)?;
    state.add_food_price(
        &price.food_id,
        price.price,
        price.per,
        price.note,
        &price.date,
    )
}

/// The currency of the prices written from now on. The old ones keep theirs.
#[tauri::command(async)]
pub fn food_set_currency(state: State<'_, AppState>, currency: String) -> Result<String, AppError> {
    state.require_food()?;
    state.food(|c| repo::set_currency(c, &currency))
}

#[cfg(test)]
mod tests {
    use super::super::testing::{food_id, plan, ready, save, MONDAY, TUESDAY};
    use super::super::PlanDishInput;
    use super::*;

    fn price(s: &AppState, food: &str, price: f64) -> Vec<FoodPrice> {
        s.add_food_price(food, price, PricePer::Kg, Some("Mercado".into()), MONDAY)
            .unwrap()
    }

    #[test]
    fn a_missing_price_is_counted_and_never_a_zero() {
        let s = ready();
        let (oats, greens) = (food_id(&s, "rolled-oats"), food_id(&s, "broccoli-raw"));
        let d = save(&s, "Avena con brócoli", &[(&oats, 100.0), (&greens, 200.0)]).unwrap();
        let meal = s
            .plan_dish(PlanDishInput {
                date: TUESDAY.into(),
                slot: 1,
                dish_id: d.id.unwrap(),
                servings: Some(1.0),
                start_min: None,
                replace_id: None,
            })
            .unwrap();
        let none = s.get_week_costs(MONDAY).unwrap();
        assert_eq!(
            (none.meals.value, none.meals.priced, none.meals.total),
            (None, 0, 2)
        );
        assert_eq!(none.missing.len(), 2);
        // The same dish another time: more uses, the same foods without a price.
        assert_eq!((none.meals.missing, none.meals.total), (2, 2));
        let twice = s
            .plan_dish(PlanDishInput {
                date: TUESDAY.into(),
                slot: 2,
                dish_id: d.id.unwrap(),
                servings: Some(1.0),
                start_min: None,
                replace_id: None,
            })
            .unwrap();
        let w = s.get_week_costs(MONDAY).unwrap();
        assert_eq!((w.meals.missing, w.meals.total), (2, 4));
        s.remove_meal(twice.id).unwrap();

        price(&s, &greens, 8.0);
        let history = price(&s, &greens, 9.0);
        assert_eq!(
            history.iter().map(|p| p.price).collect::<Vec<_>>(),
            [9.0, 8.0]
        );
        let part = s.get_week_costs(MONDAY).unwrap();
        assert_eq!((part.meals.priced, part.meals.total), (1, 2));
        assert!(
            (part.meals.value.unwrap() - 1.8).abs() < 0.3,
            "{:?}",
            part.meals
        );
        assert_eq!(part.missing.len(), 1);
        assert_eq!(part.dishes[0].per_serving, None);

        price(&s, &oats, 2.0);
        let all = s.get_week_costs(MONDAY).unwrap();
        assert!(all.missing.is_empty());
        assert_eq!(all.dishes.len(), 1, "once, planned and own");
        assert!(all.dishes[0].per_serving.is_some() && all.dishes[0].per_10g_protein.is_some());
        assert_eq!(all.days.len(), 1);
        assert!(all.shopping.value.is_some());
        // Eaten, it is still part of what the week costs, and there is nothing left to buy.
        s.log_meal(meal.id).unwrap();
        let eaten = s.get_week_costs(MONDAY).unwrap();
        assert_eq!(eaten.meals, all.meals);
        assert_eq!(eaten.shopping.total, 0);
    }

    #[test]
    fn different_currencies_are_not_added_up() {
        let s = ready();
        let (oats, greens) = (food_id(&s, "rolled-oats"), food_id(&s, "broccoli-raw"));
        price(&s, &oats, 2.0);
        s.food(|c| repo::set_currency(c, "$")).unwrap();
        price(&s, &greens, 9.0);
        save(&s, "Mezcla", &[(&oats, 100.0), (&greens, 200.0)]).unwrap();
        let w = s.get_week_costs(MONDAY).unwrap();
        assert!(w.dishes[0].cost.mixed_currency && w.dishes[0].cost.value.is_none());
        assert_eq!(w.currency, "$");
        assert!(s
            .add_food_price(&oats, 0.0, PricePer::Kg, None, MONDAY)
            .is_err());
        assert!(s
            .add_food_price("nope", 1.0, PricePer::Kg, None, MONDAY)
            .is_err());
    }

    #[test]
    fn a_price_as_bought_does_not_apply_to_what_is_weighed_cooked() {
        let s = ready();
        let salmon = food_id(&s, "salmon-cooked");
        price(&s, &salmon, 20.0);
        plan(&s, MONDAY, 2, "salmon-teriyaki-plate", 1.0);
        let w = s.get_week_costs(MONDAY).unwrap();
        assert!(w.missing.iter().any(|f| f.id == salmon && f.has_price));
        assert!(w.missing.iter().any(|f| !f.has_price));
    }

    #[test]
    fn a_week_without_meals_costs_nothing_yet() {
        let s = ready();
        plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        let w = s.get_week_costs("2027-03-01").unwrap();
        assert_eq!((w.meals.total, w.days.len()), (0, 0));
        assert!(w.meals.value.is_none());
    }
}
