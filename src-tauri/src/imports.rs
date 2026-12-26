//! Importing external files. The file is chosen with a native dialog opened here, in Rust:
//! the WebView only receives an opaque token and never sees or sends a path. All rules live
//! in `body_os_import_service`; these commands only translate errors and open the dialog.
//!
//! Nothing here touches the network, and nothing imported is read by the dashboard,
//! reports or recommendations.

use std::sync::atomic::{AtomicBool, Ordering};

use body_os_domain::ValidationError;
use body_os_import::{DataKind, Mapping};
use body_os_import_service::{
    self as svc, ActivityView, BatchMeta, ComparisonMetric, ComparisonView, ConfirmInput,
    DuplicateReport, ImportAnalysis, ImportResult, IntegrationInfo, SeriesView, ServiceError,
    SleepNightView,
};
use tauri::{Manager, State};

use crate::commands::{now_utc, AppState};
use crate::error::AppError;

impl From<ServiceError> for AppError {
    fn from(e: ServiceError) -> Self {
        match e {
            ServiceError::Validation(v) => v.into(),
            ServiceError::Stale(m) => AppError::stale(m),
            // Import errors carry no paths or file contents by construction.
            ServiceError::Import(i) => ValidationError::new("file", i.to_string()).into(),
            ServiceError::Busy => ValidationError::new("file", e.to_string()).into(),
            ServiceError::Storage(s) => s.into(),
        }
    }
}

static DIALOG_BUSY: AtomicBool = AtomicBool::new(false);

struct DialogGuard;

impl DialogGuard {
    fn acquire() -> Option<Self> {
        DIALOG_BUSY
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| DialogGuard)
    }
}

impl Drop for DialogGuard {
    fn drop(&mut self) {
        DIALOG_BUSY.store(false, Ordering::SeqCst);
    }
}

// --- tauri commands (start) ---

/// Opens the native file dialog, reads and analyzes the chosen file and stages it.
/// Returns None when the dialog was cancelled.
#[tauri::command]
pub async fn pick_import_file(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    utc_offset_min: i32,
) -> Result<Option<ImportAnalysis>, AppError> {
    use tauri_plugin_dialog::DialogExt;
    let Some(_busy) = DialogGuard::acquire() else {
        return Err(ValidationError::new("file", "Ya hay una importación en curso.").into());
    };
    let picked = app
        .dialog()
        .file()
        .set_parent(&window)
        .set_title("Importar datos")
        .add_filter(
            "Datos (CSV, JSON, GPX, TCX, FIT, Apple Health ZIP o XML)",
            &["csv", "json", "gpx", "tcx", "fit", "zip", "xml"],
        )
        .blocking_pick_file();
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = picked
        .into_path()
        .map_err(|_| AppError::from(ValidationError::new("file", "Ubicación no admitida.")))?;
    let handle = app.clone();
    let analysis = tauri::async_runtime::spawn_blocking(move || {
        handle
            .state::<AppState>()
            .imports
            .analyze_file(&path, utc_offset_min, None)
    })
    .await
    .map_err(|_| AppError::internal())??;
    Ok(Some(analysis))
}

/// Reads the staged file again with the column mapping the user chose.
#[tauri::command]
pub async fn set_import_mapping(
    app: tauri::AppHandle,
    token: String,
    mapping: Mapping,
    utc_offset_min: i32,
) -> Result<ImportAnalysis, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>()
            .imports
            .remap(&token, mapping, utc_offset_min)
    })
    .await
    .map_err(|_| AppError::internal())?
    .map_err(Into::into)
}

/// Both run off the main thread: they query the history for every row of the file.
#[tauri::command]
pub async fn check_import_duplicates(
    app: tauri::AppHandle,
    token: String,
) -> Result<DuplicateReport, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        Ok(state.imports.check_duplicates(state.db()?, &token)?)
    })
    .await
    .map_err(|_| AppError::internal())?
}

#[tauri::command]
pub async fn confirm_import(
    app: tauri::AppHandle,
    token: String,
    input: ConfirmInput,
) -> Result<ImportResult, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        Ok(state
            .imports
            .confirm(state.db()?, &token, input, &now_utc())?)
    })
    .await
    .map_err(|_| AppError::internal())?
}

/// Cancels a running analysis and discards the staged import.
#[tauri::command]
pub fn cancel_import(state: State<'_, AppState>) {
    state.imports.cancel();
}

#[tauri::command]
pub fn list_import_batches(state: State<'_, AppState>) -> Result<Vec<BatchMeta>, AppError> {
    Ok(svc::batch_metas(state.db()?)?)
}

/// Deletes the rows of one batch. Manual data is never touched; the batch record stays,
/// marked as deleted, so the history of what was imported and removed is kept.
#[tauri::command]
pub fn delete_import_batch(state: State<'_, AppState>, batch_id: u32) -> Result<bool, AppError> {
    Ok(state.db()?.delete_import_batch(batch_id, &now_utc())?)
}

#[tauri::command]
pub fn get_imported_series(
    state: State<'_, AppState>,
    kind: DataKind,
    limit: Option<u32>,
) -> Result<SeriesView, AppError> {
    Ok(svc::imported_series(state.db()?, kind, limit)?)
}

#[tauri::command]
pub fn list_imported_activities(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<ActivityView>, AppError> {
    Ok(svc::imported_activities(state.db()?, limit)?)
}

#[tauri::command]
pub fn list_imported_sleep(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<SleepNightView>, AppError> {
    Ok(svc::imported_sleep(state.db()?, limit)?)
}

#[tauri::command]
pub fn get_imported_comparison(
    state: State<'_, AppState>,
    metric: ComparisonMetric,
) -> Result<ComparisonView, AppError> {
    Ok(svc::get_comparison(state.db()?, metric)?)
}

// Outside the main thread: it asks the calendar for its permission.
#[tauri::command(async)]
pub fn list_integrations(state: State<'_, AppState>) -> Result<Vec<IntegrationInfo>, AppError> {
    let mut all = svc::list_integrations(state.db()?, &state.imports.last_errors())?;
    all.insert(0, state.calendar_integration()?);
    Ok(all)
}
// --- tauri commands (end) ---
