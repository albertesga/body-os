//! Alta de Comida y objetivo diario: propone con las fórmulas de `domain::nutrition` y guarda todo
//! o nada. El perfil llega de fuera (la app tiene uno solo para todos sus módulos).
use rusqlite::Connection;

use crate::db::repo;
use crate::domain::cooking::{BatchCooking, Budget, CookingPreferences, PrepTime, Temperature};
use crate::domain::foods::{Allergen, DietaryPattern, PatternChoice};
use crate::domain::meals::{allocate, MealInput, NutrientValues};
use crate::domain::nutrition::{
    estimate_energy, propose_macros, with_protein, DailyTargets, EnergyEstimate, MacroProposal,
    TargetMethod,
};
use crate::domain::profile::{Goal, Goals, Profile, WeightGoal};
use crate::error::AppResult;

/// Qué hace el objetivo con el peso.
pub fn weight_goal(goal: Goal) -> WeightGoal {
    match goal {
        Goal::FatLoss => WeightGoal::Lose,
        Goal::MuscleGain => WeightGoal::Gain,
        _ => WeightGoal::Maintain,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetPreview {
    pub estimate: EnergyEstimate,
    /// Punto medio de la estimación, redondeado a 10 kcal.
    pub suggested_kcal: f64,
    /// Proteína que propone el método con la energía elegida.
    pub suggested_protein_g: f64,
    pub macros: MacroProposal,
    pub warnings: Vec<String>,
}

/// Objetivo propuesto o, con `energy_kcal` y `protein_g`, el que elige el usuario con sus avisos.
pub fn preview_target(
    profile: &Profile,
    goals: &Goals,
    energy_kcal: Option<f64>,
    protein_g: Option<f64>,
) -> AppResult<TargetPreview> {
    let estimate = estimate_energy(profile, None)?;
    let suggested_kcal =
        ((estimate.energy_kcal.low + estimate.energy_kcal.high) / 20.0).round() * 10.0;
    let energy = energy_kcal.unwrap_or(suggested_kcal);
    let proposal = propose_macros(profile, Some(goals), energy)?;
    let suggested_protein_g = proposal.protein_g.round();
    let macros = with_protein(profile, &proposal, protein_g.unwrap_or(suggested_protein_g))?;
    let mut warnings = Vec::new();
    // Regla del motor: el déficit nunca se propone por debajo del metabolismo basal estimado.
    if energy < estimate.bmr_kcal.low {
        warnings.push(format!(
            "Es menos que tu metabolismo basal estimado, unas {:.0} kcal al día. Consulta a un profesional sanitario antes de comer por debajo de eso.",
            estimate.bmr_kcal.low
        ));
    } else if energy_kcal.is_none() && estimate.limited_to_bmr {
        warnings.push(
            "La propuesta se ha limitado a tu metabolismo basal estimado: no proponemos comer menos que eso."
                .into(),
        );
    }
    warnings.extend(macros.warnings.iter().cloned());
    Ok(TargetPreview {
        estimate,
        suggested_kcal,
        suggested_protein_g,
        macros,
        warnings,
    })
}

#[derive(Debug, Clone)]
pub struct SetupInput {
    pub profile: Profile,
    pub goal: Goal,
    pub energy_kcal: f64,
    pub protein_g: f64,
    pub pattern: DietaryPattern,
    pub allergens: Vec<Allergen>,
    pub meals: Vec<MealInput>,
    pub max_prep_time: PrepTime,
    pub repeat_meals: bool,
}

/// Guarda el alta entera. Sirve también para cambiarla: lo que no pregunta se conserva.
pub fn complete_setup(conn: &mut Connection, input: SetupInput) -> AppResult<()> {
    let goals = with_goal(conn, input.goal)?;
    let profile = input.profile.validated()?;
    let target = target_of(conn, &profile, &goals, input.energy_kcal, input.protein_g)?;
    let plan = allocate(input.meals, Some(&target.values))?;

    let mut restrictions = repo::get_restrictions(conn)?;
    restrictions.allergies.allergens = input.allergens;
    if restrictions.pattern.pattern != input.pattern {
        restrictions.pattern = PatternChoice {
            pattern: input.pattern,
            custom_label: None,
        };
    }
    let restrictions = restrictions.validated()?;
    let cooking = CookingPreferences {
        max_prep_time: input.max_prep_time,
        repeat_meals_ok: input.repeat_meals,
        ..repo::get_cooking(conn)?.unwrap_or(CookingPreferences {
            max_prep_time: input.max_prep_time,
            methods: vec![],
            batch_cooking: BatchCooking::Sometimes,
            temperature: Temperature::Both,
            equipment: vec![],
            budget: Budget::Medium,
            ingredients_per_meal: 5,
            repeat_meals_ok: input.repeat_meals,
        })
    }
    .validated()?;

    let tx = conn.transaction()?;
    let changed = sync_profile(&tx, profile)?;
    repo::save_goals(&tx, &goals)?;
    repo::save_restrictions(&tx, &restrictions)?;
    repo::save_cooking(&tx, &cooking)?;
    // Repetir el alta con el mismo objetivo y el mismo perfil no crea otra versión.
    let current = repo::current_targets(&tx)?;
    if changed || current.is_none_or(|c| c.targets.values != target.values) {
        repo::insert_targets(&tx, &target)?;
    }
    repo::save_meals(&tx, &plan)?;
    repo::set_step(&tx, crate::handlers::LAST_STEP)?;
    repo::complete(&tx)?;
    tx.commit()?;
    Ok(())
}

/// Cambia el objetivo diario: una versión nueva, sin tocar los días anteriores, y el reparto entre
/// comidas al día.
pub fn save_target(
    conn: &mut Connection,
    profile: Profile,
    goal: Goal,
    energy_kcal: f64,
    protein_g: f64,
) -> AppResult<()> {
    let goals = with_goal(conn, goal)?;
    let profile = profile.validated()?;
    let target = target_of(conn, &profile, &goals, energy_kcal, protein_g)?;
    let plan = allocate(repo::get_meal_inputs(conn)?, Some(&target.values))?;
    let tx = conn.transaction()?;
    repo::upsert_profile(&tx, &profile)?;
    repo::save_goals(&tx, &goals)?;
    // Siempre versión nueva: aceptar el mismo objetivo con el perfil de hoy también es decidir.
    repo::insert_targets(&tx, &target)?;
    repo::save_meals(&tx, &plan)?;
    tx.commit()?;
    Ok(())
}

/// Copia al perfil de Comida lo que ha cambiado en el de la app. El objetivo no cambia.
/// Devuelve si había algo distinto.
pub fn sync_profile(conn: &Connection, profile: Profile) -> AppResult<bool> {
    let profile = profile.validated()?;
    if repo::get_profile(conn)?.as_ref() == Some(&profile) {
        return Ok(false);
    }
    repo::upsert_profile(conn, &profile)?;
    Ok(true)
}

/// Objetivo que saldría hoy, si el perfil ha cambiado desde que se guardó el vigente y el
/// resultado es otro. La app lo ofrece; nunca lo aplica sola.
pub fn recalculation(conn: &Connection) -> AppResult<Option<TargetPreview>> {
    let (Some(profile), Some(goals), Some(current)) = (
        repo::get_profile(conn)?,
        repo::get_goals(conn)?,
        repo::current_targets(conn)?,
    ) else {
        return Ok(None);
    };
    let changed: bool = conn.query_row(
        "SELECT updated_at > ?1 FROM user_profile WHERE id = 1",
        [&current.created_at],
        |r| r.get(0),
    )?;
    if !changed {
        return Ok(None);
    }
    let new = preview_target(&profile, &goals, None, None)?;
    let v = &current.targets.values;
    let same = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1.0);
    if same(v.energy_kcal, new.macros.energy_kcal) && same(v.protein_g, new.macros.protein_g) {
        return Ok(None);
    }
    Ok(Some(new))
}

fn with_goal(conn: &Connection, goal: Goal) -> AppResult<Goals> {
    Ok(Goals {
        primary: goal,
        secondary: repo::get_goals(conn)?.map_or_else(Vec::new, |g| g.secondary),
    }
    .normalized())
}

fn target_of(
    conn: &Connection,
    profile: &Profile,
    goals: &Goals,
    energy_kcal: f64,
    protein_g: f64,
) -> AppResult<DailyTargets> {
    let p = preview_target(profile, goals, Some(energy_kcal), Some(protein_g))?;
    let as_proposed = energy_kcal == p.suggested_kcal && protein_g == p.suggested_protein_g;
    let m = &p.macros;
    DailyTargets {
        values: NutrientValues {
            energy_kcal: Some(m.energy_kcal),
            protein_g: Some(m.protein_g),
            carbs_g: Some(m.carbs_g),
            fat_g: Some(m.fat_g),
            fiber_g: Some(m.fiber_g),
            vegetables_g: None,
            fruit_g: None,
        },
        micronutrients: repo::current_targets(conn)?
            .map_or_else(Vec::new, |t| t.targets.micronutrients),
        method: if as_proposed {
            TargetMethod::Estimated
        } else {
            TargetMethod::Manual
        },
        estimate: Some(serde_json::json!({
            "estimate": p.estimate,
            "chosenEnergyKcal": m.energy_kcal,
            "proposal": m,
        })),
    }
    .validated()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::domain::profile::sample_profile;
    use crate::domain::starter::schedule;
    use crate::error::AppError;

    fn goals(primary: Goal) -> Goals {
        Goals {
            primary,
            secondary: vec![],
        }
    }

    fn input() -> SetupInput {
        SetupInput {
            profile: sample_profile(),
            goal: Goal::WeightMaintenance,
            energy_kcal: 2400.0,
            protein_g: 130.0,
            pattern: DietaryPattern::Vegetarian,
            allergens: vec![Allergen::Milk],
            meals: schedule(3, None).unwrap(),
            max_prep_time: PrepTime::From20To40,
            repeat_meals: true,
        }
    }

    fn targets(c: &Connection) -> (i64, NutrientValues) {
        let t = repo::current_targets(c).unwrap().unwrap();
        (repo::count_target_versions(c).unwrap(), t.targets.values)
    }

    /// Mifflin-St Jeor × PAL con los datos del perfil de ejemplo (35 años, 178 cm, 82 kg, sin sexo).
    #[test]
    fn propone_el_punto_medio_y_la_proteina_por_peso() {
        let p = sample_profile();
        let v = preview_target(&p, &goals(Goal::WeightMaintenance), None, None).unwrap();
        // BMR 1596,5–1762,5; × 1,85 = 2953,5–3260,6; punto medio 3107,1 → 3110.
        assert_eq!(v.suggested_kcal, 3110.0);
        assert_eq!(v.macros.energy_kcal, 3110.0);
        assert_eq!(v.macros.protein_g, 131.0, "1,6 g/kg con fuerza ≥2 días");
        assert!(v.warnings.is_empty(), "{:?}", v.warnings);
    }

    #[test]
    fn elegir_menos_que_el_basal_avisa() {
        let p = sample_profile();
        let g = goals(Goal::FatLoss);
        let v = preview_target(&p, &g, Some(1400.0), Some(100.0)).unwrap();
        assert!(v.warnings[0].contains("metabolismo basal"));
        assert_eq!(v.macros.protein_g, 100.0);
        // La energía cuadra: los hidratos se quedan con el resto.
        let m = &v.macros;
        let kcal = 4.0 * (m.protein_g + m.carbs_g) + 9.0 * m.fat_g;
        assert!((kcal - 1400.0).abs() < 1e-6);
        // Más proteína de la que cabe: avisa y no deja hidratos negativos.
        let v = preview_target(&p, &g, Some(1400.0), Some(300.0)).unwrap();
        assert_eq!(v.macros.carbs_g, 0.0);
        assert!(v.warnings.iter().any(|w| w.contains("superan")));
        for (e, pr) in [(100.0, 100.0), (2000.0, 5.0), (2000.0, f64::NAN)] {
            assert!(preview_target(&p, &g, Some(e), Some(pr)).is_err());
        }
    }

    #[test]
    fn alta_completa_y_cambio_que_conserva_lo_demas() {
        let mut c = open_in_memory();
        complete_setup(&mut c, input()).unwrap();
        let s = crate::handlers::get_state(&c).unwrap();
        assert!(s.completed_at.is_some());
        assert_eq!(s.meal_plan.unwrap().meals.len(), 3);
        assert_eq!(s.restrictions.allergies.allergens, [Allergen::Milk]);
        assert_eq!(targets(&c).0, 1);
        assert_eq!(targets(&c).1.protein_g, Some(130.0));

        // Un alimento con alergia y una cocina ajustada fuera del alta siguen ahí al cambiarla.
        let mut r = repo::get_restrictions(&c).unwrap();
        r.allergies.food_ids = vec!["prawns".into()];
        let mut k = repo::get_cooking(&c).unwrap().unwrap();
        k.ingredients_per_meal = 8;
        let tx = c.transaction().unwrap();
        repo::save_restrictions(&tx, &r).unwrap();
        repo::save_cooking(&tx, &k).unwrap();
        tx.commit().unwrap();
        complete_setup(
            &mut c,
            SetupInput {
                allergens: vec![Allergen::Fish],
                meals: schedule(4, None).unwrap(),
                ..input()
            },
        )
        .unwrap();
        let s = crate::handlers::get_state(&c).unwrap();
        assert_eq!(s.restrictions.allergies.allergens, [Allergen::Fish]);
        assert_eq!(s.restrictions.allergies.food_ids, ["prawns"]);
        assert_eq!(s.cooking.unwrap().ingredients_per_meal, 8);
        assert_eq!(s.meal_plan.unwrap().meals.len(), 4);
        assert_eq!(targets(&c).0, 1, "mismo objetivo: sin versión nueva");
        // Elegir otra energía que la propuesta no es un cambio de perfil: no se ofrece recalcular.
        assert!(recalculation(&c).unwrap().is_none());
    }

    #[test]
    fn un_fallo_no_guarda_nada() {
        let mut c = open_in_memory();
        let mut minor = input();
        minor.profile.age_years = 17;
        let e = complete_setup(&mut c, minor).unwrap_err();
        assert!(matches!(e, AppError::Validation { field, .. } if field == "ageYears"));
        let mut one = input();
        one.meals.truncate(1);
        assert!(complete_setup(&mut c, one).is_err());
        let s = crate::handlers::get_state(&c).unwrap();
        assert!(s.profile.is_none() && s.goals.is_none() && s.targets.is_none());
        assert!(s.completed_at.is_none());
    }

    #[test]
    fn cambiar_el_peso_ofrece_recalcular_sin_tocar_el_objetivo() {
        let mut c = open_in_memory();
        let p = sample_profile();
        let v = preview_target(&p, &goals(Goal::WeightMaintenance), None, None).unwrap();
        complete_setup(
            &mut c,
            SetupInput {
                energy_kcal: v.suggested_kcal,
                protein_g: v.suggested_protein_g,
                ..input()
            },
        )
        .unwrap();
        assert!(recalculation(&c).unwrap().is_none());
        assert!(!sync_profile(&c, repo::get_profile(&c).unwrap().unwrap()).unwrap());

        // La marca de tiempo tiene milisegundos: el cambio debe ser posterior.
        std::thread::sleep(std::time::Duration::from_millis(5));
        let lighter = Profile {
            weight_kg: 78.0,
            ..repo::get_profile(&c).unwrap().unwrap()
        };
        assert!(sync_profile(&c, lighter.clone()).unwrap());
        let before = targets(&c);
        let new = recalculation(&c).unwrap().unwrap();
        assert_eq!(new.macros.protein_g, 125.0);
        assert!(new.suggested_kcal < v.suggested_kcal);
        assert_eq!(targets(&c), before);

        // Aceptarlo es una versión nueva; ya no hay nada que ofrecer.
        std::thread::sleep(std::time::Duration::from_millis(5));
        save_target(
            &mut c,
            lighter,
            Goal::WeightMaintenance,
            new.suggested_kcal,
            new.suggested_protein_g,
        )
        .unwrap();
        assert_eq!(targets(&c).0, before.0 + 1);
        assert!(recalculation(&c).unwrap().is_none());
        let share = crate::handlers::get_state(&c).unwrap().meal_plan.unwrap();
        assert_eq!(share.allocated_share_pct, 100.0);
    }
}
