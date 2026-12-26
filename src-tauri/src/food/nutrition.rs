//! Energy and protein of a day and of a week next to the target. Every number comes from the
//! engine; a missing one is never a zero.

use body_os_domain::civil_date::CivilDate;
use body_os_food::db::{planner_repo, repo, tracking_repo};
use body_os_food::domain::engine::totals::{Total, TotalStatus};
use body_os_food::domain::planner::totals::PlanMetric;
use body_os_food::domain::planner::variety::VarietyWarning;
use body_os_food::domain::tracking::day::DayReport;
use body_os_food::error::AppResult as EngineResult;
use body_os_food::rusqlite::Connection;
use body_os_food::setup as rules;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use super::meals::PlannedMeal;
use super::setup::{FoodTarget, FoodTargetPreview};
use super::targets::TrainingExtra;
use crate::commands::AppState;
use crate::error::AppError;

/// One amount of a day, in the unit of its name.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DayAmount {
    pub target: Option<f64>,
    /// `null` when nothing of what was eaten has the value.
    pub eaten: Option<f64>,
    /// Still pending in the plan.
    pub planned: Option<f64>,
    /// Some food has no value, so the real amount is higher.
    pub eaten_partial: bool,
    pub planned_partial: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct FoodDay {
    pub date: String,
    pub meals: Vec<PlannedMeal>,
    pub energy_kcal: DayAmount,
    pub protein_g: DayAmount,
    /// Already in the target of the day, because of the training of that day.
    pub training: Option<TrainingExtra>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct NutritionDay {
    pub date: String,
    pub energy_kcal: DayAmount,
    pub protein_g: DayAmount,
    /// Already in the target of the day, because of the training of that day.
    pub training: Option<TrainingExtra>,
}

/// The profile changed since the target was set: what it would be now.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TargetRecalculation {
    pub before: FoodTarget,
    pub after: FoodTargetPreview,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct NutritionWeek {
    /// Monday, `YYYY-MM-DD`.
    pub week_start: String,
    pub days: Vec<NutritionDay>,
    pub target: Option<FoodTarget>,
    /// What does not follow the variety the user asked for. Nothing changes because of it.
    pub variety: Vec<String>,
    pub recalculation: Option<TargetRecalculation>,
}

pub(super) fn part(t: &Total) -> (Option<f64>, bool) {
    match t.status {
        // Nothing to add up: a real zero.
        TotalStatus::Empty => (Some(0.0), false),
        TotalStatus::Complete => (t.value, false),
        TotalStatus::Partial | TotalStatus::Trace | TotalStatus::Missing => (t.value, true),
    }
}

pub(super) fn day_amount(r: &DayReport, metric: PlanMetric) -> DayAmount {
    let Some(row) = r.rows.iter().find(|x| x.metric == metric) else {
        return DayAmount {
            target: None,
            eaten: None,
            planned: None,
            eaten_partial: true,
            planned_partial: true,
        };
    };
    let (eaten, eaten_partial) = part(&row.registered);
    let (planned, planned_partial) = part(&row.pending);
    DayAmount {
        target: row.target,
        eaten,
        planned,
        eaten_partial,
        planned_partial,
    }
}

fn variety_notes(c: &Connection, start: CivilDate) -> EngineResult<Vec<String>> {
    let mut poor = Vec::new();
    let mut out = Vec::new();
    for w in planner_repo::get_week_summary(c, &start.to_string())?.variety {
        match w {
            VarietyWarning::Repeated {
                meal_name,
                count,
                max,
                ..
            } => out.push(format!(
                "{meal_name} está {count} veces esta semana y querías {max} como mucho."
            )),
            VarietyWarning::FewGroups { day, min, .. } => poor.push((day, min)),
            // Only Food OS asked for these; here there is no way to turn them off.
            VarietyWarning::Rotation { .. } => {}
        }
    }
    if let Some((_, min)) = poor.first() {
        const DAYS: [&str; 7] = [
            "lunes",
            "martes",
            "miércoles",
            "jueves",
            "viernes",
            "sábado",
            "domingo",
        ];
        let days: Vec<&str> = poor
            .iter()
            .filter_map(|(d, _)| DAYS.get(*d).copied())
            .collect();
        out.push(format!(
            "Con lo que hay puesto, no llega a {min} grupos de alimentos: {}.",
            days.join(", ")
        ));
    }
    Ok(out)
}

impl AppState {
    fn nutrition_day(&self, date: &str) -> Result<NutritionDay, AppError> {
        let d = CivilDate::parse_field(date, "date")?;
        let day = self.food_between(d, d, |c| tracking_repo::get_day(c, date, None))?;
        Ok(NutritionDay {
            date: date.to_string(),
            energy_kcal: day_amount(&day.report, PlanMetric::EnergyKcal),
            protein_g: day_amount(&day.report, PlanMetric::ProteinG),
            training: day.adjustment.map(TrainingExtra::from),
        })
    }

    pub fn get_food_day(&self, date: &str) -> Result<FoodDay, AppError> {
        self.require_food()?;
        let day = CivilDate::parse_field(date, "date")?;
        let n = self.nutrition_day(date)?;
        Ok(FoodDay {
            meals: self.planned_meals(day, day)?,
            date: n.date,
            energy_kcal: n.energy_kcal,
            protein_g: n.protein_g,
            training: n.training,
        })
    }

    pub fn get_nutrition_week(&self, date: &str) -> Result<NutritionWeek, AppError> {
        self.require_food()?;
        self.sync_food_profile()?;
        let start = CivilDate::parse_field(date, "date")?.week_start();
        let days = (0..7)
            .map(|d| self.nutrition_day(&start.add_days(d).to_string()))
            .collect::<Result<_, _>>()?;
        let (target, after, variety) = self.food(|c| {
            Ok((
                repo::current_targets(c)?,
                rules::recalculation(c)?,
                variety_notes(c, start)?,
            ))
        })?;
        let target = target.as_ref().map(FoodTarget::from);
        Ok(NutritionWeek {
            week_start: start.to_string(),
            days,
            target,
            variety,
            recalculation: target
                .zip(after)
                .map(|(before, after)| TargetRecalculation {
                    before,
                    after: after.into(),
                }),
        })
    }
}

#[tauri::command(async)]
pub fn get_food_day(state: State<'_, AppState>, date: String) -> Result<FoodDay, AppError> {
    state.get_food_day(&date)
}

#[tauri::command(async)]
pub fn get_nutrition_week(
    state: State<'_, AppState>,
    date: String,
) -> Result<NutritionWeek, AppError> {
    state.get_nutrition_week(&date)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{plan, ready, MONDAY, TUESDAY};
    use super::*;

    #[test]
    fn a_day_separates_what_was_eaten_from_what_is_pending() {
        let s = ready();
        let lunch = plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        let dinner = plan(&s, MONDAY, 2, "salmon-teriyaki-plate", 1.0);
        s.log_meal(lunch.id).unwrap();
        let d = s.get_food_day(MONDAY).unwrap();
        assert_eq!(d.meals.len(), 2);
        let close = |a: Option<f64>, b: Option<f64>| (a.unwrap() - b.unwrap()).abs() < 1e-6;
        assert!(close(d.energy_kcal.eaten, lunch.energy_kcal));
        assert!(close(d.energy_kcal.planned, dinner.energy_kcal));
        assert!(close(d.protein_g.planned, dinner.protein_g));
        assert_eq!(d.energy_kcal.target, Some(2400.0));
        assert!(!d.energy_kcal.eaten_partial);
        // Undone: it no longer counts as eaten.
        s.undo_meal_log(lunch.id).unwrap();
        let d = s.get_food_day(MONDAY).unwrap();
        assert_eq!(d.energy_kcal.eaten, Some(0.0));
    }

    #[test]
    fn the_week_has_seven_days_with_their_target() {
        let s = ready();
        plan(&s, TUESDAY, 1, "lentil-stew", 1.0);
        let w = s.get_nutrition_week(TUESDAY).unwrap();
        assert_eq!((w.week_start.as_str(), w.days.len()), (MONDAY, 7));
        assert_eq!(w.days[0].energy_kcal.planned, Some(0.0));
        assert!(w.days[1].energy_kcal.planned.unwrap() > 100.0);
        assert!(w.days.iter().all(|d| d.protein_g.target == Some(120.0)));
        assert!(w.recalculation.is_none());
        assert!(s.get_nutrition_week("ayer").is_err());
    }

    /// A food without the value makes the sum partial, and alone it leaves it empty.
    #[test]
    fn a_missing_value_is_not_a_zero() {
        let total = |status, value| Total {
            code: "protein".into(),
            unit: "g".into(),
            value,
            status,
            missing_in: vec![],
            trace_in: vec![],
        };
        assert_eq!(part(&total(TotalStatus::Empty, None)), (Some(0.0), false));
        assert_eq!(part(&total(TotalStatus::Missing, None)), (None, true));
        assert_eq!(
            part(&total(TotalStatus::Partial, Some(9.0))),
            (Some(9.0), true)
        );
        assert_eq!(
            part(&total(TotalStatus::Complete, Some(9.0))),
            (Some(9.0), false)
        );
    }
}
