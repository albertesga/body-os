//! The shopping of a week: one list that follows the pending meals and keeps what the user
//! ticked, removed and added.

use body_os_domain::civil_date::CivilDate;
use body_os_food::db::shopping_repo::{self, ItemStatus, ItemView, ManualItemInput};
use body_os_food::domain::shopping::{export, Measure, ShoppingGroup};
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::costs::FoodPrice;
use super::id32;
use crate::commands::AppState;
use crate::error::AppError;
use crate::files;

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
    /// What has been taken off for being at home, in g or ml.
    pub home_amount: Option<f64>,
    /// It is at home without saying how much, or it cannot be compared: nothing is taken off.
    pub home_unknown: bool,
    /// The user fixed the amount: it is bought as written, whatever there is at home.
    pub fixed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct RemovedItem {
    pub id: u32,
    pub name: String,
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
    /// Taken off by the user, to bring them back.
    pub removed: Vec<RemovedItem>,
}

/// A meal a line is for.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct ShoppingUse {
    pub date: String,
    pub slot_name: String,
    pub meal_name: String,
    /// In the unit of the line.
    pub amount: f64,
}

/// A line opened. Amounts in g or ml, whatever the list shows.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct ShoppingDetail {
    pub id: u32,
    pub food_id: Option<String>,
    pub name: String,
    pub detail: Option<String>,
    pub group: ShoppingGroup,
    pub unit: String,
    pub note: Option<ShoppingNote>,
    pub own: bool,
    /// What the meals ask for; `null` when they do not say.
    pub planned: Option<f64>,
    /// What the user fixed instead.
    pub fixed: Option<f64>,
    pub home_amount: Option<f64>,
    /// It is at home but there is no way to know how much of the line it covers.
    pub home_unknown: bool,
    pub to_buy: Option<f64>,
    pub uses: Vec<ShoppingUse>,
    pub price: Option<FoodPrice>,
    /// Of what is left to buy, with the price of the user.
    pub cost: Option<f64>,
    pub currency: String,
}

/// What has gone from the list to the pantry.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct StoredShopping {
    pub stored: u32,
    /// Ticked and not added: weighed already cooked, or without an amount.
    pub skipped: Vec<String>,
    pub list: ShoppingWeek,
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
    // Bought once and now more is needed: it is pending again.
    let more = i.remaining.to_buy.is_some_and(|q| q > 0.0);
    Ok(ShoppingItem {
        id: id32(i.id)?,
        done: i.checked || at_home || (i.status != ItemStatus::Need && !more),
        at_home,
        own: i.origin == "manual",
        detail: i.short_name.as_ref().map(|_| i.label.clone()),
        name: i.short_name.unwrap_or(i.label),
        group: i.group,
        quantity: i.display_qty,
        unit: i.display_unit,
        note: note(i.measure),
        home_amount: Some(i.remaining.from_pantry).filter(|q| *q > 0.0),
        home_unknown: i.remaining.pantry_not_applied && !at_home,
        fixed: i.manual_qty.is_some() && i.food_id.is_some(),
    })
}

fn note(measure: Measure) -> Option<ShoppingNote> {
    match measure {
        Measure::CookedEdible => Some(ShoppingNote::Cooked),
        Measure::RawEdible => Some(ShoppingNote::Edible),
        _ => None,
    }
}

