use serde::ser::{Serialize, SerializeStruct, Serializer};

/// A single validation problem, addressed by a dotted path into the input.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub path: String,
    pub message: String,
}

impl Issue {
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

/// Error returned by every IPC command. Serialized as `{ kind, message, issues? }`.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{message}")]
    Validation { message: String, issues: Vec<Issue> },
    #[error("{0}")]
    NotFound(String),
    /// The record changed since the client read it (optimistic concurrency).
    #[error("{0}")]
    Conflict(String),
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("migration error: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("{0}")]
    Internal(String),
    /// The database could not be opened or migrated at startup.
    #[error("No se pudo abrir o actualizar la base de datos: {0}")]
    Startup(String),
}

impl AppError {
    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation {
            message: message.into(),
            issues: Vec::new(),
        }
    }

    pub fn issues(issues: Vec<Issue>) -> Self {
        let message = issues
            .first()
            .map(|i| i.message.clone())
            .unwrap_or_else(|| "Datos no válidos".to_string());
        Self::Validation { message, issues }
    }

    /// Message safe to show in the UI: internal details stay in the log.
    pub fn public_message(&self) -> String {
        match self {
            Self::Db(_) | Self::Migration(_) => "Error interno de base de datos".into(),
            Self::Serde(_) => "Error interno de datos".into(),
            other => other.to_string(),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Validation { .. } => "validation",
            Self::NotFound(_) => "notFound",
            Self::Conflict(_) => "conflict",
            Self::Db(_) | Self::Migration(_) | Self::Startup(_) => "db",
            Self::Serde(_) | Self::Internal(_) => "internal",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let issues = match self {
            Self::Validation { issues, .. } if !issues.is_empty() => Some(issues),
            _ => None,
        };
        let mut s =
            serializer.serialize_struct("AppError", if issues.is_some() { 3 } else { 2 })?;
        s.serialize_field("kind", self.kind())?;
        if matches!(self, Self::Db(_) | Self::Migration(_) | Self::Serde(_)) {
            eprintln!("[learn-os] {self}");
        }
        s.serialize_field("message", &self.public_message())?;
        if let Some(issues) = issues {
            s.serialize_field("issues", issues)?;
        }
        s.end()
    }
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_kind_and_message() {
        let v = serde_json::to_value(AppError::NotFound("no existe".into())).unwrap();
        assert_eq!(
            v,
            serde_json::json!({ "kind": "notFound", "message": "no existe" })
        );
    }

    #[test]
    fn serializes_validation_issues() {
        let e = AppError::issues(vec![Issue::new(
            "profile.nickname",
            "El nombre es obligatorio",
        )]);
        let v = serde_json::to_value(e).unwrap();
        assert_eq!(v["kind"], "validation");
        assert_eq!(v["message"], "El nombre es obligatorio");
        assert_eq!(v["issues"][0]["path"], "profile.nickname");
    }

    #[test]
    fn db_errors_map_to_db_kind_with_generic_message() {
        let v = serde_json::to_value(AppError::from(rusqlite::Error::InvalidQuery)).unwrap();
        assert_eq!(
            v,
            serde_json::json!({ "kind": "db", "message": "Error interno de base de datos" })
        );
    }
}
