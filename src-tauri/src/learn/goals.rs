//! Goals measured with what the user does, and the suggestions that come from their own data.

use body_os_learn::db::goals::{self as repo, Goal};
use body_os_learn::db::planning::{self, FeedbackInput};
use body_os_learn::domain::goal_templates::Template;
use body_os_learn::domain::goals::GoalInput;
use body_os_learn::domain::recommendations::Recommendations;
use body_os_learn::error::AppResult as EngineResult;
use body_os_learn::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::commands::AppState;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Goals {
    /// The active ones first.
    pub goals: Vec<Goal>,
    /// Ideas to add with one press.
    pub templates: Vec<Template>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum GoalStatus {
    Active,
    Paused,
    Achieved,
    Dropped,
}

impl GoalStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Achieved => "achieved",
            Self::Dropped => "abandoned",
        }
    }
}

/// Something the user checked by themselves and counts for a goal.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct GoalCheckInput {
    pub goal_id: i64,
    /// Local day; today when it is missing.
    pub occurred_on: Option<String>,
    pub note: String,
}

fn all(c: &Connection, offset: Option<i32>) -> EngineResult<Goals> {
    Ok(Goals {
        goals: repo::list_goals(c, None, None, offset)?,
        templates: repo::templates(c, None)?,
    })
}

#[tauri::command(async)]
pub fn learn_get_goals(
    state: State<'_, AppState>,
    utc_offset_minutes: Option<i32>,
) -> Result<Goals, AppError> {
    state.learn(|c| all(c, utc_offset_minutes))
}

#[tauri::command(async)]
pub fn learn_save_goal(
    state: State<'_, AppState>,
    id: Option<i64>,
    input: GoalInput,
) -> Result<Goals, AppError> {
    state.learn(|c| {
        repo::save_goal(c, id, &input, None)?;
        all(c, None)
    })
}

#[tauri::command(async)]
pub fn learn_set_goal_status(
    state: State<'_, AppState>,
    id: i64,
    status: GoalStatus,
) -> Result<Goals, AppError> {
    state.learn(|c| {
        repo::set_status(c, id, status.as_str(), None)?;
        all(c, None)
    })
}

#[tauri::command(async)]
pub fn learn_set_goal_step_done(
    state: State<'_, AppState>,
    step_id: i64,
    done: bool,
) -> Result<Goals, AppError> {
    state.learn(|c| {
        repo::set_milestone_done(c, step_id, done, None)?;
        all(c, None)
    })
}

#[tauri::command(async)]
pub fn learn_add_goal_check(
    state: State<'_, AppState>,
    input: GoalCheckInput,
) -> Result<Goals, AppError> {
    state.learn(|c| {
        repo::add_check(
            c,
            input.goal_id,
            input.occurred_on.as_deref(),
            &input.note,
            None,
            None,
        )?;
        all(c, None)
    })
}

/// Takes back a check noted by mistake. Both stay in the history.
#[tauri::command(async)]
pub fn learn_void_goal_check(state: State<'_, AppState>, check_id: i64) -> Result<Goals, AppError> {
    state.learn(|c| {
        repo::void_check(c, check_id, None)?;
        all(c, None)
    })
}

#[tauri::command(async)]
pub fn learn_get_suggestions(
    state: State<'_, AppState>,
    show_all: bool,
    utc_offset_minutes: Option<i32>,
) -> Result<Recommendations, AppError> {
    state.learn(|c| planning::get_recommendations(c, show_all, utc_offset_minutes))
}

/// With a day, the suggestion waits until then. Without it, it leaves until its data changes.
#[tauri::command(async)]
pub fn learn_put_off_suggestion(
    state: State<'_, AppState>,
    input: FeedbackInput,
) -> Result<Recommendations, AppError> {
    state.learn_put_off_suggestion(&input)
}

impl AppState {
    pub fn learn_put_off_suggestion(
        &self,
        input: &FeedbackInput,
    ) -> Result<Recommendations, AppError> {
        self.learn(|c| {
            if input.until_on.is_some() {
                planning::snooze(c, input, None)?;
            } else {
                planning::dismiss(c, input)?;
            }
            planning::get_recommendations(c, false, None)
        })
    }
}

#[cfg(test)]
mod tests {
    use body_os_learn::db::review;
    use serde_json::json;

    use super::super::organize::tests::card;
    use super::super::testing::ready;
    use super::*;

    fn goal(kind: &str, measure: serde_json::Value, deadline: Option<&str>) -> GoalInput {
        serde_json::from_value(json!({
            "domainId": "english", "title": "Usar expresiones", "startLevel": "",
            "targetValue": 20, "unit": "usos", "deadlineOn": deadline, "priority": 2,
            "measureKind": kind, "measure": measure, "startedOn": null,
            "milestones": [], "cardIds": [], "skillKeys": []
        }))
        .unwrap()
    }

