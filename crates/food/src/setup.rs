//! Alta de Comida y objetivo diario: propone con las fórmulas de `domain::nutrition` y guarda todo
//! o nada. El perfil llega de fuera (la app tiene uno solo para todos sus módulos).
use rusqlite::Connection;

use crate::db::{preferences_repo, repo};
use crate::domain::cooking::{BatchCooking, Budget, CookingPreferences, PrepTime, Temperature};
use crate::domain::engine::energy::EnergyConvention;
use crate::domain::foods::{Allergen, DietaryPattern, Intolerance, PatternChoice};
use crate::domain::meals::{allocate, MealInput, NutrientValues};
use crate::domain::nutrition::{
    estimate_energy, propose_macros, with_protein, DailyTargets, EnergyEstimate, MacroProposal,
    Micronutrient, TargetMethod,
};
use crate::domain::nutrition::{AdjustmentKind, Range};
use crate::domain::preferences::{ExclusionScope, PreferenceContext};
use crate::domain::profile::{Goal, Goals, Profile, WeightGoal};
use crate::error::{AppError, AppResult};

/// Objetivo mínimo que se puede guardar. Por debajo son dietas de muy baja energía, solo para
/// servicios especializados: NICE NG246, recomendación 1.16.9
/// (https://www.nice.org.uk/guidance/NG246/chapter/physical-activity-and-diet).
pub const MIN_TARGET_KCAL: f64 = 800.0;
/// De 800 a 1.200 kcal al día también piden seguimiento profesional: NICE NG246, 1.16.8.
const LOW_TARGET_KCAL: f64 = 1200.0;
/// Bajo peso en adultos: IMC menor de 18,5 kg/m² (OMS,
/// https://apps.who.int/nutrition/landscape/help.aspx?helpid=392). Solo adultos.
const UNDERWEIGHT_BMI: f64 = 18.5;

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
    /// De dónde salen las cifras propuestas, una frase por paso.
    pub how: Vec<String>,
}

fn bmi(p: &Profile) -> f64 {
    let m = p.height_cm / 100.0;
    p.weight_kg / (m * m)
}

/// Miles con punto, como los escribe la app: «2.480».
fn kcal(v: f64) -> String {
    let n = v.round() as i64;
    if n >= 1000 {
        format!("{}.{:03}", n / 1000, n % 1000)
    } else {
        n.to_string()
    }
}

/// Redondeo de las cifras estimadas: el método no da para más.
fn tens(v: f64) -> f64 {
    (v / 10.0).round() * 10.0
}

fn explain(e: &EnergyEstimate, m: &MacroProposal) -> Vec<String> {
    let Range { low, high } = e.tdee_kcal;
    let spent = if e.sex_known {
        format!("Gastas unas {} kcal al día", kcal(tens(low)))
    } else {
        format!(
            "Gastas entre {} y {} kcal al día (sin tu sexo en el perfil no se puede afinar más)",
            kcal(tens(low)),
            kcal(tens(high))
        )
    };
    let mut out = vec![format!(
        "{spent}, según la ecuación de Mifflin-St Jeor y lo que te mueves. Se hizo con personas sanas de 19 a 78 años."
    )];
    match e.adjustment.kind {
        AdjustmentKind::Deficit => out.push(format!(
            "A eso le quitamos un {:.0} % para perder grasa poco a poco.",
            e.adjustment.pct
        )),
        AdjustmentKind::Surplus => out.push(format!(
            "A eso le sumamos un {:.0} % para ganar músculo.",
            e.adjustment.pct
        )),
        AdjustmentKind::None => {}
    }
    let per_kg = format!("{:.2}", m.protein_g_per_kg)
        .trim_end_matches('0')
        .replace('.', ",");
    out.push(match m.protein_source.as_str() {
        "MOR2018" => format!(
            "Proteína: {per_kg} g por kilo de peso, porque entrenas dos días o más a la semana."
        ),
        "JAG2017" => format!("Proteína: {per_kg} g por kilo de peso, por tu objetivo."),
        _ => format!("Proteína: {per_kg} g por kilo de peso, la referencia para adultos."),
    });
    out
}

