use body_os_domain::ValidationError;
use body_os_storage::StorageError;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AppErrorKind {
    /// Input broke a rule; `field` says which one.
    Validation,
    /// Local storage could not be opened (e.g. database from a newer app version).
    Unavailable,
    /// Anything else. Never carries internal details (paths, SQL, traces).
    Internal,
    /// What the UI showed is out of date (e.g. a recommendation whose data changed):
    /// reload and try again.
    Stale,
}

/// Error returned by every command. Serializable and free of internal details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AppError {
    pub kind: AppErrorKind,
    pub field: Option<String>,
    pub message: String,
}

impl AppError {
    pub fn unavailable(message: impl Into<String>) -> Self {
        Self {
            kind: AppErrorKind::Unavailable,
            field: None,
            message: message.into(),
        }
    }

    pub fn stale(message: impl Into<String>) -> Self {
        Self {
            kind: AppErrorKind::Stale,
            field: None,
            message: message.into(),
        }
    }

    pub fn internal() -> Self {
        Self {
            kind: AppErrorKind::Internal,
            field: None,
            message: "Error interno al acceder a los datos locales.".into(),
        }
    }
}

impl From<ValidationError> for AppError {
    fn from(e: ValidationError) -> Self {
        Self {
            kind: AppErrorKind::Validation,
            field: Some(e.field),
            message: e.message,
        }
    }
}

impl From<StorageError> for AppError {
    fn from(e: StorageError) -> Self {
        // Details go to stderr for debugging, never to the WebView.
        eprintln!("[body-os] storage error: {e}");
        Self::internal()
    }
}
