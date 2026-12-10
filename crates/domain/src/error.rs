use serde::Serialize;
use ts_rs::TS;

/// A rule broken by user input. `field` names the input field (snake_case, as in the
/// IPC payload) so the UI can show the message next to it. Messages are in Spanish.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, thiserror::Error)]
#[ts(export)]
#[error("{field}: {message}")]
pub struct ValidationError {
    pub field: String,
    pub message: String,
}

impl ValidationError {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}