/// Objetivo propuesto o, con `energy_kcal` y `protein_g`, el que elige el usuario con sus avisos.
pub fn preview_target(
    profile: &Profile,
    goals: &Goals,
    energy_kcal: Option<f64>,
    protein_g: Option<f64>,
) -> AppResult<TargetPreview> {
    // Con bajo peso no se propone comer menos de lo que se gasta, diga lo que diga el objetivo.
    let underweight = bmi(profile) < UNDERWEIGHT_BMI && profile.weight_goal == WeightGoal::Lose;
    let estimate = estimate_energy(
        &Profile {
            weight_goal: if underweight {
                WeightGoal::Maintain
            } else {
                profile.weight_goal
            },
            ..profile.clone()
        },
        None,
    )?;
    let suggested_kcal =
        tens((estimate.energy_kcal.low + estimate.energy_kcal.high) / 2.0).max(MIN_TARGET_KCAL);
    let energy = energy_kcal.unwrap_or(suggested_kcal);
    if energy < MIN_TARGET_KCAL {
        return Err(AppError::validation(
            "energyKcal",
            format!("Comer menos de {MIN_TARGET_KCAL} kcal al día solo se hace con seguimiento sanitario. Elige {MIN_TARGET_KCAL} o más."),
        ));
    }
    let proposal = propose_macros(profile, Some(goals), energy)?;
    let suggested_protein_g = proposal.protein_g.round();
    let macros = with_protein(profile, &proposal, protein_g.unwrap_or(suggested_protein_g))?;
    let how = explain(&estimate, &proposal);
    let mut warnings = Vec::new();
    if underweight {
        warnings.push(
            "Con tu peso y tu altura no proponemos comer menos de lo que gastas. Consulta a un profesional sanitario antes de intentar perder peso."
                .into(),
        );
    }
    // Regla del motor: el déficit nunca se propone por debajo del metabolismo basal estimado.
    if energy < estimate.bmr_kcal.low {
        warnings.push(format!(
            "Es menos que tu metabolismo basal estimado, unas {:.0} kcal al día. Consulta a un profesional sanitario antes de comer por debajo de eso.",
            estimate.bmr_kcal.low
        ));
    } else if energy < LOW_TARGET_KCAL {
        warnings.push(
            "Comer menos de 1.200 kcal al día pide seguimiento de un profesional sanitario.".into(),
        );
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
        how,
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
    let allergens_before =
        std::mem::replace(&mut restrictions.allergies.allergens, input.allergens);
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
    preferences_repo::reopen_reviews(&tx, &allergens_before, &restrictions.allergies.allergens)?;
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

/// Food OS distinguía las intolerancias que solo avisan de las estrictas. Aquí hay una sola pregunta,
/// «alergias e intolerancias», y lo que se marca no se propone: las que traen los datos se cierran.
pub fn close_intolerances(conn: &mut Connection) -> AppResult<()> {
    let mut r = repo::get_restrictions(conn)?;
    let before = r.allergies.allergens.clone();
    let (known, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut r.intolerances)
        .into_iter()
        .partition(|i| i.allergen.is_some());
    r.allergies
        .allergens
        .extend(known.into_iter().filter_map(|i| i.allergen));
    r.intolerances = rest
        .into_iter()
        .map(|i| Intolerance {
            strict: i.food_id.is_some(),
            ..i
        })
        .collect();
    let r = r.validated()?;
    let tx = conn.transaction()?;
    repo::save_restrictions(&tx, &r)?;
    preferences_repo::reopen_reviews(&tx, &before, &r.allergies.allergens)?;
    tx.commit()?;
    Ok(())
}

/// Lo que el usuario tampoco come y estas preguntas no enseñan, porque viene de Food OS. Se aplica
/// igual: tiene que poder verlo.
pub fn other_restrictions(conn: &Connection) -> AppResult<Vec<String>> {
    let PreferenceContext {
        restrictions,
        exclusions,
        today,
        ..
    } = preferences_repo::load_context(conn)?;
    let name = |id: &str| -> AppResult<String> {
        Ok(preferences_repo::food_facts(conn, id)?.name.to_lowercase())
    };
    let mut out = Vec::new();
    for id in &restrictions.allergies.food_ids {
        out.push(format!("Alergia a {}", name(id)?));
    }
    for i in &restrictions.intolerances {
        if let Some(id) = &i.food_id {
            out.push(format!("Intolerancia a {}", name(id)?));
        } else if let Some(label) = &i.label {
            out.push(format!(
                "Intolerancia a «{label}»: es una nota y no se puede comprobar en las recetas"
            ));
        }
    }
    for e in exclusions.iter().filter(|e| e.active_on(&today)) {
        out.push(match e.scope {
            ExclusionScope::Food => format!("Excluido: {}", name(&e.value)?),
            ExclusionScope::Allergen => format!(
                "Excluido: {}",
                Allergen::parse(&e.value).map_or(e.value.as_str(), |a| a.label_es())
            ),
            _ => format!("Regla de Food OS: {}", e.value),
        });
    }
    Ok(out)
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

/// Lo que se puede fijar aparte de la energía y la proteína. `None` = sin objetivo.
#[derive(Debug, Clone, Default)]
pub struct ExtraTargets {
    pub carbs_g: Option<f64>,
    pub fat_g: Option<f64>,
    pub fiber_g: Option<f64>,
    pub vegetables_g: Option<f64>,
    pub fruit_g: Option<f64>,
    pub micronutrients: Vec<Micronutrient>,
}

/// Energía de los tres macronutrientes (4/4/9 kcal/g, Reglamento UE 1169/2011, anexo XIV), si los
/// tres tienen objetivo.
pub fn macros_kcal(v: &NutrientValues) -> Option<f64> {
    let f = EnergyConvention::Eu1169Annex14.factors();
    Some(v.protein_g? * f.protein + v.carbs_g? * f.carbohydrate + v.fat_g? * f.fat)
}

/// Límite de cordura de una cantidad diaria en gramos: evita erratas, no es una recomendación.
const MAX_EXTRA_G: f64 = 2000.0;

/// Una versión nueva del objetivo con la misma energía y proteína.
pub fn save_extra_targets(conn: &mut Connection, x: ExtraTargets) -> AppResult<()> {
    let Some(current) = repo::current_targets(conn)?.map(|t| t.targets) else {
        return Err(AppError::validation(
            "energyKcal",
            "Fija antes tu objetivo de energía.",
        ));
    };
    for (field, v) in [
        ("carbsG", x.carbs_g),
        ("fatG", x.fat_g),
        ("fiberG", x.fiber_g),
        ("vegetablesG", x.vegetables_g),
        ("fruitG", x.fruit_g),
    ] {
        if v.is_some_and(|v| !v.is_finite() || v <= 0.0 || v > MAX_EXTRA_G) {
            return Err(AppError::validation(
                field,
                "Escribe una cantidad mayor que 0, hasta 2.000 g, o déjalo vacío.",
            ));
        }
    }
    let target = DailyTargets {
        values: NutrientValues {
            carbs_g: x.carbs_g,
            fat_g: x.fat_g,
            fiber_g: x.fiber_g,
            vegetables_g: x.vegetables_g,
            fruit_g: x.fruit_g,
            ..current.values.clone()
        },
        micronutrients: x.micronutrients,
        method: TargetMethod::Manual,
        estimate: current.estimate.clone(),
    }
    .validated()?;
    if target.values == current.values && target.micronutrients == current.micronutrients {
        return Ok(());
    }
    let plan = allocate(repo::get_meal_inputs(conn)?, Some(&target.values))?;
    let tx = conn.transaction()?;
    repo::insert_targets(&tx, &target)?;
    repo::save_meals(&tx, &plan)?;
    tx.commit()?;
    Ok(())
}

/// Parte mínima del día de una comida: con menos no hay raciones que proponer.
pub const MIN_SHARE_PCT: f64 = 5.0;

/// Reparte el día entre las comidas. Lo ya planificado no cambia.
pub fn save_shares(conn: &mut Connection, pct: &[f64]) -> AppResult<()> {
    let mut meals = repo::get_meal_inputs(conn)?;
    if pct.len() != meals.len() {
        return Err(AppError::validation(
            "shares",
            "El reparto no corresponde a tus comidas.",
        ));
    }
    if pct.iter().any(|p| !p.is_finite() || *p < MIN_SHARE_PCT) {
        return Err(AppError::validation(
            "shares",
            format!("Cada comida lleva al menos el {MIN_SHARE_PCT:.0} %."),
        ));
    }
    let sum: f64 = pct.iter().sum();
    if (sum - 100.0).abs() > 0.01 {
        return Err(AppError::validation(
            "shares",
            format!("El reparto tiene que sumar 100 %. Ahora suma {sum:.0} %."),
        ));
    }
    for (m, p) in meals.iter_mut().zip(pct) {
        m.energy_share_pct = Some(*p);
        // Los valores que Food OS dejaba fijar a mano mandan sobre el reparto: elegir uno los quita.
        m.manual = NutrientValues::default();
    }
    let targets = repo::current_targets(conn)?.map(|t| t.targets.values);
    let plan = allocate(meals, targets.as_ref())?;
    let tx = conn.transaction()?;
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
    // Con la misma energía y proteína no se pierde lo que el usuario haya fijado a su gusto en lo demás.
    // Si cambian, hidratos y grasa se vuelven a repartir; fibra, verdura y fruta no dependen de ellas.
    let current = repo::current_targets(conn)?.map(|t| t.targets);
    let same = current.as_ref().filter(|c| {
        c.values.energy_kcal == Some(energy_kcal) && c.values.protein_g == Some(protein_g)
    });
    let as_proposed = energy_kcal == p.suggested_kcal && protein_g == p.suggested_protein_g;
    let m = &p.macros;
    DailyTargets {
        values: NutrientValues {
            energy_kcal: Some(m.energy_kcal),
            protein_g: Some(m.protein_g),
            carbs_g: same.map_or(Some(m.carbs_g), |c| c.values.carbs_g),
            fat_g: same.map_or(Some(m.fat_g), |c| c.values.fat_g),
            fiber_g: current
                .as_ref()
                .map_or(Some(m.fiber_g), |c| c.values.fiber_g),
            vegetables_g: current.as_ref().and_then(|c| c.values.vegetables_g),
            fruit_g: current.as_ref().and_then(|c| c.values.fruit_g),
        },
        micronutrients: current.map_or_else(Vec::new, |c| c.micronutrients),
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
    fn menos_de_800_no_se_guarda_y_hasta_1200_avisa() {
        // Alguien menudo, con un basal por debajo de 1.200: 10 × 45 + 6,25 × 150 − 5 × 70 − 161 = 876,5.
        let p = Profile {
            sex: Some(crate::domain::profile::Sex::Female),
            age_years: 70,
            height_cm: 150.0,
            weight_kg: 45.0,
            ..sample_profile()
        };
        let g = goals(Goal::WeightMaintenance);
        let e = preview_target(&p, &g, Some(799.0), None).unwrap_err();
        assert!(e.to_string().contains("seguimiento sanitario"), "{e}");
        let v = preview_target(&p, &g, Some(1100.0), None).unwrap();
        assert!(v.warnings[0].contains("1.200"), "{:?}", v.warnings);
        assert!(
            preview_target(&p, &g, Some(850.0), None).unwrap().warnings[0]
                .contains("metabolismo basal")
        );
        let v = preview_target(&p, &g, Some(1300.0), None).unwrap();
        assert!(v.warnings.iter().all(|w| !w.contains("1.200")));
    }

    #[test]
    fn con_bajo_peso_no_propone_comer_menos() {
        // IMC 17,4: 55 kg y 178 cm.
        let thin = Profile {
            weight_kg: 55.0,
            weight_goal: WeightGoal::Lose,
            ..sample_profile()
        };
        let v = preview_target(&thin, &goals(Goal::FatLoss), None, None).unwrap();
        assert_eq!(v.estimate.energy_kcal, v.estimate.tdee_kcal, "sin déficit");
        assert!(v.warnings[0].contains("profesional sanitario"));
        assert!(!v.how.iter().any(|h| h.contains("quitamos")));
        // Con 59 kg el IMC es 18,6 y el objetivo se aplica.
        let ok = Profile {
            weight_kg: 59.0,
            ..thin
        };
        let v = preview_target(&ok, &goals(Goal::FatLoss), None, None).unwrap();
        assert!(v.estimate.energy_kcal.high < v.estimate.tdee_kcal.high);
        assert!(v.warnings.is_empty(), "{:?}", v.warnings);
    }

    #[test]
    fn explica_de_donde_sale_la_propuesta() {
        // Hombre de 35 años, 178 cm y 82 kg: 1.762,5 × 1,85 = 3.260,6 kcal; con −10 %, 2.934,6.
        let p = Profile {
            sex: Some(crate::domain::profile::Sex::Male),
            weight_goal: WeightGoal::Lose,
            ..sample_profile()
        };
        let v = preview_target(&p, &goals(Goal::FatLoss), None, None).unwrap();
        assert_eq!(v.suggested_kcal, 2930.0);
        assert!(
            v.how[0].starts_with("Gastas unas 3.260 kcal al día"),
            "{:?}",
            v.how
        );
        assert!(v.how[1].contains("quitamos un 10 %"));
        assert!(
            v.how[2].starts_with("Proteína: 1,6 g por kilo"),
            "{:?}",
            v.how
        );
        let still = Profile {
            training_days_per_week: 0,
            ..p
        };
        let v = preview_target(&still, &goals(Goal::GeneralHealth), None, None).unwrap();
        assert!(v.how.last().unwrap().starts_with("Proteína: 0,83 g"));
    }

    /// Un caldo confirmado sin tener alergia al apio no vale cuando se añade esa alergia.
    #[test]
    fn otra_alergia_reabre_lo_que_depende_de_la_marca() {
        use crate::db::recipe_week_repo::list_recipe_reviews;
        let mut c = crate::db::fixtures::imported_copy();
        let with = |allergens: Vec<Allergen>| SetupInput {
            allergens,
            ..input()
        };
        complete_setup(&mut c, with(vec![])).unwrap();
        let asked = list_recipe_reviews(&c).unwrap();
        let broth = asked
            .iter()
            .find(|r| r.name == "Caldo de verduras")
            .unwrap()
            .clone();
        assert!(!broth.from_catalog && broth.allergens.is_empty());
        assert_eq!(broth.may_contain, [Allergen::Celery]);
        let own = asked.iter().filter(|r| r.from_catalog).count();
        let confirm = |c: &mut Connection, allergens: Vec<Allergen>| {
            let list = list_recipe_reviews(c)
                .unwrap()
                .into_iter()
                .map(|r| preferences_repo::RestrictionReview {
                    allergens: if r.food_id == broth.food_id {
                        allergens.clone()
                    } else {
                        r.allergens
                    },
                    origin: r.origin.unwrap_or(crate::domain::foods::Origin::Plant),
                    food_ids: vec![r.food_id],
                })
                .collect();
            preferences_repo::review_all(c, list).unwrap();
        };
        let pending = |c: &Connection| {
            let l = list_recipe_reviews(c).unwrap();
            (
                l.iter().any(|r| r.food_id == broth.food_id),
                l.iter().filter(|r| r.from_catalog).count(),
            )
        };
        confirm(&mut c, vec![]);
        assert_eq!(pending(&c), (false, 0));
        // Los ingredientes con datos propios no se vuelven a preguntar.
        assert!(own > 50, "{own}");
        complete_setup(&mut c, with(vec![Allergen::Celery])).unwrap();
        assert_eq!(pending(&c), (true, 0));
        // Repetir las mismas respuestas no reabre nada, y si lleva apio queda bloqueado.
        confirm(&mut c, vec![Allergen::Celery]);
        complete_setup(&mut c, with(vec![Allergen::Celery])).unwrap();
        assert!(!pending(&c).0);
        // Al quitar la alergia que lo bloqueaba hay que mirarlo con las que quedan.
        complete_setup(&mut c, with(vec![Allergen::Milk, Allergen::Celery])).unwrap();
        assert!(!pending(&c).0);
        complete_setup(&mut c, with(vec![Allergen::Milk])).unwrap();
        assert!(pending(&c).0);
    }

    /// El plan y los registros van por días locales; `created_at` es UTC. En una zona al este de
    /// Greenwich, un cambio de madrugada tiene fecha UTC de la víspera.
    #[test]
    fn el_objetivo_nuevo_no_cambia_el_dia_anterior() {
        let mut c = open_in_memory();
        complete_setup(&mut c, input()).unwrap();
        // El primero, de hace días; el segundo, guardado a las 00:30 y a las 23:30 locales.
        for (hour, before, same) in [("00:30:00", 2400.0, 1900.0), ("23:30:00", 2400.0, 1900.0)] {
            let c2 = &c;
            c2.execute_batch("SAVEPOINT s;").unwrap();
            let add = |at: &str, energy: f64| {
                c2.execute(
                    "INSERT INTO daily_nutrition_target (created_at, energy_kcal, method)
                     VALUES (strftime('%Y-%m-%dT%H:%M:%fZ', ?1, 'utc'), ?2, 'manual')",
                    rusqlite::params![at, energy],
                )
                .unwrap();
            };
            add("2020-03-01 12:00:00", 2400.0);
            add(&format!("2020-03-10 {hour}"), 1900.0);
            let on = |d: &str| {
                crate::db::planner_repo::daily_target_for(c2, d)
                    .unwrap()
                    .energy_kcal
            };
            assert_eq!(on("2020-03-09"), Some(before), "{hour}");
            assert_eq!(on("2020-03-10"), Some(same), "{hour}");
            c2.execute_batch("ROLLBACK TO s; RELEASE s;").unwrap();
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
