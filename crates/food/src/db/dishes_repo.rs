//! Platos propios de Plan OS: las comidas guardadas de la Fase 4 que el usuario ha creado o
//! adaptado. Las copias que se crean solas al planificar una receta no lo son y no se listan.
use rusqlite::{params, Connection};

use super::meals_repo::{self, MealQuery, MealSummary, SaveMealInput};
use super::planner_repo;
use super::recipe_week_repo::{place, put};
use super::repo;
use crate::domain::planner::dates;
use crate::domain::planner::recipe_week::servings_for;
use crate::domain::recipes::catalog;
use crate::error::{AppError, AppResult};

/// Etiqueta de un plato archivado. El motor no borra comidas y así no hace falta otra tabla.
pub const ARCHIVED_TAG: &str = "archivado";

/// `adaptations_json` de un plato adaptado a mano desde una receta: distinto de `[]`, para que la
/// receta no lo reutilice al planificarse.
pub(super) const EDITED: &str = r#"[{"edited":true}]"#;

/// Copia sin tocar de una receta, creada al planificarla.
const PLANNING_COPY: &str = "SELECT o.meal_id FROM meal_recipe_origin o
    WHERE o.adaptations_json = '[]'
      AND (SELECT MAX(version_no) FROM meal_version WHERE meal_id = o.meal_id) = 1";

#[derive(Debug, Clone)]
pub struct DishSummary {
    pub meal: MealSummary,
    pub archived: bool,
    /// Nombre de la receta de la que sale.
    pub adapted_from: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DishOption {
    pub dish: DishSummary,
    /// Raciones que mejor encajan con el objetivo de la franja.
    pub servings: f64,
    pub energy_kcal: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct PlanDishInput {
    pub date: String,
    pub slot_position: usize,
    pub meal_id: i64,
    pub servings: Option<f64>,
    pub time_hhmm: Option<String>,
    pub replace_entry_id: Option<i64>,
}

/// Receta (id y nombre) de la que sale un plato, si sigue en el catálogo.
pub fn adapted_from(conn: &Connection, meal_id: i64) -> AppResult<Option<(String, String)>> {
    let c = catalog()?;
    let id: Vec<String> = conn
        .prepare_cached("SELECT recipe_id FROM meal_recipe_origin WHERE meal_id = ?1")?
        .query_map([meal_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(id
        .first()
        .and_then(|id| c.recipe(id).ok())
        .map(|r| (r.id.clone(), r.name.clone())))
}

pub fn list(conn: &Connection) -> AppResult<Vec<DishSummary>> {
    let copies: std::collections::HashSet<i64> = conn
        .prepare(PLANNING_COPY)?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    meals_repo::list_meals(conn, &MealQuery::default())?
        .into_iter()
        .filter(|m| !copies.contains(&m.id))
        .map(|mut meal| {
            let archived = meal.tags.iter().any(|t| t == ARCHIVED_TAG);
            meal.tags.retain(|t| t != ARCHIVED_TAG);
            Ok(DishSummary {
                adapted_from: adapted_from(conn, meal.id)?.map(|(_, name)| name),
                archived,
                meal,
            })
        })
        .collect()
}

/// Guarda un plato nuevo o una versión nueva del que ya existe. `recipe_id`: receta de la que se
/// adapta; solo cuenta al crearlo.
pub fn save(
    conn: &mut Connection,
    mut input: SaveMealInput,
    recipe_id: Option<&str>,
) -> AppResult<i64> {
    input
        .tags
        .retain(|t| t.trim().to_lowercase() != ARCHIVED_TAG);
    if let Some(id) = input.meal_id {
        if is_archived(conn, id)? {
            input.tags.push(ARCHIVED_TAG.into());
        }
    }
    let new = input.meal_id.is_none();
    let c = catalog()?;
    let recipe = match recipe_id.filter(|_| new) {
        Some(id) => Some(c.recipe(id)?),
        None => None,
    };
    let at = repo::now(conn)?;
    let tx = conn.transaction()?;
    let id = meals_repo::write_meal(&tx, input)?;
    if let Some(r) = recipe {
        tx.execute(
            "INSERT INTO meal_recipe_origin (meal_id, recipe_id, recipe_catalog_version, adaptations_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, r.id, c.version, EDITED, at],
        )?;
    }
    tx.commit()?;
    meals_repo::after_meal_saved(conn, id)?;
    Ok(id)
}

fn is_archived(conn: &Connection, id: i64) -> AppResult<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM meal_tag WHERE meal_id = ?1 AND tag = ?2)",
        params![id, ARCHIVED_TAG],
        |r| r.get(0),
    )?)
}

