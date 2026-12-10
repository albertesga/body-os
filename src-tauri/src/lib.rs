mod calendar;
mod commands;
mod error;
mod exercises;
mod plan;

use body_os_storage::Db;
use tauri::Manager;

use commands::AppState;

const DB_FILE: &str = "body-os.sqlite3";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // The database path is resolved in Rust and never exposed to the WebView.
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            app.manage(AppState::new(Db::open(&dir.join(DB_FILE))));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_user_profile,
            commands::save_user_profile,
            commands::list_muscle_regions,
            commands::get_muscle_selection,
            commands::set_muscle_selection,
            exercises::get_exercise_library,
            exercises::search_exercises,
            exercises::save_custom_exercise,
            exercises::set_custom_exercise_archived,
            exercises::set_exercise_favorite,
            exercises::set_muscle_exercises,
            exercises::get_exercise_selection_history,
            plan::preview_training_plan,
            plan::apply_training_plan,
            plan::get_plan,
            plan::save_routine_version,
            plan::get_routine_versions,
            plan::create_routine,
            plan::set_routine_archived,
            plan::get_weekly_volume,
            plan::save_plan_settings,
            calendar::get_calendar,
            calendar::save_weekly_pattern,
            calendar::add_calendar_entry,
            calendar::update_calendar_entry,
            calendar::delete_calendar_entry,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Body OS");
}
