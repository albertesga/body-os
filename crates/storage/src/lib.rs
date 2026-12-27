//! Body OS local storage: SQLite (rusqlite, bundled), versioned migrations and
//! repositories. Callers pass already-validated domain values; this crate re-checks
//! nothing but integrity enforced by the schema.

mod assessment;
mod calendar;
mod calendar_sync;
pub mod copy;
mod dashboard;
mod exercises;
mod goal_plans;
mod goals;
mod imports;
mod marks;
mod migrations;
mod padel;
mod plan;
mod preferences;
mod profile;
mod recommend;
mod report;
mod selection;
mod week;
mod workout;

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;

pub use calendar_sync::CalendarSyncRow;
pub use dashboard::SessionExerciseSets;
pub use goals::{DetailsUpdate, MediaFile, NewEvent, NewGoal};
pub use imports::{
    ActivityRow, BatchRow, CommitOutcome, Conflict, DailyRow, KindTally, NewActivity, NewBatch,
    NewDaily, NewSample, NewSleep, SampleRow, SleepRow,
};
pub use migrations::{CURRENT_SCHEMA_VERSION, MIGRATIONS};
pub use recommend::{DecisionInsert, SessionSummaryRow};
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

fn configure(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
    Ok(())
}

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
        configure(&conn)?;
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

    /// Read-only text dump of every table except `skip` (and SQLite's own), in rowid
    /// order. Used by tests to prove that a command left the rest of the data intact.
    #[cfg(any(test, feature = "test-util"))]
    pub fn dump_tables_except(&self, skip: &[&str]) -> Result<String> {
        let conn = self.conn();
        let names: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = String::new();
        for n in names.into_iter().filter(|n| !skip.contains(&n.as_str())) {
            let mut stmt = conn.prepare(&format!("SELECT * FROM \"{n}\""))?;
            let cols = stmt.column_count();
            let rows = stmt
                .query_map([], |r| {
                    (0..cols)
                        .map(|i| r.get_ref(i).map(|v| format!("{v:?}")))
                        .collect::<rusqlite::Result<Vec<_>>>()
                        .map(|v| v.join("|"))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            out.push_str(&format!("{n}:{}\n", rows.join(";")));
        }
        Ok(out)
    }

    #[cfg(test)]
    pub(crate) fn execute_raw(&self, sql: &str) -> Result<()> {
        self.conn().execute_batch(sql)?;
        Ok(())
    }
}
