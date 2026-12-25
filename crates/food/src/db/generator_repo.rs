//! Datos para el generador (Fase 6): candidatos con registro del motor, veredicto de preferencias
//! (Fase 5), atributos del usuario (precio, tiempo) y rol culinario. Solo lectura. La resolución del
//! modelo se hace fuera del bloqueo de la BD (`commands::generator`).
use std::collections::{BTreeMap, HashMap};

use rusqlite::Connection;

use super::{calc_repo, foods_repo, preferences_repo, recipes_repo, shopping_repo};
use crate::domain::composition::{enum_str, Basis};
use crate::domain::engine::food::CalcFood;
use crate::domain::engine::ingredient::{calculate_ingredient, IngredientInput};
use crate::domain::engine::quantity::{QuantityInput, QuantityUnit};
use crate::domain::engine::CulinaryRole;
use crate::domain::generator::roles::suggest_role;
use crate::domain::generator::{
    Candidate, CandidateInput, GenerationRequest, OptimizeAction, OptimizeRequest,
};
use crate::domain::meals::MealType;
use crate::domain::planner::recipe_week;
use crate::domain::preferences::{evaluate, rank_candidates, PreferenceContext};
use crate::domain::recipes;
use crate::domain::shopping::cost::cost_of;
use crate::domain::shopping::{purchase_use, UseOrigin};
use crate::error::AppResult;

/// Máximo de candidatos que FOOD OS propone cuando el usuario no elige ingredientes.
pub const AUTO_POOL: usize = 40;
const AUTO_SCAN: usize = 300;

/// Lo que cuesta un kilo (o un litro) del alimento en el plato, en la moneda del usuario y con las
/// mismas reglas que la compra: un kilo sin piel ni hueso es más de un kilo comprado, y de lo que se
/// pesa ya cocinado sin saber cuánto era en crudo no se sabe. Un precio en otra moneda no se puede
/// sumar.
fn price_of(conn: &Connection, food: &CalcFood) -> AppResult<Option<f64>> {
    let own = shopping_repo::currency(conn)?;
    let price = shopping_repo::current_price(conn, &food.id)?.filter(|p| p.currency == own);
    if price.is_none() {
        return Ok(None);
    }
    let quantity = QuantityInput {
        unit: match food.basis {
            Basis::Per100ml => QuantityUnit::Ml,
            Basis::Per100g => QuantityUnit::G,
        },
        ..QuantityInput::grams(1000.0)
    };
    let input = IngredientInput {
        food_id: food.id.clone(),
        quantity,
        role: None,
        allocation: vec![],
    };
    let used = purchase_use(
        &shopping_repo::load_food_info(conn, &food.id)?,
        &calculate_ingredient(food, &input, 0)?,
        UseOrigin::none(),
    );
    Ok(cost_of(used.measure, used.qty, price.as_ref()))
}

fn candidate(
    conn: &Connection,
    ctx: &PreferenceContext,
    input: CandidateInput,
) -> AppResult<Candidate> {
    Ok(candidate_with_facts(conn, ctx, input)?.0)
}

fn candidate_with_facts(
    conn: &Connection,
    ctx: &PreferenceContext,
    input: CandidateInput,
) -> AppResult<(Candidate, crate::domain::preferences::FoodFacts)> {
    let food = calc_repo::load_calc_food(conn, &input.food_id)?;
    let facts = preferences_repo::food_facts(conn, &input.food_id)?;
    let verdict = evaluate(&facts, ctx);
    let facts_out = facts.clone();
    let attrs = preferences_repo::get_attributes(conn, &input.food_id)?;
    let summary = foods_repo::summary(conn, &input.food_id)?;
    let role = food.culinary_role.or_else(|| {
        suggest_role(
            &summary.name,
            summary.category.as_deref(),
            summary.food_group.as_deref(),
        )
    });
    Ok((
        Candidate {
            input,
            verdict,
            role,
            price_per_kg: price_of(conn, &food)?,
            food,
            prep_minutes: attrs.prep_minutes,
        },
        facts_out,
    ))
}

fn blank(id: &str) -> CandidateInput {
    CandidateInput {
        food_id: id.to_string(),
        min_g: None,
        max_g: None,
        locked_g: None,
        required: false,
        preferred: false,
        role: None,
    }
}

