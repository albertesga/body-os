//! What the user likes, what they rule out and the tastes the app may suggest. A taste only moves
//! things up or down; an exclusion blocks like an allergy. Suggestions are off until they are
//! turned on, and nothing changes without accepting it.

use body_os_domain::civil_date::CivilDate;
use body_os_food::db::{foods_repo, preferences_repo as repo, repo as base};
use body_os_food::domain::composition::{enum_parse, enum_str, PreparationState};
use body_os_food::domain::foods::{Allergen, Origin, PreferenceLevel};
use body_os_food::domain::preferences::{
    ExclusionKind, ExclusionRule, ExclusionScope, PreferenceRule, PrepStyle, RuleScope,
};
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::foods::name_of;
use super::small;
use crate::commands::AppState;
use crate::error::AppError;

/// Kinds of food excluded at once.
const MAX_AT_ONCE: usize = 30;

/// What a taste is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum TasteSubject {
    Food {
        food_id: String,
    },
    /// Kind of food of the source.
    Group {
        group_id: String,
    },
    /// Way of cooking.
    Cooked {
        style: PrepStyle,
    },
    /// Only one food cooked in one way. They come from Food OS.
    FoodCooked {
        food_id: String,
        state: PreparationState,
    },
    Category {
        category: String,
    },
    Brand {
        brand: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct Taste {
    pub subject: TasteSubject,
    pub name: String,
    pub level: PreferenceLevel,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodExclusion {
    pub id: u32,
    pub kind: ExclusionKind,
    pub scope: ExclusionScope,
    pub name: String,
    pub note: Option<String>,
    /// Last day it applies, `YYYY-MM-DD`.
    pub ends_on: Option<String>,
    /// `false` when its date has passed.
    pub active: bool,
}

/// An allergy or intolerance to one food, or one only written down. Food OS had them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodRestriction {
    /// Position in the list, to take it off.
    pub index: u32,
    pub name: String,
    pub allergy: bool,
    /// `false` when it only warns, or it is a note that cannot be checked.
    pub blocks: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct TasteSuggestion {
    pub id: u32,
    pub food_id: String,
    pub name: String,
    pub proposed: PreferenceLevel,
    /// What has been seen, in Spanish.
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodTastes {
    pub tastes: Vec<Taste>,
    pub exclusions: Vec<FoodExclusion>,
    pub restrictions: Vec<FoodRestriction>,
    pub learning: bool,
    /// Things seen and kept to suggest a taste.
    pub observed: u32,
    pub suggestions: Vec<TasteSuggestion>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct NewExclusion {
    pub kind: ExclusionKind,
    pub scope: ExclusionScope,
    /// Ids of foods or groups, or the origins.
    pub values: Vec<String>,
    pub note: Option<String>,
    /// Only with `temporary`.
    pub ends_on: Option<String>,
}

/// Categories of the general foods. The records of the sources go by their group.
fn category_label(category: &str) -> &str {
    match category {
        "cereals_grains" => "Cereales y granos",
        "potatoes_tubers" => "Patatas y tubérculos",
        "legumes" => "Legumbres",
        "meat_poultry" => "Carne y aves",
        "fish_seafood" => "Pescado y marisco",
        "eggs" => "Huevos",
        "dairy" => "Lácteos",
        "plant_proteins" => "Proteínas vegetales",
        "vegetables" => "Verduras",
        "fruit" => "Fruta",
        "nuts_seeds" => "Frutos secos y semillas",
        "oils_fats" => "Aceites y grasas",
        "sauces_condiments" => "Salsas y condimentos",
        other => other,
    }
}

fn style_label(style: PrepStyle) -> &'static str {
    match style {
        PrepStyle::Raw => "Crudo",
        PrepStyle::Cooked => "Cocinado",
        PrepStyle::Grilled => "A la plancha",
        PrepStyle::Baked => "Al horno",
        PrepStyle::Steamed => "Al vapor",
        PrepStyle::Boiled => "Hervido",
        PrepStyle::Roasted => "Asado",
        PrepStyle::Cold => "Frío",
        PrepStyle::Warm => "Templado",
    }
}

fn state_label(state: &str) -> &'static str {
    match state {
        "raw" => "crudo",
        "cooked" => "cocinado",
        "grilled" => "a la plancha",
        "boiled" => "hervido",
        "fried" => "frito",
        "roasted" => "asado",
        _ => "tal como se vende",
    }
}

fn origin_label(origin: Origin) -> &'static str {
    match origin {
        Origin::Plant => "Vegetal",
        Origin::Dairy => "Lácteos",
        Origin::Egg => "Huevo",
        Origin::FishSeafood => "Pescado y marisco",
        Origin::Meat => "Carne",
        Origin::OtherAnimal => "Otros de origen animal",
    }
}

fn food_name(conn: &Connection, id: &str) -> EngineResult<String> {
    let name = repo::food_facts(conn, id)?.name;
    name_of(conn, id, &name)
}

/// Names of the kinds of food, as the screens show them.
struct Groups(Vec<foods_repo::FoodGroupView>);

impl Groups {
    fn name(&self, id: &str) -> String {
        self.0
            .iter()
            .find(|g| g.id == id)
            .map_or_else(|| id.to_string(), |g| g.name.clone())
    }
}

fn taste_of(conn: &Connection, groups: &Groups, r: PreferenceRule) -> EngineResult<Option<Taste>> {
    let (subject, name) = match r.scope {
        RuleScope::FoodGroup => (
            TasteSubject::Group {
                group_id: r.value.clone(),
            },
            groups.name(&r.value),
        ),
        RuleScope::Preparation => match enum_parse::<PrepStyle>(&r.value) {
            Some(style) => (TasteSubject::Cooked { style }, style_label(style).into()),
            None => return Ok(None),
        },
        RuleScope::FoodPreparation => {
            let state = r.qualifier.as_deref().unwrap_or_default();
            let Some(parsed) = enum_parse::<PreparationState>(state) else {
                return Ok(None);
            };
            let name = format!("{}, {}", food_name(conn, &r.value)?, state_label(state));
            (
                TasteSubject::FoodCooked {
                    food_id: r.value.clone(),
                    state: parsed,
                },
                name,
            )
        }
        RuleScope::Category => (
            TasteSubject::Category {
                category: r.value.clone(),
            },
            category_label(&r.value).into(),
        ),
        RuleScope::Brand => (
            TasteSubject::Brand {
                brand: r.value.clone(),
            },
            r.value.clone(),
        ),
    };
    Ok(Some(Taste {
        subject,
        name,
        level: r.level,
    }))
}

fn exclusion_name(conn: &Connection, groups: &Groups, e: &ExclusionRule) -> EngineResult<String> {
    Ok(match e.scope {
        ExclusionScope::Food => food_name(conn, &e.value)?,
        ExclusionScope::FoodGroup => groups.name(&e.value),
        ExclusionScope::Category => category_label(&e.value).into(),
        ExclusionScope::Allergen => {
            Allergen::parse(&e.value).map_or_else(|| e.value.clone(), |a| a.label_es().into())
        }
        ExclusionScope::Origin => enum_parse::<Origin>(&e.value)
            .map_or_else(|| e.value.clone(), |o| origin_label(o).into()),
        ExclusionScope::Preparation => enum_parse::<PrepStyle>(&e.value)
            .map_or_else(|| e.value.clone(), |s| style_label(s).into()),
        ExclusionScope::Brand => e.value.clone(),
    })
}

/// First the foods the user is allergic to and then the intolerances the settings do not show.
fn restrictions(conn: &Connection) -> EngineResult<Vec<FoodRestriction>> {
    let r = base::get_restrictions(conn)?;
    let mut out = vec![];
    for id in &r.allergies.food_ids {
        out.push((food_name(conn, id)?, true, true));
    }
    for i in &r.intolerances {
        let name = match (&i.food_id, i.allergen, &i.label) {
            (Some(id), ..) => food_name(conn, id)?,
            (_, Some(a), _) => a.label_es().to_string(),
            (_, _, Some(label)) => label.clone(),
            _ => continue,
        };
        let checked = i.food_id.is_some() || i.allergen.is_some();
        out.push((name, false, i.strict && checked));
    }
    Ok(out
        .into_iter()
        .zip(0..)
        .map(|((name, allergy, blocks), index)| FoodRestriction {
            index,
            name,
            allergy,
            blocks,
        })
        .collect())
}

fn tastes(conn: &Connection) -> EngineResult<FoodTastes> {
    let ctx = repo::load_context(conn)?;
    let groups = Groups(foods_repo::list_groups(conn)?);
    let mut tastes = vec![];
    for (id, level) in &ctx.food_levels {
        // An exclusion that Food OS kept as a taste is listed below, with the exclusions.
        if *level != PreferenceLevel::Exclude {
            tastes.push(Taste {
                subject: TasteSubject::Food {
                    food_id: id.clone(),
                },
                name: food_name(conn, id)?,
                level: *level,
            });
        }
    }
    for r in ctx.rules {
        tastes.extend(taste_of(conn, &groups, r)?);
    }
    tastes.sort_by_key(|t| t.name.to_lowercase());
    let mut exclusions = vec![];
    for e in &ctx.exclusions {
        let Some(id) = e.id else { continue };
        exclusions.push(FoodExclusion {
            id: small(id)?,
            kind: e.kind,
            scope: e.scope,
            name: exclusion_name(conn, &groups, e)?,
            note: e.note.clone(),
            ends_on: e.ends_on.clone(),
            active: e.active_on(&ctx.today),
        });
    }
    let learning = repo::learning_enabled(conn)?;
    let suggestions = if learning {
        repo::list_suggestions(conn)?
            .into_iter()
            .map(|s| {
                Ok(TasteSuggestion {
                    id: small(s.id)?,
                    name: name_of(conn, &s.food.id, &s.food.name)?,
                    food_id: s.food.id,
                    proposed: s.proposed_level,
                    reason: s.reason,
                })
            })
            .collect::<EngineResult<_>>()?
    } else {
        vec![]
    };
    Ok(FoodTastes {
        tastes,
        exclusions,
        restrictions: restrictions(conn)?,
        learning,
        observed: repo::count_events(conn)?,
        suggestions,
    })
}

impl AppState {
    pub fn get_food_tastes(&self) -> Result<FoodTastes, AppError> {
        self.require_food()?;
        self.food(|c| tastes(c))
    }

    /// `neutral` takes the taste off.
    pub fn set_food_taste(
        &self,
        subject: TasteSubject,
        level: PreferenceLevel,
    ) -> Result<FoodTastes, AppError> {
        self.require_food()?;
        self.food(|c| {
            if level == PreferenceLevel::Exclude {
                return Err(EngineError::validation(
                    "level",
                    "Para no verlo nunca, exclúyelo.",
                ));
            }
            let (scope, value, qualifier) = match subject {
                TasteSubject::Food { food_id } => {
                    repo::set_taste(c, &food_id, level)?;
                    return tastes(c);
                }
                TasteSubject::Group { group_id } => {
                    if !foods_repo::list_groups(c)?.iter().any(|g| g.id == group_id) {
                        return Err(EngineError::validation(
                            "group_id",
                            "Ese tipo de alimento no existe.",
                        ));
                    }
                    (RuleScope::FoodGroup, group_id, None)
                }
                TasteSubject::Cooked { style } => (RuleScope::Preparation, enum_str(style), None),
                TasteSubject::FoodCooked { food_id, state } => {
                    (RuleScope::FoodPreparation, food_id, Some(enum_str(state)))
                }
                TasteSubject::Category { category } => (RuleScope::Category, category, None),
                TasteSubject::Brand { brand } => (RuleScope::Brand, brand, None),
            };
            if level == PreferenceLevel::Neutral {
                repo::delete_rule(c, scope, &value, qualifier.as_deref())?;
            } else {
                repo::set_rule(
                    c,
                    PreferenceRule {
                        scope,
                        value,
                        qualifier,
                        level,
                    },
                )?;
            }
            tastes(c)
        })
    }

    pub fn add_food_exclusions(
        &self,
        new: NewExclusion,
        today: CivilDate,
    ) -> Result<FoodTastes, AppError> {
        self.require_food()?;
        if let (ExclusionKind::Temporary, Some(d)) = (new.kind, &new.ends_on) {
            if CivilDate::parse_field(d, "ends_on")? < today {
                let e = EngineError::validation("ends_on", "Elige hoy o un día posterior.");
                return Err(e.into());
            }
        }
        self.food(|c| {
            if new.values.is_empty() || new.values.len() > MAX_AT_ONCE {
                return Err(EngineError::validation(
                    "values",
                    format!("Elige entre 1 y {MAX_AT_ONCE}."),
                ));
            }
            match new.scope {
                ExclusionScope::Food | ExclusionScope::Origin => {}
                ExclusionScope::FoodGroup => {
                    let groups = foods_repo::list_groups(c)?;
                    if new.values.iter().any(|v| groups.iter().all(|g| g.id != *v)) {
                        return Err(EngineError::validation(
                            "values",
                            "Ese tipo de alimento no existe.",
                        ));
                    }
                }
                // The others only come from Food OS: allergens have their own place.
                _ => {
                    return Err(EngineError::validation(
                        "scope",
                        "Excluye un alimento, un tipo o un origen.",
                    ))
                }
            }
            let rules = new
                .values
                .into_iter()
                .map(|value| ExclusionRule {
                    id: None,
                    kind: new.kind,
                    scope: new.scope,
                    value,
                    note: new.note.clone(),
                    ends_on: new.ends_on.clone(),
                })
                .collect();
            repo::add_exclusions(c, rules)?;
            tastes(c)
        })
    }

    pub fn remove_food_exclusion(&self, id: u32) -> Result<FoodTastes, AppError> {
        self.require_food()?;
        self.food(|c| {
            repo::remove_exclusion(c, id.into())?;
            tastes(c)
        })
    }

    /// Takes off an allergy or intolerance to one food. `name` is the one on the screen: if the
    /// list has changed meanwhile, nothing is taken off.
    pub fn remove_food_restriction(&self, index: u32, name: &str) -> Result<FoodTastes, AppError> {
        self.require_food()?;
        self.food(|c| {
            if !restrictions(c)?
                .iter()
                .any(|r| r.index == index && r.name == name)
            {
                return Err(EngineError::validation("index", "Esa lista ha cambiado."));
            }
            let mut all = base::get_restrictions(c)?;
            let (i, foods) = (index as usize, all.allergies.food_ids.len());
            if i < foods {
                all.allergies.food_ids.remove(i);
            } else {
                all.intolerances.remove(i - foods);
            }
            let tx = c.transaction()?;
            base::save_restrictions(&tx, &all)?;
            tx.commit()?;
            tastes(c)
        })
    }

    /// `forget` also deletes what had been seen.
    pub fn set_taste_learning(&self, on: bool, forget: bool) -> Result<FoodTastes, AppError> {
        self.require_food()?;
        self.food(|c| {
            repo::set_learning_enabled(c, on)?;
            if forget {
                repo::clear_learning(c)?;
            }
            tastes(c)
        })
    }

    pub fn decide_taste(&self, id: u32, accept: bool) -> Result<FoodTastes, AppError> {
        self.require_food()?;
        self.food(|c| {
            repo::decide_suggestion(c, id.into(), accept)?;
            tastes(c)
        })
    }
}

#[tauri::command(async)]
pub fn food_get_tastes(state: State<'_, AppState>) -> Result<FoodTastes, AppError> {
    state.get_food_tastes()
}

#[tauri::command(async)]
pub fn food_set_taste(
    state: State<'_, AppState>,
    subject: TasteSubject,
    level: PreferenceLevel,
) -> Result<FoodTastes, AppError> {
    state.set_food_taste(subject, level)
}

#[tauri::command(async)]
pub fn food_add_exclusions(
    state: State<'_, AppState>,
    exclusion: NewExclusion,
    today: String,
) -> Result<FoodTastes, AppError> {
    state.add_food_exclusions(exclusion, super::check_today(&today)?)
}

#[tauri::command(async)]
pub fn food_remove_exclusion(state: State<'_, AppState>, id: u32) -> Result<FoodTastes, AppError> {
    state.remove_food_exclusion(id)
}

#[tauri::command(async)]
pub fn food_remove_restriction(
    state: State<'_, AppState>,
    index: u32,
    name: String,
) -> Result<FoodTastes, AppError> {
    state.remove_food_restriction(index, &name)
}

#[tauri::command(async)]
pub fn food_set_learning(
    state: State<'_, AppState>,
    on: bool,
    forget: bool,
) -> Result<FoodTastes, AppError> {
    state.set_taste_learning(on, forget)
}

#[tauri::command(async)]
pub fn food_decide_suggestion(
    state: State<'_, AppState>,
    id: u32,
    accept: bool,
) -> Result<FoodTastes, AppError> {
    state.decide_taste(id, accept)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{dish_of, food_id, plan, ready, save, MONDAY, TUESDAY};
    use super::super::DishInput;
    use super::*;

    fn food(id: &str) -> TasteSubject {
        TasteSubject::Food { food_id: id.into() }
    }

    fn day(d: &str) -> CivilDate {
        CivilDate::parse_field(d, "today").unwrap()
    }

    fn exclusion(scope: ExclusionScope, values: &[&str]) -> NewExclusion {
        NewExclusion {
            kind: ExclusionKind::Personal,
            scope,
            values: values.iter().map(|v| (*v).to_string()).collect(),
            note: None,
            ends_on: None,
        }
    }

    #[test]
    fn a_taste_is_kept_and_neutral_takes_it_off() {
        let s = ready();
        let cauliflower = food_id(&s, "cauliflower-cooked");
        let t = s
            .set_food_taste(food(&cauliflower), PreferenceLevel::Dislike)
            .unwrap();
        assert_eq!(t.tastes.len(), 1);
        assert_eq!(t.tastes[0].name, "Coliflor cocida");
        // It does not rule anything out, but it is lower in the gallery.
        let mut with = 0;
        for r in s.list_recipes().unwrap() {
            if r.ingredients.iter().any(|i| i == "Coliflor cocida") {
                with += 1;
                assert_ne!(r.suitability, super::super::RecipeSuitability::Blocked);
                assert_eq!(r.taste, -1);
            } else {
                assert_eq!(r.taste, 0);
            }
        }
        assert!(with > 0);
        let t = s
            .set_food_taste(food(&cauliflower), PreferenceLevel::Neutral)
            .unwrap();
        assert!(t.tastes.is_empty());
        let grilled = TasteSubject::Cooked {
            style: PrepStyle::Grilled,
        };
        let group = s.list_food_groups().unwrap()[0].clone();
        s.set_food_taste(grilled, PreferenceLevel::Love).unwrap();
        let t = s
            .set_food_taste(
                TasteSubject::Group {
                    group_id: group.id.clone(),
                },
                PreferenceLevel::Like,
            )
            .unwrap();
        assert!(t.tastes.iter().any(|t| t.name == "A la plancha"));
        assert!(t.tastes.iter().any(|t| t.name == group.name));
        let unknown = TasteSubject::Group {
            group_id: "nada".into(),
        };
        assert!(s.set_food_taste(unknown, PreferenceLevel::Like).is_err());
        assert!(s
            .set_food_taste(food(&cauliflower), PreferenceLevel::Exclude)
            .is_err());
    }

    /// «Me da igual» counts against what is said of its group, not only against its own taste.
    #[test]
    fn neutral_wins_over_the_taste_of_its_group() {
        let s = ready();
        let cauliflower = food_id(&s, "cauliflower-cooked");
        let level = |s: &AppState| s.get_food_sheet(&cauliflower).unwrap().food.level;
        let group = |s: &AppState, level| {
            let facts = s.food(|c| repo::food_facts(c, &cauliflower)).unwrap();
            let group_id = facts.food_group_id.unwrap();
            s.set_food_taste(TasteSubject::Group { group_id }, level)
                .unwrap()
        };
        group(&s, PreferenceLevel::Dislike);
        assert_eq!(level(&s), PreferenceLevel::Dislike);
        let t = s
            .set_food_taste(food(&cauliflower), PreferenceLevel::Neutral)
            .unwrap();
        assert_eq!(level(&s), PreferenceLevel::Neutral);
        assert_eq!(t.tastes.len(), 2);
        // Without the one of the group there is nothing left to say.
        group(&s, PreferenceLevel::Neutral);
        let t = s
            .set_food_taste(food(&cauliflower), PreferenceLevel::Neutral)
            .unwrap();
        assert!(t.tastes.is_empty());
        // The same food said with its state, as Food OS did, does not win over the last answer.
        let state = s.get_food_sheet(&cauliflower).unwrap().food.state;
        let cooked = TasteSubject::FoodCooked {
            food_id: cauliflower.clone(),
            state,
        };
        s.set_food_taste(cooked, PreferenceLevel::Dislike).unwrap();
        assert_eq!(level(&s), PreferenceLevel::Dislike);
        let t = s
            .set_food_taste(food(&cauliflower), PreferenceLevel::Love)
            .unwrap();
        assert_eq!(level(&s), PreferenceLevel::Love);
        assert_eq!(t.tastes.len(), 1);
    }

    #[test]
    fn an_exclusion_blocks_what_comes_and_warns_about_what_is_planned() {
        let s = ready();
        let salmon = food_id(&s, "salmon-cooked");
        let meal = plan(&s, MONDAY, 2, "salmon-teriyaki-plate", 1.0);
        let t = s
            .add_food_exclusions(exclusion(ExclusionScope::Food, &[&salmon]), day(MONDAY))
            .unwrap();
        assert_eq!(t.exclusions[0].name, "Salmón cocinado");
        assert!(t.exclusions[0].active);
        let today = s.get_food_day(MONDAY).unwrap();
        assert_eq!(today.meals[0].id, meal.id);
        assert!(today.meals[0].blocked_foods[0]
            .to_lowercase()
            .contains("salmón"));
        assert!(save(&s, "Salmón", &[(&salmon, 120.0)]).is_err());
        assert!(s
            .set_food_taste(food(&salmon), PreferenceLevel::Love)
            .is_err());
        // Nor does saying that it makes no difference.
        s.set_food_taste(food(&salmon), PreferenceLevel::Neutral)
            .unwrap();
        assert_eq!(s.get_food_tastes().unwrap().exclusions.len(), 1);
        let t = s.remove_food_exclusion(t.exclusions[0].id).unwrap();
        assert!(t.exclusions.is_empty());
        assert!(save(&s, "Salmón", &[(&salmon, 120.0)]).is_ok());
    }

    /// The engine compares with the clock of the computer: far dates do not depend on the day.
    #[test]
    fn an_exclusion_until_a_date_ends_by_itself() {
        let s = ready();
        let salmon = food_id(&s, "salmon-cooked");
        let until = |d: &str| NewExclusion {
            kind: ExclusionKind::Temporary,
            ends_on: Some(d.into()),
            note: Some("Enero sin pescado".into()),
            ..exclusion(ExclusionScope::Food, &[&salmon])
        };
        assert!(s.add_food_exclusions(until(MONDAY), day(TUESDAY)).is_err());
        assert!(s
            .add_food_exclusions(until("mañana"), day(TUESDAY))
            .is_err());
        let t = s
            .add_food_exclusions(until("2099-01-31"), day(MONDAY))
            .unwrap();
        assert!(t.exclusions[0].active);
        assert!(save(&s, "Salmón", &[(&salmon, 120.0)]).is_err());
        let t = s
            .add_food_exclusions(until("2001-01-31"), day("2001-01-31"))
            .unwrap();
        assert_eq!(t.exclusions.len(), 1, "the same one, with another date");
        assert!(!t.exclusions[0].active);
        assert!(save(&s, "Salmón", &[(&salmon, 120.0)]).is_ok());
        let none = NewExclusion {
            ends_on: None,
            ..until(MONDAY)
        };
        assert!(s.add_food_exclusions(none, day(MONDAY)).is_err());
    }

    #[test]
    fn only_foods_kinds_and_origins_are_ruled_out_here() {
        let s = ready();
        let add =
            |scope, values: &[&str]| s.add_food_exclusions(exclusion(scope, values), day(MONDAY));
        assert!(add(ExclusionScope::Allergen, &["fish"]).is_err());
        assert!(add(ExclusionScope::Food, &[]).is_err());
        assert!(add(ExclusionScope::Food, &["nada"]).is_err());
        assert!(add(ExclusionScope::FoodGroup, &["nada"]).is_err());
        let groups = s.list_food_groups().unwrap();
        let pork: Vec<&str> = groups
            .iter()
            .filter(|g| g.name.to_lowercase().contains("cerdo"))
            .map(|g| g.id.as_str())
            .collect();
        let t = add(ExclusionScope::Origin, &["fish_seafood"]).unwrap();
        assert_eq!(t.exclusions[0].name, "Pescado y marisco");
        s.remove_food_exclusion(t.exclusions[0].id).unwrap();
        let t = add(ExclusionScope::FoodGroup, &pork).unwrap();
        assert_eq!(t.exclusions.len(), pork.len());
        let loin = food_id(&s, "pork-tenderloin-roasted");
        assert!(save(&s, "Lomo", &[(&loin, 120.0)]).is_err());
    }

    #[test]
    fn an_allergy_to_one_food_is_taken_off_by_name() {
        let s = ready();
        let salmon = food_id(&s, "salmon-cooked");
        s.food(|c| {
            let mut r = base::get_restrictions(c)?;
            r.allergies.food_ids.push(salmon.clone());
            let tx = c.transaction()?;
            base::save_restrictions(&tx, &r)?;
            tx.commit()?;
            Ok(())
        })
        .unwrap();
        let t = s.get_food_tastes().unwrap();
        assert!(t.restrictions[0].allergy && t.restrictions[0].blocks);
        assert!(s.remove_food_restriction(0, "Otra cosa").is_err());
        let name = t.restrictions[0].name.clone();
        let t = s.remove_food_restriction(0, &name).unwrap();
        assert!(t.restrictions.is_empty());
        assert!(save(&s, "Salmón", &[(&salmon, 120.0)]).is_ok());
    }

    /// Takes the broccoli off three dishes.
    fn without_broccoli(s: &AppState) {
        let (broccoli, rice) = (
            food_id(s, "broccoli-cooked"),
            food_id(s, "white-rice-cooked"),
        );
        for n in 0..3 {
            let d = save(
                s,
                &format!("Plato {n}"),
                &[(&rice, 100.0), (&broccoli, 100.0)],
            )
            .unwrap();
            s.save_dish(
                DishInput {
                    id: d.id,
                    name: d.name,
                    draft: dish_of(&[(&rice, 100.0)]),
                    steps: String::new(),
                    notes: String::new(),
                    tags: vec![],
                    recipe_id: None,
                },
                MONDAY,
            )
            .unwrap();
        }
    }

    #[test]
    fn nothing_is_seen_until_it_is_turned_on_and_nothing_changes_without_accepting() {
        let s = ready();
        without_broccoli(&s);
        let t = s.get_food_tastes().unwrap();
        assert!(!t.learning && t.suggestions.is_empty());
        assert_eq!(t.observed, 0);

        s.set_taste_learning(true, false).unwrap();
        without_broccoli(&s);
        let t = s.get_food_tastes().unwrap();
        assert!(t.observed > 0 && t.tastes.is_empty());
        let less = t
            .suggestions
            .iter()
            .find(|x| x.proposed == PreferenceLevel::Dislike)
            .unwrap()
            .clone();
        assert!(less.name.contains("Brócoli"), "{less:?}");
        let t = s.decide_taste(less.id, true).unwrap();
        assert!(t.suggestions.iter().all(|x| x.id != less.id));
        assert_eq!(t.tastes[0].level, PreferenceLevel::Dislike);
        assert!(s.decide_taste(less.id, true).is_err());

        let t = s.set_taste_learning(false, true).unwrap();
        assert!(!t.learning && t.suggestions.is_empty());
        assert_eq!((t.observed, t.tastes.len()), (0, 1));
    }
}
