//! Foods: search, one sheet with everything about each one, and the ones the user writes from a
//! label or corrects. A value the source does not give is never shown as a zero.

use body_os_food::db::foods_repo::{self, CustomFoodInput, FoodDetail, NutrientInput};
use body_os_food::db::preferences_repo::{
    self as prefs, ListFilter, PreferenceFoodView, PreferenceSearch, RestrictionReview,
};
use body_os_food::db::shopping_repo::{self, PriceInput};
use body_os_food::domain::composition::label::{energy_from_macros, energy_mismatch, LabelMacros};
use body_os_food::domain::composition::text::{normalize, tokens};
use body_os_food::domain::composition::{Basis, FoodKind, Portion, PreparationState, ValueStatus};
use body_os_food::domain::foods::{Allergen, BlockKind, Origin, PreferenceLevel};
use body_os_food::domain::preferences::substitution::UserAttributes;
use body_os_food::domain::preferences::{DataStatus, PreferenceRule, RuleScope, Verdict};
use body_os_food::domain::shopping::PantryStock;
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::costs::FoodPrice;
use super::FoodUnit;
use crate::commands::AppState;
use crate::error::AppError;

const PAGE: u32 = 40;
/// What is at home, all at once.
const MAX_HOME: u32 = 200;

/// Short name of a food (the one of the recipes or of its concept), or the one of its record.
pub(super) fn name_of(conn: &Connection, id: &str, record: &str) -> EngineResult<String> {
    Ok(shopping_repo::short_name(conn, id)?
        .0
        .unwrap_or_else(|| record.to_string()))
}

/// Who gives the values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum FoodOriginKind {
    /// An official table included in the app.
    Included,
    /// Written or corrected by the user.
    Own,
    /// From a file the user imported.
    File,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodHit {
    pub id: String,
    /// Full name of its record.
    pub name: String,
    pub brand: Option<String>,
    pub state: PreparationState,
    /// The values are per 100 of this.
    pub unit: FoodUnit,
    pub energy_kcal: Option<f64>,
    pub protein_g: Option<f64>,
    pub source: FoodOriginKind,
    pub level: PreferenceLevel,
    pub at_home: bool,
    /// Why the user does not eat it; `null` when it can be used.
    pub blocked: Option<String>,
    /// Its allergens have to be confirmed before using it.
    pub needs_review: bool,
}

impl FoodHit {
    pub(super) fn of(v: PreferenceFoodView) -> Self {
        let f = v.food;
        Self {
            source: if f.kind == FoodKind::Custom {
                FoodOriginKind::Own
            } else if f.source_id.starts_with("usda-") {
                FoodOriginKind::Included
            } else {
                FoodOriginKind::File
            },
            blocked: v.verdict.blocks.first().map(|b| b.message.clone()),
            needs_review: only_unconfirmed(&v.verdict),
            level: v.verdict.level,
            at_home: v.verdict.in_pantry,
            id: f.id,
            name: f.name,
            brand: f.brand,
            state: f.preparation_state,
            unit: f.basis.into(),
            energy_kcal: f.energy_kcal,
            protein_g: f.protein,
        }
    }
}

/// Nothing forbids it: it only lacks the word of the user.
fn only_unconfirmed(v: &Verdict) -> bool {
    !v.blocks.is_empty() && v.blocks.iter().all(|b| b.kind == BlockKind::UnverifiedData)
}

