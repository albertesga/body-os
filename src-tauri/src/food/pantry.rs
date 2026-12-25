//! What there is at home. It is what the user says: the app only takes off what a planned meal
//! had when it is eaten, and every change stays in a history.

use body_os_food::db::preferences_repo::{self as prefs, PantryItem};
use body_os_food::db::shopping_repo as repo;
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use super::dishes::unit_of;
use super::foods::name_of;
use super::prep::{prepared, PreparedFood};
use super::{small, FoodUnit};
use crate::commands::AppState;
use crate::error::AppError;

/// Changes shown, the last ones first.
const MOVEMENTS: u32 = 40;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodAtHome {
    pub food_id: String,
    pub name: String,
    /// `null`: there is some, and nobody has said how much.
    pub quantity: Option<f64>,
    pub unit: FoodUnit,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum PantryChangeKind {
    Bought,
    Used,
    Adjusted,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct PantryChange {
    pub id: u32,
    pub name: String,
    pub kind: PantryChangeKind,
    /// Negative when it goes out.
    pub quantity: f64,
    pub unit: FoodUnit,
    /// UTC.
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct Pantry {
    pub items: Vec<FoodAtHome>,
    /// Cooked for several days and not finished yet.
    pub prepared: Vec<PreparedFood>,
    pub changes: Vec<PantryChange>,
}

fn pantry(conn: &Connection) -> EngineResult<Pantry> {
    let mut items = vec![];
    for i in prefs::list_pantry(conn)? {
        let name = prefs::food_facts(conn, &i.food_id)?.name;
        items.push(FoodAtHome {
            name: name_of(conn, &i.food_id, &name)?,
            unit: unit_of(conn, &i.food_id)?,
            quantity: i.quantity_g,
            note: i.note,
            food_id: i.food_id,
        });
    }
    items.sort_by_key(|i| i.name.to_lowercase());
    let mut changes = vec![];
    for m in repo::list_movements(conn, MOVEMENTS)? {
        changes.push(PantryChange {
            id: small(m.id)?,
            name: name_of(conn, &m.food_id, &m.food_name)?,
            kind: match m.kind.as_str() {
                "purchase" => PantryChangeKind::Bought,
                "use" => PantryChangeKind::Used,
                _ => PantryChangeKind::Adjusted,
            },
            quantity: m.delta_g,
            unit: unit_of(conn, &m.food_id)?,
            at: m.created_at,
        });
    }
    Ok(Pantry {
        items,
        prepared: prepared(conn)?,
        changes,
    })
}

impl AppState {
    pub fn get_pantry(&self) -> Result<Pantry, AppError> {
        self.require_food()?;
        self.food(|c| pantry(c))
    }

    /// Adds a food or changes how much there is, in g or ml.
    pub fn set_pantry(
        &self,
        food_id: String,
        quantity: Option<f64>,
        note: Option<String>,
    ) -> Result<Pantry, AppError> {
        self.require_food()?;
        self.food(|c| {
            if quantity.is_some_and(|q| q > 1_000_000.0) {
                return Err(EngineError::validation(
                    "quantity",
                    "La cantidad es demasiado grande.",
                ));
            }
            prefs::upsert_pantry(
                c,
                vec![PantryItem {
                    food_id,
                    quantity_g: quantity,
                    note,
                }],
            )?;
            pantry(c)
        })
    }

    /// `used`: it has been eaten. Otherwise it was a mistake or it was thrown away.
    pub fn remove_pantry(&self, food_id: &str, used: bool) -> Result<Pantry, AppError> {
        self.require_food()?;
        self.food(|c| {
            let item = prefs::list_pantry(c)?
                .into_iter()
                .find(|i| i.food_id == food_id);
            let Some(item) = item else {
                return Err(EngineError::validation(
                    "food_id",
                    "Eso ya no está en casa.",
                ));
            };
            match item.quantity_g {
                // Down to nothing: it leaves the list and the history says it.
                Some(q) => {
                    let kind = if used { "use" } else { "adjust" };
                    repo::move_pantry(c, food_id, -q, kind, None)?;
                }
                None => prefs::remove_pantry(c, &[food_id.to_string()])?,
            }
            pantry(c)
        })
    }
}

#[tauri::command(async)]
pub fn food_get_pantry(state: State<'_, AppState>) -> Result<Pantry, AppError> {
    state.get_pantry()
}

#[tauri::command(async)]
pub fn food_set_pantry(
    state: State<'_, AppState>,
    food_id: String,
    quantity: Option<f64>,
    note: Option<String>,
) -> Result<Pantry, AppError> {
    state.set_pantry(food_id, quantity, note)
}

#[tauri::command(async)]
pub fn food_remove_pantry(
    state: State<'_, AppState>,
    food_id: String,
    used: bool,
) -> Result<Pantry, AppError> {
    state.remove_pantry(&food_id, used)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{food_id, label, plan, ready, save, MONDAY, TUESDAY};
    use super::super::{LogWhat, PlanDishInput, PlannedMeal, ShoppingItem};
    use super::*;

    fn there_is(s: &AppState, id: &str) -> Option<f64> {
        s.get_pantry()
            .unwrap()
            .items
            .into_iter()
            .find(|i| i.food_id == id)
            .and_then(|i| i.quantity)
    }

    fn planned(s: &AppState, foods: &[(&str, f64)], slot: u32) -> PlannedMeal {
        let id = save(s, "Plato", foods).unwrap().id.unwrap();
        s.plan_dish(PlanDishInput {
            date: MONDAY.into(),
            slot,
            dish_id: id,
            servings: Some(1.0),
            start_min: None,
            replace_id: None,
        })
        .unwrap()
    }

    #[test]
    fn what_there_is_can_go_without_an_amount() {
        let s = ready();
        let oil = food_id(&s, "olive-oil");
        let p = s
            .set_pantry(oil.clone(), None, Some("Media".into()))
            .unwrap();
        assert_eq!((p.items.len(), p.items[0].quantity), (1, None));
        assert!(p.changes.is_empty());
        assert!(s.set_pantry(oil.clone(), Some(-1.0), None).is_err());
        assert!(s.set_pantry("nada".into(), None, None).is_err());
        // The list says it is there and takes nothing off.
        planned(&s, &[(&oil, 20.0)], 1);
        let line = s.get_shopping_list(MONDAY).unwrap().items[0].clone();
        let d = s.get_shopping_item(line.id).unwrap();
        assert!(d.home_unknown && d.home_amount.is_none());
        assert_eq!(d.to_buy, Some(20.0));
        assert!(line.home_unknown && !line.at_home);
        assert!(s.remove_pantry(&oil, true).unwrap().items.is_empty());
        assert!(s.remove_pantry(&oil, true).is_err());
    }

    #[test]
    fn eating_what_was_planned_takes_it_off_and_undoing_gives_it_back() {
        let s = ready();
        let (oats, broccoli) = (food_id(&s, "rolled-oats"), food_id(&s, "broccoli-raw"));
        s.set_pantry(oats.clone(), Some(500.0), None).unwrap();
        s.set_pantry(broccoli.clone(), Some(50.0), None).unwrap();
        let m = planned(&s, &[(&oats, 200.0), (&broccoli, 80.0)], 1);
        s.log_meal(m.id).unwrap();
        assert_eq!(there_is(&s, &oats), Some(300.0));
        // Never below zero: finished, it is no longer at home.
        let p = s.get_pantry().unwrap();
        assert!(p.items.iter().all(|i| i.food_id != broccoli));
        assert_eq!(p.changes[0].kind, PantryChangeKind::Used);
        s.undo_meal_log(m.id).unwrap();
        assert_eq!(there_is(&s, &oats), Some(500.0));
        assert_eq!(there_is(&s, &broccoli), Some(50.0));
        // Eaten again and then half of it: what counts is the last one.
        s.log_meal(m.id).unwrap();
        s.undo_meal_log(m.id).unwrap();
        assert_eq!(there_is(&s, &oats), Some(500.0));
    }

    #[test]
    fn what_is_weighed_cooked_or_outside_the_plan_takes_nothing_off() {
        let s = ready();
        let (rice, oats) = (food_id(&s, "white-rice-cooked"), food_id(&s, "rolled-oats"));
        s.set_pantry(rice.clone(), Some(900.0), None).unwrap();
        s.set_pantry(oats.clone(), Some(500.0), None).unwrap();
        let m = planned(&s, &[(&rice, 150.0)], 1);
        s.log_meal(m.id).unwrap();
        assert_eq!(there_is(&s, &rice), Some(900.0));
        let dish = save(&s, "Avena", &[(&oats, 100.0)]).unwrap().id.unwrap();
        s.log_food(
            super::super::FoodLogInput {
                what: LogWhat::Dish { dish_id: dish },
                date: MONDAY.into(),
                start_min: 600,
                estimated: false,
                servings: None,
                items: None,
                name: None,
                note: None,
            },
            body_os_domain::civil_date::CivilDate::parse(MONDAY).unwrap(),
        )
        .unwrap();
        assert_eq!(there_is(&s, &oats), Some(500.0));
    }

    #[test]
    fn the_shopping_goes_home_once() {
        let s = ready();
        let (oats, rice) = (food_id(&s, "rolled-oats"), food_id(&s, "white-rice-cooked"));
        s.set_pantry(oats.clone(), Some(100.0), None).unwrap();
        planned(&s, &[(&oats, 400.0), (&rice, 200.0)], 1);
        let list = s.get_shopping_list(MONDAY).unwrap();
        let line = |food: &str| {
            list.items
                .iter()
                .find(|i| s.get_shopping_item(i.id).unwrap().food_id.as_deref() == Some(food))
                .unwrap()
        };
        assert_eq!(line(&oats).home_amount, Some(100.0));
        assert_eq!(line(&oats).quantity, Some(300.0));
        // What the user fixes is bought as written.
        let fixed = s.fix_shopping_item(line(&oats).id, Some(1000.0)).unwrap();
        assert_eq!((fixed.to_buy, fixed.planned), (Some(1000.0), Some(400.0)));
        s.fix_shopping_item(line(&oats).id, None).unwrap();
        for i in &list.items {
            s.set_shopping_item(i.id, Some(true), None).unwrap();
        }
        let r = s.store_shopping(MONDAY).unwrap();
        assert_eq!((r.stored, r.skipped.len()), (1, 1), "{:?}", r.skipped);
        assert_eq!(there_is(&s, &oats), Some(400.0));
        assert!(r.list.items.iter().all(|i| i.done));
        assert_eq!(s.store_shopping(MONDAY).unwrap().stored, 0);
        assert_eq!(there_is(&s, &oats), Some(400.0));
        // Another meal with the same: only what is missing.
        planned(&s, &[(&oats, 50.0)], 2);
        let now = s.get_shopping_list(MONDAY).unwrap();
        let more = now.items.iter().find(|i| i.id == line(&oats).id).unwrap();
        assert!(!more.done);
        assert_eq!(more.quantity, Some(50.0));
    }

    /// The list of the week with one food, ticked and taken home.
    fn bought(s: &AppState) -> ShoppingItem {
        let list = s.get_shopping_list(MONDAY).unwrap();
        s.set_shopping_item(list.items[0].id, Some(true), None)
            .unwrap();
        let r = s.store_shopping(MONDAY).unwrap();
        assert_eq!((r.stored, r.skipped.len()), (1, 0));
        r.list.items[0].clone()
    }

    #[test]
    fn what_is_bought_when_it_is_not_known_how_much_there_is_stays_bought() {
        let s = ready();
        let oil = food_id(&s, "olive-oil");
        s.set_pantry(oil.clone(), None, Some("Media".into()))
            .unwrap();
        planned(&s, &[(&oil, 20.0)], 1);
        assert!(bought(&s).done);
        assert_eq!(s.store_shopping(MONDAY).unwrap().stored, 0, "only once");
        // There is more, but how much is still not known.
        let p = s.get_pantry().unwrap();
        assert_eq!(p.items[0].quantity, None);
        assert_eq!(p.items[0].note.as_deref(), Some("Media"));
        assert_eq!(p.changes[0].quantity, 20.0);
        // Another meal with it: what is missing is pending again and can be bought.
        planned(&s, &[(&oil, 30.0)], 2);
        let more = s.get_shopping_list(MONDAY).unwrap().items[0].clone();
        assert!(!more.done);
        assert_eq!(more.quantity, Some(30.0));
        assert!(bought(&s).done);
    }

    #[test]
    fn buying_what_was_fixed_does_not_ask_for_it_again() {
        let s = ready();
        let oats = food_id(&s, "rolled-oats");
        planned(&s, &[(&oats, 400.0)], 1);
        let id = s.get_shopping_list(MONDAY).unwrap().items[0].id;
        s.fix_shopping_item(id, Some(1000.0)).unwrap();
        let line = bought(&s);
        assert!(line.done && line.at_home);
        assert_eq!(there_is(&s, &oats), Some(1000.0));
        assert_eq!(s.get_shopping_item(id).unwrap().fixed, None);
    }

    /// The meals already planned keep the food as it was before correcting it.
    #[test]
    fn what_is_at_home_counts_after_correcting_the_food() {
        let s = ready();
        let oats = food_id(&s, "rolled-oats");
        s.set_pantry(oats.clone(), Some(100.0), None).unwrap();
        let meal = planned(&s, &[(&oats, 400.0)], 1);
        let mut fixed = label("Avena mía", &[("protein", 12.0)]);
        fixed.state = s.get_food_sheet(&oats).unwrap().food.state;
        let new = s.save_own_food(fixed, Some(&oats)).unwrap().food.id;
        assert_eq!(there_is(&s, &new), Some(100.0));
        let line = s.get_shopping_list(MONDAY).unwrap().items[0].clone();
        assert_eq!(
            (line.home_amount, line.quantity),
            (Some(100.0), Some(300.0))
        );
        assert!(bought(&s).done);
        assert_eq!(there_is(&s, &new), Some(400.0));
        s.log_meal(meal.id).unwrap();
        assert!(s.get_pantry().unwrap().items.is_empty());
        // And with nothing at home, it goes in with its name of today.
        planned(&s, &[(&oats, 50.0)], 2);
        bought(&s);
        assert_eq!(there_is(&s, &new), Some(50.0));
    }

    #[test]
    fn a_line_opens_with_its_meals_and_keeps_what_is_fixed() {
        let s = ready();
        plan(&s, TUESDAY, 1, "lentil-stew", 1.0);
        let list = s.get_shopping_list(MONDAY).unwrap();
        let i = &list.items[0];
        let d = s.get_shopping_item(i.id).unwrap();
        assert_eq!(d.uses.len(), 1);
        assert_eq!(d.uses[0].date, TUESDAY);
        let planned = d.planned.unwrap();
        let fixed = s.fix_shopping_item(i.id, Some(1000.0)).unwrap();
        assert_eq!((fixed.fixed, fixed.planned), (Some(1000.0), Some(planned)));
        plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        s.get_shopping_list(MONDAY).unwrap();
        let after = s.get_shopping_item(i.id).unwrap();
        assert_eq!(after.fixed, Some(1000.0));
        assert!((after.planned.unwrap() - 2.0 * planned).abs() < 0.01 * planned);
        let back = s.fix_shopping_item(i.id, None).unwrap();
        assert_eq!(back.to_buy, back.planned);
        assert!(s.fix_shopping_item(i.id, Some(-1.0)).is_err());
        // Its section, for this list and the ones to come.
        use body_os_food::domain::shopping::ShoppingGroup;
        let other = s.set_shopping_section(i.id, ShoppingGroup::Other).unwrap();
        assert_eq!(other.group, ShoppingGroup::Other);
        s.set_shopping_item(i.id, None, Some(true)).unwrap();
        let without = s.get_shopping_list(MONDAY).unwrap();
        assert_eq!(without.removed.len(), 1);
        s.set_shopping_item(i.id, None, Some(false)).unwrap();
        assert!(s.get_shopping_list(MONDAY).unwrap().removed.is_empty());
        let csv = s.get_shopping_csv(MONDAY).unwrap();
        assert!(csv.starts_with("sección,producto,cantidad,unidad,marcado\r\n"));
        assert_eq!(csv.lines().count(), without.items.len() + 2);
    }
}
