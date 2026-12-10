mod commands;
mod error;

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
        ])
        .run(tauri::generate_context!())
        .expect("error while running Body OS");
}
