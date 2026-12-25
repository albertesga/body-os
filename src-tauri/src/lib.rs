mod assessment;
mod calendar;
mod calendar_sync;
mod commands;
mod copies;
mod dashboard;
mod error;
mod exercises;
mod files;
mod food;
mod goal_plans;
mod goals;
mod guides;
mod imports;
mod learn;
mod marks;
mod media;
mod plan;
mod recommend;
mod report;
mod tutorials;
mod week;
mod workout;

use body_os_storage::Db;
use std::sync::atomic::{AtomicUsize, Ordering};

use tauri::webview::PermissionResponse;
use tauri::Manager;

use commands::AppState;
use food::FoodStore;
use learn::LearnStore;
use media::MEDIA_SCHEME;

const DB_FILE: &str = "body-os.sqlite3";
const FOOD_DB_FILE: &str = "food.sqlite3";
/// Folder (next to ours) and file of the Food OS app. Only read: until Comida is set up, to know
/// whether there is something to bring, and once more if the user asks for the copy.
const FOOD_OS_DIR: &str = "app.foodos.desktop";
const FOOD_OS_DB_FILE: &str = "food-os.sqlite3";
const LEARN_DB_FILE: &str = "learn.sqlite3";
/// The same with Learn OS and Aprender.
const LEARN_OS_DIR: &str = "com.learnos.app";
const LEARN_OS_DB_FILE: &str = "learn-os.db";
const MEDIA_DIR: &str = "goal-media";
const MAX_MEDIA_REQUESTS: usize = 8;
static MEDIA_REQUESTS: AtomicUsize = AtomicUsize::new(0);

