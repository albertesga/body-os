//! The import flow without Tauri: stage a file, preview, check duplicates, confirm with
//! consent, and read what was imported. The dashboard, reports and recommendations do not
//! depend on this crate (an architecture test enforces it).

mod compare;
mod integrations;
mod views;
mod workspace;

pub use compare::{
    get_comparison, ComparisonMetric, ComparisonPair, ComparisonView, UnpairedPoint,
};
pub use integrations::{
    list_integrations, IntegrationInfo, IntegrationMethod, IntegrationStatus, SyncState,
};
pub use views::{
    batch_metas, imported_activities, imported_series, imported_sleep, ActivityView, BatchMeta,
    SeriesPointView, SeriesView, SleepNightView,
};
pub use workspace::{
    ConfirmInput, ConflictView, DuplicateReport, ImportAnalysis, ImportResult, KindDuplicates,
    KindResult, KindSummary, PreviewRowView, ProbableDuplicate, Workspace,
};

use body_os_domain::ValidationError;
use body_os_import::ImportError;
use body_os_storage::StorageError;

#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error("{0}")]
    Validation(ValidationError),
    /// The staged import is gone (token unknown or expired): start again.
    #[error("{0}")]
    Stale(String),
    #[error("{0}")]
    Import(ImportError),
    #[error("{0}")]
    Storage(#[from] StorageError),
    #[error("Ya hay una importación en curso.")]
    Busy,
}

impl From<ValidationError> for ServiceError {
    fn from(e: ValidationError) -> Self {
        ServiceError::Validation(e)
    }
}

pub(crate) fn invalid(field: &str, msg: &str) -> ServiceError {
    ServiceError::Validation(ValidationError::new(field, msg))
}
