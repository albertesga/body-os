//! Backup manifest and archive-name rules (pure). A backup is a ZIP with `manifest.json`, an
//! SQLite snapshot (`db.sqlite`) and optional `audio/` files; the manifest lists every other file
//! with its SHA-256 so a restore can prove the archive is complete and untampered.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const FORMAT: &str = "learn-os.backup";
pub const FORMAT_VERSION: u32 = 1;
pub const MANIFEST_NAME: &str = "manifest.json";
pub const DB_NAME: &str = "db.sqlite";
pub const AUDIO_PREFIX: &str = "audio/";
pub const EXTENSION: &str = "learnosbackup";
/// What a copy can take once unpacked. The data of years do not reach 100 MB: this only stops a
/// file that is not what it says.
pub const MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "BackupFile")]
pub struct FileEntry {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "BackupManifest")]
pub struct Manifest {
    pub format: String,
    pub format_version: u32,
    pub app_version: String,
    pub schema_version: i64,
    pub created_at: String,
    pub files: Vec<FileEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    UnknownFormat,
    UnsupportedVersion(u32),
    /// The backup comes from a newer schema than this app understands.
    SchemaTooNew {
        backup: i64,
        app: i64,
    },
    UnsafePath(String),
    DuplicatePath(String),
    MissingDatabase,
    TooBig,
}

impl ManifestError {
    pub fn message(&self) -> String {
        match self {
            Self::UnknownFormat => "El archivo no es una copia de seguridad de Aprender.".into(),
            Self::UnsupportedVersion(v) => format!("Versión de formato {v} no soportada por esta versión de la app."),
            Self::SchemaTooNew { backup, app } => format!(
                "La copia viene de una versión más nueva de la app (esquema {backup}; esta app entiende hasta {app}). Actualiza la app para restaurarla."
            ),
            Self::UnsafePath(p) => format!("La copia contiene una ruta no permitida: {p}"),
            Self::DuplicatePath(p) => format!("La copia repite el archivo {p}."),
            Self::MissingDatabase => "La copia no contiene la base de datos.".into(),
            Self::TooBig => "La copia ocupa demasiado para ser de Aprender.".into(),
        }
    }
}

/// Only `db.sqlite` and relative files under `audio/` are allowed; no absolute paths, `..`,
/// backslashes, empty segments or hidden traversal tricks (zip-slip).
pub fn is_safe_entry_name(name: &str) -> bool {
    if name == DB_NAME || name == MANIFEST_NAME {
        return true;
    }
    let Some(rest) = name.strip_prefix(AUDIO_PREFIX) else {
        return false;
    };
    !rest.is_empty()
        && !rest.contains('\\')
        && !rest.contains('\0')
        && rest
            .split('/')
            .all(|seg| !seg.is_empty() && seg != "." && seg != ".." && !seg.contains(':'))
}

pub fn validate(m: &Manifest, app_schema_version: i64) -> Result<(), ManifestError> {
    if m.format != FORMAT {
        return Err(ManifestError::UnknownFormat);
    }
    if m.format_version != FORMAT_VERSION {
        return Err(ManifestError::UnsupportedVersion(m.format_version));
    }
    if m.schema_version > app_schema_version {
        return Err(ManifestError::SchemaTooNew {
            backup: m.schema_version,
            app: app_schema_version,
        });
    }
    let mut seen = std::collections::HashSet::new();
    for f in &m.files {
        if f.path == MANIFEST_NAME || !is_safe_entry_name(&f.path) {
            return Err(ManifestError::UnsafePath(f.path.clone()));
        }
        if !seen.insert(f.path.as_str()) {
            return Err(ManifestError::DuplicatePath(f.path.clone()));
        }
    }
    if m.files
        .iter()
        .fold(0, |n: u64, f| n.saturating_add(f.bytes))
        > MAX_BYTES
    {
        return Err(ManifestError::TooBig);
    }
    if !m.files.iter().any(|f| f.path == DB_NAME) {
        return Err(ManifestError::MissingDatabase);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(files: &[&str]) -> Manifest {
        Manifest {
            format: FORMAT.into(),
            format_version: FORMAT_VERSION,
            app_version: "0.1.0".into(),
            schema_version: 10,
            created_at: "2026-12-11T00:00:00Z".into(),
            files: files
                .iter()
                .map(|p| FileEntry {
                    path: (*p).into(),
                    sha256: "0".repeat(64),
                    bytes: 1,
                })
                .collect(),
        }
    }

    #[test]
    fn valid_manifest_passes() {
        assert_eq!(
            validate(&manifest(&["db.sqlite", "audio/s1/a.m4a"]), 10),
            Ok(())
        );
    }

    #[test]
    fn rejects_unknown_format_and_version() {
        let mut m = manifest(&["db.sqlite"]);
        m.format = "other".into();
        assert_eq!(validate(&m, 10), Err(ManifestError::UnknownFormat));
        let mut m = manifest(&["db.sqlite"]);
        m.format_version = 2;
        assert_eq!(validate(&m, 10), Err(ManifestError::UnsupportedVersion(2)));
    }

    #[test]
    fn rejects_schema_newer_than_the_app() {
        let mut m = manifest(&["db.sqlite"]);
        m.schema_version = 11;
        assert!(matches!(
            validate(&m, 10),
            Err(ManifestError::SchemaTooNew {
                backup: 11,
                app: 10
            })
        ));
        m.schema_version = 9;
        assert_eq!(validate(&m, 10), Ok(()));
    }

    #[test]
    fn rejects_path_traversal_and_foreign_names() {
        for bad in [
            "../evil",
            "/etc/passwd",
            "audio/../../evil",
            "audio//x",
            "audio/",
            "other.txt",
            "audio\\x",
            "audio/C:x",
            "manifest.json",
        ] {
            assert!(
                matches!(
                    validate(&manifest(&["db.sqlite", bad]), 10),
                    Err(ManifestError::UnsafePath(_))
                ),
                "{bad}"
            );
        }
    }

    #[test]
    fn rejects_more_than_a_copy_can_take() {
        let mut m = manifest(&["db.sqlite", "audio/a.wav", "audio/b.wav"]);
        m.files[1].bytes = MAX_BYTES - 2;
        assert_eq!(validate(&m, 10), Ok(()));
        m.files[2].bytes = u64::MAX;
        assert_eq!(validate(&m, 10), Err(ManifestError::TooBig));
    }

    #[test]
    fn rejects_duplicates_and_missing_database() {
        assert!(matches!(
            validate(&manifest(&["db.sqlite", "db.sqlite"]), 10),
            Err(ManifestError::DuplicatePath(_))
        ));
        assert_eq!(
            validate(&manifest(&["audio/a.wav"]), 10),
            Err(ManifestError::MissingDatabase)
        );
    }
}
