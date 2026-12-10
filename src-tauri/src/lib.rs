mod assessment;
mod calendar;
mod commands;
mod dashboard;
mod error;
mod exercises;
mod goals;
mod plan;
mod workout;

use body_os_storage::Db;
use tauri::Manager;

use commands::AppState;

const DB_FILE: &str = "body-os.sqlite3";
const MEDIA_DIR: &str = "goal-media";
const MEDIA_SCHEME: &str = "bodyos-media";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Dialog plugin used only from Rust (attach_goal_media); the capability grants
        // the WebView no `dialog:*` permission.
        .plugin(tauri_plugin_dialog::init())
        // Read-only goal media by numeric id: bodyos-media://localhost/<id>.
        .register_asynchronous_uri_scheme_protocol(MEDIA_SCHEME, |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            let method = request.method().as_str().to_string();
            let path = request.uri().path().to_string();
            let range = request
                .headers()
                .get("range")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);
            std::thread::spawn(move || {
                let r = app
                    .state::<AppState>()
                    .serve_media(&method, &path, range.as_deref());
                let mut b = tauri::http::Response::builder().status(r.status);
                for (k, v) in r.headers {
                    b = b.header(k, v);
                }
                let resp = b.body(r.body).unwrap_or_else(|_| {
                    tauri::http::Response::builder()
                        .status(500)
                        .body(Vec::new())
                        .expect("static response")
                });
                responder.respond(resp);
            });
        })
        .setup(|app| {
            // The database and media paths are resolved in Rust and never exposed to
            // the WebView.
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let media = dir.join(MEDIA_DIR);
            std::fs::create_dir_all(&media)?;
            app.manage(AppState::new(Db::open(&dir.join(DB_FILE))).with_media_dir(media));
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
            workout::get_active_workout,
            workout::get_workout,
            workout::start_workout,
            workout::save_workout_set,
            workout::complete_workout_set,
            workout::delete_workout_set,
            workout::add_workout_set,
            workout::substitute_workout_exercise,
            workout::skip_workout_exercise,
            workout::add_workout_exercise,
            workout::reorder_workout_exercises,
            workout::control_rest_timer,
            workout::set_workout_note,
            workout::finish_workout,
            workout::cancel_workout,
            workout::decide_progression,
            workout::list_workout_history,
            workout::get_exercise_progress,
            workout::compare_exercise_periods,
            workout::get_training_settings,
            workout::save_training_settings,
            assessment::commands::get_assessment_library,
            assessment::commands::save_custom_metric,
            assessment::commands::set_custom_metric_archived,
            assessment::commands::submit_readiness_check,
            assessment::commands::get_readiness_check,
            assessment::commands::record_assessment_result,
            assessment::commands::get_metric_history,
            assessment::commands::get_measurement_comparison,
            assessment::commands::compare_assessment_months,
            dashboard::get_dashboard,
            dashboard::get_muscle_performance,
            dashboard::save_metric_target,
            dashboard::archive_metric_target,
            goals::get_goal_catalog,
            goals::list_goals,
            goals::get_goal,
            goals::create_goal,
            goals::update_goal,
            goals::set_goal_stages,
            goals::set_goal_milestones,
            goals::set_goal_status,
            goals::set_stage_reached,
            goals::record_goal_attempt,
            goals::delete_goal_attempt,
            goals::attach_goal_media,
            goals::delete_goal_media,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Body OS");
}
