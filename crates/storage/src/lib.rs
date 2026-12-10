//! Body OS local storage: SQLite (rusqlite, bundled), versioned migrations and
//! repositories. Callers pass already-validated domain values; this crate re-checks
//! nothing but integrity enforced by the schema.

mod assessment;
mod calendar;
mod dashboard;
mod exercises;
mod goals;
mod migrations;
mod plan;
mod profile;
mod report;
mod selection;
mod workout;

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;

pub use dashboard::SessionExerciseSets;
pub use goals::{DetailsUpdate, MediaFile, NewEvent, NewGoal};
pub use migrations::{CURRENT_SCHEMA_VERSION, MIGRATIONS};
pub use report::ReportSession;
pub use workout::{CloseAs, NewWorkout, NewWorkoutExercise};

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("la base de datos usa el esquema {found} y esta versión de la app solo conoce hasta el {supported}")]
    FutureSchema { found: u32, supported: u32 },
    #[error("dato almacenado no válido: {0}")]
    Corrupt(String),
}

pub type Result<T> = std::result::Result<T, StorageError>;

/// Handle to the local database. One connection behind a mutex is enough for a
/// single-user desktop app.
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// Opens (or creates) the database file and applies pending migrations.
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
        migrations::migrate(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        // A poisoned lock only means another thread panicked mid-call; every write
        // runs in a transaction, so the connection itself is still consistent.
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn schema_version(&self) -> Result<u32> {
        migrations::user_version(&self.conn())
    }

    #[cfg(test)]
    pub(crate) fn execute_raw(&self, sql: &str) -> Result<()> {
        self.conn().execute_batch(sql)?;
        Ok(())
    }
}
