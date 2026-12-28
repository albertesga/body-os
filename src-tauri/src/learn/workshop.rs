//! Workshop sessions: an hour with a video, a practice outside the app and a close.

use body_os_learn::db::focus::EventInput;
use body_os_learn::db::workshop::{
    self as repo, WorkshopEnd, WorkshopRun, WorkshopSaveInput, WorkshopView,
};
use serde::Deserialize;
use tauri::State;
use ts_rs::TS;

use crate::commands::AppState;
use crate::error::AppError;

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct FinishWorkshopInput {
    pub session_id: i64,
    /// Session of the week it was started from.
    pub block_id: Option<u32>,
    pub utc_offset_minutes: Option<i32>,
}

/// Without a module, the session left halfway or the next one of the path.
#[tauri::command(async)]
pub fn learn_get_workshop(
    state: State<'_, AppState>,
    domain_id: String,
    module_key: Option<String>,
) -> Result<WorkshopView, AppError> {
    state.learn(|c| repo::view(c, &domain_id, module_key.as_deref()))
}

#[tauri::command(async)]
pub fn learn_start_workshop(
    state: State<'_, AppState>,
    domain_id: String,
    module_key: String,
) -> Result<WorkshopRun, AppError> {
    state.learn(|c| repo::start(c, &domain_id, &module_key))
}

/// Ticked steps and what the user writes.
#[tauri::command(async)]
pub fn learn_save_workshop(
    state: State<'_, AppState>,
    input: WorkshopSaveInput,
) -> Result<(), AppError> {
    state.learn(|c| repo::save(c, &input))
}

#[tauri::command(async)]
pub fn learn_record_workshop(
    state: State<'_, AppState>,
    input: EventInput,
) -> Result<WorkshopRun, AppError> {
    state.learn(|c| repo::record(c, &input))
}

#[tauri::command(async)]
pub fn learn_finish_workshop(
    state: State<'_, AppState>,
    input: FinishWorkshopInput,
) -> Result<WorkshopEnd, AppError> {
    state.learn(|c| {
        repo::finish(
            c,
            input.session_id,
            input.block_id.map(i64::from),
            input.utc_offset_minutes,
        )
    })
}
