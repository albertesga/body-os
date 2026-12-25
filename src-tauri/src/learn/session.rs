//! Guided sessions: what to study now, the session itself and saving each answer.

use body_os_learn::db::lesson::{self as repo, LessonInput, LessonRun, LessonSummary, Today};
use body_os_learn::db::practice::{submit_attempt, AttemptInput};
use body_os_learn::db::review::{self, ReviewInput, ReviewResult};
use body_os_learn::db::skill_practice::log_prompt_practice;
use body_os_learn::db::study_week;
use body_os_learn::domain::answer_check::Verdict;
use body_os_learn::error::AppError as EngineError;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::week::{study_block, StudyBlock};
use crate::commands::AppState;
use crate::error::AppError;

/// What there is to study today.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct StudyToday {
    /// Domains, topics and sizes of the session that would start now.
    pub plan: Today,
    /// Sessions planned for today, by hour; the ones without an hour go last.
    pub blocks: Vec<StudyBlock>,
}

/// A practice answer to save, and the question it also reschedules.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct PracticeInput {
    pub attempt: AttemptInput,
    pub prompt_id: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct FinishStudyInput {
    pub session_id: i64,
    /// Session of the week it was started from.
    pub block_id: Option<u32>,
    /// `false` when the user left before the end: the planned session is still pending.
    pub completed: bool,
    pub utc_offset_minutes: Option<i32>,
}

impl AppState {
    pub fn learn_today(&self, offset: Option<i32>) -> Result<StudyToday, AppError> {
        let (plan, blocks) = self.learn(|c| {
            let plan = repo::today(c, offset)?;
            let (today, ..) = body_os_learn::db::calendar::today_string(c, offset)?;
            Ok((plan, study_week::blocks(c, &today, &today)?))
        })?;
        Ok(StudyToday {
            plan,
            blocks: blocks
                .into_iter()
                .map(study_block)
                .collect::<Result<_, _>>()?,
        })
    }

    pub fn learn_finish(&self, input: &FinishStudyInput) -> Result<LessonSummary, AppError> {
        self.learn(|c| {
            let summary = repo::finish(c, input.session_id, input.utc_offset_minutes)?;
            if input.completed {
                let from = input.block_id.map(i64::from);
                match study_week::close_block(c, from, input.session_id, input.utc_offset_minutes) {
                    // It was removed from the week meanwhile: the session is finished anyway.
                    Err(EngineError::NotFound(_)) => {}
                    r => drop(r?),
                }
            }
            Ok(summary)
        })
    }

    pub fn learn_practise(&self, input: &PracticeInput) -> Result<i64, AppError> {
        self.learn(|c| {
            let id = submit_attempt(c, &input.attempt)?.attempt.id;
            if let Some(prompt) = input.prompt_id {
                log_prompt_practice(c, prompt, id)?;
            }
            Ok(id)
        })
    }
}

#[tauri::command(async)]
pub fn learn_get_today(
    state: State<'_, AppState>,
    utc_offset_minutes: Option<i32>,
) -> Result<StudyToday, AppError> {
    state.learn_today(utc_offset_minutes)
}

#[tauri::command(async)]
pub fn learn_start_session(
    state: State<'_, AppState>,
    input: LessonInput,
) -> Result<LessonRun, AppError> {
    state.learn(|c| repo::start(c, &input))
}

#[tauri::command(async)]
pub fn learn_finish_session(
    state: State<'_, AppState>,
    input: FinishStudyInput,
) -> Result<LessonSummary, AppError> {
    state.learn_finish(&input)
}

#[tauri::command(async)]
pub fn learn_check_answer(
    state: State<'_, AppState>,
    item_id: i64,
    accepted: Vec<String>,
    given: String,
) -> Result<Verdict, AppError> {
    state.learn(|c| repo::check_answer(c, item_id, &accepted, &given))
}

#[tauri::command(async)]
pub fn learn_record_review(
    state: State<'_, AppState>,
    input: ReviewInput,
) -> Result<ReviewResult, AppError> {
    state.learn(|c| review::record_review(c, &input))
}

/// The user disagrees with a verdict: a new entry corrects the first one.
#[tauri::command(async)]
pub fn learn_correct_review(
    state: State<'_, AppState>,
    review_id: i64,
    rating: i64,
) -> Result<ReviewResult, AppError> {
    state.learn(|c| review::correct_review(c, review_id, rating))
}

