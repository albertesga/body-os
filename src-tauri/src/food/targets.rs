//! Everything of the target besides energy and protein, how the day is shared between meals, the
//! days with training and the variety the user wants. No amount is suggested here.

use std::collections::HashMap;

use body_os_domain::calendar::{EntryKind, EntryStatus};
use body_os_domain::civil_date::CivilDate;
use body_os_food::db::{planner_repo, repo, tracking_repo};
use body_os_food::domain::composition::nutrients::NUTRIENTS;
use body_os_food::domain::nutrition::Micronutrient;
use body_os_food::domain::planner::{Activity, TargetAdjustment, TrainingRule};
use body_os_food::domain::tracking::day::MICRONUTRIENTS;
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use body_os_food::setup as rules;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::commands::AppState;
use crate::error::AppError;

/// Every amount by day. `null`: no target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct ExtraTarget {
    pub carbs_g: Option<f64>,
    pub fat_g: Option<f64>,
    pub fiber_g: Option<f64>,
    pub vegetables_g: Option<f64>,
    pub fruit_g: Option<f64>,
    pub micronutrients: Vec<NutrientTarget>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct NutrientTarget {
    pub code: String,
    /// In the unit of the nutrient.
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct NutrientName {
    pub code: String,
    pub name: String,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct MealShare {
    pub name: String,
    pub time: String,
    /// `null` when what came from Food OS gives it no share.
    pub pct: Option<f64>,
}

/// What a day with training adds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct TrainingExtra {
    pub energy_kcal: Option<f64>,
    pub carbs_g: Option<f64>,
}

impl From<TargetAdjustment> for TrainingExtra {
    fn from(a: TargetAdjustment) -> Self {
        Self {
            energy_kcal: a.energy_delta_kcal,
            carbs_g: a.carbs_delta_g,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct VarietyGoal {
    /// Times a dish can be in a week.
    pub max_repeats: Option<u32>,
    /// Food groups wanted every day.
    pub min_groups: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodTargets {
    pub energy_kcal: Option<f64>,
    pub protein_g: Option<f64>,
    pub extra: ExtraTarget,
    /// Energy of the protein, carbohydrate and fat, when the three have a target.
    pub macros_kcal: Option<f64>,
    pub nutrients: Vec<NutrientName>,
    pub meals: Vec<MealShare>,
    /// `null`: training changes nothing.
    pub training: Option<TrainingExtra>,
    pub variety: VarietyGoal,
}

fn targets(conn: &Connection) -> EngineResult<FoodTargets> {
    let current = repo::current_targets(conn)?;
    let micronutrients = tracking_repo::micro_targets(conn, current.as_ref().map(|t| t.id))?
        .into_iter()
        .filter(|m| MICRONUTRIENTS.contains(&m.code.as_str()) && m.code != "fiber")
        .map(|m| NutrientTarget {
            code: m.code,
            amount: m.amount,
        })
        .collect();
    let v = current.map(|t| t.targets.values).unwrap_or_default();
    let settings = planner_repo::get_settings(conn)?;
    Ok(FoodTargets {
        energy_kcal: v.energy_kcal,
        protein_g: v.protein_g,
        macros_kcal: rules::macros_kcal(&v),
        extra: ExtraTarget {
            carbs_g: v.carbs_g,
            fat_g: v.fat_g,
            fiber_g: v.fiber_g,
            vegetables_g: v.vegetables_g,
            fruit_g: v.fruit_g,
            micronutrients,
        },
        nutrients: nutrients(conn)?,
        meals: repo::get_meal_inputs(conn)?
            .into_iter()
            .map(|m| MealShare {
                name: m.name,
                time: m.time_hhmm,
                pct: m.energy_share_pct,
            })
            .collect(),
        training: settings
            .training_rules
            .iter()
            .find(|r| r.activity == Activity::Strength)
            .map(|r| TrainingExtra {
                energy_kcal: r.energy_delta_kcal,
                carbs_g: r.carbs_delta_g,
            }),
        variety: VarietyGoal {
            max_repeats: settings.variety.max_repeats_per_week,
            min_groups: settings.variety.min_food_groups_per_day,
        },
    })
}

/// The nutrients that can have a target, with their name in Spanish.
pub(super) fn nutrients(conn: &Connection) -> EngineResult<Vec<NutrientName>> {
    let names: HashMap<String, String> = conn
        .prepare_cached("SELECT code, name_es FROM nutrient_definition")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(MICRONUTRIENTS
        .iter()
        .filter(|c| **c != "fiber")
        .filter_map(|c| {
            let def = NUTRIENTS.iter().find(|n| n.code == *c)?;
            Some(NutrientName {
                code: (*c).into(),
                name: names.get(*c)?.clone(),
                unit: def.unit.as_str().into(),
            })
        })
        .collect())
}

/// Something is added, never taken away.
fn check_training(t: &TrainingExtra) -> EngineResult<()> {
    if t.energy_kcal.is_none() && t.carbs_g.is_none() {
        return Err(EngineError::validation(
            "training",
            "Escribe cuánto sumar, o apágalo.",
        ));
    }
    for (field, v) in [("energyKcal", t.energy_kcal), ("carbsG", t.carbs_g)] {
        if v.is_some_and(|v| !v.is_finite() || v <= 0.0) {
            return Err(EngineError::validation(
                field,
                "Escribe una cantidad mayor que 0.",
            ));
        }
    }
    Ok(())
}

impl AppState {
    /// Days with a session, planned or done. A skipped one does not count.
    fn training_days(&self, from: CivilDate, to: CivilDate) -> Result<Vec<String>, AppError> {
        let mut days: Vec<String> = self
            .db()?
            .calendar_entries(from, to.add_days(1))?
            .into_iter()
            .filter(|e| e.kind != EntryKind::Rest && e.status != EntryStatus::Skipped)
            .map(|e| e.date)
            .collect();
        days.dedup();
        Ok(days)
    }

    /// Runs `f` on the food database knowing which days have training. It reads the calendar each
    /// time: neither database keeps anything of the other.
    pub(super) fn food_between<T>(
        &self,
        from: CivilDate,
        to: CivilDate,
        f: impl FnOnce(&mut Connection) -> EngineResult<T>,
    ) -> Result<T, AppError> {
        let days = self.training_days(from, to)?;
        self.food(|c| {
            planner_repo::set_training_days(c, &days)?;
            f(c)
        })
    }

    pub fn get_food_targets(&self) -> Result<FoodTargets, AppError> {
        self.require_food()?;
        self.food(|c| targets(c))
    }

    /// A new version of the target from today on, with the same energy and protein.
    pub fn save_extra_targets(&self, x: ExtraTarget) -> Result<FoodTargets, AppError> {
        self.require_food()?;
        self.food(|c| {
            let known = nutrients(c)?;
            let micronutrients = x
                .micronutrients
                .into_iter()
                .map(|m| {
                    let n = known.iter().find(|n| n.code == m.code).ok_or_else(|| {
                        EngineError::validation("code", "Ese nutriente no existe.")
                    })?;
                    if !m.amount.is_finite() || m.amount <= 0.0 || m.amount > 1e6 {
                        return Err(EngineError::validation(
                            format!("micronutrients.{}", n.code),
                            format!("{}: escribe una cantidad mayor que 0.", n.name),
                        ));
                    }
                    Ok(Micronutrient {
                        nutrient: n.code.clone(),
                        amount: m.amount,
                        unit: n.unit.clone(),
                    })
                })
                .collect::<EngineResult<_>>()?;
            rules::save_extra_targets(
                c,
                rules::ExtraTargets {
                    carbs_g: x.carbs_g,
                    fat_g: x.fat_g,
                    fiber_g: x.fiber_g,
                    vegetables_g: x.vegetables_g,
                    fruit_g: x.fruit_g,
                    micronutrients,
                },
            )?;
            targets(c)
        })
    }

    pub fn save_meal_shares(&self, pct: &[f64]) -> Result<FoodTargets, AppError> {
        self.require_food()?;
        self.food(|c| {
            rules::save_shares(c, pct)?;
            targets(c)
        })
    }

    pub fn save_food_rules(
        &self,
        training: Option<TrainingExtra>,
        variety: VarietyGoal,
    ) -> Result<FoodTargets, AppError> {
        self.require_food()?;
        self.food(|c| {
            let mut s = planner_repo::get_settings(c)?;
            // The only activity this app knows is training: a rule of Food OS for another one
            // could not be seen or turned off here.
            s.training_rules = match training {
                None => vec![],
                Some(t) => {
                    check_training(&t)?;
                    vec![TrainingRule {
                        activity: Activity::Strength,
                        energy_delta_kcal: t.energy_kcal,
                        carbs_delta_g: t.carbs_g,
                    }]
                }
            };
            s.variety.max_repeats_per_week = variety.max_repeats;
            s.variety.min_food_groups_per_day = variety.min_groups;
            planner_repo::save_settings(c, s)?;
            targets(c)
        })
    }
}

#[tauri::command(async)]
pub fn food_get_targets(state: State<'_, AppState>) -> Result<FoodTargets, AppError> {
    state.get_food_targets()
}

#[tauri::command(async)]
pub fn food_save_extra_targets(
    state: State<'_, AppState>,
    extra: ExtraTarget,
) -> Result<FoodTargets, AppError> {
    state.save_extra_targets(extra)
}

#[tauri::command(async)]
pub fn food_save_meal_shares(
    state: State<'_, AppState>,
    pct: Vec<f64>,
) -> Result<FoodTargets, AppError> {
    state.save_meal_shares(&pct)
}

#[tauri::command(async)]
pub fn food_save_rules(
    state: State<'_, AppState>,
    training: Option<TrainingExtra>,
    variety: VarietyGoal,
) -> Result<FoodTargets, AppError> {
    state.save_food_rules(training, variety)
}

#[cfg(test)]
mod tests {
    use body_os_domain::calendar::EntryKind;

    use super::super::testing::{day, plan, ready, train, MONDAY, TUESDAY};
    use super::*;
    use crate::calendar::EntryAction;

    const NOW: &str = "2026-12-14T08:00:00Z";

    fn energy(s: &AppState, date: &str) -> f64 {
        s.get_food_day(date).unwrap().energy_kcal.target.unwrap()
    }

    fn adding(kcal: f64) -> Option<TrainingExtra> {
        Some(TrainingExtra {
            energy_kcal: Some(kcal),
            carbs_g: None,
        })
    }

    const FREE: VarietyGoal = VarietyGoal {
        max_repeats: None,
        min_groups: None,
    };

    #[test]
    fn each_target_is_optional_and_changing_the_energy_keeps_the_rest() {
        let s = ready();
        let t = s.get_food_targets().unwrap();
        assert_eq!((t.energy_kcal, t.protein_g), (Some(2400.0), Some(120.0)));
        // 4/4/9: the three add up to the energy.
        assert!((t.macros_kcal.unwrap() - 2400.0).abs() < 5.0);
        assert!(t
            .nutrients
            .iter()
            .any(|n| n.code == "iron" && n.unit == "mg"));
        // Nothing optional comes set.
        assert!(t.extra.micronutrients.is_empty() && t.extra.fiber_g.is_none());
        let mut x = t.extra;
        x.fiber_g = Some(30.0);
        x.carbs_g = None;
        x.micronutrients = vec![NutrientTarget {
            code: "iron".into(),
            amount: 18.0,
        }];
        let t = s.save_extra_targets(x.clone()).unwrap();
        assert_eq!((&t.extra, t.macros_kcal), (&x, None));
        // Another energy: the shares of the macronutrients are calculated again, but not the one
        // left blank, and the rest stays.
        s.save_food_target(2200.0, 120.0).unwrap();
        let t = s.get_food_targets().unwrap();
        assert_eq!(t.extra.fiber_g, Some(30.0));
        assert_eq!(t.extra.micronutrients, x.micronutrients);
        assert_eq!(t.extra.carbs_g, None);
        assert!(t.extra.fat_g.unwrap() < x.fat_g.unwrap());
        for bad in [0.0, -5.0, f64::NAN, 5000.0] {
            let x = ExtraTarget {
                fiber_g: Some(bad),
                ..x.clone()
            };
            assert!(s.save_extra_targets(x).is_err(), "{bad}");
        }
        let unknown = ExtraTarget {
            micronutrients: vec![NutrientTarget {
                code: "caffeine".into(),
                amount: 1.0,
            }],
            ..x
        };
        assert!(s.save_extra_targets(unknown).is_err());
    }

    #[test]
    fn the_day_is_shared_out_whole_and_proposals_follow_it() {
        let s = ready();
        let before = s.list_meal_options(1).unwrap();
        plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        let t = s.save_meal_shares(&[20.0, 55.0, 25.0]).unwrap();
        assert_eq!(t.meals[1].pct, Some(55.0));
        let after = s.list_meal_options(1).unwrap();
        let sum = |v: &[super::super::MealOption]| v.iter().map(|o| o.servings).sum::<f64>();
        assert!(sum(&after) / after.len() as f64 > sum(&before) / before.len() as f64);
        assert_eq!(
            s.planned_meals(day(MONDAY), day(MONDAY)).unwrap()[0].servings,
            1.0
        );
        for bad in [
            &[20.0, 45.0, 25.0][..],
            &[50.0, 50.0],
            &[0.0, 60.0, 40.0],
            &[f64::NAN, 50.0, 50.0],
        ] {
            assert!(s.save_meal_shares(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn training_adds_only_when_asked_and_only_that_day() {
        let s = ready();
        let entry = train(&s, TUESDAY, EntryKind::Cardio);
        assert_eq!(energy(&s, TUESDAY), 2400.0);
        assert!(s.get_food_targets().unwrap().training.is_none());
        s.save_food_rules(adding(200.0), FREE).unwrap();
        assert_eq!((energy(&s, MONDAY), energy(&s, TUESDAY)), (2400.0, 2600.0));
        assert_eq!(s.get_food_day(TUESDAY).unwrap().training, adding(200.0));
        assert_eq!(s.get_food_day(MONDAY).unwrap().training, None);
        // The one that was saved stays.
        assert_eq!(s.get_food_targets().unwrap().energy_kcal, Some(2400.0));
        // Moved to the next day.
        let to = "2026-12-16";
        let action = EntryAction::Move { date: to.into() };
        s.update_calendar_entry(entry, action, true, NOW).unwrap();
        assert_eq!((energy(&s, TUESDAY), energy(&s, to)), (2400.0, 2600.0));
        // Skipped, or a day off.
        s.update_calendar_entry(entry, EntryAction::Skip, true, NOW)
            .unwrap();
        train(&s, TUESDAY, EntryKind::Rest);
        assert_eq!((energy(&s, TUESDAY), energy(&s, to)), (2400.0, 2400.0));
        for bad in [
            adding(-200.0),
            adding(0.0),
            adding(9999.0),
            Some(TrainingExtra {
                energy_kcal: None,
                carbs_g: None,
            }),
        ] {
            assert!(s.save_food_rules(bad, FREE).is_err(), "{bad:?}");
        }
        assert!(s.save_food_rules(None, FREE).unwrap().training.is_none());
    }

    /// What one module knows is not copied into the file of the other.
    #[test]
    fn asking_about_training_writes_in_neither_database() {
        let s = ready();
        train(&s, TUESDAY, EntryKind::Cardio);
        s.save_food_rules(adding(200.0), FREE).unwrap();
        let changes = |s: &AppState| {
            let food: i64 = s
                .food(|c| {
                    Ok(c.query_row(
                        "SELECT (SELECT COUNT(*) FROM plan_day_activity) * 1000
                              + (SELECT COUNT(*) FROM main.sqlite_master)",
                        [],
                        |r| r.get(0),
                    )?)
                })
                .unwrap();
            let body = s
                .db()
                .unwrap()
                .calendar_entries(day(MONDAY), day("2027-01-01"))
                .unwrap();
            (food, body)
        };
        let before = changes(&s);
        s.get_nutrition_week(TUESDAY).unwrap();
        assert_eq!(energy(&s, TUESDAY), 2600.0);
        assert_eq!(changes(&s), before);
    }

    #[test]
    fn variety_is_said_and_changes_nothing() {
        let s = ready();
        for d in 14..=17 {
            plan(&s, &format!("2026-12-{d}"), 1, "lentil-stew", 1.0);
        }
        assert!(s.get_nutrition_week(MONDAY).unwrap().variety.is_empty());
        let goal = VarietyGoal {
            max_repeats: Some(3),
            min_groups: Some(6),
        };
        assert_eq!(s.save_food_rules(None, goal).unwrap().variety, goal);
        let notes = s.get_nutrition_week(MONDAY).unwrap().variety;
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes[0].contains("4 veces") && notes[0].contains("querías 3"));
        assert!(notes[1].contains("6 grupos") && notes[1].contains("jueves"));
        assert_eq!(
            s.planned_meals(day(MONDAY), day("2026-12-20"))
                .unwrap()
                .len(),
            4
        );
        let bad = VarietyGoal {
            max_repeats: Some(0),
            min_groups: None,
        };
        assert!(s.save_food_rules(None, bad).is_err());
    }
}