/// Archivado, deja de ofrecerse; lo planificado y lo registrado no cambian.
pub fn set_archived(conn: &mut Connection, id: i64, archived: bool) -> AppResult<()> {
    let mut tags = meals_repo::get_meal(conn, id, None)?.tags;
    tags.retain(|t| t != ARCHIVED_TAG);
    if archived {
        tags.push(ARCHIVED_TAG.into());
    }
    meals_repo::set_tags(conn, id, &tags)?;
    Ok(())
}

/// Platos que se pueden poner en una franja, los más parecidos a su energía primero.
pub fn options(conn: &Connection, slot_position: usize) -> AppResult<Vec<DishOption>> {
    let defs = planner_repo::slots(conn)?;
    let target = planner_repo::slot_def(&defs, slot_position)?
        .targets
        .energy_kcal;
    let mut out = vec![];
    for dish in list(conn)?.into_iter().filter(|d| !d.archived) {
        let (version, _) = planner_repo::latest_version(conn, dish.meal.id)?;
        let issues = planner_repo::version_issues(conn, version)?;
        if !issues.blocks.is_empty() || !issues.needs_review.is_empty() {
            continue;
        }
        let energy = dish.meal.energy_kcal_per_serving;
        let servings = servings_for(energy, target);
        out.push(DishOption {
            energy_kcal: energy.map(|e| e * servings),
            servings,
            dish,
        });
    }
    let gap = |o: &DishOption| match (o.energy_kcal, target) {
        (Some(e), Some(t)) => (e - t).abs(),
        _ => f64::MAX,
    };
    out.sort_by(|a, b| {
        gap(a)
            .total_cmp(&gap(b))
            .then_with(|| a.dish.meal.name.cmp(&b.dish.meal.name))
    });
    Ok(out)
}

/// Pone un plato en una franja y, si se indica, quita la entrada que sustituye.
pub fn plan(conn: &mut Connection, input: PlanDishInput) -> AppResult<i64> {
    let p = place(
        conn,
        input.date,
        input.slot_position,
        input.time_hhmm,
        input.replace_entry_id,
    )?;
    let dish = meals_repo::get_meal(conn, input.meal_id, None)?;
    if dish.tags.iter().any(|t| t == ARCHIVED_TAG) {
        return Err(AppError::validation(
            "mealId",
            "Este plato está archivado: recupéralo para planificarlo.",
        ));
    }
    let energy = dish
        .versions
        .first()
        .and_then(|v| v.energy_kcal_per_serving);
    put(conn, p, input.meal_id, input.servings, energy)
}

/// Comidas pendientes desde `from` que siguen con una versión anterior del plato.
pub fn outdated_entries(conn: &Connection, meal_id: i64, from: &str) -> AppResult<Vec<i64>> {
    dates::parse("today", from)?;
    let (latest, _) = planner_repo::latest_version(conn, meal_id)?;
    Ok(conn
        .prepare_cached(
            "SELECT e.id FROM plan_entry e
             WHERE e.meal_id = ?1 AND e.date >= ?2 AND e.meal_version_id <> ?3
               AND NOT EXISTS (
                 SELECT 1 FROM meal_log l WHERE l.plan_entry_id = e.id
                   AND NOT EXISTS (SELECT 1 FROM meal_log_void x WHERE x.log_id = l.id))
             ORDER BY e.date, e.id",
        )?
        .query_map(params![meal_id, from, latest], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

/// Pasa esas comidas a la versión nueva. Devuelve cuántas han cambiado.
pub fn update_entries(conn: &mut Connection, meal_id: i64, from: &str) -> AppResult<u32> {
    match outdated_entries(conn, meal_id, from)?.first() {
        Some(id) => planner_repo::use_latest_version(conn, *id, Some(from.into())),
        None => Ok(0),
    }
}
