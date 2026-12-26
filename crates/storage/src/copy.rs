//! Copies of the whole database: a snapshot in a file of its own, and the way back. What comes
//! back is checked and brought up to date apart, and replaces the live database in one step.

use std::path::Path;

use body_os_adopt::Failure;
use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags};

use crate::{configure, migrations, Db, Result, StorageError, CURRENT_SCHEMA_VERSION};

/// The database of a copy, checked and with the current schema, away from the live one.
pub struct Candidate(Connection);

fn snapshot(from: &Connection, dest: &Path) -> Result<()> {
    from.execute("VACUUM INTO ?1", [dest.to_string_lossy().as_ref()])?;
    Ok(())
}

/// Copies a database that is not open, as it is: its schema can be of an earlier version.
pub fn copy_file(from: &Path, dest: &Path) -> Result<()> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    snapshot(&Connection::open_with_flags(from, flags)?, dest)
}

/// Opens the database of a copy, which may come from anywhere. `file` belongs to the caller: it
/// is migrated in place.
pub fn check_copy(file: &Path) -> Result<Candidate> {
    let not_ours = |e: Failure| StorageError::Corrupt(format!("copy refused: {e}"));
    let mut c = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    let found = migrations::user_version(&c)?;
    if found > CURRENT_SCHEMA_VERSION {
        return Err(StorageError::FutureSchema {
            found,
            supported: CURRENT_SCHEMA_VERSION,
        });
    }
    if found == 0 {
        return Err(not_ours("no schema".into()));
    }
    body_os_adopt::check_exact(
        &mut c,
        |c| {
            configure(c)?;
            Ok(migrations::migrate(c)?)
        },
        |c, version| Ok(migrations::migrate_to(c, u32::try_from(version)?)?),
    )
    .map_err(not_ours)?;
    let broken: bool = c.query_row(
        "SELECT EXISTS (SELECT 1 FROM pragma_foreign_key_check)",
        [],
        |r| r.get(0),
    )?;
    if broken {
        return Err(not_ours("broken foreign keys".into()));
    }
    // The calendar went on without these data: an event that is not there was not deleted by
    // anyone, so the next sync publishes it again.
    c.execute("UPDATE calendar_sync SET relinking = 1", [])?;
    Ok(Candidate(c))
}

impl Candidate {
    /// Writes it in a new file, when there is no live database to replace.
    pub fn save_as(&self, path: &Path) -> Result<()> {
        snapshot(&self.0, path)
    }
}

impl Db {
    pub fn copy_to(&self, dest: &Path) -> Result<()> {
        snapshot(&self.conn(), dest)
    }

    /// Every page in one step: the database changes whole or not at all.
    pub fn replace_with(&self, copy: &Candidate) -> Result<()> {
        let mut live = self.conn();
        match Backup::new(&copy.0, &mut live)?.step(-1)? {
            StepResult::Done => {}
            other => {
                return Err(StorageError::Corrupt(format!(
                    "the database was not replaced: {other:?}"
                )))
            }
        }
        // From here on the database has changed, so nothing that fails is a reason to say it has
        // not. Its mode comes inside it, and what was there should not stay in the journal.
        let tidy = configure(&live).and_then(|()| {
            Ok(live.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?)
        });
        if let Err(e) = tidy {
            eprintln!("[plan-os] journal of Cuerpo not emptied: {e}");
        }
        Ok(())
    }

    /// How much has been written since it was opened: it says whether something changed.
    pub fn written(&self) -> u64 {
        self.conn().total_changes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MIGRATIONS;

    const COUNT: &str = "SELECT count(*) FROM calendar_entry";
    const ADD: &str = "INSERT INTO calendar_entry (date, kind, title, status, from_pattern, moved_manually, created_at, updated_at)
        VALUES ('2026-12-08', 'sport', 'Pádel', 'pending', 0, 0, 't', 't')";

    fn entries(db: &Db) -> i64 {
        db.conn().query_row(COUNT, [], |r| r.get(0)).unwrap()
    }

    fn refused(file: &Path) -> String {
        match check_copy(file) {
            Err(e) => e.to_string(),
            Ok(_) => panic!("accepted"),
        }
    }

    #[test]
    fn going_back_does_not_take_what_the_calendar_lacks_for_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join(n);
        let db = Db::open(&at("live.sqlite3")).unwrap();
        let connected = crate::CalendarSyncRow {
            connected: true,
            target_calendar_id: Some("own".into()),
            ..Default::default()
        };
        db.save_calendar_sync(&connected, "t").unwrap();
        db.copy_to(&at("copy")).unwrap();
        db.replace_with(&check_copy(&at("copy")).unwrap()).unwrap();
        let back = db.calendar_sync().unwrap();
        assert!(back.connected && back.relinking);
    }

