//! The shopping of a week: one list that follows the pending meals and keeps what the user
//! ticked, removed and added.

use body_os_domain::civil_date::CivilDate;
use body_os_food::db::shopping_repo::{self, ItemStatus, ItemView, ManualItemInput};
use body_os_food::domain::shopping::{Measure, ShoppingGroup};
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use super::id32;
use crate::commands::AppState;
use crate::error::AppError;

/// Why a quantity is not simply what to put in the basket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ShoppingNote {
    /// Weight once cooked: rice, pasta and pulses weigh much less dry.
    Cooked,
    /// What is eaten, without peel or bones.
    Edible,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ShoppingItem {
    pub id: u32,
    pub name: String,
    /// The food the amount was calculated with.
    pub detail: Option<String>,
    pub group: ShoppingGroup,
    /// Still to buy; `null` when it is unknown.
    pub quantity: Option<f64>,
    pub unit: String,
    pub note: Option<ShoppingNote>,
    pub done: bool,
    /// Already at home according to the pantry of Food OS.
    pub at_home: bool,
    /// Added by the user.
    pub own: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ShoppingWeek {
    /// Monday, `YYYY-MM-DD`.
    pub week_start: String,
    /// `false` when the week has no pending meals: what is left are the things the user added.
    pub has_meals: bool,
    /// By section of the shop.
    pub items: Vec<ShoppingItem>,
}

/// Lines worth showing: not removed, and still in some meal or added by the user.
fn visible(i: &ItemView) -> bool {
    !i.removed && (i.uses > 0 || i.origin == "manual")
}

fn at_home(i: &ItemView) -> bool {
    i.status == ItemStatus::Available || (i.remaining.to_buy == Some(0.0) && !i.checked)
}

fn item(i: ItemView) -> Result<ShoppingItem, AppError> {
    let at_home = at_home(&i);
    Ok(ShoppingItem {
        id: id32(i.id)?,
        done: i.checked || i.status != ItemStatus::Need || at_home,
        at_home,
        own: i.origin == "manual",
        detail: i.short_name.as_ref().map(|_| i.label.clone()),
        name: i.short_name.unwrap_or(i.label),
        group: i.group,
        quantity: i.display_qty,
        unit: i.display_unit,
        note: match i.measure {
            Measure::CookedEdible => Some(ShoppingNote::Cooked),
            Measure::RawEdible => Some(ShoppingNote::Edible),
            _ => None,
        },
    })
}

/// Spanish decimals, without more precision than the amount has.
fn amount(quantity: f64, unit: &str) -> String {
    let n = if quantity >= 10.0 || quantity.fract().abs() < 0.05 {
        format!("{quantity:.0}")
    } else {
        format!("{quantity:.1}").replace('.', ",")
    };
    if unit.is_empty() {
        n
    } else {
        format!("{n} {unit}")
    }
}

fn text(week: &ShoppingWeek) -> String {
    let mut out = String::from("Lista de la compra\n");
    for g in ShoppingGroup::ALL {
        let lines: Vec<&ShoppingItem> = week
            .items
            .iter()
            .filter(|i| i.group == g && !i.done)
            .collect();
        if lines.is_empty() {
            continue;
        }
        out.push_str(&format!("\n{}\n", g.label_es()));
        for i in lines {
            out.push_str(&format!("- {}", i.name));
            if let Some(q) = i.quantity {
                out.push_str(&format!(", {}", amount(q, &i.unit)));
                if i.note == Some(ShoppingNote::Cooked) {
                    out.push_str(" ya cocinado");
                }
            }
            out.push('\n');
        }
    }
    out
}

fn week_of(date: &str) -> Result<String, AppError> {
    Ok(CivilDate::parse_field(date, "date")?
        .week_start()
        .to_string())
}

fn own_line(conn: &Connection, id: i64) -> EngineResult<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM shopping_list_item WHERE id = ?1)",
        [id],
        |r| r.get(0),
    )?)
}