/// Conjunto propuesto: registros con nutrientes que el usuario prefiere, tiene en la despensa o
/// suele tener; filtrados por exclusiones y ordenados por el ranking de la Fase 5, cubriendo roles.
fn auto_pool(conn: &Connection, ctx: &PreferenceContext) -> AppResult<Vec<Candidate>> {
    let ids: Vec<String> = conn
        .prepare(&format!(
            "SELECT f.id FROM food f
             JOIN food_nutrient ne ON ne.food_id = f.id AND ne.nutrient_code = 'energy_kcal' AND ne.value IS NOT NULL
             WHERE f.kind <> 'concept' AND f.superseded_by_food_id IS NULL
               AND EXISTS (SELECT 1 FROM (
                      SELECT food_id FROM food_preference WHERE level IN ('love', 'like')
                      UNION SELECT food_id FROM pantry_item
                      UNION SELECT food_id FROM food_availability WHERE status IN ('always', 'usually')
                    ) k WHERE k.food_id = f.id OR k.food_id = f.concept_id)
             ORDER BY f.id LIMIT {AUTO_SCAN}"
        ))?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut all = Vec::with_capacity(ids.len());
    let mut facts = Vec::with_capacity(ids.len());
    for id in &ids {
        let (c, f) = candidate_with_facts(conn, ctx, blank(id))?;
        all.push(c);
        facts.push(f);
    }
    let allowed = crate::domain::preferences::filter_candidates(&facts, ctx);
    let ranked = rank_candidates(allowed);
    let by_id: HashMap<&str, &Candidate> = all.iter().map(|c| (c.food.id.as_str(), c)).collect();
    // Reparto por rol: hasta 8 por rol en orden de ranking, y se completa hasta AUTO_POOL.
    let mut per_role: HashMap<Option<crate::domain::engine::food::CulinaryRole>, usize> =
        HashMap::new();
    let mut out: Vec<Candidate> = vec![];
    for (f, _, _) in &ranked {
        let c = by_id[f.id.as_str()];
        let n = per_role.entry(c.role).or_default();
        if *n < 8 && out.len() < AUTO_POOL {
            *n += 1;
            out.push(c.clone());
        }
    }
    for (f, _, _) in &ranked {
        if out.len() >= AUTO_POOL {
            break;
        }
        if !out.iter().any(|c| c.food.id == f.id) {
            out.push(by_id[f.id.as_str()].clone());
        }
    }
    Ok(out)
}

/// Candidatos de la petición (los elegidos por el usuario, o el conjunto propuesto si no eligió).
pub fn generation_candidates(
    conn: &Connection,
    req: &GenerationRequest,
) -> AppResult<(Vec<Candidate>, bool)> {
    let ctx = preferences_repo::load_context(conn)?;
    if req.candidates.is_empty() {
        return Ok((auto_pool(conn, &ctx)?, true));
    }
    let mut out = Vec::with_capacity(req.candidates.len());
    for c in &req.candidates {
        out.push(candidate(conn, &ctx, c.clone())?);
    }
    Ok((out, false))
}

/// Alimentos de cada tipo que se ofrecen a la vez: con más, el cálculo tarda y no propone mejor.
const PER_ROLE: usize = 10;
/// Por debajo, en las recetas adereza (ajo, alcaparras, parmesano) y no hace de proteína, hidrato
/// ni verdura del plato. *Criterio de Plan OS*.
const MAIN_G: f64 = 40.0;

/// Gramos por ración de un ingrediente en las recetas que van con una comida del día.
struct Servings {
    role: CulinaryRole,
    /// En orden; nunca vacío.
    grams: Vec<f64>,
}

impl Servings {
    fn makes_a_dish(&self) -> bool {
        match self.role {
            CulinaryRole::Condiment | CulinaryRole::Other => false,
            CulinaryRole::AddedFat => true,
            _ => self.grams[self.grams.len() / 2] >= MAIN_G,
        }
    }

    /// De algo menos que la ración más pequeña a algo más que la más grande.
    fn limits(&self) -> (Option<f64>, Option<f64>) {
        let (first, last) = (self.grams[0], self.grams[self.grams.len() - 1]);
        (Some((first * 0.8).round()), Some((last * 1.5).round()))
    }
}

