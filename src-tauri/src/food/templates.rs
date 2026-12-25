//! Repeating a meal and saving a day or a week to use it again.

use body_os_domain::civil_date::CivilDate;
use body_os_food::db::planner_repo as repo;
use body_os_food::domain::planner::TemplateKind;
use body_os_food::error::AppResult as EngineResult;
use body_os_food::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::{check_today, small};
use crate::commands::AppState;
use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct RepeatedMeal {
    pub created: u32,
    pub replaced: u32,
    /// Days that already had something there and stay as they were.
    pub kept: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct TemplateMeal {
    /// 0 to 6 from Monday; always 0 in a template of a day.
    pub weekday: u32,
    pub slot: u32,
    pub name: String,
    pub servings: f64,
    pub energy_kcal: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodTemplate {
    pub id: u32,
    pub name: String,
    pub kind: TemplateKind,
    pub meals: Vec<TemplateMeal>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct NewTemplate {
    pub name: String,
    pub kind: TemplateKind,
    /// The day, or any day of the week.
    pub date: String,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct UseTemplate {
    pub id: u32,
    /// The day, or any day of the first week.
    pub date: String,
    pub weeks: u32,
    /// Only for a template of a day: 0 to 6 from Monday, or `null` for `date` alone.
    pub weekdays: Option<Vec<u8>>,
    /// Changes the pending meals too. Eaten and skipped ones always stay.
    pub replace: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct UsedTemplate {
    pub created: u32,
    pub replaced: u32,
    pub kept: u32,
    /// Why some meal was not placed.
    pub warnings: Vec<String>,
}

fn templates(conn: &Connection) -> EngineResult<Vec<FoodTemplate>> {
    repo::list_templates(conn)?
        .into_iter()
        .map(|t| {
            Ok(FoodTemplate {
                id: small(t.id)?,
                name: t.name,
                kind: t.kind,
                meals: t
                    .entries
                    .into_iter()
                    .map(|e| TemplateMeal {
                        weekday: e.entry.day_offset.into(),
                        slot: e.entry.slot_position as u32,
                        name: e.meal_name,
                        servings: e.entry.servings,
                        energy_kcal: e.energy_kcal,
                    })
                    .collect(),
            })
        })
        .collect()
}

impl AppState {
    pub fn repeat_meal(
        &self,
        id: u32,
        dates: &[String],
        replace: bool,
        today: CivilDate,
    ) -> Result<RepeatedMeal, AppError> {
        self.require_food()?;
        let today = today.to_string();
        if dates.iter().any(|d| *d < today) {
            return Err(body_os_food::error::AppError::validation(
                "dates",
                "Elige días a partir de hoy.",
            )
            .into());
        }
        let r = self.food(|c| repo::repeat_entry(c, id.into(), dates, replace))?;
        Ok(RepeatedMeal {
            created: r.created,
            replaced: r.replaced,
            kept: r.kept,
        })
    }

    pub fn list_food_templates(&self) -> Result<Vec<FoodTemplate>, AppError> {
        self.require_food()?;
        self.food(|c| templates(c))
    }

    pub fn save_food_template(&self, t: NewTemplate) -> Result<Vec<FoodTemplate>, AppError> {
        self.require_food()?;
        self.food(|c| {
            repo::template_from_plan(c, &t.name, t.kind, None, &t.date)?;
            templates(c)
        })
    }

    pub fn delete_food_template(&self, id: u32) -> Result<Vec<FoodTemplate>, AppError> {
        self.require_food()?;
        self.food(|c| {
            repo::delete_template(c, id.into())?;
            templates(c)
        })
    }

    pub fn use_food_template(
        &self,
        t: UseTemplate,
        today: CivilDate,
    ) -> Result<UsedTemplate, AppError> {
        self.require_food()?;
        let r = self.food(|c| {
            repo::apply_template(
                c,
                repo::ApplyTemplateInput {
                    template_id: t.id.into(),
                    start_date: t.date,
                    weeks: t.weeks,
                    weekdays: t.weekdays,
                    replace: t.replace,
                    not_before: Some(today.to_string()),
                },
            )
        })?;
        Ok(UsedTemplate {
            created: r.created,
            replaced: r.replaced,
            kept: r.kept,
            warnings: r.warnings,
        })
    }
}

#[tauri::command(async)]
pub fn food_repeat_meal(
    state: State<'_, AppState>,
    id: u32,
    dates: Vec<String>,
    replace: bool,
    today: String,
) -> Result<RepeatedMeal, AppError> {
    state.repeat_meal(id, &dates, replace, check_today(&today)?)
}

#[tauri::command(async)]
pub fn food_list_templates(state: State<'_, AppState>) -> Result<Vec<FoodTemplate>, AppError> {
    state.list_food_templates()
}

#[tauri::command(async)]
pub fn food_save_template(
    state: State<'_, AppState>,
    template: NewTemplate,
) -> Result<Vec<FoodTemplate>, AppError> {
    state.save_food_template(template)
}

#[tauri::command(async)]
pub fn food_use_template(
    state: State<'_, AppState>,
    template: UseTemplate,
    today: String,
) -> Result<UsedTemplate, AppError> {
    state.use_food_template(template, check_today(&today)?)
}

#[tauri::command(async)]
pub fn food_delete_template(
    state: State<'_, AppState>,
    id: u32,
) -> Result<Vec<FoodTemplate>, AppError> {
    state.delete_food_template(id)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{food_id, plan, ready, MONDAY, TUESDAY};
    use super::super::{NewExclusion, PlannedMeal};
    use super::*;
    use body_os_food::domain::planner::EntryStatus;
    use body_os_food::domain::preferences::{ExclusionKind, ExclusionScope};

    fn day(d: &str) -> CivilDate {
        CivilDate::parse(d).unwrap()
    }

    fn week(s: &AppState, monday: &str) -> Vec<PlannedMeal> {
        s.planned_meals(day(monday), day(monday).add_days(6))
            .unwrap()
    }

    #[test]
    fn a_meal_is_repeated_and_what_was_there_is_told() {
        let s = ready();
        let m = plan(&s, MONDAY, 1, "lentil-stew", 1.5);
        let there = plan(&s, "2026-12-17", 1, "salmon-teriyaki-plate", 1.0);
        let days: Vec<String> = (15..=18).map(|d| format!("2026-12-{d}")).collect();
        let r = s.repeat_meal(m.id, &days, false, day(MONDAY)).unwrap();
        assert_eq!((r.created, r.replaced), (3, 0));
        assert_eq!(r.kept, ["2026-12-17"]);
        let all = week(&s, MONDAY);
        assert_eq!(all.len(), 5);
        assert!(all.iter().any(|x| x.id == there.id));
        assert!(all
            .iter()
            .filter(|x| x.id != there.id)
            .all(|x| (x.slot, x.servings, x.start_min) == (1, 1.5, m.start_min)));
        // Changing them too leaves what was eaten or skipped.
        let eaten = all.iter().find(|x| x.date == TUESDAY).unwrap().id;
        s.log_meal(eaten).unwrap();
        let skipped = all.iter().find(|x| x.date == "2026-12-16").unwrap().id;
        s.update_meal(skipped, None, Some(true)).unwrap();
        let r = s.repeat_meal(m.id, &days, true, day(MONDAY)).unwrap();
        assert_eq!((r.created, r.replaced), (2, 2));
        assert_eq!(r.kept, [TUESDAY, "2026-12-16"]);
        assert!(s
            .repeat_meal(m.id, &days, false, day("2026-12-16"))
            .is_err());
        assert!(s.repeat_meal(m.id, &[], false, day(MONDAY)).is_err());
    }

    #[test]
    fn a_week_is_used_again_without_touching_what_is_there() {
        let s = ready();
        plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        plan(&s, "2026-12-18", 2, "salmon-teriyaki-plate", 1.0);
        let t = s
            .save_food_template(NewTemplate {
                name: "Semana de volumen".into(),
                kind: TemplateKind::Week,
                date: TUESDAY.into(),
            })
            .unwrap();
        assert_eq!((t.len(), t[0].meals.len()), (1, 2));
        assert_eq!((t[0].meals[1].weekday, t[0].meals[1].slot), (4, 2));
        let own = plan(&s, "2026-12-25", 2, "lentil-stew", 2.0);
        let using = |replace| UseTemplate {
            id: t[0].id,
            date: "2026-12-22".into(),
            weeks: 1,
            weekdays: None,
            replace,
        };
        let r = s.use_food_template(using(false), day(MONDAY)).unwrap();
        assert_eq!((r.created, r.replaced, r.kept), (1, 0, 1));
        let next = week(&s, "2026-12-21");
        assert_eq!(next.len(), 2);
        assert!(next.iter().any(|m| m.id == own.id));
        // The skipped one is a decision of the user.
        s.update_meal(own.id, None, Some(true)).unwrap();
        let r = s.use_food_template(using(true), day(MONDAY)).unwrap();
        assert_eq!((r.created, r.replaced, r.kept), (1, 1, 1));
        let m = s.meal(own.id.into()).unwrap();
        assert_eq!(m.status, EntryStatus::Skipped);
        // Days that have passed are not filled.
        let r = s
            .use_food_template(
                UseTemplate {
                    date: MONDAY.into(),
                    ..using(true)
                },
                day("2026-12-19"),
            )
            .unwrap();
        assert_eq!(r.created, 0);
        assert!(s.delete_food_template(t[0].id).unwrap().is_empty());
        assert_eq!(week(&s, "2026-12-21").len(), 2);
    }

    #[test]
    fn what_no_longer_fits_is_left_out_and_said() {
        let s = ready();
        plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        plan(&s, MONDAY, 2, "salmon-teriyaki-plate", 1.0);
        let t = s
            .save_food_template(NewTemplate {
                name: "Lunes".into(),
                kind: TemplateKind::Day,
                date: MONDAY.into(),
            })
            .unwrap();
        let salmon = food_id(&s, "salmon-cooked");
        s.add_food_exclusions(
            NewExclusion {
                kind: ExclusionKind::Personal,
                scope: ExclusionScope::Food,
                values: vec![salmon],
                note: None,
                ends_on: None,
            },
            day(MONDAY),
        )
        .unwrap();
        let r = s
            .use_food_template(
                UseTemplate {
                    id: t[0].id,
                    date: TUESDAY.into(),
                    weeks: 2,
                    weekdays: Some(vec![1, 3]),
                    replace: false,
                },
                day(MONDAY),
            )
            .unwrap();
        assert_eq!(r.created, 4, "{r:?}");
        assert_eq!(r.warnings.len(), 1);
        assert!(
            r.warnings[0].ends_with("lleva Salmón cocinado, que no comes."),
            "{:?}",
            r.warnings
        );
        assert!(week(&s, MONDAY)
            .iter()
            .filter(|m| m.date != MONDAY)
            .all(|m| m.slot == 1));
    }
}
