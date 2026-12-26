//! Recipes: the gallery, one recipe with its amounts, what the user thinks of it and the
//! ingredients to confirm when there are allergies or a way of eating.

use body_os_food::db::{
    meals_repo::{self, MealDetail},
    planner_repo, preferences_repo, recipe_week_repo, recipes_repo,
};
use body_os_food::domain::composition::Basis;
use body_os_food::domain::engine::totals::find;
use body_os_food::domain::foods::{Allergen, Origin};
use body_os_food::domain::recipes::affinity::{FitIssue, RecipeFit};
use body_os_food::domain::recipes::steps::{parse_instructions, step_minutes};
use body_os_food::domain::recipes::{
    catalog, RecipeKind, RecipePhoto, RecipePreference, RecipeVideo,
};
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::foods::name_of;
use crate::commands::AppState;
use crate::error::AppError;

/// More than all the ingredients of the recipes together.
const MAX_REVIEWS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RecipeSuitability {
    Suitable,
    /// An ingredient has to be confirmed before it can be planned.
    NeedsReview,
    /// Something the user does not eat.
    Blocked,
}

impl From<&RecipeFit> for RecipeSuitability {
    fn from(f: &RecipeFit) -> Self {
        if !f.blocks.is_empty() {
            Self::Blocked
        } else if f.suitable {
            Self::Suitable
        } else {
            Self::NeedsReview
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RecipeCard {
    pub id: String,
    pub name: String,
    pub kind: RecipeKind,
    pub minutes: u32,
    /// Per serving; `null` when the foods are not ready yet.
    pub energy_kcal: Option<f64>,
    pub protein_g: Option<f64>,
    /// File in `/recipe-photos/`.
    pub photo: Option<String>,
    pub has_video: bool,
    pub ingredients: Vec<String>,
    pub preference: Option<RecipePreference>,
    /// 1 when it has something they like, -1 when it has something they do not, 0 otherwise.
    pub taste: i32,
    pub suitability: RecipeSuitability,
}

impl From<recipes_repo::RecipeSummary> for RecipeCard {
    fn from(r: recipes_repo::RecipeSummary) -> Self {
        let n = r.per_serving.as_ref();
        Self {
            energy_kcal: n.and_then(|n| n.energy_kcal),
            protein_g: n.and_then(|n| n.protein_g),
            photo: r.photo.map(|p| p.file),
            has_video: r.video.is_some(),
            taste: match (r.fit.raises.is_empty(), r.fit.lowers.is_empty()) {
                (_, false) => -1,
                (false, true) => 1,
                _ => 0,
            },
            suitability: (&r.fit).into(),
            id: r.id,
            name: r.name,
            kind: r.kind,
            minutes: r.minutes,
            ingredients: r.ingredient_names,
            preference: r.preference,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RecipeMedia {
    /// File in `/recipe-photos/`, or the video in the media protocol.
    pub file: String,
    pub title: String,
    pub author: String,
    pub license: String,
    pub license_url: Option<String>,
    pub source_url: String,
}

impl From<&RecipePhoto> for RecipeMedia {
    fn from(p: &RecipePhoto) -> Self {
        Self {
            file: p.file.clone(),
            title: p.title.clone(),
            author: p.author.clone(),
            license: p.license.clone(),
            license_url: p.license_url.clone(),
            source_url: p.source_url.clone(),
        }
    }
}

impl From<&RecipeVideo> for RecipeMedia {
    fn from(v: &RecipeVideo) -> Self {
        Self {
            file: v.file.clone(),
            title: v.title.clone(),
            author: v.author.clone(),
            license: v.license.clone(),
            license_url: v.license_url.clone(),
            source_url: v.source_url.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RecipeLine {
    pub name: String,
    pub amount: f64,
    /// `g` or `ml`.
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RecipeStep {
    pub text: String,
    /// Minutes the step mentions, for its timer.
    pub timer_min: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RecipeView {
    /// `null` for a meal of Food OS that did not come from a recipe.
    pub recipe_id: Option<String>,
    pub name: String,
    pub minutes: Option<u32>,
    /// Servings of the amounts below.
    pub servings: f64,
    /// For those servings.
    pub energy_kcal: Option<f64>,
    pub protein_g: Option<f64>,
    pub carbs_g: Option<f64>,
    pub fat_g: Option<f64>,
    pub ingredients: Vec<RecipeLine>,
    pub steps: Vec<RecipeStep>,
    pub photo: Option<RecipeMedia>,
    pub video: Option<RecipeMedia>,
    pub preference: Option<RecipePreference>,
    pub suitability: RecipeSuitability,
    /// Why it cannot be planned, or what has to be confirmed first.
    pub reasons: Vec<String>,
}

fn steps_of(steps: impl IntoIterator<Item = String>) -> Vec<RecipeStep> {
    steps
        .into_iter()
        .map(|text| RecipeStep {
            timer_min: step_minutes(&text),
            text,
        })
        .collect()
}

/// What forbids it or, if nothing does, what has to be confirmed.
fn reasons_of(blocks: &[FitIssue], needs_review: &[FitIssue]) -> Vec<String> {
    let list = if blocks.is_empty() {
        needs_review
    } else {
        blocks
    };
    list.iter()
        .map(
            |FitIssue {
                 ingredient,
                 message,
             }| format!("{ingredient}: {message}"),
        )
        .collect()
}

fn check_servings(servings: f64) -> EngineResult<f64> {
    body_os_food::domain::planner::check_servings("servings", servings)
}

fn from_catalog(conn: &Connection, id: &str, servings: f64) -> EngineResult<RecipeView> {
    check_servings(servings)?;
    let d = recipes_repo::detail(conn, id, &[])?;
    let per = |code: &str| {
        let total = find(&d.evaluation.as_ref()?.result.per_serving, code)?.value?;
        Some(total * servings)
    };
    let carbs = d.evaluation.as_ref().and_then(|e| {
        Some(e.result.energy.carbohydrate.grams.value? / e.result.servings * servings)
    });
    Ok(RecipeView {
        recipe_id: Some(d.recipe.id.clone()),
        name: d.recipe.name.clone(),
        minutes: Some(d.recipe.minutes),
        servings,
        energy_kcal: per("energy_kcal"),
        protein_g: per("protein"),
        carbs_g: carbs,
        fat_g: per("fat_total"),
        ingredients: d
            .ingredients
            .iter()
            .map(|i| RecipeLine {
                name: i.name.clone(),
                amount: i.grams / d.recipe.servings * servings,
                unit: "g".into(),
            })
            .collect(),
        steps: steps_of(d.recipe.steps.clone()),
        photo: d.photo.as_ref().map(RecipeMedia::from),
        video: d.video.as_ref().map(RecipeMedia::from),
        preference: d.preference,
        suitability: (&d.fit).into(),
        reasons: reasons_of(&d.fit.blocks, &d.fit.needs_review),
    })
}

/// A planned meal: the version that was planned, with its own servings. If the recipe changes
/// later, this one does not.
fn from_plan(conn: &Connection, meal: u32) -> EngineResult<RecipeView> {
    let entry = planner_repo::entry_ref(conn, i64::from(meal))?;
    let version_no: i64 = conn.query_row(
        "SELECT version_no FROM meal_version WHERE id = ?1",
        [entry.version_id],
        |r| r.get(0),
    )?;
    from_meal(
        conn,
        meals_repo::get_meal(conn, entry.meal_id, Some(version_no))?,
        entry.servings,
    )
}

/// A saved meal, in the version it was read, for some servings.
pub(super) fn from_meal(
    conn: &Connection,
    m: MealDetail,
    servings: f64,
) -> EngineResult<RecipeView> {
    // A recipe that left the catalog still has its planned copy.
    let base = (m.recipe_id.as_ref()).and_then(|id| from_catalog(conn, id, servings).ok());
    let result = &m.version.snapshot.result;
    let factor = servings / result.servings;
    let total = |code: &str| Some(find(&result.total, code)?.value? * factor);
    let mut ingredients = Vec::with_capacity(result.ingredients.len());
    for i in &result.ingredients {
        ingredients.push(RecipeLine {
            name: name_of(conn, &i.food.id, &i.food.name)?,
            amount: i.edible_as_weighed * factor,
            unit: match i.food.basis {
                Basis::Per100ml => "ml",
                _ => "g",
            }
            .into(),
        });
    }
    let issues = planner_repo::version_issues(conn, m.version.id)?;
    let steps = steps_of(parse_instructions(m.instructions.as_deref().unwrap_or("")));
    Ok(RecipeView {
        name: m.name,
        servings,
        energy_kcal: total("energy_kcal"),
        protein_g: total("protein"),
        carbs_g: result.energy.carbohydrate.grams.value.map(|v| v * factor),
        fat_g: total("fat_total"),
        ingredients,
        steps,
        minutes: base.as_ref().and_then(|b| b.minutes),
        photo: base.as_ref().and_then(|b| b.photo.clone()),
        video: base.as_ref().and_then(|b| b.video.clone()),
        preference: base.as_ref().and_then(|b| b.preference),
        suitability: if !issues.blocks.is_empty() {
            RecipeSuitability::Blocked
        } else if !issues.needs_review.is_empty() {
            RecipeSuitability::NeedsReview
        } else {
            RecipeSuitability::Suitable
        },
        reasons: reasons_of(&issues.blocks, &issues.needs_review),
        recipe_id: m.recipe_id,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct IngredientReview {
    pub food_id: String,
    pub name: String,
    pub origin: Option<Origin>,
    pub allergens: Vec<Allergen>,
    /// What it is usually made of has these ones: what to look for in the label.
    pub may_contain: Vec<Allergen>,
    /// The proposal is about this very ingredient, not about its family: the user only has to
    /// check it. Otherwise it depends on the brand.
    pub known: bool,
    pub recipe_count: u32,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct IngredientReviewInput {
    pub food_id: String,
    pub origin: Origin,
    pub allergens: Vec<Allergen>,
}

fn reviews(conn: &Connection) -> EngineResult<Vec<IngredientReview>> {
    Ok(recipe_week_repo::list_recipe_reviews(conn)?
        .into_iter()
        .map(|r| IngredientReview {
            food_id: r.food_id,
            name: r.name,
            origin: r.origin,
            allergens: r.allergens,
            may_contain: r.may_contain,
            known: r.from_catalog,
            recipe_count: r.recipe_count as u32,
        })
        .collect())
}

impl AppState {
    pub fn list_recipes(&self) -> Result<Vec<RecipeCard>, AppError> {
        self.food(|c| {
            Ok(recipes_repo::list(c)?
                .into_iter()
                .map(RecipeCard::from)
                .collect())
        })
    }

    /// A recipe of the catalog, or the one of a planned meal with its amounts.
    pub fn get_recipe(
        &self,
        recipe_id: Option<String>,
        meal_id: Option<u32>,
        servings: Option<f64>,
    ) -> Result<RecipeView, AppError> {
        self.food(|c| match (&recipe_id, meal_id) {
            (Some(id), None) => from_catalog(c, id, servings.unwrap_or(1.0)),
            (None, Some(meal)) => from_plan(c, meal),
            _ => Err(EngineError::validation(
                "recipeId",
                "Indica una receta o una comida.",
            )),
        })
    }

    pub fn set_recipe_preference(
        &self,
        recipe_id: &str,
        preference: Option<RecipePreference>,
    ) -> Result<(), AppError> {
        self.require_food()?;
        self.food(|c| recipes_repo::set_preference(c, recipe_id, preference))
    }

    pub fn list_ingredient_reviews(&self) -> Result<Vec<IngredientReview>, AppError> {
        self.food(|c| reviews(c))
    }

    /// Saves what the user has checked, all or nothing, and returns what is left. Only the
    /// ingredients that were asked about are accepted.
    pub fn confirm_ingredient_reviews(
        &self,
        confirmed: Vec<IngredientReviewInput>,
    ) -> Result<Vec<IngredientReview>, AppError> {
        self.require_food()?;
        self.food(|c| {
            if confirmed.is_empty() || confirmed.len() > MAX_REVIEWS {
                return Err(EngineError::validation(
                    "confirmed",
                    "Marca al menos un ingrediente.",
                ));
            }
            let asked = reviews(c)?;
            if confirmed
                .iter()
                .any(|r| !asked.iter().any(|a| a.food_id == r.food_id))
            {
                return Err(EngineError::validation(
                    "confirmed",
                    "La lista de ingredientes ha cambiado. Vuelve a abrirla.",
                ));
            }
            preferences_repo::review_all(
                c,
                confirmed
                    .into_iter()
                    .map(|r| preferences_repo::RestrictionReview {
                        food_ids: vec![r.food_id],
                        origin: r.origin,
                        allergens: r.allergens,
                    })
                    .collect(),
            )?;
            reviews(c)
        })
    }
}

/// Photos of the recipes for the credits: they do not need the database.
pub(crate) fn photo_file(recipe_id: Option<&str>) -> Option<String> {
    let photos = &catalog().ok()?.photos;
    photos.get(recipe_id?).map(|p| p.file.clone())
}

#[tauri::command(async)]
pub fn list_recipes(state: State<'_, AppState>) -> Result<Vec<RecipeCard>, AppError> {
    state.list_recipes()
}

#[tauri::command(async)]
pub fn get_recipe(
    state: State<'_, AppState>,
    recipe_id: Option<String>,
    meal_id: Option<u32>,
    servings: Option<f64>,
) -> Result<RecipeView, AppError> {
    state.get_recipe(recipe_id, meal_id, servings)
}

#[tauri::command(async)]
pub fn set_recipe_preference(
    state: State<'_, AppState>,
    recipe_id: String,
    preference: Option<RecipePreference>,
) -> Result<(), AppError> {
    state.set_recipe_preference(&recipe_id, preference)
}

#[tauri::command(async)]
pub fn list_ingredient_reviews(
    state: State<'_, AppState>,
) -> Result<Vec<IngredientReview>, AppError> {
    state.list_ingredient_reviews()
}

#[tauri::command(async)]
pub fn confirm_ingredient_reviews(
    state: State<'_, AppState>,
    confirmed: Vec<IngredientReviewInput>,
) -> Result<Vec<IngredientReview>, AppError> {
    state.confirm_ingredient_reviews(confirmed)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{allergic_to, plan, ready, MONDAY};
    use super::*;

    fn card<'a>(all: &'a [RecipeCard], id: &str) -> &'a RecipeCard {
        all.iter().find(|r| r.id == id).unwrap()
    }

    #[test]
    fn every_recipe_brings_its_values_and_its_ingredients() {
        let s = ready();
        let all = s.list_recipes().unwrap();
        assert!(all.len() >= 550);
        assert!(all
            .iter()
            .all(|r| r.energy_kcal.is_some() && r.suitability == RecipeSuitability::Suitable));
        let stew = card(&all, "lentil-stew");
        assert!(stew.photo.as_deref().is_some_and(|p| p.ends_with(".jpg")));
        assert!(stew
            .ingredients
            .iter()
            .any(|i| i.to_lowercase().contains("lentejas")));
        assert!(card(&all, "miso-soup-tofu").has_video);
    }

    /// A meal of Food OS made by hand, with salmon and a food that no recipe uses.
    #[test]
    fn a_meal_without_recipe_also_says_what_is_wrong_and_can_be_confirmed() {
        use body_os_food::domain::builder::{BuilderIngredient, MealDraft, PlateFormat};
        use body_os_food::domain::engine::{quantity::QuantityInput, CulinaryRole};
        let s = ready();
        let salmon = catalog().unwrap().def("salmon-cooked").fdc_id.clone();
        let (meal, past) = s
            .food(|c| {
                let id = |sql: &str, p: &str| c.query_row(sql, [p], |r| r.get::<_, String>(0));
                let fish = id("SELECT id FROM food WHERE source_food_id = ?1", &salmon)?;
                let used: Vec<&str> = catalog()?
                    .ingredients
                    .values()
                    .map(|d| d.fdc_id.as_str())
                    .collect();
                let mut others = c
                    .prepare(
                        "SELECT id, source_food_id FROM food
                         WHERE kind <> 'concept' AND concept_id IS NULL ORDER BY id",
                    )?
                    .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                    .filter_map(Result::ok)
                    .filter(|(_, fdc)| !used.contains(&fdc.as_str()))
                    .map(|(id, _)| id)
                    .collect::<Vec<_>>()
                    .into_iter();
                let (other, past) = (others.next().unwrap(), others.next().unwrap());
                let today = preferences_repo::today(c)?;
                let ing = |food_id: String, role| BuilderIngredient {
                    food_id,
                    quantity: QuantityInput::grams(100.0),
                    role: Some(role),
                    allocation: vec![],
                    locked: false,
                };
                let mut plan = |date: String, ingredients| {
                    let meal_id = meals_repo::save_meal(
                        c,
                        meals_repo::SaveMealInput {
                            meal_id: None,
                            name: "Lo de casa".into(),
                            draft: MealDraft {
                                format: PlateFormat::Plate,
                                servings: 1.0,
                                ingredients,
                                targets: vec![],
                                margin_pct: 5.0,
                            },
                            notes: None,
                            instructions: None,
                            tags: vec![],
                        },
                    )?
                    .id;
                    planner_repo::add_entry(
                        c,
                        planner_repo::AddEntryInput {
                            date,
                            slot_position: 1,
                            meal_id,
                            servings: None,
                            time_hhmm: None,
                        },
                    )
                };
                // Never logged and long gone: nobody is going to eat it.
                plan(
                    "2020-01-06".into(),
                    vec![ing(past.clone(), CulinaryRole::Other)],
                )?;
                let meal = plan(
                    today,
                    vec![
                        ing(fish, CulinaryRole::Protein),
                        ing(other, CulinaryRole::Other),
                    ],
                )?;
                Ok((meal, past))
            })
            .unwrap();
        let view = || s.get_recipe(None, Some(meal as u32), None).unwrap();
        assert_eq!(view().suitability, RecipeSuitability::Suitable);
        s.complete_food_setup(allergic_to(vec![Allergen::Fish]))
            .unwrap();
        let v = view();
        assert_eq!(v.suitability, RecipeSuitability::Blocked);
        assert_eq!(v.reasons.len(), 1, "{:?}", v.reasons);
        assert_eq!(v.reasons[0], "Salmón cocinado: Contiene pescado (alergia)");

        // With another allergy the salmon is fine and the rest can be confirmed in the list.
        s.complete_food_setup(allergic_to(vec![Allergen::Celery]))
            .unwrap();
        assert_eq!(view().suitability, RecipeSuitability::NeedsReview);
        let all = s.list_ingredient_reviews().unwrap();
        assert!(all.iter().all(|r| r.food_id != past));
        let yes = all
            .into_iter()
            .map(|r| IngredientReviewInput {
                food_id: r.food_id,
                origin: r.origin.unwrap_or(Origin::Plant),
                allergens: r
                    .allergens
                    .into_iter()
                    .filter(|a| *a != Allergen::Celery)
                    .collect(),
            })
            .collect();
        assert!(s.confirm_ingredient_reviews(yes).unwrap().is_empty());
        assert_eq!(view().suitability, RecipeSuitability::Suitable);
    }

    #[test]
    fn a_recipe_shows_the_amounts_of_the_servings() {
        let s = ready();
        let one = s
            .get_recipe(Some("lentil-stew".into()), None, None)
            .unwrap();
        let more = s
            .get_recipe(Some("lentil-stew".into()), None, Some(1.5))
            .unwrap();
        for (a, b) in one.ingredients.iter().zip(&more.ingredients) {
            assert!((a.amount * 1.5 - b.amount).abs() < 1e-9);
        }
        assert!((one.energy_kcal.unwrap() * 1.5 - more.energy_kcal.unwrap()).abs() < 1e-6);
        assert!(one.steps.iter().any(|x| x.timer_min.is_some()));
        assert!(one
            .photo
            .is_some_and(|p| !p.author.is_empty() && !p.license.is_empty()));
        assert!(s.get_recipe(None, None, None).is_err());
        assert!(s.get_recipe(Some("nope".into()), None, None).is_err());
        assert!(s
            .get_recipe(Some("lentil-stew".into()), None, Some(0.0))
            .is_err());
    }

    #[test]
    fn a_planned_meal_is_cooked_with_its_own_amounts() {
        let s = ready();
        let m = plan(&s, MONDAY, 1, "lentil-stew", 1.5);
        let planned = s.get_recipe(None, Some(m.id), None).unwrap();
        let catalog = s
            .get_recipe(Some("lentil-stew".into()), None, Some(1.5))
            .unwrap();
        assert_eq!(planned.servings, 1.5);
        assert_eq!(planned.steps, catalog.steps);
        for (a, b) in planned.ingredients.iter().zip(&catalog.ingredients) {
            assert_eq!(a.name, b.name);
            assert!((a.amount - b.amount).abs() < 1e-9, "{}", a.name);
        }
        assert!((planned.energy_kcal.unwrap() - m.energy_kcal.unwrap()).abs() < 1e-6);
        assert_eq!(planned.photo, catalog.photo);
    }

    #[test]
    fn a_disliked_recipe_is_not_offered_and_what_was_planned_stays() {
        let s = ready();
        let m = plan(&s, MONDAY, 2, "salmon-teriyaki-plate", 1.0);
        s.set_recipe_preference("salmon-teriyaki-plate", Some(RecipePreference::Dislike))
            .unwrap();
        assert_eq!(
            card(&s.list_recipes().unwrap(), "salmon-teriyaki-plate").preference,
            Some(RecipePreference::Dislike)
        );
        assert!(s
            .list_meal_options(2)
            .unwrap()
            .iter()
            .all(|o| o.recipe.id != "salmon-teriyaki-plate"));
        let day = s.get_food_day(MONDAY).unwrap();
        assert_eq!(day.meals[0].id, m.id);
        s.set_recipe_preference("salmon-teriyaki-plate", None)
            .unwrap();
        assert!(s.set_recipe_preference("nope", None).is_err());
    }

    /// With an allergy nothing is used until its ingredients are confirmed, and what has the
    /// allergen is never planned.
    #[test]
    fn an_allergy_blocks_and_asks_to_confirm_the_rest() {
        let s = ready();
        s.complete_food_setup(allergic_to(vec![Allergen::Fish]))
            .unwrap();
        let all = s.list_recipes().unwrap();
        let salmon = card(&all, "salmon-teriyaki-plate");
        assert_eq!(salmon.suitability, RecipeSuitability::Blocked);
        let sheet = s
            .get_recipe(Some("salmon-teriyaki-plate".into()), None, None)
            .unwrap();
        assert!(
            sheet
                .reasons
                .iter()
                .any(|r| r.to_lowercase().contains("pescado")),
            "{:?}",
            sheet.reasons
        );
        let input = |id: &str| super::super::PlanMealInput {
            date: MONDAY.into(),
            slot: 1,
            recipe_id: id.into(),
            servings: None,
            start_min: None,
            replace_id: None,
        };
        assert!(s.plan_recipe(input("salmon-teriyaki-plate")).is_err());
        assert_eq!(
            card(&all, "lentil-stew").suitability,
            RecipeSuitability::NeedsReview
        );
        assert!(s.plan_recipe(input("lentil-stew")).is_err());

        let asked = s.list_ingredient_reviews().unwrap();
        assert!(asked.iter().any(|r| !r.known) && asked.iter().any(|r| r.known));
        assert!(s.confirm_ingredient_reviews(vec![]).is_err());
        let unknown = vec![IngredientReviewInput {
            food_id: "user:otro".into(),
            origin: Origin::Plant,
            allergens: vec![],
        }];
        assert!(s.confirm_ingredient_reviews(unknown).is_err());
        let left = s
            .confirm_ingredient_reviews(
                asked
                    .iter()
                    .filter(|r| r.known)
                    .map(|r| IngredientReviewInput {
                        food_id: r.food_id.clone(),
                        origin: r.origin.unwrap(),
                        allergens: r.allergens.clone(),
                    })
                    .collect(),
            )
            .unwrap();
        assert!(left.iter().all(|r| !r.known));
        // Its broth depends on the brand: until the user says what it has, it is not used.
        let sheet = s
            .get_recipe(Some("lentil-stew".into()), None, None)
            .unwrap();
        assert_eq!(sheet.suitability, RecipeSuitability::NeedsReview);
        assert_eq!(sheet.reasons.len(), 1, "{:?}", sheet.reasons);
        assert!(s.plan_recipe(input("lentil-stew")).is_err());
        let rest = left.into_iter().map(|r| IngredientReviewInput {
            food_id: r.food_id,
            origin: Origin::Plant,
            allergens: vec![],
        });
        assert!(s
            .confirm_ingredient_reviews(rest.collect())
            .unwrap()
            .is_empty());
        assert!(s.plan_recipe(input("lentil-stew")).is_ok());
        assert!(s.plan_recipe(input("salmon-teriyaki-plate")).is_err());
    }
}