fn media_status(status: u16) -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        .status(status)
        .body(Vec::new())
        .expect("static response")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Dialog plugin used only from Rust (attach_goal_media); the capability grants
        // the WebView no `dialog:*` permission.
        .plugin(tauri_plugin_dialog::init())
        // Nothing in the app uses the camera, the microphone or the location, and WebKit would
        // otherwise grant them to a frame: the tutorial player shares this WebView.
        .on_permission_request(|_, _| PermissionResponse::Deny)
        // Read-only media: goal photos and videos (bodyos-media://localhost/<token>/<id>) and
        // the exercise clips and recipe videos embedded in the binary (/clip/<exercise id>/clip.mp4,
        // /recipe/<video>.mp4). The label
        // does not tell the app from a frame inside it: that is what the token is for.
        .register_asynchronous_uri_scheme_protocol(MEDIA_SCHEME, |ctx, request, responder| {
            // Only the main window may read media (defense in depth).
            if ctx.webview_label() != "main" {
                responder.respond(media_status(403));
                return;
            }
            // Bounded concurrency: each request reads at most one chunk, and at most
            // MAX_MEDIA_REQUESTS run at once.
            if MEDIA_REQUESTS.fetch_add(1, Ordering::SeqCst) >= MAX_MEDIA_REQUESTS {
                MEDIA_REQUESTS.fetch_sub(1, Ordering::SeqCst);
                responder.respond(media_status(503));
                return;
            }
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
                MEDIA_REQUESTS.fetch_sub(1, Ordering::SeqCst);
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
            let other = |folder: &str, file: &str| dir.parent().map(|p| p.join(folder).join(file));
            let food_os = other(FOOD_OS_DIR, FOOD_OS_DB_FILE);
            let learn_os = other(LEARN_OS_DIR, LEARN_OS_DB_FILE);
            let state = AppState::new(Db::open(&dir.join(DB_FILE)))
                .with_media_dir(media)
                .with_food(FoodStore::open(dir.join(FOOD_DB_FILE), food_os))
                .with_learn(LearnStore::open(dir.join(LEARN_DB_FILE), learn_os))
                .with_calendar(body_os_mac_calendar::system_store());
            state.clean_media_dir();
            // Goals created before phase plans existed receive the app's plan once. A
            // failure here only leaves those plans empty; the app still opens.
            let _ = state.seed_goal_plans(&commands::now_utc());
            app.manage(state);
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
            plan::suggest_routine_items,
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
            calendar::save_entry_routine,
            week::get_week,
            week::save_island,
            week::delete_island,
            week::propose_week,
            week::apply_week_proposal,
            week::copy_week,
            week::save_theme,
            week::set_theme_archived,
            calendar_sync::get_calendar_sync,
            calendar_sync::connect_calendar,
            calendar_sync::save_calendar_sync,
            calendar_sync::sync_calendar,
            calendar_sync::resolve_calendar_pause,
            calendar_sync::disconnect_calendar,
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
            workout::update_workout_record,
            workout::delete_workout_record,
            workout::get_exercise_progress,
            workout::compare_exercise_periods,
            guides::get_training_guides,
            guides::add_guide_routine,
            marks::list_exercise_marks,
            marks::save_exercise_mark,
            marks::delete_exercise_mark,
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
            recommend::get_recommendations,
            recommend::decide_recommendation,
            recommend::get_recommendation_feedback,
            recommend::save_recommendation_settings,
            recommend::save_volume_targets,
            goals::get_goal_catalog,
            goals::list_goals,
            goals::get_goal,
            goals::create_goal,
            goals::update_goal,
            goals::set_goal_stages,
            goal_plans::set_goal_phase_plan,
            goal_plans::reset_goal_phase_plan,
            goals::set_goal_milestones,
            goals::set_goal_status,
            goals::set_stage_reached,
            goals::record_goal_attempt,
            goals::delete_goal_attempt,
            goals::attach_goal_media,
            goals::delete_goal_media,
            report::generate_monthly_report,
            report::generate_annual_report,
            report::list_reports,
            report::get_report,
            report::delete_report,
            report::export_report,
            imports::pick_import_file,
            imports::set_import_mapping,
            imports::check_import_duplicates,
            imports::confirm_import,
            imports::cancel_import,
            imports::list_import_batches,
            imports::delete_import_batch,
            imports::get_imported_series,
            imports::list_imported_activities,
            imports::list_imported_sleep,
            imports::get_imported_comparison,
            imports::list_integrations,
            tutorials::get_app_preferences,
            tutorials::save_app_preferences,
            tutorials::get_tutorial_url,
            tutorials::open_tutorial_in_browser,
            food::get_food_state,
            food::adopt_food_data,
            food::preview_food_target,
            food::complete_food_setup,
            food::save_food_target,
            food::list_recipes,
            food::get_recipe,
            food::set_recipe_preference,
            food::list_ingredient_reviews,
            food::confirm_ingredient_reviews,
            food::get_food_day,
            food::fill_meal_week,
            food::list_meal_options,
            food::plan_recipe,
            food::move_meal,
            food::update_meal,
            food::remove_meal,
            food::log_meal,
            food::undo_meal_log,
            food::get_shopping_list,
            food::set_shopping_item,
            food::add_shopping_item,
            food::get_shopping_text,
            food::get_nutrition_week,
            food::food_add_exclusions,
            food::food_add_note,
            food::food_add_price,
            food::food_adjust_dish,
            food::food_check_label,
            food::food_commit_import,
            food::food_confirm_allergens,
            food::food_correct_log,
            food::food_create_backup,
            food::food_decide_suggestion,
            food::food_delete_data,
            food::food_delete_template,
            food::food_duplicate_dish,
            food::food_duplicate_food,
            food::food_evaluate_dish,
            food::food_export_data,
            food::food_finish_prepared,
            food::food_fix_shopping_item,
            food::food_get_cooking_plan,
            food::food_get_costs,
            food::food_get_data_files,
            food::food_get_day_detail,
            food::food_get_dish,
            food::food_get_dish_recipe,
            food::food_get_food,
            food::food_get_keeping_guide,
            food::food_get_log_draft,
            food::food_get_on_hand,
            food::food_get_pantry,
            food::food_get_report,
            food::food_get_shopping_item,
            food::food_get_targets,
            food::food_get_tastes,
            food::food_get_trends,
            food::food_list_dish_options,
            food::food_list_dish_swaps,
            food::food_list_dishes,
            food::food_list_food_groups,
            food::food_list_prices,
            food::food_list_templates,
            food::food_log,
            food::food_mark_dish,
            food::food_open_copy,
            food::food_open_keeping_source,
            food::food_pick_backup,
            food::food_pick_import,
            food::food_plan_dish,
            food::food_propose_dishes,
            food::food_remove_exclusion,
            food::food_remove_pantry,
            food::food_remove_restriction,
            food::food_repeat_meal,
            food::food_restore_backup,
            food::food_save_dish,
            food::food_save_extra_targets,
            food::food_save_meal_shares,
            food::food_save_own_food,
            food::food_save_prepared,
            food::food_save_report,
            food::food_save_rules,
            food::food_save_shopping_list,
            food::food_save_template,
            food::food_search_foods,
            food::food_set_currency,
            food::food_set_learning,
            food::food_set_on_hand,
            food::food_set_opinion,
            food::food_set_pantry,
            food::food_set_shopping_section,
            food::food_set_taste,
            food::food_store_shopping,
            food::food_update_dish_meals,
            food::food_use_template,
            food::food_void_log,
            learn::learn_get_state,
            learn::learn_adopt_data,
            learn::learn_complete_setup,
            learn::learn_save_profile,
            learn::learn_create_domain,
            learn::learn_get_review_settings,
            learn::learn_save_review_settings,
            learn::learn_get_path,
            learn::learn_get_topic,
            learn::learn_add_topic,
            learn::learn_add_all_topics,
            learn::learn_get_today,
            learn::learn_start_session,
            learn::learn_finish_session,
            learn::learn_check_answer,
            learn::learn_record_review,
            learn::learn_correct_review,
            learn::learn_record_practice,
            learn::learn_list_formats,
            learn::learn_compose_round,
            learn::learn_get_review_queue,
            learn::learn_postpone_reviews,
            learn::learn_search_cards,
            learn::learn_get_card,
            learn::learn_list_card_types,
            learn::learn_save_card,
            learn::learn_restore_card_version,
            learn::learn_set_card_archived,
            learn::learn_set_card_favorite,
            learn::learn_list_documentaries,
            learn::learn_get_documentary_player,
            learn::learn_open_documentary_page,
            learn::learn_get_progress,
            learn::learn_prepare_card,
            learn::learn_save_capture,
            learn::learn_list_captures,
            learn::learn_count_captures,
            learn::learn_get_capture,
            learn::learn_move_capture,
            learn::learn_delete_capture,
            learn::learn_merge_captures,
            learn::learn_make_source_from_capture,
            learn::learn_list_sources,
            learn::learn_get_source,
            learn::learn_save_source,
            learn::learn_set_source_archived,
            learn::learn_add_source_quote,
            learn::learn_add_source_mark,
            learn::learn_add_source_text,
            learn::learn_set_source_part_archived,
            learn::learn_add_transcript,
            learn::learn_pick_transcript,
            learn::learn_quote_transcript,
            learn::learn_propose_cards,
            learn::learn_add_proposal,
            learn::learn_set_proposal_rejected,
            learn::learn_link_source,
            learn::learn_open_source,
            learn::learn_pick_video,
            learn::learn_get_video_address,
            learn::learn_get_video_setup,
            learn::learn_get_videos_pending,
            learn::learn_start_video,
            learn::learn_get_video_session,
            learn::learn_record_video_event,
            learn::learn_touch_video,
            learn::learn_set_video_pauses,
            learn::learn_get_video_pause,
            learn::learn_resolve_video_pause,
            learn::learn_add_video_note,
            learn::learn_set_video_note_archived,
            learn::learn_record_video_activity,
            learn::learn_save_video_check,
            learn::learn_set_video_prediction,
            learn::learn_finish_video,
            learn::learn_get_video_close,
            learn::learn_confirm_video_ideas,
            learn::learn_propose_video_cards,
            learn::learn_verify_video_note,
            learn::learn_schedule_video_follow_up,
            learn::learn_get_video_follow_up,
            learn::learn_complete_video_follow_up,
            learn::learn_get_focus_setup,
            learn::learn_preview_focus,
            learn::learn_start_focus,
            learn::learn_get_open_focus,
            learn::learn_get_focus,
            learn::learn_record_focus_event,
            learn::learn_save_focus_notes,
            learn::learn_mark_focus_card,
            learn::learn_get_focus_cards,
            learn::learn_finish_focus,
            learn::learn_list_sessions,
            learn::learn_get_methods,
            learn::learn_generate_exercise,
            learn::learn_reveal_exercise,
            learn::learn_submit_exercise,
            learn::learn_get_portfolio,
            learn::learn_get_practice_plans,
            learn::learn_save_practice_plan,
            learn::learn_set_practice_plan_status,
            learn::learn_get_organization,
            learn::learn_save_group,
            learn::learn_rename_tag,
            learn::learn_save_card_type,
            learn::learn_list_card_questions,
            learn::learn_save_card_question,
            learn::learn_archive_card_question,
            learn::learn_regenerate_card_questions,
            learn::learn_record_card_use,
            learn::learn_get_map,
            learn::learn_create_link,
            learn::learn_update_link,
            learn::learn_remove_link,
            learn::learn_get_goals,
            learn::learn_save_goal,
            learn::learn_set_goal_status,
            learn::learn_set_goal_step_done,
            learn::learn_add_goal_check,
            learn::learn_void_goal_check,
            learn::learn_get_suggestions,
            learn::learn_put_off_suggestion,
            learn::learn_compare_periods,
            learn::learn_list_reports,
            learn::learn_make_report,
            learn::learn_get_report,
            learn::learn_export_report,
            learn::learn_get_timeline,
            learn::learn_add_milestone,
            learn::learn_get_data_status,
            learn::learn_pick_import,
            learn::learn_commit_import,
            learn::learn_export_data,
            learn::learn_create_backup,
            learn::learn_pick_backup,
            learn::learn_open_copy,
            learn::learn_restore_backup,
            learn::learn_delete_data,
            learn::learn_propose_week,
            learn::learn_save_block,
            learn::learn_set_block_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Body OS");
}
