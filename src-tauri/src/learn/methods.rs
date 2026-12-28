//! Every method of practice of a domain, with what supports it, and the plans to repeat them.

use body_os_learn::db::methodology::{registry_for_domain, DomainRegistry};
use body_os_learn::db::practice::{
    self as repo, AttemptInput, AttemptResult, GenerateInput, PortfolioEntry, RevealInput,
};
use body_os_learn::db::skill_practice::{
    self as plans, PlanInput, PracticeSkill, SkillPlan, SkillQueue,
};
use body_os_learn::domain::exercise::{Feedback, Generated};
use body_os_learn::error::AppResult as EngineResult;
use body_os_learn::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::commands::AppState;
use crate::error::AppError;

/// The plans to repeat a practice and what they ask for today.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PracticePlans {
    pub plans: Vec<SkillPlan>,
    pub queue: SkillQueue,
    pub skills: Vec<PracticeSkill>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum PlanStatus {
    Active,
    Paused,
    Completed,
}

impl PlanStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Completed => "completed",
        }
    }
}

fn all_plans(c: &Connection, offset: Option<i32>) -> EngineResult<PracticePlans> {
    Ok(PracticePlans {
        plans: plans::list_plans(c, None)?,
        queue: plans::get_plan_queue(c, offset)?,
        skills: plans::list_skills(c)?,
    })
}

#[tauri::command(async)]
pub fn learn_get_methods(
    state: State<'_, AppState>,
    domain_id: String,
) -> Result<DomainRegistry, AppError> {
    state.learn(|c| registry_for_domain(c, &domain_id))
}

#[tauri::command(async)]
pub fn learn_generate_exercise(
    state: State<'_, AppState>,
    input: GenerateInput,
) -> Result<Generated, AppError> {
    state.learn(|c| repo::generate_exercise(c, &input))
}

/// The answer of an exercise. The interface asks for it once the user has tried.
#[tauri::command(async)]
pub fn learn_reveal_exercise(
    state: State<'_, AppState>,
    input: RevealInput,
) -> Result<Feedback, AppError> {
    state.learn(|c| repo::reveal_feedback(c, &input))
}

#[tauri::command(async)]
pub fn learn_submit_exercise(
    state: State<'_, AppState>,
    input: AttemptInput,
) -> Result<AttemptResult, AppError> {
    state.learn(|c| repo::submit_attempt(c, &input))
}

/// What the user wrote and said, newest first.
#[tauri::command(async)]
pub fn learn_get_portfolio(
    state: State<'_, AppState>,
    domain_id: String,
) -> Result<Vec<PortfolioEntry>, AppError> {
    state.learn(|c| repo::portfolio(c, &domain_id))
}

#[tauri::command(async)]
pub fn learn_get_practice_plans(
    state: State<'_, AppState>,
    utc_offset_minutes: Option<i32>,
) -> Result<PracticePlans, AppError> {
    state.learn(|c| all_plans(c, utc_offset_minutes))
}

#[tauri::command(async)]
pub fn learn_save_practice_plan(
    state: State<'_, AppState>,
    id: Option<i64>,
    input: PlanInput,
) -> Result<PracticePlans, AppError> {
    state.learn(|c| {
        match id {
            Some(id) => plans::update_plan(c, id, &input)?,
            None => plans::create_plan(c, &input)?,
        };
        all_plans(c, None)
    })
}

#[tauri::command(async)]
pub fn learn_set_practice_plan_status(
    state: State<'_, AppState>,
    id: i64,
    status: PlanStatus,
) -> Result<PracticePlans, AppError> {
    state.learn(|c| {
        plans::set_plan_status(c, id, status.as_str())?;
        all_plans(c, None)
    })
}

#[cfg(test)]
mod tests {
    use body_os_learn::domain::methodology::Interaction;
    use serde_json::json;

    use super::super::testing::ready;
    use super::*;

    const DOMAINS: [&str; 8] = [
        "english",
        "history",
        "rhetoric",
        "humor",
        "core-economics",
        "core-science",
        "core-philosophy",
        "core-music-production",
    ];

    #[test]
    fn every_method_says_what_supports_it() {
        let s = ready();
        for d in DOMAINS {
            let reg = s.learn(|c| registry_for_domain(c, d)).unwrap();
            assert!(!reg.methods.is_empty(), "{d}");
            for m in &reg.methods {
                assert!(!m.method.evidence_statement.is_empty(), "{}", m.method.key);
                for r in &m.method.references {
                    assert!(reg.references.iter().any(|x| x.id == r.reference_id));
                }
            }
        }
    }

