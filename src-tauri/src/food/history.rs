//! What was eaten: a day in detail, a period and the reports of a week or a month. Everything
//! comes from what was logged, so correcting a food later changes nothing here.

use body_os_domain::civil_date::CivilDate;
use body_os_food::db::{planner_repo, reports_repo, tracking_repo};
use body_os_food::domain::export::pdf::{self, Block, Doc};
use body_os_food::domain::export::report;
use body_os_food::domain::planner::totals::PlanMetric;
use body_os_food::domain::reports::{averages, month_range, top_ingredients, top_meals};
use body_os_food::domain::tracking::analytics::{analytics, period_range, Period};
use body_os_food::domain::tracking::day::{FoodGroup, GroupTracking, IntakeBrief, MacroRow};
use body_os_food::domain::tracking::intake::{ItemChange, ItemFact, ValueKind};
use body_os_food::error::AppResult as EngineResult;
use body_os_food::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::{State, WebviewWindow};
use ts_rs::TS;

use super::foods::name_of;
use super::nutrition::{day_amount, part, DayAmount};
use super::targets::{nutrients, TrainingExtra};
use super::{check_today, minutes_of, small, FoodUnit};
use crate::commands::AppState;
use crate::error::AppError;
use crate::files;

/// Dishes and foods named in a period.
const TOP: usize = 8;

/// What has a target in a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum FoodMetric {
    Energy,
    Protein,
    Carbs,
    Fat,
    Fiber,
    Vegetables,
    Fruit,
}