fn servings<'a>(
    c: &'a recipes::Catalog,
    meal_type: MealType,
) -> impl Iterator<Item = (&'a str, f64)> + 'a {
    c.recipes
        .iter()
        .filter(move |r| recipe_week::fits(meal_type, r.kind))
        .flat_map(|r| {
            let per = |g: f64| g / r.servings;
            r.ingredients
                .iter()
                .map(move |i| (i.key.as_str(), per(i.grams)))
        })
}

/// Lo que hace un plato, por tipo: primero lo que más se usa en las recetas.
fn by_role(c: &recipes::Catalog, meal_type: MealType) -> BTreeMap<String, Vec<(&str, Servings)>> {
    let mut all: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for (key, g) in servings(c, meal_type) {
        all.entry(key).or_default().push(g);
    }
    let mut out: BTreeMap<String, Vec<(&str, Servings)>> = BTreeMap::new();
    for (key, mut grams) in all {
        grams.sort_by(f64::total_cmp);
        let role = c.def(key).role;
        let s = Servings { role, grams };
        if s.makes_a_dish() {
            out.entry(enum_str(role)).or_default().push((key, s));
        }
    }
    for v in out.values_mut() {
        v.sort_by_key(|(key, s)| (std::cmp::Reverse(s.grams.len()), *key));
    }
    out
}

/// Las raciones de un alimento, si es de los que citan las recetas.
fn servings_of(
    conn: &Connection,
    c: &recipes::Catalog,
    meal_type: MealType,
    food_id: &str,
) -> AppResult<Option<Servings>> {
    let (source, id): (String, Option<String>) = conn.query_row(
        "SELECT source_id, source_food_id FROM food WHERE id = ?1",
        [food_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let Some(def) = id.and_then(|id| {
        recipes::defs_for_source(&source, &id)
            .ok()?
            .first()
            .copied()
    }) else {
        return Ok(None);
    };
    let mut grams: Vec<f64> = servings(c, meal_type)
        .filter(|(key, _)| *key == def.key)
        .map(|(_, g)| g)
        .collect();
    grams.sort_by(f64::total_cmp);
    Ok((!grams.is_empty()).then_some(Servings {
        role: def.role,
        grams,
    }))
}

/// Candidatos para proponer platos de una franja: los que pide el usuario, los que le gustan o suele
/// tener y los ingredientes de las recetas que encajan en esa comida. Sin lo que no come.
pub fn dish_candidates(
    conn: &Connection,
    meal_type: MealType,
    chosen: &[String],
    round: u32,
) -> AppResult<Vec<Candidate>> {
    let ctx = preferences_repo::load_context(conn)?;
    let mut out: Vec<Candidate> = vec![];
    for id in chosen {
        if out.iter().any(|c| &c.food.id == id) {
            continue;
        }
        // Lo que pide va en el plato aunque en las recetas solo aderece.
        let known = servings_of(conn, recipes::catalog()?, meal_type, id)?;
        let (min_g, max_g) = known.map_or((None, None), |s| s.limits());
        let input = CandidateInput {
            required: true,
            preferred: true,
            min_g,
            max_g,
            ..blank(id)
        };
        out.push(candidate(conn, &ctx, input)?);
    }
    let c = recipes::catalog()?;
    let mut more = vec![];
    for mut x in auto_pool(conn, &ctx)? {
        // Lo que le gusta o tiene en casa entra siempre, en las cantidades de las recetas.
        match servings_of(conn, c, meal_type, &x.food.id)? {
            Some(s) if !s.makes_a_dish() => continue,
            Some(s) => (x.input.min_g, x.input.max_g) = s.limits(),
            None => {}
        }
        more.push(x);
    }
    for (_, mut keys) in by_role(c, meal_type) {
        let n = keys.len();
        // Otra tanda: los siguientes de cada tipo, y vuelta a empezar.
        keys.rotate_left((round as usize * PER_ROLE) % n.max(1));
        for (key, s) in keys.into_iter().take(PER_ROLE) {
            let def = c.def(key);
            if let Some(id) = recipes_repo::resolve(conn, def)? {
                let id = foods_repo::current(conn, &id)?;
                let (min_g, max_g) = s.limits();
                let input = CandidateInput {
                    role: Some(def.role),
                    min_g,
                    max_g,
                    ..blank(&id)
                };
                more.push(candidate(conn, &ctx, input)?);
            }
        }
    }
    for c in more {
        // Sin revisar o no apto: fuera, igual que en las recetas.
        let ok = c.verdict.allowed && c.verdict.warnings.is_empty();
        if ok && !out.iter().any(|o| o.food.id == c.food.id) {
            out.push(c);
        }
    }
    Ok(out)
}

/// Candidatos de cada alimento del borrador, del sustituto y de los extra.
pub fn optimize_candidates(
    conn: &Connection,
    req: &OptimizeRequest,
) -> AppResult<HashMap<String, Candidate>> {
    let ctx = preferences_repo::load_context(conn)?;
    let mut ids: Vec<&str> = req
        .draft
        .ingredients
        .iter()
        .map(|i| i.food_id.as_str())
        .collect();
    if let OptimizeAction::Replace { food_id, .. } = &req.action {
        ids.push(food_id);
    }
    ids.extend(req.extra_food_ids.iter().map(String::as_str));
    let mut out = HashMap::new();
    for id in ids {
        if !out.contains_key(id) {
            out.insert(id.to_string(), candidate(conn, &ctx, blank(id))?);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::foods_repo::{create_custom, CustomFoodInput, NutrientInput};
    use crate::db::open_in_memory;
    use crate::domain::builder::TargetMetric;
    use crate::domain::composition::{Basis, PreparationState};
    use crate::domain::generator::microlp_solver::MicroLpSolver;
    use crate::domain::generator::{generate, GenStatus, GenTarget, Level};

    /// Alimentos SINTÉTICOS (valores inventados) creados como personalizados.
    fn add(c: &mut Connection, name: &str, cat: &str, v: [f64; 5]) -> String {
        let codes = [
            "energy_kcal",
            "protein",
            "carbohydrate_total",
            "fat_total",
            "fiber",
        ];
        create_custom(
            c,
            CustomFoodInput {
                name: name.into(),
                preparation_state: PreparationState::Unspecified,
                basis: Basis::Per100g,
                brand: None,
                barcode: None,
                category: Some(cat.into()),
                scientific_name: None,
                aliases: vec![],
                serving_size: None,
                serving_label: None,
                nutrients: codes
                    .iter()
                    .zip(v)
                    .map(|(code, value)| NutrientInput {
                        code: (*code).into(),
                        value: Some(value),
                        status: None,
                    })
                    .collect(),
                notes: None,
            },
        )
        .unwrap()
        .summary
        .id
    }

    fn req(ids: &[String]) -> GenerationRequest {
        let mut r: GenerationRequest =
            serde_json::from_value(serde_json::json!({ "targets": [] })).unwrap();
        r.targets = vec![
            GenTarget {
                metric: TargetMetric::EnergyKcal,
                value: 550.0,
                level: Level::Hard,
            },
            GenTarget {
                metric: TargetMetric::ProteinG,
                value: 35.0,
                level: Level::Preferred,
            },
        ];
        r.candidates = ids.iter().map(|i| blank(i)).collect();
        r
    }

    #[test]
    fn el_precio_de_un_candidato_es_el_de_la_compra() {
        let mut c = open_in_memory();
        let id = add(
            &mut c,
            "Sintético pescado",
            "fish_seafood",
            [120.0, 20.0, 0.0, 4.0, 0.0],
        );
        let price = |c: &Connection| {
            let ctx = preferences_repo::load_context(c).unwrap();
            candidate(c, &ctx, blank(&id)).unwrap().price_per_kg
        };
        assert_eq!(price(&c), None);
        shopping_repo::add_price(
            &c,
            shopping_repo::PriceInput {
                food_id: id.clone(),
                price: 10.0,
                per: crate::domain::shopping::cost::PricePer::Kg,
                currency: None,
                source_note: None,
                recorded_on: None,
            },
        )
        .unwrap();
        assert_eq!(price(&c), Some(10.0));
        let set = |c: &Connection, sql: &str| {
            c.execute(&format!("UPDATE food SET {sql} WHERE id = ?1"), [&id])
                .unwrap()
        };
        c.execute_batch("DROP TRIGGER food_provenance_immutable")
            .unwrap();
        // La mitad se tira: el kilo que se come sale por el doble.
        set(&c, "edible_portion_pct = 50");
        assert_eq!(price(&c), Some(20.0));
        // Pesado ya cocinado, sin saber cuánto era en crudo: tampoco en Gastos tiene precio.
        set(&c, "preparation_state = 'roasted'");
        assert_eq!(price(&c), None);
        set(&c, "preparation_state = 'raw'");
        shopping_repo::set_currency(&c, "$").unwrap();
        assert_eq!(price(&c), None, "en otra moneda no se suma");
    }

    #[test]
    fn candidatos_con_rol_preferencias_y_exclusiones() {
        let mut c = open_in_memory();
        let hc = add(
            &mut c,
            "Sintético cereal",
            "cereals_grains",
            [360.0, 7.0, 80.0, 1.0, 1.5],
        );
        let prot = add(
            &mut c,
            "Sintético proteína",
            "meat_poultry",
            [165.0, 31.0, 0.0, 3.6, 0.0],
        );
        let veg = add(
            &mut c,
            "Sintético verdura",
            "vegetables",
            [35.0, 2.4, 7.0, 0.4, 3.3],
        );
        c.execute(
            "INSERT INTO exclusion_rule (kind, scope, scope_value, created_at) VALUES ('personal', 'food', ?1, '2026-12-10T00:00:00Z')",
            [&prot],
        )
        .unwrap();
        let (cands, auto) =
            generation_candidates(&c, &req(&[hc.clone(), prot.clone(), veg.clone()])).unwrap();
        assert!(!auto);
        assert_eq!(cands.len(), 3);
        let p = cands.iter().find(|x| x.food.id == prot).unwrap();
        assert!(!p.verdict.allowed);
        let h = cands.iter().find(|x| x.food.id == hc).unwrap();
        assert_eq!(
            h.role,
            Some(crate::domain::engine::food::CulinaryRole::Carbohydrate)
        );
        let res = generate(&req(&[hc, prot.clone(), veg]), &cands, &MicroLpSolver);
        assert!(
            matches!(res.status, GenStatus::Optimal | GenStatus::Feasible),
            "{res:?}"
        );
        assert!(res
            .solutions
            .iter()
            .all(|s| s.items.iter().all(|i| i.food_id != prot)));
        assert!(res.discarded.iter().any(|d| d.food_id == prot));
    }

    #[test]
    fn conjunto_propuesto_sale_de_preferidos_y_despensa() {
        let mut c = open_in_memory();
        let hc = add(
            &mut c,
            "Sintético cereal",
            "cereals_grains",
            [360.0, 7.0, 80.0, 1.0, 1.5],
        );
        let _otro = add(
            &mut c,
            "Sintético sin preferencia",
            "vegetables",
            [20.0, 1.0, 4.0, 0.2, 1.5],
        );
        c.execute(
            "INSERT INTO food_preference (food_id, level, updated_at) VALUES (?1, 'love', '2026-12-10T00:00:00Z')",
            [&hc],
        )
        .unwrap();
        let (cands, auto) = generation_candidates(&c, &req(&[])).unwrap();
        assert!(auto);
        assert_eq!(
            cands.iter().map(|x| x.food.id.clone()).collect::<Vec<_>>(),
            vec![hc]
        );
    }

    #[test]
    fn conjunto_propuesto_incluye_lo_vinculado_a_un_concepto_preferido() {
        let mut c = open_in_memory();
        let arroz = add(
            &mut c,
            "Sintético arroz",
            "cereals_grains",
            [360.0, 7.0, 80.0, 1.0, 1.5],
        );
        // Favorito elegido en el onboarding (concepto del catálogo) y registro vinculado a él.
        c.execute(
            "INSERT INTO food_preference (food_id, level, updated_at) VALUES ('white-rice', 'love', '2026-12-10T00:00:00Z')",
            [],
        )
        .unwrap();
        c.execute(
            "UPDATE food SET concept_id = 'white-rice' WHERE id = ?1",
            [&arroz],
        )
        .unwrap();
        let (cands, _) = generation_candidates(&c, &req(&[])).unwrap();
        assert_eq!(
            cands.iter().map(|x| x.food.id.clone()).collect::<Vec<_>>(),
            vec![arroz]
        );
    }
}