impl AppState {
    pub fn get_shopping_list(&self, date: &str) -> Result<ShoppingWeek, AppError> {
        self.require_food()?;
        let week_start = week_of(date)?;
        let (list, has_meals) = self.food(|c| {
            let list = match shopping_repo::week_list(c, &week_start)? {
                Some(id) => Some(shopping_repo::get_list(c, id)?),
                None => None,
            };
            Ok((list, shopping_repo::has_pending_meals(c, &week_start)?))
        })?;
        Ok(ShoppingWeek {
            week_start,
            has_meals,
            items: list
                .map_or_else(Vec::new, |l| l.items)
                .into_iter()
                .filter(visible)
                .map(item)
                .collect::<Result<_, _>>()?,
        })
    }

    pub fn set_shopping_item(
        &self,
        id: u32,
        checked: Option<bool>,
        removed: Option<bool>,
    ) -> Result<(), AppError> {
        self.require_food()?;
        let id = i64::from(id);
        self.food(|c| {
            if !own_line(c, id)? {
                return Err(EngineError::validation("id", "Eso ya no está en la lista."));
            }
            if let Some(x) = checked {
                shopping_repo::set_item_checked(c, id, x)?;
            }
            if let Some(x) = removed {
                shopping_repo::set_item_removed(c, id, x)?;
            }
            Ok(())
        })
    }

    pub fn add_shopping_item(&self, date: &str, name: String) -> Result<ShoppingWeek, AppError> {
        self.require_food()?;
        let week_start = week_of(date)?;
        self.food(|c| {
            let list = shopping_repo::week_list(c, &week_start)?.ok_or_else(|| {
                EngineError::validation(
                    "date",
                    "Esa semana todavía no tiene lista: crea antes sus comidas.",
                )
            })?;
            shopping_repo::add_manual_item(
                c,
                list,
                ManualItemInput {
                    food_id: None,
                    label: Some(name),
                    qty: None,
                    measure: None,
                    free_unit: None,
                    group: Some(ShoppingGroup::Other),
                },
            )
        })?;
        self.get_shopping_list(date)
    }

    /// What is left to buy, by section, to paste it anywhere.
    pub fn get_shopping_text(&self, date: &str) -> Result<String, AppError> {
        Ok(text(&self.get_shopping_list(date)?))
    }
}

#[tauri::command(async)]
pub fn get_shopping_list(
    state: State<'_, AppState>,
    date: String,
) -> Result<ShoppingWeek, AppError> {
    state.get_shopping_list(&date)
}

#[tauri::command(async)]
pub fn set_shopping_item(
    state: State<'_, AppState>,
    id: u32,
    checked: Option<bool>,
    removed: Option<bool>,
) -> Result<(), AppError> {
    state.set_shopping_item(id, checked, removed)
}

#[tauri::command(async)]
pub fn add_shopping_item(
    state: State<'_, AppState>,
    date: String,
    name: String,
) -> Result<ShoppingWeek, AppError> {
    state.add_shopping_item(&date, name)
}

