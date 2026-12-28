pub mod adopt;
pub mod analytics;
pub mod backup;
pub mod calendar;
pub mod capture;
pub mod domains;
pub mod export;
pub mod extraction;
pub mod focus;
pub mod goals;
pub mod graph;
pub mod integration;
pub mod knowledge;
pub mod knowledge_import;
pub mod knowledge_organization;
pub mod knowledge_search;
pub mod lesson;
pub mod methodology;
pub mod migrations;
pub mod planning;
pub mod practice;
pub mod profile;
pub mod progress;
pub mod reports;
pub mod retrieval_prompts;
pub mod review;
pub mod skill_practice;
pub mod sources;
pub mod starter_pack;
pub mod study_week;
pub mod transcripts;
pub mod video;
pub mod video_consolidation;
pub mod video_sessions;
pub mod workshop;

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use rusqlite::Connection;

use crate::error::{AppError, AppResult};

/// Managed state holding the single SQLite connection. Only the backend touches the database.
/// If the database failed to open at startup, the error is kept and returned by every command.
pub struct DbState {
    conn: Mutex<Option<Connection>>,
    startup_error: Option<String>,
}

impl DbState {
    pub fn ready(conn: Connection) -> Self {
        Self {
            conn: Mutex::new(Some(conn)),
            startup_error: None,
        }
    }

    pub fn failed(error: String) -> Self {
        Self {
            conn: Mutex::new(None),
            startup_error: Some(error),
        }
    }

    /// Runs `f` with the connection. A poisoned lock is recovered: every write is transactional.
    pub fn with<T>(&self, f: impl FnOnce(&mut Connection) -> AppResult<T>) -> AppResult<T> {
        let mut guard = self.conn.lock().unwrap_or_else(PoisonError::into_inner);
        match guard.as_mut() {
            Some(conn) => f(conn),
            None => Err(AppError::Startup(
                self.startup_error
                    .clone()
                    .unwrap_or_else(|| "estado desconocido".into()),
            )),
        }
    }
}

pub const DB_FILE_NAME: &str = "learn-os.db";

/// Opens (or creates) the database file and applies pending migrations.
pub fn open(path: &Path) -> AppResult<Connection> {
    let mut conn = Connection::open(path)?;
    prepare(&mut conn)?;
    Ok(conn)
}

/// Settings of a connection, pending migrations and the data derived from the cards.
fn prepare(conn: &mut Connection) -> AppResult<()> {
    configure(conn)?;
    migrations::migrations().to_latest(conn)?;
    domains::ensure(conn)?;
    knowledge_search::ensure_index(conn)?;
    retrieval_prompts::backfill(conn)?;
    Ok(())
}

#[cfg(any(test, feature = "test-util"))]
pub fn open_in_memory() -> AppResult<Connection> {
    let mut conn = Connection::open_in_memory()?;
    prepare(&mut conn)?;
    Ok(conn)
}

fn configure(conn: &Connection) -> AppResult<()> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "busy_timeout", 5000)?;
    // WAL improves durability/concurrency for the on-disk database (ignored in memory).
    let _mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
    Ok(())
}

pub fn schema_version(conn: &Connection) -> AppResult<i64> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite_migration::{Migrations, M};

    #[test]
    fn new_database_gets_all_migrations() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join(DB_FILE_NAME)).unwrap();
        assert_eq!(
            schema_version(&conn).unwrap() as usize,
            migrations::latest_version()
        );
        let fk: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(fk, 1);
    }

    #[test]
    fn existing_database_keeps_rows_across_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(DB_FILE_NAME);
        {
            let conn = open(&path).unwrap();
            conn.execute(
                "INSERT INTO app_meta (key, value) VALUES ('probe', 'kept')",
                [],
            )
            .unwrap();
        }
        let conn = open(&path).unwrap();
        let v: String = conn
            .query_row("SELECT value FROM app_meta WHERE key = 'probe'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(v, "kept");
    }

    #[test]
    fn failed_startup_is_reported_by_commands() {
        let state = DbState::failed("disco lleno".into());
        let err = state.with(|_| Ok(())).unwrap_err();
        assert_eq!(err.kind(), "db");
        assert!(err.to_string().contains("disco lleno"));
    }

    #[test]
    fn app_migrations_roll_back_on_failure() {
        // Apply the app's real migrations, then a broken one on top: nothing of it must remain.
        let mut conn = open_in_memory().unwrap();
        let mut all: Vec<M> = vec![];
        for sql in migrations::sources() {
            all.push(M::up(sql));
        }
        all.push(M::up(
            "CREATE TABLE broken (x INTEGER); INSERT INTO nope VALUES (1);",
        ));
        assert!(Migrations::new(all).to_latest(&mut conn).is_err());
        assert_eq!(
            schema_version(&conn).unwrap() as usize,
            migrations::latest_version()
        );
        let exists: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'broken'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(exists, 0);
    }

    #[test]
    fn failed_migration_is_rolled_back() {
        let mut conn = Connection::open_in_memory().unwrap();
        let first = Migrations::new(vec![M::up(
            "CREATE TABLE a (x INTEGER); INSERT INTO a VALUES (1);",
        )]);
        first.to_latest(&mut conn).unwrap();
        let broken = Migrations::new(vec![
            M::up("CREATE TABLE a (x INTEGER); INSERT INTO a VALUES (1);"),
            M::up("CREATE TABLE b (y INTEGER); THIS IS NOT SQL;"),
        ]);
        assert!(broken.to_latest(&mut conn).is_err());
        assert_eq!(schema_version(&conn).unwrap(), 1);
        let b_exists: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'b'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(b_exists, 0);
        let a: i64 = conn.query_row("SELECT x FROM a", [], |r| r.get(0)).unwrap();
        assert_eq!(a, 1);
    }
}