    #[test]
    fn there_and_back() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join(n);
        let db = Db::open(&at("live.sqlite3")).unwrap();
        db.execute_raw(ADD).unwrap();
        db.copy_to(&at("copy")).unwrap();
        let before = db.dump_tables_except(&[]).unwrap();
        db.execute_raw(ADD).unwrap();
        assert_eq!(entries(&db), 2);
        let copy = check_copy(&at("copy")).unwrap();
        db.replace_with(&copy).unwrap();
        assert_eq!(db.dump_tables_except(&[]).unwrap(), before);
        // It goes on as a normal database, now and the next time.
        assert!(db
            .execute_raw("INSERT INTO calendar_entry_item (entry_id, position, exercise_id, proposed, sets, reps_min, reps_max, rest_s) VALUES (99, 0, 'x', 0, 3, 8, 12, 90)")
            .is_err());
        db.execute_raw(ADD).unwrap();
        drop(db);
        assert_eq!(entries(&Db::open(&at("live.sqlite3")).unwrap()), 2);
        copy.save_as(&at("new.sqlite3")).unwrap();
        assert_eq!(entries(&Db::open(&at("new.sqlite3")).unwrap()), 1);
    }

    #[test]
    fn a_copy_of_any_earlier_version_is_brought_up_to_date() {
        let dir = tempfile::tempdir().unwrap();
        for version in 1..=CURRENT_SCHEMA_VERSION {
            let (old, copy) = (
                dir.path().join(format!("{version}.db")),
                dir.path().join(format!("{version}.copy")),
            );
            let mut c = Connection::open(&old).unwrap();
            migrations::migrate_to(&mut c, version).unwrap();
            drop(c);
            let before = std::fs::read(&old).unwrap();
            copy_file(&old, &copy).unwrap();
            assert_eq!(std::fs::read(&old).unwrap(), before);
            let ready = check_copy(&copy).unwrap();
            assert_eq!(
                migrations::user_version(&ready.0).unwrap(),
                CURRENT_SCHEMA_VERSION
            );
        }
    }

    #[test]
    fn what_is_not_ours_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join(n);
        let db = Db::open_in_memory().unwrap();
        db.copy_to(&at("good")).unwrap();
        let changed = |name: &str, sql: &str| {
            let p = at(name);
            std::fs::copy(at("good"), &p).unwrap();
            Connection::open(&p).unwrap().execute_batch(sql).unwrap();
            refused(&p)
        };
        for (name, sql) in [
            ("table", "CREATE TABLE other (x)"),
            ("column", "ALTER TABLE calendar_entry ADD COLUMN other TEXT"),
            ("view", "CREATE VIEW v AS SELECT 1"),
            (
                "trigger",
                "CREATE TRIGGER t AFTER INSERT ON calendar_entry BEGIN DELETE FROM calendar_entry; END",
            ),
            ("empty", "PRAGMA user_version = 0"),
            ("early", "PRAGMA user_version = 3"),
            ("index", "CREATE UNIQUE INDEX one ON calendar_entry (kind)"),
            ("page", "PRAGMA journal_mode = DELETE; PRAGMA page_size = 8192; VACUUM"),
            (
                "key",
                "PRAGMA foreign_keys = OFF; INSERT INTO calendar_entry_item (entry_id, position, exercise_id, proposed, sets, reps_min, reps_max, rest_s) VALUES (99, 0, 'x', 0, 3, 8, 12, 90)",
            ),
        ] {
            assert!(changed(name, sql).contains("copy refused"), "{name}");
        }
        let newer = format!("PRAGMA user_version = {}", MIGRATIONS.len() + 1);
        assert!(changed("newer", &newer).contains("solo conoce hasta"));
        std::fs::write(at("text"), "no es una base de datos, ni de lejos").unwrap();
        refused(&at("text"));
        assert!(check_copy(&at("missing")).is_err() && !at("missing").exists());
        // Cut in half.
        let mut half = std::fs::read(at("good")).unwrap();
        half.truncate(half.len() / 2);
        std::fs::write(at("half"), half).unwrap();
        refused(&at("half"));
    }

    #[test]
    fn a_database_in_use_by_another_window_is_not_half_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let live = dir.path().join("live.sqlite3");
        let db = Db::open(&live).unwrap();
        db.copy_to(&dir.path().join("copy")).unwrap();
        db.execute_raw(ADD).unwrap();
        db.conn()
            .busy_timeout(std::time::Duration::from_millis(10))
            .unwrap();
        let other = Connection::open(&live).unwrap();
        other.execute_batch("BEGIN IMMEDIATE").unwrap();
        let copy = check_copy(&dir.path().join("copy")).unwrap();
        assert!(db.replace_with(&copy).is_err());
        assert_eq!(entries(&db), 1);
        other.execute_batch("ROLLBACK").unwrap();
        db.replace_with(&copy).unwrap();
        assert_eq!(entries(&db), 0);
    }
}