/// Saves a practice answer and returns its id.
#[tauri::command(async)]
pub fn learn_record_practice(
    state: State<'_, AppState>,
    input: PracticeInput,
) -> Result<i64, AppError> {
    state.learn_practise(&input)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use body_os_learn::domain::exercise_format::{Phase, Record};
    use serde_json::json;

    use super::super::testing::{new_state, ready};
    use super::super::{LearnStore, StudyBlockInput, StudyStatus};
    use super::*;
    use crate::error::AppErrorKind;
    use crate::plan::tests::state_with_profile;
    use body_os_domain::profile::GoalId;

    fn start(s: &AppState, domain: &str) -> LessonRun {
        let input = json!({"domainId": domain, "minutes": 12, "seed": 7, "audio": false,
            "utcOffsetMinutes": 0});
        s.learn(|c| repo::start(c, &serde_json::from_value(input).unwrap()))
            .unwrap()
    }

    fn answer(s: &AppState, prompt: i64, rating: i64, session: i64) -> ReviewResult {
        let input = json!({"promptId": prompt, "rating": rating, "origin": "focus",
            "focusSessionId": session, "utcOffsetMinutes": 0});
        s.learn(|c| review::record_review(c, &serde_json::from_value(input).unwrap()))
            .unwrap()
    }

    fn prompts(run: &LessonRun) -> Vec<i64> {
        run.steps
            .iter()
            .filter_map(|s| match s.record {
                Record::Review { prompt_id } => Some(prompt_id),
                _ => None,
            })
            .collect()
    }

    fn today(s: &AppState) -> String {
        s.learn(|c| Ok(body_os_learn::db::calendar::today_string(c, Some(0))?.0))
            .unwrap()
    }

    fn finish(run: &LessonRun, block_id: Option<u32>, completed: bool) -> FinishStudyInput {
        FinishStudyInput {
            session_id: run.session_id,
            block_id,
            completed,
            utc_offset_minutes: Some(0),
        }
    }

    #[test]
    fn a_session_goes_from_meeting_to_using_and_saves_each_answer() {
        let s = ready();
        let run = start(&s, "english");
        let mut phases: Vec<Phase> = run.steps.iter().map(|x| x.phase).collect();
        phases.dedup();
        assert_eq!(
            phases,
            [Phase::Meet, Phase::Recognise, Phase::Recall, Phase::Use]
        );
        let p = prompts(&run);
        let first = answer(&s, p[0], 1, run.session_id);
        // "Mi respuesta era válida": another entry corrects the first one.
        let better = s
            .learn(|c| review::correct_review(c, first.review_id, 3))
            .unwrap();
        assert_ne!(better.review_id, first.review_id);
        assert_eq!(better.rating, 3);
        for id in &p[1..] {
            answer(&s, *id, 3, run.session_id);
        }
        let end = s.learn_finish(&finish(&run, None, true)).unwrap();
        assert!(end.asked > 0 && end.recalled == end.asked);
        assert!(!end.new_cards.is_empty() && end.next_review.is_some());
    }

    #[test]
    fn a_practice_answer_is_saved_with_its_question() {
        let s = ready();
        let run = start(&s, "english");
        let step = run
            .steps
            .iter()
            .find(|x| matches!(x.record, Record::Practice { .. }) && !x.criteria.is_empty())
            .unwrap();
        let Record::Practice {
            method_key,
            item_ids,
            prompt_id,
        } = &step.record
        else {
            unreachable!()
        };
        let rubric: BTreeMap<_, _> = step.criteria.iter().map(|c| (&c.key, true)).collect();
        let input = |method: &str| -> PracticeInput {
            serde_json::from_value(json!({
                "attempt": {
                    "domainId": "english", "methodKey": method, "itemIds": item_ids, "seed": 0,
                    "answer": {"text": "I looked it up yesterday.", "rubric": rubric}, "durationSeconds": 20,
                    "focusSessionId": run.session_id, "stagePosition": 0
                },
                "promptId": prompt_id
            }))
            .unwrap()
        };
        assert!(s.learn_practise(&input(method_key)).unwrap() > 0);
        assert_eq!(
            s.learn_practise(&input("nope")).unwrap_err().kind,
            AppErrorKind::Stale
        );
    }

    #[test]
    fn finishing_does_the_planned_one_and_leaving_does_not() {
        let s = ready();
        let day = today(&s);
        let plan = |domain: &str| {
            s.learn_save_study(&StudyBlockInput {
                id: None,
                domain_id: Some(domain.into()),
                date: day.clone(),
                start_min: None,
                duration_min: 12,
            })
            .unwrap()
            .id
        };
        let (english, history) = (plan("english"), plan("history"));
        let status = |id: u32| {
            let t = s.learn_today(Some(0)).unwrap();
            t.blocks.iter().find(|b| b.id == id).unwrap().status
        };

        let run = start(&s, "history");
        answer(&s, prompts(&run)[0], 3, run.session_id);
        let left = s.learn_finish(&finish(&run, Some(history), false)).unwrap();
        assert!(left.asked + left.new_asked > 0);
        assert_eq!(status(history), StudyStatus::Pending);

        // Leaving does not stop another one.
        let run = start(&s, "history");
        s.learn_finish(&finish(&run, Some(history), true)).unwrap();
        assert_eq!(status(history), StudyStatus::Done);
        assert_eq!(status(english), StudyStatus::Pending);
        // Started from the path: the one of that domain today.
        let run = start(&s, "english");
        s.learn_finish(&finish(&run, None, true)).unwrap();
        assert_eq!(status(english), StudyStatus::Done);
    }

    #[test]
    fn a_planned_session_that_no_longer_exists_does_not_stop_the_end() {
        let s = ready();
        let run = start(&s, "english");
        let done = s.learn_finish(&finish(&run, Some(999), true)).unwrap();
        assert_eq!(done.asked, 0);
    }

    #[test]
    fn a_session_cut_short_ends_when_the_app_opens_again() {
        let dir = tempfile::tempdir().unwrap();
        let open = || {
            state_with_profile(GoalId::Strength, 5400)
                .with_learn(LearnStore::open(dir.path().join("learn.sqlite3"), None))
        };
        let s = open();
        s.learn_save_settings(&super::super::testing::answers(), true)
            .unwrap();
        let run = start(&s, "english");
        answer(&s, prompts(&run)[0], 3, run.session_id);
        drop(s);

        let s = open();
        let (status, answers): (String, i64) = s
            .learn(|c| {
                Ok(c.query_row(
                    "SELECT status, (SELECT count(*) FROM review_log) FROM focus_session WHERE id = ?1",
                    [run.session_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })
            .unwrap();
        assert_ne!(status, "active");
        assert_eq!(answers, 1);
        start(&s, "english");
    }

    #[test]
    fn without_setup_there_is_nothing_to_study() {
        let t = new_state().learn_today(Some(0)).unwrap();
        assert_eq!(t.plan.status, "no_profile");
        assert!(t.blocks.is_empty());
    }
}
