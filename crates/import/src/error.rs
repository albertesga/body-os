use serde::Serialize;
use ts_rs::TS;

/// Why a whole file was refused. Messages never include file contents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, thiserror::Error)]
#[ts(export)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum ImportError {
    #[error("formato no reconocido")]
    UnsupportedFormat,
    #[error("versión de esquema no admitida")]
    UnsupportedSchemaVersion,
    #[error("el archivo supera el límite de {limit_mib} MiB para este formato")]
    TooLarge { limit_mib: u64 },
    #[error("el archivo tiene demasiados registros (máximo {max})")]
    TooManyRecords { max: u64 },
    #[error("el archivo generaría demasiadas filas (máximo {max}); impórtalo por partes")]
    TooManyRows { max: u64 },
    #[error("el archivo está dañado o incompleto")]
    CorruptFile,
    #[error("el archivo no está codificado en UTF-8")]
    NotUtf8,
    #[error("el XML supera la profundidad o el tamaño de nodo permitidos")]
    XmlLimits,
    #[error("importación cancelada")]
    Cancelled,
    #[error("falta elegir qué columna es la fecha")]
    MissingTimestampColumn,
    #[error("no se ha mapeado ninguna columna a un tipo de dato")]
    NothingMapped,
    #[error("el mapeo no es válido: {reason}")]
    InvalidMapping { reason: String },
    #[error("no se ha podido leer el archivo")]
    Io,
}

impl From<std::io::Error> for ImportError {
    fn from(_: std::io::Error) -> Self {
        // Details (paths, OS messages) stay out of the error on purpose.
        ImportError::Io
    }
}
