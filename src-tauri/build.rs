// Only these commands are exposed to the WebView; each gets `allow-*`/`deny-*`
// permissions, granted explicitly in capabilities/main.json.
const COMMANDS: &[&str] = &[
    "get_user_profile",
    "save_user_profile",
    "list_muscle_regions",
    "get_muscle_selection",
    "set_muscle_selection",
    "get_exercise_library",
    "search_exercises",
    "save_custom_exercise",
    "set_custom_exercise_archived",
    "set_exercise_favorite",
    "set_muscle_exercises",
    "get_exercise_selection_history",
    "preview_training_plan",
    "apply_training_plan",
    "get_plan",
    "save_routine_version",
    "get_routine_versions",
    "create_routine",
    "set_routine_archived",
    "get_weekly_volume",
    "save_plan_settings",
    "get_calendar",
    "save_weekly_pattern",
    "add_calendar_entry",
    "update_calendar_entry",
    "delete_calendar_entry",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