    #[test]
    fn remembering_does_not_move_a_goal_of_using() {
        let s = ready();
        let used = json!({"cardTypeKey": null, "topicId": null, "minStatus": "applied",
            "methodKey": null, "linkedCards": false});
        s.learn(|c| repo::save_goal(c, None, &goal("cards_status", used, None), None))
            .unwrap();
        let id = card(
            &s,
            "give up",
            "english",
            json!({"questions": [{"id": null, "kind": "question", "prompt": "¿Rendirse?",
                "answer": "give up"}]}),
        )
        .card
        .id;
        let current = || {
            s.learn(|c| all(c, Some(0))).unwrap().goals[0]
                .progress
                .current
        };
        s.learn(|c| {
            for p in body_os_learn::db::retrieval_prompts::list_prompts(c, id, false)? {
                let input = json!({"promptId": p.id, "rating": 3, "utcOffsetMinutes": 0});
                review::record_review(c, &serde_json::from_value(input).unwrap())?;
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(current(), 0);
        s.learn(|c| {
            let use_it = json!({"itemId": id, "kind": "real_world", "description": "Con Ana",
                "occurredOn": "2026-12-20"});
            body_os_learn::db::knowledge::record_application(
                c,
                &serde_json::from_value(use_it).unwrap(),
            )
        })
        .unwrap();
        assert_eq!(current(), 1);
    }

    #[test]
    fn an_idea_is_added_at_once_and_can_be_dropped() {
        let s = ready();
        let ideas = s.learn(|c| all(c, Some(0))).unwrap().templates;
        let t = ideas.iter().find(|t| t.domain_id == "english").unwrap();
        assert!(t.active_goal_id.is_none());
        let input = serde_json::from_value(json!({
            "domainId": t.domain_id, "title": t.title, "startLevel": "",
            "targetValue": t.target_value, "unit": t.unit, "deadlineOn": null, "priority": 2,
            "measureKind": t.measure_kind,
            "measure": {"cardTypeKey": t.card_type_key, "topicId": t.topic_id,
                "minStatus": t.min_status, "methodKey": t.method_key, "linkedCards": false},
            "startedOn": null, "milestones": [], "cardIds": [],
            "skillKeys": t.skill_key.iter().collect::<Vec<_>>()
        }))
        .unwrap();
        let made = s.learn(|c| repo::save_goal(c, None, &input, None)).unwrap();
        assert!(!made.progress.explanation.is_empty());
        let status = |x: GoalStatus| {
            s.learn(|c| {
                repo::set_status(c, made.id, x.as_str(), None)?;
                all(c, None)
            })
            .unwrap()
        };
        for x in [
            GoalStatus::Paused,
            GoalStatus::Active,
            GoalStatus::Achieved,
            GoalStatus::Dropped,
        ] {
            assert_eq!(status(x).goals[0].status, x.as_str());
        }
    }

    #[test]
    fn a_date_that_passed_is_told_without_a_count_of_days() {
        let s = ready();
        let mine = json!({"cardTypeKey": null, "topicId": null, "minStatus": null,
            "methodKey": null, "linkedCards": false});
        let mut input = goal("manual_checks", mine, Some("2020-02-01"));
        input.started_on = Some("2020-01-01".into());
        let g = s.learn(|c| repo::save_goal(c, None, &input, None)).unwrap();
        assert_eq!(g.status, "active");
        assert_eq!(
            serde_json::to_value(&g.deadline).unwrap(),
            json!({"state": "passed"})
        );
    }

    #[test]
    fn a_suggestion_says_why_and_leaves_when_told() {
        let s = ready();
        let id = card(
            &s,
            "give up",
            "english",
            json!({"questions": [{"id": null, "kind": "question", "prompt": "¿Rendirse?",
                "answer": "give up"}]}),
        )
        .card
        .id;
        s.learn(|c| {
            for p in body_os_learn::db::retrieval_prompts::list_prompts(c, id, false)? {
                let input = json!({"promptId": p.id, "rating": 3, "utcOffsetMinutes": 0});
                review::record_review(c, &serde_json::from_value(input).unwrap())?;
            }
            Ok(c.execute(
                "UPDATE review_schedule SET due_at = '2020-01-01T00:00:00Z'",
                [],
            )?)
        })
        .unwrap();
        let all = s
            .learn(|c| planning::get_recommendations(c, true, Some(0)))
            .unwrap();
        assert!(!all.items.is_empty(), "un repaso atrasado se dice");
        for r in &all.items {
            assert!(!r.why.is_empty(), "{}", r.rule_key);
            let f: FeedbackInput = serde_json::from_value(json!({
                "ruleKey": r.rule_key, "subjectKind": r.subject_kind, "subjectId": r.subject_id,
                "fingerprint": r.fingerprint, "untilOn": null
            }))
            .unwrap();
            let left = s.learn_put_off_suggestion(&f).unwrap();
            assert!(!left
                .items
                .iter()
                .any(|x| x.rule_key == r.rule_key && x.subject_id == r.subject_id));
        }
    }
}
