//! Cooking for several days: what the pending meals need cooked, what is ready at home and what
//! the official sheets say about keeping it. Only a date the user writes is a limit.

use body_os_domain::civil_date::CivilDate;
use body_os_food::db::planner_repo;
use body_os_food::db::preferences_repo;
use body_os_food::db::prep_repo::{self as repo, BatchEventKind, BatchInput, BatchView, Storage};
use body_os_food::db::shopping_repo::PlanScope;
use body_os_food::domain::planner::EntryStatus;
use body_os_food::domain::prep::batch::{BatchTask, PrepMethod};
use body_os_food::domain::prep::safety::{guide, GuidanceEntry, SafetySource};
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::foods::name_of;
use super::{check_today, small};
use crate::commands::AppState;
use crate::error::AppError;
use crate::tutorials::open_in_browser;

/// Days cooked at once.
const MAX_DAYS: i64 = 14;

/// Who says it, and when it was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct KeepingSource {
    pub id: String,
    pub name: String,
    pub publisher: String,
    /// `YYYY-MM-DD`.
    pub retrieved_on: String,
}

impl From<&SafetySource> for KeepingSource {
    fn from(s: &SafetySource) -> Self {
        Self {
            id: s.id.clone(),
            name: s.name.clone(),
            publisher: s.publisher.clone(),
            retrieved_on: s.retrieved_on.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct KeepingRule {
    pub text: String,
    pub source_id: String,
}

/// An official sheet about keeping a kind of food.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct KeepingSheet {
    pub id: String,
    pub title: String,
    /// `null`: the source gives no number of days for this.
    pub fridge: Option<String>,
    pub freezer: Option<String>,
    pub handling: Vec<String>,
    pub source_id: String,
}

impl From<&GuidanceEntry> for KeepingSheet {
    fn from(e: &GuidanceEntry) -> Self {
        Self {
            id: e.id.clone(),
            title: e.title_es.clone(),
            fridge: e.fridge.clone(),
            freezer: e.freezer.clone(),
            handling: e.handling.clone(),
            source_id: e.source_id.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct KeepingGuide {
    pub sheets: Vec<KeepingSheet>,
    /// Cooling and reheating, for everything.
    pub rules: Vec<KeepingRule>,
    pub fridge: String,
    pub freezer: String,
    /// Sources of the temperatures.
    pub conditions_from: Vec<String>,
    pub sources: Vec<KeepingSource>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct CookingUse {
    pub meal_id: u32,
    pub date: String,
    pub slot_name: String,
    pub meal_name: String,
    pub cooked_g: Option<f64>,
    pub raw_g: Option<f64>,
}

/// One food cooked in one way for all its meals.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct CookingTask {
    pub food_id: String,
    pub name: String,
    pub method: PrepMethod,
    pub cooked_g: Option<f64>,
    /// Some meal does not say its cooked weight.
    pub cooked_partial: bool,
    pub raw_g: Option<f64>,
    pub raw_partial: bool,
    /// The ones the user wrote for this food; `null` when there are none.
    pub minutes: Option<u32>,
    pub uses: Vec<CookingUse>,
    pub sheet_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct CookingPlan {
    pub from: String,
    pub to: String,
    /// Pending meals of those days.
    pub meals: u32,
    pub tasks: Vec<CookingTask>,
    /// Of the tasks that have them.
    pub minutes: u32,
    pub without_minutes: u32,
}

/// Something cooked that has not been finished.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct PreparedFood {
    pub id: u32,
    pub food_id: Option<String>,
    pub name: String,
    pub cooked_on: String,
    pub quantity_g: f64,
    pub storage: Storage,
    /// Only if the user wrote it.
    pub use_by: Option<String>,
    pub note: Option<String>,
    pub sheet_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct PreparedInput {
    pub food_id: Option<String>,
    pub name: String,
    pub method: PrepMethod,
    pub cooked_on: String,
    pub quantity_g: f64,
    pub storage: Storage,
    pub use_by: Option<String>,
    pub note: Option<String>,
    pub sheet_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum PreparedEnd {
    Eaten,
    ThrownAway,
}

fn task(c: &Connection, t: BatchTask) -> EngineResult<CookingTask> {
    // Without a concept, the engine says the long name of the source.
    let name = if t.label == preferences_repo::food_facts(c, &t.food_id)?.name {
        name_of(c, &t.food_id, &t.label)?
    } else {
        t.label
    };
    Ok(CookingTask {
        food_id: t.food_id,
        name,
        method: t.method,
        cooked_g: t.cooked_g,
        cooked_partial: t.cooked_partial,
        raw_g: t.raw_g,
        raw_partial: t.raw_partial,
        minutes: t.minutes,
        uses: t
            .uses
            .into_iter()
            .map(|u| {
                Ok(CookingUse {
                    meal_id: small(u.origin.entry_id)?,
                    date: u.origin.date,
                    slot_name: u.origin.slot_name,
                    meal_name: u.origin.meal_name,
                    cooked_g: u.cooked_g,
                    raw_g: u.raw_g,
                })
            })
            .collect::<EngineResult<_>>()?,
        sheet_id: t.guidance_id,
    })
}

fn kept(b: BatchView) -> EngineResult<PreparedFood> {
    Ok(PreparedFood {
        id: small(b.id)?,
        food_id: b.food_id,
        name: b.label,
        cooked_on: b.prepared_on,
        quantity_g: b.quantity_g,
        storage: b.storage,
        use_by: b.expires_on,
        note: b.notes,
        sheet_id: b.guidance_id,
    })
}

pub(super) fn prepared(conn: &Connection) -> EngineResult<Vec<PreparedFood>> {
    repo::list_batches(conn, false)?
        .into_iter()
        .map(kept)
        .collect()
}

impl AppState {
    pub fn get_cooking_plan(&self, from: &str, to: &str) -> Result<CookingPlan, AppError> {
        self.require_food()?;
        let (first, last) = (
            CivilDate::parse_field(from, "from")?,
            CivilDate::parse_field(to, "to")?,
        );
        self.food(|c| {
            if last < first || first.add_days(MAX_DAYS as _) <= last {
                return Err(EngineError::validation(
                    "to",
                    format!("Elige entre 1 y {MAX_DAYS} días."),
                ));
            }
            let ids: Vec<i64> = planner_repo::get_plan(c, from, to)?
                .days
                .into_iter()
                .flat_map(|d| d.entries)
                .filter(|e| e.status == EntryStatus::Planned)
                .map(|e| e.id)
                .collect();
            let meals = ids.len() as u32;
            let groups = if ids.is_empty() {
                vec![]
            } else {
                repo::batch_plan(c, PlanScope::Entries { ids })?.groups
            };
            Ok(CookingPlan {
                from: from.into(),
                to: to.into(),
                meals,
                minutes: groups.iter().map(|g| g.minutes).sum(),
                without_minutes: groups.iter().map(|g| g.without_minutes as u32).sum(),
                tasks: groups
                    .into_iter()
                    .flat_map(|g| g.tasks)
                    .map(|t| task(c, t))
                    .collect::<EngineResult<_>>()?,
            })
        })
    }

    pub fn save_prepared(
        &self,
        input: PreparedInput,
        today: CivilDate,
    ) -> Result<Vec<PreparedFood>, AppError> {
        self.require_food()?;
        if CivilDate::parse_field(&input.cooked_on, "cooked_on")? > today {
            let e = EngineError::validation("cooked_on", "Todavía no ha llegado ese día.");
            return Err(e.into());
        }
        self.food(|c| {
            repo::record_batch(
                c,
                BatchInput {
                    food_id: input.food_id,
                    label: input.name,
                    method: input.method,
                    prepared_on: input.cooked_on,
                    quantity_g: input.quantity_g,
                    storage: input.storage,
                    expires_on: input.use_by,
                    guidance_id: input.sheet_id,
                    notes: input.note,
                    meals: vec![],
                },
            )?;
            prepared(c)
        })
    }

    pub fn finish_prepared(
        &self,
        id: u32,
        end: PreparedEnd,
    ) -> Result<Vec<PreparedFood>, AppError> {
        self.require_food()?;
        self.food(|c| {
            let kind = match end {
                PreparedEnd::Eaten => BatchEventKind::Consumed,
                PreparedEnd::ThrownAway => BatchEventKind::Discarded,
            };
            repo::add_event(c, id.into(), kind, None)?;
            prepared(c)
        })
    }
}

fn keeping_guide() -> KeepingGuide {
    let g = guide();
    KeepingGuide {
        sheets: g.entries.iter().map(KeepingSheet::from).collect(),
        rules: g
            .general
            .iter()
            .map(|r| KeepingRule {
                text: r.text.clone(),
                source_id: r.source_id.clone(),
            })
            .collect(),
        fridge: g.conditions.fridge.clone(),
        freezer: g.conditions.freezer.clone(),
        conditions_from: g.conditions.source_ids.clone(),
        sources: g.sources.iter().map(KeepingSource::from).collect(),
    }
}

/// Only the addresses of the sheets that come with the app.
fn source_url(id: &str) -> Result<&'static str, AppError> {
    match guide().source(id) {
        Some(s) => Ok(&s.url),
        None => Err(EngineError::validation("source_id", "Esa fuente no existe.").into()),
    }
}

#[tauri::command(async)]
pub fn food_get_cooking_plan(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> Result<CookingPlan, AppError> {
    state.get_cooking_plan(&from, &to)
}

#[tauri::command]
pub fn food_get_keeping_guide() -> KeepingGuide {
    keeping_guide()
}

#[tauri::command(async)]
pub fn food_open_keeping_source(source_id: String) -> Result<(), AppError> {
    open_in_browser(source_url(&source_id)?)
}

#[tauri::command(async)]
pub fn food_save_prepared(
    state: State<'_, AppState>,
    prepared: PreparedInput,
    today: String,
) -> Result<Vec<PreparedFood>, AppError> {
    state.save_prepared(prepared, check_today(&today)?)
}

#[tauri::command(async)]
pub fn food_finish_prepared(
    state: State<'_, AppState>,
    id: u32,
    end: PreparedEnd,
) -> Result<Vec<PreparedFood>, AppError> {
    state.finish_prepared(id, end)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{food_id, ready, save, MONDAY, TUESDAY};
    use super::super::{FoodOpinion, PlanDishInput};
    use super::*;
    use body_os_food::domain::foods::PreferenceLevel;

    fn meal(s: &AppState, date: &str, foods: &[(&str, f64)]) -> u32 {
        let dish_id = save(s, "Plato", foods).unwrap().id.unwrap();
        s.plan_dish(PlanDishInput {
            date: date.into(),
            slot: 1,
            dish_id,
            servings: Some(1.0),
            start_min: None,
            replace_id: None,
        })
        .unwrap()
        .id
    }

    #[test]
    fn the_same_food_of_several_meals_is_one_task() {
        let s = ready();
        let rice = food_id(&s, "white-rice-cooked");
        for (d, g) in [(MONDAY, 150.0), (TUESDAY, 200.0), ("2026-12-16", 150.0)] {
            meal(&s, d, &[(&rice, g)]);
        }
        let p = s.get_cooking_plan(MONDAY, "2026-12-16").unwrap();
        assert_eq!((p.meals, p.tasks.len()), (3, 1));
        let t = &p.tasks[0];
        assert_eq!((t.cooked_g, t.uses.len()), (Some(500.0), 3));
        assert_eq!((p.minutes, p.without_minutes), (0, 1));
        s.set_food_opinion(
            &rice,
            FoodOpinion {
                level: PreferenceLevel::Neutral,
                prep_minutes: Some(20),
            },
        )
        .unwrap();
        let p = s.get_cooking_plan(MONDAY, TUESDAY).unwrap();
        assert_eq!((p.meals, p.minutes, p.without_minutes), (2, 20, 0));
        // The rice says that its source gives no days.
        let sheet = p.tasks[0].sheet_id.clone().unwrap();
        let g = keeping_guide();
        let sheet = g.sheets.iter().find(|x| x.id == sheet).unwrap();
        assert!(sheet.fridge.is_none() && !sheet.handling.is_empty());
        let empty = s.get_cooking_plan("2027-01-04", "2027-01-05").unwrap();
        assert_eq!((empty.meals, empty.tasks.len()), (0, 0));
        assert!(s.get_cooking_plan(TUESDAY, MONDAY).is_err());
        assert!(s.get_cooking_plan(MONDAY, "2026-12-28").is_err());
    }

    #[test]
    fn what_is_ready_is_seen_until_it_is_finished_without_a_made_up_limit() {
        let s = ready();
        let day = |d| CivilDate::parse(d).unwrap();
        let input = |cooked_on: &str, use_by: Option<&str>| PreparedInput {
            food_id: Some(food_id(&s, "white-rice-cooked")),
            name: "Arroz".into(),
            method: PrepMethod::Boiled,
            cooked_on: cooked_on.into(),
            quantity_g: 500.0,
            storage: Storage::Fridge,
            use_by: use_by.map(String::from),
            note: None,
            sheet_id: Some("cooked-rice-starch".into()),
        };
        let all = s.save_prepared(input(MONDAY, None), day(MONDAY)).unwrap();
        assert_eq!((all.len(), all[0].use_by.clone()), (1, None));
        assert_eq!(s.get_pantry().unwrap().prepared, all);
        assert!(s.save_prepared(input(TUESDAY, None), day(MONDAY)).is_err());
        assert!(s
            .save_prepared(input(TUESDAY, Some(MONDAY)), day(TUESDAY))
            .is_err());
        assert!(s
            .finish_prepared(all[0].id, PreparedEnd::ThrownAway)
            .unwrap()
            .is_empty());
        assert!(s.finish_prepared(all[0].id, PreparedEnd::Eaten).is_err());
        let kept: u32 = s
            .food(|c| Ok(c.query_row("SELECT COUNT(*) FROM prep_batch", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(kept, 1);
    }

    #[test]
    fn every_sheet_has_its_source_and_only_those_open() {
        let g = keeping_guide();
        for s in &g.sheets {
            assert!(g.sources.iter().any(|x| x.id == s.source_id), "{}", s.id);
        }
        for r in &g.rules {
            assert!(g.sources.iter().any(|x| x.id == r.source_id));
        }
        for x in &g.sources {
            assert!(source_url(&x.id).unwrap().starts_with("https://"));
            assert_eq!(x.retrieved_on.len(), 10);
        }
        assert!(source_url("https://example.com").is_err());
    }
}
