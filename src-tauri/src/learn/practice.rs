//! Single exercises and the reviews of the day.

use body_os_learn::db::lesson::{self as repo, FormatStatus, Round, RoundInput};
use body_os_learn::db::review::{self, PostponeInput, PostponeResult, ReviewQueue};
use tauri::State;

use crate::commands::AppState;
use crate::error::AppError;

#[tauri::command(async)]
pub fn learn_list_formats(state: State<'_, AppState>) -> Result<Vec<FormatStatus>, AppError> {
    state.learn(|c| repo::list_formats(c))
}

#[tauri::command(async)]
pub fn learn_compose_round(
    state: State<'_, AppState>,
    input: RoundInput,
) -> Result<Round, AppError> {
    state.learn(|c| repo::compose_round(c, &input))
}

impl AppState {
    /// The reviews that are due, in the order and with the limits of the engine. A question
    /// that was never asked stays for the sessions, which present its card before.
    pub fn learn_due_reviews(
        &self,
        domain_id: Option<&str>,
        offset: Option<i32>,
    ) -> Result<ReviewQueue, AppError> {
        let mut queue = self.learn(|c| review::get_queue(c, domain_id, offset))?;
        queue.items.retain(|i| !i.is_new);
        queue.deferred.retain(|i| !i.is_new);
        Ok(queue)
    }
}

#[tauri::command(async)]
pub fn learn_get_review_queue(
    state: State<'_, AppState>,
    domain_id: Option<String>,
    utc_offset_minutes: Option<i32>,
) -> Result<ReviewQueue, AppError> {
    state.learn_due_reviews(domain_id.as_deref(), utc_offset_minutes)
}

#[tauri::command(async)]
pub fn learn_postpone_reviews(
    state: State<'_, AppState>,
    input: PostponeInput,
) -> Result<PostponeResult, AppError> {
    state.learn(|c| review::postpone(c, &input))
}

#[cfg(test)]
mod tests {
    use body_os_learn::db::lesson::add_module;
    use body_os_learn::db::starter_pack::get_path;

    use super::super::testing::ready;
    use super::*;

    #[test]
    fn a_question_never_asked_waits_for_a_session() {
        let s = ready();
        s.learn(|c| {
            let path = get_path(c)?;
            let english = &path.domains[0];
            add_module(c, &english.domain_id, &english.modules[0].key)
        })
        .unwrap();
        // The engine offers the new ones too; they were never presented.
        let all = s.learn(|c| review::get_queue(c, None, Some(0))).unwrap();
        assert!(all.new_available > 0 && !all.items.is_empty());
        let due = s.learn_due_reviews(None, Some(0)).unwrap();
        assert!(due.items.is_empty() && due.deferred.is_empty());
        assert_eq!(due.due_total, 0);

        // Once answered and due, they come back in the reviews.
        let ids: Vec<i64> = all.items.iter().take(2).map(|i| i.prompt.id).collect();
        s.learn(|c| {
            for id in &ids {
                let input = serde_json::json!({"promptId": id, "rating": 3, "utcOffsetMinutes": 0});
                review::record_review(c, &serde_json::from_value(input).unwrap())?;
                c.execute(
                    "UPDATE review_schedule SET due_at = '2020-01-01T00:00:00Z' WHERE prompt_id = ?1",
                    [id],
                )?;
            }
            Ok(())
        })
        .unwrap();
        let due = s.learn_due_reviews(None, Some(0)).unwrap();
        assert_eq!((due.items.len(), due.due_total), (2, 2));
    }
}