pub(super) fn hit(conn: &Connection, id: &str) -> EngineResult<FoodHit> {
    prefs::verdicts(conn, &[id.to_string()])?
        .into_iter()
        .next()
        .map(FoodHit::of)
        .ok_or_else(|| EngineError::validation("foodId", "Alimento no encontrado."))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum FoodFilter {
    /// The ones written or corrected by the user.
    Own,
    AtHome,
    /// The ones they love.
    Favorites,
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodSearch {
    pub text: String,
    pub filter: Option<FoodFilter>,
    /// One of `food_list_food_groups`.
    pub group_id: Option<String>,
    /// Foods to skip: the ones already on screen.
    pub offset: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodPage {
    pub foods: Vec<FoodHit>,
    pub has_more: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodGroup {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodNutrient {
    pub code: String,
    pub name: String,
    pub unit: String,
    /// `null` when the source does not give it: never a zero.
    pub value: Option<f64>,
    /// So little that the source gives no figure.
    pub trace: bool,
    /// Worked out from another value of the food (salt from sodium).
    pub calculated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodLink {
    pub id: String,
    pub name: String,
}

/// Everything about one food in one place.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodSheet {
    pub food: FoodHit,
    pub group: Option<String>,
    pub source_name: String,
    pub source_url: Option<String>,
    pub license: String,
    pub nutrients: Vec<FoodNutrient>,
    pub portions: Vec<Portion>,
    pub note: Option<String>,
    /// How much of it is at home, in the unit of the food; `null` when it is not known.
    pub home_amount: Option<f64>,
    /// What the user wrote about it: open, in the freezer…
    pub home_note: Option<String>,
    pub prep_minutes: Option<u32>,
    pub price: Option<FoodPrice>,
    pub origin: Option<Origin>,
    pub allergens: Vec<Allergen>,
    /// `false`: nobody has checked its allergens yet.
    pub allergens_known: bool,
    /// The food it corrects, which stays as it was.
    pub corrects: Option<FoodLink>,
    pub corrected_by: Option<FoodLink>,
}

fn link(f: Option<foods_repo::FoodRef>) -> Option<FoodLink> {
    f.map(|f| FoodLink {
        id: f.id,
        name: f.name,
    })
}

pub(super) fn sheet(conn: &Connection, id: &str) -> EngineResult<FoodSheet> {
    let d = foods_repo::get_food(conn, id)?;
    if d.summary.kind == FoodKind::Concept {
        return Err(EngineError::validation("id", "Alimento no encontrado."));
    }
    let facts = prefs::food_facts(conn, id)?;
    let (stock, row) = shopping_repo::pantry_stock(conn, id)?;
    let home = match stock {
        PantryStock::Quantity(q) => Some(q),
        _ => None,
    };
    let home_note = match row {
        Some(row) => prefs::list_pantry(conn)?
            .into_iter()
            .find(|p| p.food_id == row)
            .and_then(|p| p.note),
        None => None,
    };
    // A correction is still of the kind of the food it corrects.
    let mut group = d.summary.food_group;
    if let (None, Some(o)) = (&group, &d.derived_from) {
        group = foods_repo::get_food(conn, &o.id)?.summary.food_group;
    }
    Ok(FoodSheet {
        food: hit(conn, id)?,
        group,
        source_name: d.source.name,
        source_url: d.source.homepage,
        license: d.source.license,
        nutrients: d
            .nutrients
            .into_iter()
            .map(|n| FoodNutrient {
                trace: matches!(
                    n.status,
                    Some(ValueStatus::Trace | ValueStatus::BelowDetection)
                ),
                calculated: n.status == Some(ValueStatus::Calculated),
                code: n.code,
                name: n.name,
                unit: n.unit,
                value: n.value,
            })
            .collect(),
        portions: d.portions,
        note: d.notes,
        home_amount: home,
        home_note,
        prep_minutes: prefs::get_attributes(conn, id)?.prep_minutes,
        price: shopping_repo::current_price(conn, id)?.map(FoodPrice::from),
        origin: facts.origin,
        allergens: facts.allergens,
        allergens_known: facts.data_status != DataStatus::Unverified,
        corrects: link(d.derived_from),
        corrected_by: link(d.superseded_by),
    })
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct OwnNutrient {
    /// Code of the nutrient, as in the sheet of a food.
    pub code: String,
    /// `null` when the label does not say it.
    pub value: Option<f64>,
}

/// A food written from its label. What is left out is unknown, not a zero.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct OwnFoodInput {
    pub name: String,
    pub brand: Option<String>,
    pub state: PreparationState,
    pub unit: FoodUnit,
    /// Size of the serving the values are for; `null` when they are per 100.
    pub serving_size: Option<f64>,
    pub nutrients: Vec<OwnNutrient>,
    pub note: Option<String>,
}

/// What does not add up in a label. It warns and does not stop it from being saved.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct LabelCheck {
    /// Energy of the macronutrients that were written; `null` when one is missing.
    pub energy_from_macros: Option<f64>,
    pub warnings: Vec<String>,
}

fn value(n: &[OwnNutrient], code: &str) -> Option<f64> {
    n.iter().find(|x| x.code == code).and_then(|x| x.value)
}

fn check(input: &OwnFoodInput) -> LabelCheck {
    let n = &input.nutrients;
    let fiber = value(n, "fiber").unwrap_or(0.0);
    // The total of some tables includes the fiber; a label of the EU does not.
    let carbohydrate = value(n, "carbohydrate_label")
        .or_else(|| value(n, "carbohydrate_available"))
        .or_else(|| value(n, "carbohydrate_total").map(|c| (c - fiber).max(0.0)));
    let macros = match (value(n, "protein"), carbohydrate, value(n, "fat_total")) {
        (Some(protein), Some(carbohydrate), Some(fat)) => Some(energy_from_macros(LabelMacros {
            protein,
            carbohydrate,
            fat,
            fiber,
            alcohol: value(n, "alcohol").unwrap_or(0.0),
        })),
        _ => None,
    };
    // Even without the rest, the energy cannot be lower than the one of what was written.
    let known = energy_from_macros(LabelMacros {
        protein: value(n, "protein").unwrap_or(0.0),
        carbohydrate: carbohydrate.unwrap_or(0.0),
        fat: value(n, "fat_total").unwrap_or(0.0),
        fiber,
        alcohol: value(n, "alcohol").unwrap_or(0.0),
    });
    let mut warnings = vec![];
    if let Some(e) = value(n, "energy_kcal") {
        let wrong = match macros {
            Some(m) => energy_mismatch(e, m),
            None => known > e && energy_mismatch(e, known),
        };
        if wrong {
            warnings.push(format!(
                "La energía no cuadra: {e:.0} kcal escritas y {known:.0} kcal según proteína, hidratos y grasa. Repasa la etiqueta."
            ));
        }
    }
    let over = |part: &str, whole: Option<f64>| matches!((value(n, part), whole), (Some(p), Some(w)) if p > w);
    if over("sugars", carbohydrate) {
        warnings.push("Hay más azúcares que hidratos de carbono.".into());
    }
    if over("fat_saturated", value(n, "fat_total")) {
        warnings.push("Hay más grasa saturada que grasa.".into());
    }
    LabelCheck {
        energy_from_macros: macros,
        warnings,
    }
}

fn basis(u: FoodUnit) -> Basis {
    match u {
        FoodUnit::G => Basis::Per100g,
        FoodUnit::Ml => Basis::Per100ml,
    }
}

/// What the user wrote plus, in a correction, what they left as it was.
fn custom(input: OwnFoodInput, original: Option<&FoodDetail>) -> CustomFoodInput {
    let mut nutrients: Vec<NutrientInput> = input
        .nutrients
        .into_iter()
        .map(|n| NutrientInput {
            code: n.code,
            value: n.value,
            status: None,
        })
        .collect();
    if let Some(d) = original {
        let written: Vec<String> = nutrients.iter().map(|n| n.code.clone()).collect();
        let has = |c: &str| written.iter().any(|w| w == c);
        for n in &d.nutrients {
            // Two ways of saying the same: the old one no longer matches the new one.
            let replaced = match n.code.as_str() {
                "salt" => has("sodium"),
                "sodium" => has("salt"),
                "energy_kj" => has("energy_kcal"),
                _ => false,
            };
            if n.status.is_some() && !has(&n.code) && !replaced {
                nutrients.push(NutrientInput {
                    code: n.code.clone(),
                    value: n.value,
                    status: n.status,
                });
            }
        }
    }
    CustomFoodInput {
        name: input.name,
        preparation_state: input.state,
        basis: basis(input.unit),
        brand: input.brand,
        barcode: None,
        category: original.and_then(|d| d.summary.category.clone()),
        scientific_name: None,
        aliases: vec![],
        serving_size: input.serving_size,
        serving_label: None,
        nutrients,
        notes: input.note,
    }
}

/// Moves to a corrected food what the user had said about the original one. What they do not eat
/// needs no copy: it is looked up through the food it corrects.
fn carry(c: &mut Connection, from: &str, to: &str) -> EngineResult<()> {
    // Only what was said about this very food: what comes from its group reaches the new one too.
    let ctx = prefs::load_context(c)?;
    if let Some(level) = ctx.food_levels.get(from) {
        if *level != PreferenceLevel::Exclude {
            // Without confirmed allergens it cannot be a favorite yet: the taste can wait.
            let _ = prefs::set_taste(c, to, *level);
        }
    }
    for r in ctx.rules {
        if r.scope == RuleScope::FoodPreparation && r.value == from {
            prefs::set_rule(
                c,
                PreferenceRule {
                    value: to.into(),
                    ..r
                },
            )?;
        }
    }
    prefs::set_attributes(c, to, prefs::get_attributes(c, from)?)?;
    let pantry = prefs::list_pantry(c)?;
    if let Some(p) = pantry.into_iter().find(|p| p.food_id == from) {
        prefs::upsert_pantry(
            c,
            vec![prefs::PantryItem {
                food_id: to.into(),
                ..p
            }],
        )?;
        prefs::remove_pantry(c, &[from.to_string()])?;
    }
    if let Some(p) = shopping_repo::list_prices(c, Some(from))?
        .into_iter()
        .next()
    {
        shopping_repo::add_price(
            c,
            PriceInput {
                food_id: to.into(),
                price: p.price,
                per: p.per,
                currency: Some(p.currency),
                source_note: p.source_note,
                recorded_on: Some(p.recorded_on),
            },
        )?;
    }
    Ok(())
}

/// What the user says about a food.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodOpinion {
    /// `null` leaves it as it is.
    pub level: Option<PreferenceLevel>,
    /// Minutes of work it gives, to add up the ones of a dish; `null` clears them.
    pub prep_minutes: Option<u32>,
}

impl AppState {
    pub fn search_foods(&self, q: FoodSearch) -> Result<FoodPage, AppError> {
        self.food(|c| {
            let text = q.text.trim().to_string();
            let mut search = PreferenceSearch {
                list: (q.filter == Some(FoodFilter::AtHome)).then_some(ListFilter::Pantry),
                ..Default::default()
            };
            search.search.text = Some(text.clone());
            search.search.limit = Some(if search.list.is_some() {
                MAX_HOME
            } else {
                PAGE
            });
            search.search.offset = q.offset;
            search.search.food_group_id = q.group_id;
            search.search.favorites_only = q.filter == Some(FoodFilter::Favorites);
            if q.filter == Some(FoodFilter::Own) {
                search.search.kinds = vec![FoodKind::Custom];
            }
            let page = prefs::search(c, &search)?;
            let mut foods: Vec<FoodHit> = page.items.into_iter().map(FoodHit::of).collect();
            if search.list.is_some() {
                // The list of what is at home is short and comes without searching.
                let words = tokens(&text);
                foods.retain(|f| {
                    let name = normalize(&f.name);
                    words.iter().all(|w| name.contains(w.as_str()))
                });
            }
            Ok(FoodPage {
                foods,
                has_more: page.has_more,
            })
        })
    }

    pub fn list_food_groups(&self) -> Result<Vec<FoodGroup>, AppError> {
        self.food(|c| {
            let mut groups: Vec<FoodGroup> = foods_repo::list_groups(c)?
                .into_iter()
                .map(|g| FoodGroup {
                    id: g.id,
                    name: g.name,
                })
                .collect();
            groups.dedup_by(|a, b| a.id == b.id);
            Ok(groups)
        })
    }

    pub fn get_food_sheet(&self, id: &str) -> Result<FoodSheet, AppError> {
        self.food(|c| sheet(c, id))
    }

    /// Creates a food or, with `corrects`, a corrected copy that is used from now on.
    pub fn save_own_food(
        &self,
        input: OwnFoodInput,
        corrects: Option<&str>,
    ) -> Result<FoodSheet, AppError> {
        self.require_food()?;
        if input
            .nutrients
            .iter()
            .any(|n| n.value.is_some_and(|v| !v.is_finite() || v < 0.0))
        {
            let e = EngineError::validation("nutrients", "Los valores no pueden ser negativos.");
            return Err(e.into());
        }
        self.food(|c| {
            let id = match corrects {
                None => {
                    foods_repo::create_custom(c, custom(input, None))?
                        .summary
                        .id
                }
                Some(old) => {
                    if input.serving_size.is_some() {
                        return Err(EngineError::validation(
                            "servingSize",
                            "Las correcciones se escriben por 100 g o 100 ml.",
                        ));
                    }
                    let d = foods_repo::get_food(c, old)?;
                    if d.superseded_by.is_some() {
                        return Err(EngineError::validation(
                            "corrects",
                            "Ese alimento ya está corregido: abre el nuevo.",
                        ));
                    }
                    let new = foods_repo::correct(c, old, custom(input, Some(&d)))?
                        .summary
                        .id;
                    if let Some(concept) = &d.concept {
                        foods_repo::link_concept(c, &new, Some(&concept.id))?;
                    }
                    carry(c, old, &new)?;
                    new
                }
            };
            sheet(c, &id)
        })
    }

    pub fn duplicate_food(&self, id: &str) -> Result<FoodSheet, AppError> {
        self.require_food()?;
        self.food(|c| {
            let new = foods_repo::duplicate(c, id)?.summary.id;
            sheet(c, &new)
        })
    }

    pub fn set_food_opinion(&self, id: &str, o: FoodOpinion) -> Result<FoodSheet, AppError> {
        self.require_food()?;
        self.food(|c| {
            if let Some(level) = o.level {
                prefs::set_taste(c, id, level)?;
            }
            let old = prefs::get_attributes(c, id)?;
            prefs::set_attributes(
                c,
                id,
                UserAttributes {
                    prep_minutes: o.prep_minutes,
                    ..old
                },
            )?;
            sheet(c, id)
        })
    }

    pub fn confirm_food_allergens(
        &self,
        id: &str,
        origin: Origin,
        allergens: Vec<Allergen>,
    ) -> Result<FoodSheet, AppError> {
        self.require_food()?;
        self.food(|c| {
            prefs::review_foods(
                c,
                RestrictionReview {
                    food_ids: vec![id.to_string()],
                    origin,
                    allergens,
                },
            )?;
            sheet(c, id)
        })
    }
}

#[tauri::command(async)]
pub fn food_search_foods(
    state: State<'_, AppState>,
    query: FoodSearch,
) -> Result<FoodPage, AppError> {
    state.search_foods(query)
}

#[tauri::command(async)]
pub fn food_list_food_groups(state: State<'_, AppState>) -> Result<Vec<FoodGroup>, AppError> {
    state.list_food_groups()
}

#[tauri::command(async)]
pub fn food_get_food(state: State<'_, AppState>, id: String) -> Result<FoodSheet, AppError> {
    state.get_food_sheet(&id)
}

/// Only looks at the figures: nothing is saved.
#[tauri::command(async)]
pub fn food_check_label(food: OwnFoodInput) -> LabelCheck {
    check(&food)
}

#[tauri::command(async)]
pub fn food_save_own_food(
    state: State<'_, AppState>,
    food: OwnFoodInput,
    corrects: Option<String>,
) -> Result<FoodSheet, AppError> {
    state.save_own_food(food, corrects.as_deref())
}

#[tauri::command(async)]
pub fn food_duplicate_food(state: State<'_, AppState>, id: String) -> Result<FoodSheet, AppError> {
    state.duplicate_food(&id)
}

#[tauri::command(async)]
pub fn food_set_opinion(
    state: State<'_, AppState>,
    id: String,
    opinion: FoodOpinion,
) -> Result<FoodSheet, AppError> {
    state.set_food_opinion(&id, opinion)
}

#[tauri::command(async)]
pub fn food_confirm_allergens(
    state: State<'_, AppState>,
    id: String,
    origin: Origin,
    allergens: Vec<Allergen>,
) -> Result<FoodSheet, AppError> {
    state.confirm_food_allergens(&id, origin, allergens)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{allergic_to, day, eating_foods, food_id, label, ready, MONDAY};
    use super::*;
    use body_os_food::domain::shopping::cost::PricePer;

    fn search(s: &AppState, text: &str, filter: Option<FoodFilter>) -> Vec<FoodHit> {
        s.search_foods(FoodSearch {
            text: text.into(),
            filter,
            ..Default::default()
        })
        .unwrap()
        .foods
    }

    fn of(s: &FoodSheet, code: &str) -> Option<f64> {
        s.nutrients.iter().find(|n| n.code == code).unwrap().value
    }

    #[test]
    fn accents_do_not_matter_and_raw_is_told_from_cooked() {
        let s = ready();
        assert!(search(&s, "platano", None)
            .iter()
            .any(|f| f.name.to_lowercase().contains("plátano")));
        let rice = search(&s, "arroz", None);
        let has = |st| rice.iter().any(|f| f.state == st);
        assert!(has(PreparationState::Raw), "{rice:?}");
        assert!(has(PreparationState::Cooked) || has(PreparationState::Boiled));
        assert!(rice.iter().all(|f| f.source == FoodOriginKind::Included));
        assert!(s.list_food_groups().unwrap().len() > 10);
    }

    /// Names of the first foods found, in lowercase.
    fn first(s: &AppState, text: &str, n: usize) -> Vec<String> {
        let found = search(s, text, None);
        found
            .iter()
            .take(n)
            .map(|f| f.name.to_lowercase())
            .collect()
    }

    #[test]
    fn what_is_called_like_the_search_goes_before_what_only_has_it() {
        let s = ready();
        for (text, starts, n) in [
            // More than the usual ones: what only has the word comes later.
            ("arroz", "arroz", 10),
            ("leche", "leche", 10),
            // None of these is linked to the app's own catalogue.
            ("sal", "sal,", 2),
            ("agua", "agua,", 3),
            ("harina", "harina", 5),
            ("azucar", "azúcar", 4),
            ("pan", "pan,", 3),
            ("pollo", "pollo", 4),
            ("queso", "queso", 5),
            ("huevo", "huevo", 3),
            ("manzana", "manzanas", 2),
            ("tomate", "tomate", 3),
            ("ARROZ", "arroz", 4),
        ] {
            let names = first(&s, text, n);
            assert_eq!(names.len(), n, "{text}");
            assert!(
                names.iter().all(|f| f.starts_with(starts)),
                "{text}: {names:?}"
            );
        }
        // Several words, in any order, and what only has them is still found.
        assert!(first(&s, "pechuga pollo", 2)
            .iter()
            .all(|f| f.starts_with("pollo, ")));
        let rice = s
            .search_foods(FoodSearch {
                text: "arroz".into(),
                offset: PAGE,
                ..Default::default()
            })
            .unwrap();
        assert!(!rice.foods.is_empty());
    }

    #[test]
    fn what_is_yours_and_the_usual_goes_first() {
        let s = ready();
        // Without a search, the usual before the rest of the catalogue in alphabetical order.
        let usual = search(&s, "", None);
        assert!(
            usual.iter().all(|f| !f.name.starts_with("Abadejo")),
            "{:?}",
            usual[0]
        );
        s.save_own_food(label("Arroz de casa", &[("protein", 7.0)]), None)
            .unwrap();
        s.save_own_food(label("Zumo de casa", &[]), None).unwrap();
        assert_eq!(first(&s, "arroz", 1), ["arroz de casa"]);
        s.save_own_food(label("Mi bebida de arroz", &[]), None)
            .unwrap();
        assert!(first(&s, "arroz", 2).contains(&"mi bebida de arroz".to_string()));
        assert_eq!(
            first(&s, "", 3),
            ["arroz de casa", "mi bebida de arroz", "zumo de casa"]
        );
        // One that is liked, although the app does not link it to anything.
        let puffed = search(&s, "arroz", None)
            .into_iter()
            .find(|f| f.name == "Arroz integral, inflado")
            .expect("in the first page");
        s.set_food_opinion(
            &puffed.id,
            FoodOpinion {
                level: Some(PreferenceLevel::Like),
                prep_minutes: None,
            },
        )
        .unwrap();
        assert!(first(&s, "arroz", 3).contains(&"arroz integral, inflado".to_string()));
    }

    #[test]
    fn a_missing_value_is_said_and_not_a_zero() {
        let s = ready();
        let id = s
            .food(|c| {
                Ok(c.query_row(
                    "SELECT f.id FROM food f WHERE f.kind = 'generic' AND NOT EXISTS (
                       SELECT 1 FROM food_nutrient n WHERE n.food_id = f.id AND n.nutrient_code = 'vitamin_d')
                     LIMIT 1",
                    [],
                    |r| r.get::<_, String>(0),
                )?)
            })
            .unwrap();
        let sheet = s.get_food_sheet(&id).unwrap();
        assert_eq!(of(&sheet, "vitamin_d"), None);
        assert!(!sheet.source_name.is_empty() && !sheet.license.is_empty());
        assert!(
            s.get_food_sheet("white-rice").is_err(),
            "a concept has no values"
        );
        assert!(s.get_food_sheet("nope").is_err());
    }

    #[test]
    fn a_label_by_serving_is_kept_per_100() {
        let s = ready();
        let mut input = label(
            "Barrita de la tienda",
            &[("protein", 6.0), ("energy_kcal", 120.0), ("salt", 0.3)],
        );
        input.serving_size = Some(30.0);
        let f = s.save_own_food(input, None).unwrap();
        assert_eq!(of(&f, "protein"), Some(20.0));
        assert!((of(&f, "sodium").unwrap() - 400.0).abs() < 1e-6);
        assert!(f
            .nutrients
            .iter()
            .any(|n| n.code == "sodium" && n.calculated));
        assert_eq!(f.portions[0].gram_weight, 30.0);
        assert_eq!(f.food.source, FoodOriginKind::Own);
        assert_eq!(search(&s, "", Some(FoodFilter::Own)).len(), 1);
        assert!(s.save_own_food(label(" ", &[]), None).is_err());
        assert!(s
            .save_own_food(label("Mal", &[("protein", -1.0)]), None)
            .is_err());
        assert!(s
            .save_own_food(label("Mal", &[("inventado", 1.0)]), None)
            .is_err());
    }

    #[test]
    fn a_label_that_does_not_add_up_warns_and_can_be_saved() {
        let wrong = label("Crema", &[("energy_kcal", 100.0), ("fat_total", 50.0)]);
        assert_eq!(check(&wrong).warnings.len(), 1);
        assert_eq!(check(&wrong).energy_from_macros, None);
        assert!(ready().save_own_food(wrong, None).is_ok());
        let fine = label(
            "Copos",
            &[
                ("energy_kcal", 372.0),
                ("protein", 13.5),
                ("carbohydrate_label", 58.7),
                ("sugars", 1.0),
                ("fat_total", 7.0),
                ("fiber", 10.0),
            ],
        );
        assert!(check(&fine).warnings.is_empty());
        let sugars = label("Zumo", &[("carbohydrate_label", 5.0), ("sugars", 9.0)]);
        assert!(check(&sugars).warnings[0].contains("azúcares"));
    }

    #[test]
    fn a_correction_replaces_the_food_and_keeps_the_original() {
        let s = ready();
        let old = search(&s, "yogur", None)[0].clone();
        s.set_food_opinion(
            &old.id,
            FoodOpinion {
                level: Some(PreferenceLevel::Like),
                prep_minutes: Some(2),
            },
        )
        .unwrap();
        s.add_food_price(&old.id, 2.5, PricePer::Kg, Some("Mercado".into()), MONDAY)
            .unwrap();
        let before = s.get_food_sheet(&old.id).unwrap();
        s.log_food(eating_foods(&[(&old.id, 125.0)]), day(MONDAY))
            .unwrap();
        let eaten = || s.get_food_day_detail(MONDAY).unwrap().amounts;
        let yesterday = eaten();
        let mut input = label("Yogur corregido", &[("protein", 9.9)]);
        input.state = old.state;
        let new = s.save_own_food(input, Some(&old.id)).unwrap();
        assert_eq!(of(&new, "protein"), Some(9.9));
        // What was not written stays as the source gave it.
        assert_eq!(of(&new, "fat_total"), of(&before, "fat_total"));
        assert_eq!(new.food.level, PreferenceLevel::Like);
        assert_eq!(new.prep_minutes, Some(2));
        assert_eq!(new.corrects.as_ref().unwrap().id, old.id);
        assert_eq!(new.price, before.price);
        assert_eq!(eaten(), yesterday, "what was eaten stays as it was");
        assert_eq!(new.group, before.group);
        let after = s.get_food_sheet(&old.id).unwrap();
        assert_eq!(after.nutrients, before.nutrients);
        assert_eq!(after.corrected_by.unwrap().id, new.food.id);
        let found = search(&s, "yogur", None);
        assert!(found.iter().all(|f| f.id != old.id));
        assert!(found.iter().any(|f| f.id == new.food.id));
        assert!(s.save_own_food(label("Otra", &[]), Some(&old.id)).is_err());
    }

    /// What was said of its group reaches it by itself: it is not a taste of the food.
    #[test]
    fn a_correction_only_takes_with_it_its_own_taste() {
        use super::super::tastes::TasteSubject;
        let s = ready();
        let oats = food_id(&s, "rolled-oats");
        let sheet = s.get_food_sheet(&oats).unwrap();
        let facts = s.food(|c| prefs::food_facts(c, &oats)).unwrap();
        let group_id = facts.food_group_id.unwrap();
        let group = |level| {
            let subject = TasteSubject::Group {
                group_id: group_id.clone(),
            };
            s.set_food_taste(subject, level).unwrap()
        };
        group(PreferenceLevel::Dislike);
        // The minutes say nothing about whether they like it.
        let timed = FoodOpinion {
            level: None,
            prep_minutes: Some(5),
        };
        let f = s.set_food_opinion(&oats, timed).unwrap();
        assert_eq!(f.prep_minutes, Some(5));
        assert_eq!(s.get_food_tastes().unwrap().tastes.len(), 1);
        s.set_pantry(oats.clone(), Some(300.0), Some("Abierto".into()))
            .unwrap();
        let mut input = label("Avena mía", &[("protein", 12.0)]);
        input.state = sheet.food.state;
        let new = s.save_own_food(input, Some(&oats)).unwrap();
        assert_eq!(new.food.level, PreferenceLevel::Dislike);
        assert_eq!(new.home_amount, Some(300.0));
        assert_eq!(new.home_note.as_deref(), Some("Abierto"));
        assert_eq!(group(PreferenceLevel::Neutral).tastes.len(), 0);
        let now = s.get_food_sheet(&new.food.id).unwrap();
        assert_eq!(now.food.level, PreferenceLevel::Neutral);
    }

    /// What they do not eat is said of a food, not of one of its versions.
    #[test]
    fn a_correction_or_a_copy_does_not_escape_what_they_do_not_eat() {
        use super::super::tastes::NewExclusion;
        use body_os_food::domain::preferences::{ExclusionKind, ExclusionScope};
        let s = ready();
        let salmon = food_id(&s, "salmon-cooked");
        let rule = |kind, value: &str| NewExclusion {
            kind,
            scope: ExclusionScope::Food,
            values: vec![value.into()],
            note: None,
            ends_on: None,
        };
        let day = body_os_domain::civil_date::CivilDate::parse_field(MONDAY, "today").unwrap();
        s.add_food_exclusions(rule(ExclusionKind::Personal, &salmon), day)
            .unwrap();
        let state = s.get_food_sheet(&salmon).unwrap().food.state;
        let version = |name: &str, protein: f64| {
            let mut x = label(name, &[("protein", protein)]);
            x.state = state;
            x
        };
        let one = s
            .save_own_food(version("Salmón mío", 21.0), Some(&salmon))
            .unwrap();
        assert!(one.food.blocked.is_some());
        let two = s
            .save_own_food(version("Salmón de verdad", 22.0), Some(&one.food.id))
            .unwrap();
        assert!(two.food.blocked.is_some(), "the correction of a correction");
        // A medical one reaches also what comes from that food.
        let oats = food_id(&s, "rolled-oats");
        s.add_food_exclusions(rule(ExclusionKind::Medical, &oats), day)
            .unwrap();
        let copy = s.duplicate_food(&oats).unwrap();
        assert!(copy.food.blocked.is_some());
    }

    #[test]
    fn with_an_allergy_a_new_food_waits_until_its_allergens_are_confirmed() {
        let s = ready();
        s.complete_food_setup(allergic_to(vec![Allergen::TreeNuts]))
            .unwrap();
        let f = s
            .save_own_food(label("Granola", &[("energy_kcal", 450.0)]), None)
            .unwrap();
        assert!(f.food.needs_review && f.food.blocked.is_some() && !f.allergens_known);
        let ok = s
            .confirm_food_allergens(&f.food.id, Origin::Plant, vec![Allergen::GlutenCereals])
            .unwrap();
        assert!(ok.food.blocked.is_none() && ok.allergens_known);
        let no = s
            .confirm_food_allergens(&f.food.id, Origin::Plant, vec![Allergen::TreeNuts])
            .unwrap();
        assert!(no.food.blocked.is_some() && !no.food.needs_review);
        assert!(s
            .set_food_opinion(
                &f.food.id,
                FoodOpinion {
                    level: Some(PreferenceLevel::Exclude),
                    prep_minutes: None
                }
            )
            .is_err());
    }
}