fn opened(i: ItemView, currency: String) -> Result<ShoppingDetail, AppError> {
    Ok(ShoppingDetail {
        id: id32(i.id)?,
        own: i.origin == "manual",
        detail: i.short_name.as_ref().map(|_| i.label.clone()),
        name: i.short_name.unwrap_or(i.label),
        food_id: i.food_id,
        group: i.group,
        unit: i
            .free_unit
            .unwrap_or_else(|| i.measure.base_unit().to_string()),
        note: note(i.measure),
        planned: i.required_qty,
        fixed: i.manual_qty,
        home_amount: Some(i.remaining.from_pantry).filter(|q| *q > 0.0),
        home_unknown: i.remaining.pantry_not_applied,
        to_buy: i.remaining.to_buy,
        uses: i
            .use_details
            .into_iter()
            .map(|u| ShoppingUse {
                date: u.origin.date,
                slot_name: u.origin.slot_name,
                meal_name: u.origin.meal_name,
                amount: u.qty,
            })
            .collect(),
        price: i.price.map(FoodPrice::from),
        cost: i.cost,
        currency,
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

fn csv(week: &ShoppingWeek) -> String {
    let mut out = String::from("sección,producto,cantidad,unidad,marcado\r\n");
    for g in ShoppingGroup::ALL {
        for i in week.items.iter().filter(|i| i.group == g) {
            // With a point, as the other files of the app.
            let quantity = i.quantity.map_or_else(String::new, |q| {
                format!("{q:.1}").trim_end_matches(".0").to_string()
            });
            let row = [
                g.label_es().to_string(),
                export::csv_text(&i.name),
                quantity,
                export::csv_text(&i.unit),
                if i.done { "sí" } else { "no" }.to_string(),
            ];
            out.push_str(&row.map(|x| export::csv_field(&x)).join(","));
            out.push_str("\r\n");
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
        let items = list.map_or_else(Vec::new, |l| l.items);
        Ok(ShoppingWeek {
            week_start,
            has_meals,
            removed: items
                .iter()
                .filter(|i| i.removed && (i.uses > 0 || i.origin == "manual"))
                .map(|i| {
                    Ok(RemovedItem {
                        id: id32(i.id)?,
                        name: i.short_name.clone().unwrap_or_else(|| i.label.clone()),
                    })
                })
                .collect::<Result<_, AppError>>()?,
            items: items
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

    fn shopping_detail(c: &Connection, id: i64) -> EngineResult<(ItemView, String)> {
        let list = shopping_repo::get_list(c, shopping_repo::item_list(c, id)?)?;
        let item = list.items.into_iter().find(|i| i.id == id);
        item.map(|i| (i, list.currency))
            .ok_or_else(|| EngineError::validation("id", "Eso ya no está en la lista."))
    }

    pub fn get_shopping_item(&self, id: u32) -> Result<ShoppingDetail, AppError> {
        self.require_food()?;
        let (item, currency) = self.food(|c| Self::shopping_detail(c, id.into()))?;
        opened(item, currency)
    }

    /// Another amount, in the unit of the detail; `null` goes back to the one of the meals.
    pub fn fix_shopping_item(
        &self,
        id: u32,
        quantity: Option<f64>,
    ) -> Result<ShoppingDetail, AppError> {
        self.require_food()?;
        self.food(|c| shopping_repo::set_item_qty(c, id.into(), quantity))?;
        self.get_shopping_item(id)
    }

    pub fn set_shopping_section(
        &self,
        id: u32,
        group: ShoppingGroup,
    ) -> Result<ShoppingDetail, AppError> {
        self.require_food()?;
        self.food(|c| shopping_repo::set_item_group(c, id.into(), group))?;
        self.get_shopping_item(id)
    }

    /// What is ticked goes to the pantry. Pressed twice, it is only added once.
    pub fn store_shopping(&self, date: &str) -> Result<StoredShopping, AppError> {
        self.require_food()?;
        let week_start = week_of(date)?;
        let r = self.food(|c| match shopping_repo::week_list(c, &week_start)? {
            Some(id) => shopping_repo::store_checked(c, id),
            None => Ok(Default::default()),
        })?;
        Ok(StoredShopping {
            stored: r.stored as u32,
            skipped: r.skipped,
            list: self.get_shopping_list(date)?,
        })
    }

    /// The whole list for a spreadsheet: section, product, amount and whether it is ticked.
    pub fn get_shopping_csv(&self, date: &str) -> Result<String, AppError> {
        Ok(csv(&self.get_shopping_list(date)?))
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
pub fn food_get_shopping_item(
    state: State<'_, AppState>,
    id: u32,
) -> Result<ShoppingDetail, AppError> {
    state.get_shopping_item(id)
}

#[tauri::command(async)]
pub fn food_fix_shopping_item(
    state: State<'_, AppState>,
    id: u32,
    quantity: Option<f64>,
) -> Result<ShoppingDetail, AppError> {
    state.fix_shopping_item(id, quantity)
}

#[tauri::command(async)]
pub fn food_set_shopping_section(
    state: State<'_, AppState>,
    id: u32,
    group: ShoppingGroup,
) -> Result<ShoppingDetail, AppError> {
    state.set_shopping_section(id, group)
}

#[tauri::command(async)]
pub fn food_store_shopping(
    state: State<'_, AppState>,
    date: String,
) -> Result<StoredShopping, AppError> {
    state.store_shopping(&date)
}

/// Kinds of file the list is saved in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum ShoppingFile {
    Text,
    Csv,
}

/// Name of the file, or `null` if the user closed the dialog.
#[tauri::command(async)]
pub fn food_save_shopping_list(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    date: String,
    format: ShoppingFile,
) -> Result<Option<String>, AppError> {
    let (text, kind, extension) = match format {
        ShoppingFile::Text => (state.get_shopping_text(&date)?, "Texto", "txt"),
        ShoppingFile::Csv => (state.get_shopping_csv(&date)?, "CSV", "csv"),
    };
    let name = format!("compra-{}.{extension}", week_of(&date)?);
    let path = files::ask_save(&window, "Guardar la lista", kind, &name, extension)?;
    path.map(|p| files::save(&p, text.as_bytes())).transpose()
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
