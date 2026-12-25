//! Looking back: a period compared with the one before, reports that stay as they were made and
//! the line of milestones.

use body_os_learn::db::analytics::{domain_analytics, DomainAnalytics};
use body_os_learn::db::reports::{self as repo, ReportSummary, StoredReport, TimelineEvent};
use body_os_learn::domain::analytics::period::Period;
use body_os_learn::domain::reports::text;
use serde::Deserialize;
use tauri::State;
use ts_rs::TS;

use super::files::{ask_save, save};
use crate::commands::AppState;
use crate::error::AppError;

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct MilestoneInput {
    /// Local day.
    pub occurred_on: String,
    pub title: String,
    pub domain_id: Option<String>,
    pub note: String,
    /// The milestone this one corrects.
    pub supersedes: Option<i64>,
}

#[tauri::command(async)]
pub fn learn_compare_periods(
    state: State<'_, AppState>,
    domain_id: String,
    period: Period,
) -> Result<DomainAnalytics, AppError> {
    state.learn(|c| domain_analytics(c, &domain_id, period, None))
}

#[tauri::command(async)]
pub fn learn_list_reports(state: State<'_, AppState>) -> Result<Vec<ReportSummary>, AppError> {
    state.learn(|c| repo::list(c))
}

/// Without a month, the report is of the whole year.
#[tauri::command(async)]
pub fn learn_make_report(
    state: State<'_, AppState>,
    year: i32,
    month: Option<u32>,
) -> Result<StoredReport, AppError> {
    state.learn_make_report(year, month)
}

#[tauri::command(async)]
pub fn learn_get_report(state: State<'_, AppState>, id: i64) -> Result<StoredReport, AppError> {
    state.learn(|c| repo::get(c, id))
}

/// Saves a report where the user says. Returns the name of the file, or `null` if they cancel.
#[tauri::command]
pub async fn learn_export_report(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    id: i64,
) -> Result<Option<String>, AppError> {
    let report = state.learn(|c| repo::get(c, id))?.report;
    let name = text::title(&report).to_lowercase().replace(' ', "-");
    let picked = ask_save(
        &window,
        "Guardar informe",
        "Texto (Markdown)",
        &format!("{name}.md"),
        "md",
    )?;
    picked
        .map(|p| save(&p, text::markdown(&report).as_bytes()))
        .transpose()
}

#[tauri::command(async)]
pub fn learn_get_timeline(state: State<'_, AppState>) -> Result<Vec<TimelineEvent>, AppError> {
    state.learn(|c| repo::timeline(c, None, None))
}

#[tauri::command(async)]
pub fn learn_add_milestone(
    state: State<'_, AppState>,
    input: MilestoneInput,
) -> Result<Vec<TimelineEvent>, AppError> {
    state.learn_add_milestone(&input)
}

impl AppState {
    pub fn learn_make_report(
        &self,
        year: i32,
        month: Option<u32>,
    ) -> Result<StoredReport, AppError> {
        let kind = if month.is_some() { "monthly" } else { "yearly" };
        self.learn(|c| repo::generate(c, kind, year.into(), month, None))
    }

    pub fn learn_add_milestone(
        &self,
        input: &MilestoneInput,
    ) -> Result<Vec<TimelineEvent>, AppError> {
        self.learn(|c| {
            repo::add_milestone(
                c,
                &input.occurred_on,
                &input.title,
                input.domain_id.as_deref(),
                &input.note,
                input.supersedes,
            )?;
            repo::timeline(c, None, None)
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::organize::tests::card;
    use super::super::testing::ready;
    use super::*;

    #[test]
    fn a_report_stays_as_it_was_made() {
        let s = ready();
        let now: (i32, u32) = s
            .learn(|c| {
                Ok(c.query_row(
                    "SELECT strftime('%Y', 'now') + 0, strftime('%m', 'now') + 0",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })
            .unwrap();
        let made = s.learn_make_report(now.0, Some(now.1)).unwrap();
        for i in 0..3 {
            card(&s, &format!("palabra {i}"), "english", json!({}));
        }
        let again = s.learn(|c| repo::get(c, made.id)).unwrap();
        assert_eq!(again.report, made.report);
        let md = text::markdown(&again.report);
        assert!(md.starts_with("# Aprender en "), "{md}");
        assert!(md.contains(&format!("de {}", now.0)));
        for d in ["Inglés", "Historia", "Retórica", "Humor"] {
            assert!(md.contains(&format!("## {d}")), "{d} aparte");
        }
        assert!(s.learn_make_report(now.0, None).is_ok());
        assert!(s.learn_make_report(now.0, Some(13)).is_err());
    }

    #[test]
    fn a_milestone_of_the_user_takes_its_place_in_the_line() {
        let s = ready();
        let add = |on: &str, title: &str| {
            s.learn_add_milestone(&MilestoneInput {
                occurred_on: on.into(),
                title: title.into(),
                domain_id: Some("english".into()),
                note: String::new(),
                supersedes: None,
            })
        };
        add("2026-11-20", "Segunda charla").unwrap();
        let line = add("2026-10-02", "Primera charla en inglés").unwrap();
        let mine: Vec<&str> = line
            .iter()
            .filter(|e| e.origin == "manual")
            .map(|e| e.title.as_str())
            .collect();
        assert_eq!(mine, ["Primera charla en inglés", "Segunda charla"]);
        assert!(add("2026-13-02", "Mal").is_err());
        assert!(add("2026-10-02", " ").is_err());
    }

    #[test]
    fn a_period_without_answers_says_nothing_of_them() {
        let s = ready();
        let a = s
            .learn(|c| domain_analytics(c, "humor", Period::D30, Some(0)))
            .unwrap();
        let v = serde_json::to_value(&a).unwrap();
        for g in v["groups"].as_array().unwrap() {
            for i in g["indicators"].as_array().unwrap() {
                if i["value"]["type"] == "proportion" {
                    assert_eq!(i["value"]["comparison"]["trend"], "insufficient");
                }
            }
        }
    }
}
