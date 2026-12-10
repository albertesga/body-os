//! Minimal migration runner on `PRAGMA user_version`. Each migration runs once, in
//! order, inside its own transaction. A database newer than this binary is left
//! untouched.

use rusqlite::Connection;

use crate::{Result, StorageError};

/// Append-only. Never edit a published migration: add a new one.
pub const MIGRATIONS: &[&str] = &[include_str!("../migrations/0001_initial.sql")];

pub const CURRENT_SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

pub(crate) fn user_version(conn: &Connection) -> Result<u32> {
    Ok(conn.pragma_query_value(None, "user_version", |r| r.get(0))?)
}

pub(crate) fn migrate(conn: &mut Connection) -> Result<()> {
    let found = user_version(conn)?;
    if found > CURRENT_SCHEMA_VERSION {
        return Err(StorageError::FutureSchema {
            found,
            supported: CURRENT_SCHEMA_VERSION,
        });
    }
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(found as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", index as u32 + 1)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Db;

    fn table_count(conn: &Connection) -> u32 {
        conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name LIKE 'user_%'",
            [],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn first_start_creates_schema() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(table_count(&db.conn()), 5);
    }

    #[test]
    fn reopening_does_not_reapply_and_keeps_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.sqlite3");
        {
            let db = Db::open(&path).unwrap();
            db.execute_raw("INSERT INTO user_equipment VALUES ('dumbbell')")
                .unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        let n: u32 = db
            .conn()
            .query_row("SELECT count(*) FROM user_equipment", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn future_schema_is_refused_and_left_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("future.sqlite3");
        {
            let conn = Connection::open(&path).unwrap();
            conn.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION + 1)
                .unwrap();
        }
        match Db::open(&path) {
            Err(StorageError::FutureSchema { found, supported }) => {
                assert_eq!(found, CURRENT_SCHEMA_VERSION + 1);
                assert_eq!(supported, CURRENT_SCHEMA_VERSION);
            }
            other => panic!("expected FutureSchema, got {:?}", other.map(|_| ())),
        }
        let conn = Connection::open(&path).unwrap();
        assert_eq!(table_count(&conn), 0);
        assert_eq!(user_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION + 1);
    }

    #[test]
    fn schema_enforces_single_primary_goal() {
        let db = Db::open_in_memory().unwrap();
        db.execute_raw("INSERT INTO user_goal VALUES ('strength', 1)")
            .unwrap();
        assert!(db
            .execute_raw("INSERT INTO user_goal VALUES ('mobility', 1)")
            .is_err());
    }
}