impl From<PlanMetric> for FoodMetric {
    fn from(m: PlanMetric) -> Self {
        match m {
            PlanMetric::EnergyKcal => Self::Energy,
            PlanMetric::ProteinG => Self::Protein,
            PlanMetric::CarbsG => Self::Carbs,
            PlanMetric::FatG => Self::Fat,
            PlanMetric::FiberG => Self::Fiber,
            PlanMetric::VegetablesG => Self::Vegetables,
            PlanMetric::FruitG => Self::Fruit,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct MetricDay {
    pub metric: FoodMetric,
    pub amount: DayAmount,
}

/// How the food differs from what was planned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum FoodChange {
    None,
    Quantity,
    Replaced,
    Added,
    Removed,
}

impl From<ItemChange> for FoodChange {
    fn from(c: ItemChange) -> Self {
        match c {
            ItemChange::None | ItemChange::AsPlanned => Self::None,
            ItemChange::Quantity => Self::Quantity,
            ItemChange::Substituted => Self::Replaced,
            ItemChange::Added => Self::Added,
            ItemChange::Removed => Self::Removed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct EatenFood {
    pub name: String,
    pub quantity: f64,
    pub unit: FoodUnit,
    pub change: FoodChange,
    /// What was planned instead.
    pub planned_name: Option<String>,
    pub planned_quantity: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodNote {
    pub text: String,
}

/// Something eaten.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct EatenMeal {
    pub log_id: u32,
    /// The planned meal it comes from.
    pub meal_id: Option<u32>,
    pub start_min: u32,
    pub slot_name: Option<String>,
    pub name: String,
    pub energy_kcal: Option<f64>,
    pub energy_partial: bool,
    /// By eye, not weighed.
    pub estimated: bool,
    pub foods: Vec<EatenFood>,
    pub notes: Vec<FoodNote>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct EnergyPart {
    pub metric: FoodMetric,
    pub grams: Option<f64>,
    pub energy_kcal: Option<f64>,
    /// Some food has no value: it is at least this.
    pub partial: bool,
    /// `null` when one of the three is not known whole.
    pub pct: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum EatenGroup {
    Vegetables,
    Fruit,
    /// Cereals, potatoes and other bases, whole or not: this app does not ask which ones are.
    Carbs,
    Legumes,
    Protein,
    Fats,
}

fn groups(g: &GroupTracking) -> Vec<GroupAmount> {
    let of = |group: FoodGroup| {
        g.groups
            .iter()
            .find(|x| x.group == group)
            .map_or(0.0, |x| x.grams)
    };
    [
        (EatenGroup::Vegetables, of(FoodGroup::Vegetables)),
        (EatenGroup::Fruit, of(FoodGroup::Fruit)),
        (
            EatenGroup::Carbs,
            of(FoodGroup::WholeGrains) + g.unclassified_carb_g,
        ),
        (EatenGroup::Legumes, of(FoodGroup::Legumes)),
        (EatenGroup::Protein, of(FoodGroup::ProteinSources)),
        (EatenGroup::Fats, of(FoodGroup::AddedFats)),
    ]
    .into_iter()
    .filter(|(_, grams)| *grams > 0.0)
    .map(|(group, grams)| GroupAmount { group, grams })
    .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct GroupAmount {
    pub group: EatenGroup,
    pub grams: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct NutrientDay {
    pub code: String,
    pub name: String,
    pub unit: String,
    pub value: Option<f64>,
    /// Foods with the value, of all the ones eaten: with fewer, the real amount is higher.
    pub foods_with_data: u32,
    pub foods: u32,
    pub target: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodDayDetail {
    pub date: String,
    /// Meals of the day neither logged nor skipped.
    pub open_meals: Vec<String>,
    pub eaten: Vec<EatenMeal>,
    pub amounts: Vec<MetricDay>,
    pub training: Option<TrainingExtra>,
    pub energy_parts: Vec<EnergyPart>,
    pub groups: Vec<GroupAmount>,
    /// Foods measured in ml: they are not added to a weight.
    pub groups_without: u32,
    pub nutrients: Vec<NutrientDay>,
    /// Of the day, not of a meal.
    pub notes: Vec<FoodNote>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct TrendAverage {
    pub metric: FoodMetric,
    pub value: Option<f64>,
    pub partial: bool,
    pub target: Option<f64>,
}

/// A day, or the average of a week in long periods.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct TrendPoint {
    /// The day, or the Monday of the week.
    pub date: String,
    pub energy_kcal: Option<f64>,
    pub protein_g: Option<f64>,
    /// A meal was left without logging, or some food without the value.
    pub partial: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct TimesEaten {
    pub name: String,
    pub times: u32,
}

/// Complete days close to a target. Each one is on its own: they do not add up to a mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct NearTarget {
    pub metric: FoodMetric,
    pub near: u32,
    pub below: u32,
    pub above: u32,
    pub days: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodTrends {
    pub from: String,
    pub to: String,
    pub days: u32,
    pub days_logged: u32,
    pub days_incomplete: u32,
    pub averages: Vec<TrendAverage>,
    pub points: Vec<TrendPoint>,
    /// `points` are weeks.
    pub by_week: bool,
    pub dishes: Vec<TimesEaten>,
    pub foods: Vec<TimesEaten>,
    pub near: Vec<NearTarget>,
    pub tolerance_pct: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum ReportPeriod {
    Week,
    Month,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum ReportFormat {
    Pdf,
    Csv,
}

/// The same content in the screen and in the PDF.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodReport {
    pub from: String,
    pub to: String,
    pub blocks: Vec<Block>,
}

struct Report {
    from: String,
    to: String,
    doc: Doc,
    csv: String,
}

/// The same names as in the recipes and the shopping list, instead of the ones of the source.
fn with_short_names<'a>(
    c: &Connection,
    items: impl IntoIterator<Item = &'a mut ItemFact>,
) -> EngineResult<()> {
    for i in items {
        i.food_name = name_of(c, &i.food_id, &i.food_name)?;
        if let (Some(id), Some(name)) = (&i.planned_food_id, &i.planned_food_name) {
            i.planned_food_name = Some(name_of(c, id, name)?);
        }
    }
    Ok(())
}

fn eaten(c: &Connection, mut e: IntakeBrief, notes: Vec<FoodNote>) -> EngineResult<EatenMeal> {
    with_short_names(c, &mut e.items)?;
    let energy_partial = part_missing(&e);
    Ok(EatenMeal {
        log_id: small(e.id)?,
        meal_id: e.plan_entry_id.map(small).transpose()?,
        start_min: minutes_of(&e.time_hhmm),
        slot_name: e.slot_name,
        name: e.label,
        energy_kcal: e.kcal,
        energy_partial,
        estimated: e.value_kind == ValueKind::Estimated,
        foods: e
            .items
            .into_iter()
            .map(|i| EatenFood {
                name: i.food_name,
                quantity: i.edible,
                unit: if i.per_100ml {
                    FoodUnit::Ml
                } else {
                    FoodUnit::G
                },
                change: i.change.into(),
                planned_name: i.planned_food_name,
                planned_quantity: i.planned_edible,
            })
            .collect(),
        notes,
    })
}

fn part_missing(e: &IntakeBrief) -> bool {
    use body_os_food::domain::engine::totals::TotalStatus;
    !matches!(e.kcal_status, TotalStatus::Complete | TotalStatus::Empty)
}

fn energy_part(metric: FoodMetric, r: &MacroRow) -> EnergyPart {
    let (grams, partial) = part(&r.grams);
    EnergyPart {
        metric,
        grams,
        partial,
        energy_kcal: r.kcal,
        pct: r.pct,
    }
}

fn detail(c: &Connection, date: &str) -> EngineResult<FoodDayDetail> {
    let day = tracking_repo::get_day(c, date, None)?;
    let r = day.report;
    let names = nutrients(c)?;
    let notes_of = |id: Option<i64>| {
        day.notes
            .iter()
            .filter(|n| n.entry_id == id)
            .map(|n| FoodNote {
                text: n.text.clone(),
            })
            .collect::<Vec<_>>()
    };
    Ok(FoodDayDetail {
        open_meals: r
            .open_slots
            .iter()
            .filter_map(|p| Some(day.slots.iter().find(|s| s.position == *p)?.name.clone()))
            .collect(),
        amounts: PlanMetric::ALL
            .iter()
            .map(|m| MetricDay {
                metric: (*m).into(),
                amount: day_amount(&r, *m),
            })
            .collect(),
        training: day.adjustment.map(TrainingExtra::from),
        energy_parts: vec![
            energy_part(FoodMetric::Protein, &r.macros.protein),
            energy_part(FoodMetric::Carbs, &r.macros.carbohydrate),
            energy_part(FoodMetric::Fat, &r.macros.fat),
        ],
        groups: groups(&r.groups),
        groups_without: r.groups.volume_items,
        nutrients: r
            .micronutrients
            .into_iter()
            .filter_map(|m| {
                let n = names.iter().find(|n| n.code == m.code)?;
                Some(NutrientDay {
                    code: n.code.clone(),
                    name: n.name.clone(),
                    unit: n.unit.clone(),
                    value: m.value,
                    foods_with_data: m.items_with_data,
                    foods: m.items,
                    target: m.target,
                })
            })
            .collect(),
        eaten: r
            .entries
            .into_iter()
            .map(|e| {
                let notes = notes_of(Some(e.id));
                eaten(c, e, notes)
            })
            .collect::<EngineResult<_>>()?,
        notes: notes_of(None),
        date: r.date,
    })
}

/// Longer periods are drawn by weeks.
const MAX_DAILY_POINTS: usize = 90;

fn trends(c: &Connection, period: Period, from: &str, to: &str) -> EngineResult<FoodTrends> {
    let mut data = tracking_repo::range_data(c, from, to)?;
    with_short_names(c, data.intake.iter_mut().flat_map(|e| &mut e.items))?;
    let averages = averages(&data.days);
    let times = |v: Vec<(String, u32)>| {
        v.into_iter()
            .map(|(name, times)| TimesEaten { name, times })
            .collect()
    };
    let dishes = top_meals(&data.intake, &Default::default(), TOP);
    let foods = top_ingredients(&data.intake, TOP);
    let tolerance = planner_repo::get_settings(c)?.tolerance_pct;
    let a = analytics(period, from, to, data.days, &data.logs, tolerance);
    let (e, p) = (
        PlanMetric::EnergyKcal as usize,
        PlanMetric::ProteinG as usize,
    );
    let by_week = a.days.len() > MAX_DAILY_POINTS;
    let points = if by_week {
        a.weekly
            .iter()
            .map(|w| TrendPoint {
                date: w.key.clone(),
                energy_kcal: w.averages[e],
                protein_g: w.averages[p],
                partial: w.days_incomplete > 0 || w.partial[e] || w.partial[p],
            })
            .collect()
    } else {
        a.days
            .iter()
            .map(|d| TrendPoint {
                date: d.date.clone(),
                energy_kcal: d.registered[e].value.filter(|_| d.has_log),
                protein_g: d.registered[p].value.filter(|_| d.has_log),
                partial: d.has_log
                    && (!d.complete || d.registered[e].partial || d.registered[p].partial),
            })
            .collect()
    };
    Ok(FoodTrends {
        days: a.days.len() as u32,
        days_logged: a.days_logged,
        days_incomplete: a.days_incomplete,
        averages: averages
            .into_iter()
            .map(|r| TrendAverage {
                metric: r.metric.into(),
                value: r.value,
                partial: r.partial,
                target: r.target,
            })
            .collect(),
        points,
        by_week,
        dishes: times(dishes.into_iter().map(|m| (m.name, m.count)).collect()),
        foods: times(foods.into_iter().map(|i| (i.name, i.entries)).collect()),
        near: a
            .adherence
            .iter()
            .filter(|x| x.days_evaluated > 0)
            .map(|x| NearTarget {
                metric: x.metric.into(),
                near: x.days_within,
                below: x.days_under,
                above: x.days_over,
                days: x.days_evaluated,
            })
            .collect(),
        tolerance_pct: a.tolerance_pct,
        from: a.from,
        to: a.to,
    })
}

impl AppState {
    pub fn get_food_day_detail(&self, date: &str) -> Result<FoodDayDetail, AppError> {
        self.require_food()?;
        let d = CivilDate::parse_field(date, "date")?;
        self.food_between(d, d, |c| detail(c, date))
    }

    pub fn get_food_trends(
        &self,
        period: Period,
        today: CivilDate,
    ) -> Result<FoodTrends, AppError> {
        self.require_food()?;
        let today = today.to_string();
        let (from, to) =
            self.food(|c| period_range(period, &today, tracking_repo::first_date(c)?.as_deref()))?;
        let day = |d: &str| CivilDate::parse_field(d, "date");
        self.food_between(day(&from)?, day(&to)?, |c| trends(c, period, &from, &to))
    }

    fn food_report(
        &self,
        period: ReportPeriod,
        date: &str,
        today: CivilDate,
    ) -> Result<Report, AppError> {
        self.require_food()?;
        let d = CivilDate::parse_field(date, "date")?;
        let today = today.to_string();
        match period {
            ReportPeriod::Week => {
                let from = d.week_start();
                self.food_between(from, from.add_days(6), |c| {
                    let r = reports_repo::weekly(c, date, &today)?;
                    Ok(Report {
                        doc: report::weekly_doc(&r),
                        csv: report::weekly_csv(&r),
                        from: r.from,
                        to: r.to,
                    })
                })
            }
            ReportPeriod::Month => {
                let month = date.get(..7).unwrap_or(date);
                let (from, to) = month_range(month)?;
                let day = |d: &str| CivilDate::parse_field(d, "date");
                self.food_between(day(&from)?, day(&to)?, |c| {
                    let r = reports_repo::monthly(c, month)?;
                    Ok(Report {
                        doc: report::monthly_doc(&r),
                        csv: report::monthly_csv(&r),
                        from: r.from,
                        to: r.to,
                    })
                })
            }
        }
    }

    pub fn get_food_report(
        &self,
        period: ReportPeriod,
        date: &str,
        today: CivilDate,
    ) -> Result<FoodReport, AppError> {
        let r = self.food_report(period, date, today)?;
        Ok(FoodReport {
            from: r.from,
            to: r.to,
            blocks: r.doc.blocks,
        })
    }

    /// Bytes and name of the file.
    fn food_report_file(
        &self,
        period: ReportPeriod,
        date: &str,
        format: ReportFormat,
        today: CivilDate,
    ) -> Result<(String, &'static str, Vec<u8>), AppError> {
        let r = self.food_report(period, date, today)?;
        let name = format!("comida-{}-{}", r.from, r.to);
        Ok(match format {
            ReportFormat::Pdf => (
                name,
                "pdf",
                pdf::render(&r.doc, &crate::commands::now_utc()),
            ),
            // The mark lets a spreadsheet read the accents.
            ReportFormat::Csv => (name, "csv", format!("\u{feff}{}", r.csv).into_bytes()),
        })
    }
}

#[tauri::command(async)]
pub fn food_get_day_detail(
    state: State<'_, AppState>,
    date: String,
) -> Result<FoodDayDetail, AppError> {
    state.get_food_day_detail(&date)
}

#[tauri::command(async)]
pub fn food_get_trends(
    state: State<'_, AppState>,
    period: Period,
    today: String,
) -> Result<FoodTrends, AppError> {
    state.get_food_trends(period, check_today(&today)?)
}

#[tauri::command(async)]
pub fn food_get_report(
    state: State<'_, AppState>,
    period: ReportPeriod,
    date: String,
    today: String,
) -> Result<FoodReport, AppError> {
    state.get_food_report(period, &date, check_today(&today)?)
}

/// Name of the saved file, or `null` when the user closes the dialog.
#[tauri::command(async)]
pub fn food_save_report(
    window: WebviewWindow,
    state: State<'_, AppState>,
    period: ReportPeriod,
    date: String,
    format: ReportFormat,
    today: String,
) -> Result<Option<String>, AppError> {
    let (name, ext, bytes) = state.food_report_file(period, &date, format, check_today(&today)?)?;
    let kind = ext.to_uppercase();
    let path = files::ask_save(
        &window,
        "Guardar informe",
        &kind,
        &format!("{name}.{ext}"),
        ext,
    )?;
    path.map(|p| files::save(&p, &bytes)).transpose()
}

#[cfg(test)]
mod tests {
    use super::super::testing::{
        day, eating, eating_foods, food_id, plan, ready, save, MONDAY, TUESDAY,
    };
    use super::super::{FoodLogInput, FoodNoteInput, LogWhat};
    use super::*;

    const SUNDAY: &str = "2026-12-20";

    fn amount(d: &FoodDayDetail, m: FoodMetric) -> DayAmount {
        d.amounts.iter().find(|x| x.metric == m).unwrap().amount
    }

    #[test]
    fn a_day_tells_what_was_weighed_what_was_by_eye_and_what_is_left() {
        let s = ready();
        let eaten = plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        s.log_meal(eaten.id).unwrap();
        plan(&s, MONDAY, 2, "salmon-teriyaki-plate", 1.0);
        let banana = food_id(&s, "banana");
        let snack = FoodLogInput {
            estimated: true,
            note: Some("Antes de entrenar".into()),
            ..eating_foods(&[(&banana, 120.0)])
        };
        s.log_food(snack, day(MONDAY)).unwrap();
        s.add_food_note(FoodNoteInput {
            log_id: None,
            date: Some(MONDAY.into()),
            text: "Día largo".into(),
        })
        .unwrap();
        let d = s.get_food_day_detail(MONDAY).unwrap();
        assert_eq!(d.open_meals, ["Desayuno", "Cena"]);
        assert_eq!(d.eaten.len(), 2);
        let snack = d.eaten.iter().find(|e| e.estimated).unwrap();
        assert_eq!((snack.start_min, snack.foods.len()), (660, 1));
        // The short name, not the one of the source.
        assert_eq!(snack.foods[0].name, "Plátano");
        assert_eq!(snack.notes[0].text, "Antes de entrenar");
        assert_eq!(d.notes[0].text, "Día largo");
        let lunch = d.eaten.iter().find(|e| !e.estimated).unwrap();
        assert_eq!(lunch.meal_id, Some(eaten.id));
        assert!(lunch.foods.iter().all(|f| f.change == FoodChange::None));
        let kcal = amount(&d, FoodMetric::Energy);
        assert!(kcal.planned.unwrap() > 0.0 && kcal.eaten.unwrap() > 0.0);
        // The three parts are a whole.
        let pct: f64 = d.energy_parts.iter().filter_map(|p| p.pct).sum();
        assert!((pct - 100.0).abs() < 1e-6, "{pct}");
        assert!(d.groups.iter().any(|g| g.group == EatenGroup::Fruit));
        // Without a target there is only the amount.
        let calcium = d.nutrients.iter().find(|n| n.code == "calcium").unwrap();
        assert!(calcium.value.is_some() && calcium.target.is_none());
        assert!(calcium.foods_with_data <= calcium.foods && calcium.foods > 1);
        let empty = s.get_food_day_detail(TUESDAY).unwrap();
        assert_eq!((empty.eaten.len(), empty.open_meals.len()), (0, 3));
    }

    #[test]
    fn a_period_only_averages_the_days_with_something_logged() {
        let s = ready();
        let none = s.get_food_trends(Period::Days30, day(SUNDAY)).unwrap();
        assert_eq!((none.days, none.days_logged), (30, 0));
        assert!(none.near.is_empty() && none.dishes.is_empty());
        assert!(none.averages.iter().all(|a| a.value.is_none()));
        for d in [MONDAY, TUESDAY] {
            let m = plan(&s, d, 1, "lentil-stew", 1.0);
            s.log_meal(m.id).unwrap();
        }
        let one = s.get_food_day(MONDAY).unwrap().energy_kcal.eaten.unwrap();
        let t = s.get_food_trends(Period::Days30, day(SUNDAY)).unwrap();
        assert_eq!((t.days_logged, t.days_incomplete), (2, 2));
        let e = &t.averages[0];
        assert_eq!(e.metric, FoodMetric::Energy);
        assert!((e.value.unwrap() - one).abs() < 1e-6);
        assert_eq!(t.dishes[0].times, 2);
        assert!(!t.by_week && t.points.len() == 30);
        // Days with something left to log are not compared with the target.
        assert!(t.near.is_empty());
        let year = s.get_food_trends(Period::Year1, day(SUNDAY)).unwrap();
        assert!(year.by_week && year.points.len() < 54);
    }

    fn text(r: &FoodReport) -> String {
        format!("{:?}", r.blocks)
    }

    #[test]
    fn a_report_says_what_happened_with_the_plan_and_what_is_missing() {
        let s = ready();
        let a = plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        s.log_meal(a.id).unwrap();
        let skipped = plan(&s, MONDAY, 2, "lentil-stew", 1.0);
        s.update_meal(skipped.id, None, Some(true)).unwrap();
        plan(&s, TUESDAY, 1, "salmon-teriyaki-plate", 1.0);
        plan(&s, SUNDAY, 1, "salmon-teriyaki-plate", 1.0);
        let get = |p| {
            s.get_food_report(p, "2026-12-16", day("2026-12-17"))
                .unwrap()
        };
        let week = text(&get(ReportPeriod::Week));
        for x in [
            "del 14 de diciembre al 20 de diciembre de 2026",
            "Días incompletos",
            "\"Comida\"",
            "Saltada",
            "Sin apuntar",
            "Pendiente",
            "No es una valoración médica",
        ] {
            assert!(week.contains(x), "{x}: {week}");
        }
        let month = text(&get(ReportPeriod::Month));
        assert!(month.contains("diciembre de 2026") && month.contains("14 de diciembre"));
        let file = |f| {
            s.food_report_file(ReportPeriod::Month, MONDAY, f, day(SUNDAY))
                .unwrap()
        };
        let (name, ext, pdf) = file(ReportFormat::Pdf);
        assert_eq!(
            (name.as_str(), ext),
            ("comida-2026-12-01-2026-12-31", "pdf")
        );
        assert!(pdf.starts_with(b"%PDF"));
        let csv = String::from_utf8(file(ReportFormat::Csv).2).unwrap();
        assert!(csv.contains("media,Energía,registrado,"), "{csv}");
        assert!(s
            .get_food_report(ReportPeriod::Month, "2026-13-01", day(SUNDAY))
            .is_err());
    }

    #[test]
    fn text_of_the_user_is_never_a_formula() {
        let s = ready();
        let banana = food_id(&s, "banana");
        let dish = save(&s, "=1+1", &[(&banana, 100.0)]).unwrap();
        let what = LogWhat::Dish {
            dish_id: dish.id.unwrap(),
        };
        s.log_food(eating(what), day(MONDAY)).unwrap();
        for p in [ReportPeriod::Week, ReportPeriod::Month] {
            let f = s
                .food_report_file(p, MONDAY, ReportFormat::Csv, day(SUNDAY))
                .unwrap();
            let csv = String::from_utf8(f.2).unwrap();
            assert!(csv.contains(",'=1+1,") && !csv.contains(",=1+1"), "{csv}");
        }
    }
}
