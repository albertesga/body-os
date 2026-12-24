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

#[tauri::command(async)]
pub fn learn_get_review_queue(
    state: State<'_, AppState>,
    domain_id: Option<String>,
    utc_offset_minutes: Option<i32>,
) -> Result<ReviewQueue, AppError> {
    state.learn(|c| review::get_queue(c, domain_id.as_deref(), utc_offset_minutes))
}

#[tauri::command(async)]
pub fn learn_postpone_reviews(
    state: State<'_, AppState>,
    input: PostponeInput,
) -> Result<PostponeResult, AppError> {
    state.learn(|c| review::postpone(c, &input))
}
