//! "Con lo que tengo": the recipes that use the most of the ingredients the user chooses.

use std::collections::{BTreeMap, BTreeSet};

use body_os_food::db::{preferences_repo as prefs, recipes_repo as repo};
use body_os_food::domain::engine::food::CulinaryRole;
use body_os_food::domain::recipes::advisor::MAX_FOCUS;
use body_os_food::domain::recipes::catalog;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use super::{Connection, EngineResult};
use crate::commands::AppState;
use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct OnHandChoice {
    pub id: String,
    pub name: String,
    pub at_home: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct OnHandRecipe {
    pub id: String,
    pub uses: Vec<String>,
    /// Without herbs, spices nor sauces.
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct OnHand {
    /// How many can be chosen.
    pub max: u32,
    pub chosen: Vec<String>,
    /// By name. Only what the user can eat.
    pub choices: Vec<OnHandChoice>,
    /// The ones that use something of it, the most first.
    pub recipes: Vec<OnHandRecipe>,
}

fn on_hand(conn: &Connection) -> EngineResult<OnHand> {
    let c = catalog()?;
    let chosen: Vec<String> = repo::list_focus(conn)?
        .into_iter()
        .filter(|f| f.allowed)
        .map(|f| f.concept_id)
        .collect();
    let mut home = BTreeSet::new();
    for p in prefs::list_pantry(conn)? {
        let concept: Option<String> = conn.query_row(
            "SELECT concept_id FROM food WHERE id = ?1",
            [&p.food_id],
            |r| r.get(0),
        )?;
        home.extend(concept);
    }
    let ctx = prefs::load_context(conn)?;
    // The recipes know more ways of an ingredient (cooked, tinned) than the user has to choose from.
    let mut choices = BTreeMap::new();
    let mut recipes = vec![];
    for r in &c.recipes {
        let (mut uses, mut missing) = (vec![], vec![]);
        for i in &r.ingredients {
            let d = c.def(&i.key);
            if let Some(id) = &d.concept_id {
                if !choices.contains_key(id) && prefs::verdict(conn, &ctx, id)?.allowed {
                    choices.insert(
                        id.clone(),
                        OnHandChoice {
                            id: id.clone(),
                            name: prefs::food_facts(conn, id)?.name,
                            at_home: home.contains(id),
                        },
                    );
                }
            }
            if d.concept_id.as_ref().is_some_and(|x| chosen.contains(x)) {
                uses.push(d.name_es.clone());
            } else if d.role != CulinaryRole::Condiment {
                missing.push(d.name_es.clone());
            }
        }
        if !uses.is_empty() {
            recipes.push(OnHandRecipe {
                id: r.id.clone(),
                uses,
                missing,
            });
        }
    }
    recipes.sort_by_key(|r| (std::cmp::Reverse(r.uses.len()), r.missing.len()));
    let mut choices: Vec<_> = choices.into_values().collect();
    choices.sort_by_key(|x| x.name.to_lowercase());
    Ok(OnHand {
        max: MAX_FOCUS as u32,
        chosen,
        choices,
        recipes,
    })
}

impl AppState {
    pub fn get_on_hand(&self) -> Result<OnHand, AppError> {
        self.require_food()?;
        self.food(|c| on_hand(c))
    }

    pub fn set_on_hand(&self, ids: &[String]) -> Result<OnHand, AppError> {
        self.require_food()?;
        self.food(|c| {
            repo::set_focus(c, ids)?;
            on_hand(c)
        })
    }
}

#[tauri::command(async)]
pub fn food_get_on_hand(state: State<'_, AppState>) -> Result<OnHand, AppError> {
    state.get_on_hand()
}

/// Replaces the chosen ingredients. Without any, the gallery is the usual one.
#[tauri::command(async)]
pub fn food_set_on_hand(state: State<'_, AppState>, ids: Vec<String>) -> Result<OnHand, AppError> {
    state.set_on_hand(&ids)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{food_id, ready};
    use super::*;

    #[test]
    fn the_recipes_that_use_the_most_go_first_and_say_what_is_missing() {
        let s = ready();
        assert!(s.get_on_hand().unwrap().recipes.is_empty());
        let spinach = food_id(&s, "spinach-raw");
        s.set_pantry(spinach, Some(200.0), None).unwrap();
        let o = s.get_on_hand().unwrap();
        let find = |n: &str| o.choices.iter().find(|c| c.name == n).unwrap();
        assert!(
            find("Espinacas").at_home && !find("Huevo").at_home,
            "{:?}",
            o.choices
        );
        let ids: Vec<String> = ["Garbanzos", "Espinacas", "Huevo"]
            .iter()
            .map(|n| find(n).id.clone())
            .collect();
        let o = s.set_on_hand(&ids).unwrap();
        assert_eq!(o.chosen, ids);
        assert!(o.recipes[0].uses.len() >= 2, "{:?}", o.recipes[0]);
        assert!(o
            .recipes
            .windows(2)
            .all(|w| w[0].uses.len() >= w[1].uses.len()));
        // It is remembered, and choosing none takes it off.
        assert_eq!(s.get_on_hand().unwrap(), o);
        assert!(s.set_on_hand(&[]).unwrap().recipes.is_empty());
        assert!(s.set_on_hand(&["nada".into()]).is_err());
    }
}
