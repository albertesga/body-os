// Only these commands are exposed to the WebView; each gets `allow-*`/`deny-*`
// permissions, granted explicitly in capabilities/main.json.
const COMMANDS: &[&str] = &[
    "get_user_profile",
    "save_user_profile",
    "list_muscle_regions",
    "get_muscle_selection",
    "set_muscle_selection",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