#[tauri::command(async)]
pub fn get_shopping_text(state: State<'_, AppState>, date: String) -> Result<String, AppError> {
    state.get_shopping_text(&date)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{plan, ready, MONDAY, TUESDAY};
    use super::*;

    fn line<'a>(w: &'a ShoppingWeek, name: &str) -> &'a ShoppingItem {
        w.items
            .iter()
            .find(|i| i.name.to_lowercase().contains(name))
            .unwrap_or_else(|| panic!("{name}: {:?}", w.items))
    }

    #[test]
    fn the_list_adds_up_the_week_and_keeps_what_was_ticked() {
        let s = ready();
        let empty = s.get_shopping_list(TUESDAY).unwrap();
        assert_eq!(empty.week_start, MONDAY);
        assert!(!empty.has_meals && empty.items.is_empty());
        assert!(s.add_shopping_item(MONDAY, "Café".into()).is_err());

        plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        let one = s.get_shopping_list(MONDAY).unwrap();
        let lentils = line(&one, "lentejas").clone();
        s.set_shopping_item(lentils.id, Some(true), None).unwrap();
        let onion = line(&one, "cebolla").clone();
        s.set_shopping_item(onion.id, None, Some(true)).unwrap();
        let w = s.add_shopping_item(MONDAY, " Café ".into()).unwrap();
        assert!(line(&w, "café").own);

        // Another day with the same recipe: twice as much, once in the list.
        let second = plan(&s, TUESDAY, 1, "lentil-stew", 1.0);
        let w = s.get_shopping_list(MONDAY).unwrap();
        let now = line(&w, "lentejas");
        assert_eq!(now.id, lentils.id);
        assert!(now.done);
        assert!((now.quantity.unwrap() - 2.0 * lentils.quantity.unwrap()).abs() < 1e-6);
        assert!(
            w.items.iter().all(|i| i.id != onion.id),
            "removed stays out"
        );
        assert_eq!(line(&w, "café").group, ShoppingGroup::Other);

        // Without that meal it goes back.
        s.remove_meal(second.id).unwrap();
        let w = s.get_shopping_list(MONDAY).unwrap();
        assert!((line(&w, "lentejas").quantity.unwrap() - lentils.quantity.unwrap()).abs() < 1e-6);
        assert!(s.set_shopping_item(9999, Some(true), None).is_err());
    }

    #[test]
    fn a_recipe_that_leaves_the_week_takes_its_lines_with_it() {
        let s = ready();
        plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        let salmon = plan(&s, MONDAY, 2, "salmon-teriyaki-plate", 1.0);
        let w = s.get_shopping_list(MONDAY).unwrap();
        let id = line(&w, "salmón").id;
        s.remove_meal(salmon.id).unwrap();
        let w = s.get_shopping_list(MONDAY).unwrap();
        assert!(w.items.iter().all(|i| i.id != id));
    }

    /// The list was already open when the last pending meal stopped being one.
    #[test]
    fn a_week_without_pending_meals_says_so_and_keeps_what_the_user_added() {
        let s = ready();
        let m = plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        assert!(s.get_shopping_list(MONDAY).unwrap().has_meals);
        s.log_meal(m.id).unwrap();
        let w = s.get_shopping_list(MONDAY).unwrap();
        assert!(!w.has_meals && w.items.is_empty(), "{:?}", w.items);
        s.undo_meal_log(m.id).unwrap();
        s.add_shopping_item(MONDAY, "Café".into()).unwrap();
        s.update_meal(m.id, None, Some(true)).unwrap();
        let w = s.get_shopping_list(MONDAY).unwrap();
        assert!(!w.has_meals);
        assert_eq!(w.items.len(), 1);
        assert!(line(&w, "café").own);
    }

    #[test]
    fn the_text_has_only_what_is_left_to_buy() {
        let s = ready();
        plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        let w = s.add_shopping_item(MONDAY, "Servilletas".into()).unwrap();
        let lentils = line(&w, "lentejas").clone();
        s.set_shopping_item(lentils.id, Some(true), None).unwrap();
        let t = s.get_shopping_text(MONDAY).unwrap();
        assert!(t.starts_with("Lista de la compra\n\nVerduras\n"), "{t}");
        assert!(
            t.contains("\nOtros\n") && t.contains("- Servilletas\n"),
            "{t}"
        );
        assert!(!t.contains(&lentils.name), "{t}");
    }

    #[test]
    fn amounts_are_written_in_spanish() {
        assert_eq!(amount(449.6, "g"), "450 g");
        assert_eq!(amount(2.25, "kg"), "2,2 kg");
        assert_eq!(amount(3.0, ""), "3");
    }
}