    #[test]
    fn a_method_without_cards_says_what_is_missing() {
        let s = ready();
        for d in DOMAINS {
            let reg = s.learn(|c| registry_for_domain(c, d)).unwrap();
            for m in reg.methods.iter().map(|m| &m.method) {
                let input = serde_json::from_value(json!({
                    "domainId": d, "methodKey": m.key, "itemIds": [], "seed": 7
                }))
                .unwrap();
                match s.learn(|c| repo::generate_exercise(c, &input)).unwrap() {
                    Generated::Insufficient { reason } => assert!(!reason.is_empty()),
                    Generated::Ready(x) => {
                        let alone = m.params.item_optional || m.interaction == Interaction::Log;
                        assert!(alone && x.item_ids.is_empty(), "{}", m.key);
                    }
                }
            }
        }
    }

    fn write(s: &AppState, outcome: &str) -> AttemptResult {
        let reg = s.learn(|c| registry_for_domain(c, "rhetoric")).unwrap();
        let m = reg
            .methods
            .iter()
            .map(|m| &m.method)
            .find(|m| m.key == "rh_build_argument")
            .unwrap();
        assert_eq!(m.interaction, Interaction::Structured);
        let fields: serde_json::Map<_, _> = m
            .params
            .fields
            .iter()
            .map(|f| {
                let v = if f.kind == "list" {
                    json!(["Una razón"])
                } else {
                    json!("Conviene leer cada día")
                };
                (f.key.clone(), v)
            })
            .collect();
        let rubric: serde_json::Map<_, _> = reg
            .assessments
            .iter()
            .find(|a| a.key == m.assessment_key)
            .unwrap()
            .criteria
            .iter()
            .map(|c| (c.key.clone(), json!(outcome == "success")))
            .collect();
        let input = serde_json::from_value(json!({
            "domainId": "rhetoric", "methodKey": m.key, "itemIds": [], "seed": 7,
            "answer": {"text": "", "selfOutcome": outcome, "choice": null, "order": [],
                "fields": fields, "responses": [], "rubric": rubric, "notes": ""},
            "durationSeconds": 120, "repeatsAttemptId": null
        }))
        .unwrap();
        s.learn(|c| repo::submit_attempt(c, &input)).unwrap()
    }

    fn plan(s: &AppState) -> PracticePlans {
        let input = serde_json::from_value(json!({
            "skillKey": "argument_building", "domainId": "rhetoric", "goal": "",
            "frequencyPerWeek": 2, "difficulty": 1, "assessmentKey": "rh_toulmin_rubric"
        }))
        .unwrap();
        s.learn(|c| {
            plans::create_plan(c, &input)?;
            all_plans(c, Some(0))
        })
        .unwrap()
    }

    #[test]
    fn a_practice_that_went_wrong_comes_back_sooner() {
        let days = |outcome: &str| {
            let s = ready();
            let p = plan(&s);
            assert_eq!(p.queue.today.len(), 1, "sin hacer, toca hoy");
            write(&s, outcome);
            let p = s.learn(|c| all_plans(c, Some(0))).unwrap();
            assert!(p.queue.today.is_empty());
            assert_eq!(p.plans[0].repetitions_done, 1);
            assert!(p.plans[0]
                .next_reason
                .as_deref()
                .is_some_and(|r| !r.is_empty()));
            p.plans[0].next_due_at.clone().unwrap()
        };
        assert!(days("fail") < days("success"));
    }

    #[test]
    fn the_questions_of_the_cards_do_not_take_the_place_of_a_practice() {
        use body_os_learn::db::{lesson::add_module, starter_pack::get_path};
        let s = ready();
        s.learn(|c| {
            let path = get_path(c)?;
            let english = path.domains.iter().find(|d| d.domain_id == "english");
            add_module(c, "english", &english.unwrap().modules[0].key)
        })
        .unwrap();
        let p = plan(&s);
        let today: Vec<_> = p.queue.today.iter().map(|d| d.kind).collect();
        assert_eq!(today, ["plan"]);
        assert!(p.queue.deferred.is_empty());
    }

    #[test]
    fn what_was_written_is_kept_newest_first() {
        let s = ready();
        let mut made = [0; 2].map(|_| write(&s, "success").attempt.id);
        made.reverse();
        let all = s.learn(|c| repo::portfolio(c, "rhetoric")).unwrap();
        let shown: Vec<i64> = all
            .iter()
            .map(|e| match e {
                repo::PortfolioEntry::Production { attempt_id, .. } => *attempt_id,
                repo::PortfolioEntry::Card { .. } => panic!("no hay tarjetas propias"),
            })
            .collect();
        assert_eq!(shown, made);
        assert!(s.learn(|c| repo::portfolio(c, "humor")).unwrap().is_empty());
        let e = s
            .learn(|c| Ok(c.execute("UPDATE practice_attempt SET occurred_at = '2020-01-01'", [])?))
            .unwrap_err();
        assert_eq!(e, AppError::internal(), "lo hecho no se cambia");
    }
}
