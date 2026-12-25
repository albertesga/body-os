//! Copy of the data of another app. The original is opened read-only and never changes: it is
//! copied to a temporary file, checked, migrated, and only then takes the place of ours.
//!
//! The file comes from outside and is not trusted: its size and the time it can take are
//! limited, and triggers or views that are not the ones of the known schema are refused.

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use rusqlite::{Connection, OpenFlags};

/// What is known about the app the data come from.
pub struct Origin {
    /// Its name, for the messages: "Food OS".
    pub app: &'static str,
    /// The module here that keeps the copy: "Comida".
    pub module: &'static str,
    /// Newest schema version that can be read.
    pub supported: i64,
    /// Query that returns whether the user finished its setup.
    pub finished: &'static str,
    pub migrate: Migrate,
    pub at: At,
    /// Last changes to a copy with the current schema.
    pub adapt: fn(&mut Connection) -> Result<(), Failure>,
}

pub type Failure = Box<dyn std::error::Error>;
/// Configures a connection and applies the missing migrations; all of them on a new one.
pub type Migrate = fn(&mut Connection) -> Result<(), Failure>;
/// Builds a new database with the schema it had in an earlier version, without data.
pub type At = fn(&mut Connection, i64) -> Result<(), Failure>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The message says why, for the user.
    Refused(String),
    /// The data come from a newer version than the ones known here.
    Newer { found: i64, supported: i64 },
}

/// Limit of what is copied, journal included. A database of these apps does not reach 100 MB:
/// this only stops a file that is not what it says.
const MAX_SOURCE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Time to know whether the copy is offered. It is asked when opening screens.
pub const OFFER_LIMIT: Duration = Duration::from_secs(1);
/// Time to copy and check.
const COPY_LIMIT: Duration = Duration::from_secs(120);

/// Cuts whatever `c` runs after `limit`.
fn stop_after(c: &mut Connection, limit: Duration) -> rusqlite::Result<()> {
    let end = Instant::now() + limit;
    c.progress_handler(10_000, Some(move || Instant::now() > end))
}

/// A normal file. A link is not valid: its journal is next to the real file, not next to the
/// link, and the copy would miss the last changes.
fn is_plain_file(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_file())
}

fn size(p: &Path) -> u64 {
    std::fs::symlink_metadata(p).map_or(0, |m| m.len())
}

/// Size and time of the database and its journal: they tell whether the other app wrote.
fn stamp(source: &Path) -> [Option<(u64, SystemTime)>; 2] {
    [source.to_path_buf(), with_suffix(source, "-wal")].map(|p| {
        let m = std::fs::symlink_metadata(p).ok()?;
        Some((m.len(), m.modified().ok()?))
    })
}

fn open_source(source: &Path, limit: Duration) -> Result<Connection, Failure> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    // Without a journal the other app is closed and the file is complete: opening it as
    // immutable keeps SQLite from leaving its auxiliary files in the folder of that app. With a
    // journal the shared index (`-shm`) is needed and SQLite can create it; the database and the
    // journal do not change.
    let mut c = if with_suffix(source, "-wal").exists() {
        Connection::open_with_flags(source, flags)?
    } else {
        Connection::open_with_flags(immutable_uri(source)?, flags | OpenFlags::SQLITE_OPEN_URI)?
    };
    // The other app can be open and writing.
    c.busy_timeout(limit.min(Duration::from_secs(5)))?;
    c.pragma_update(None, "trusted_schema", false)?;
    stop_after(&mut c, limit)?;
    Ok(c)
}

/// SQLite `file:` address (https://www.sqlite.org/uri.html) of a file that does not change.
fn immutable_uri(path: &Path) -> Result<String, Failure> {
    let path = path
        .to_str()
        .ok_or("path is not UTF-8")?
        .replace('%', "%25")
        .replace('?', "%3f")
        .replace('#', "%23");
    let path = if cfg!(windows) {
        format!("/{}", path.replace('\\', "/"))
    } else {
        path
    };
    Ok(format!("file://{path}?immutable=1"))
}

/// Folder for a database that is being copied or checked, deleted when dropped. The temporary
/// folder of the system can be shared with other users, and only this one can look inside.
pub fn work_dir() -> std::io::Result<tempfile::TempDir> {
    let mut b = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        b.permissions(std::fs::Permissions::from_mode(0o700));
    }
    b.tempdir()
}

/// Temporary file of a copy to `dest`.
pub fn staging(dest: &Path) -> PathBuf {
    with_suffix(dest, "-adopting")
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    s.into()
}

fn remove_if_any(p: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(p) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Files SQLite keeps next to a database.
const AUXILIARY: [&str; 3] = ["-wal", "-shm", "-journal"];

fn remove_db(path: &Path) -> std::io::Result<()> {
    remove_if_any(path)?;
    AUXILIARY
        .iter()
        .try_for_each(|s| remove_if_any(&with_suffix(path, s)))
}

/// Removes what an interrupted copy may have left. Called when the app opens.
pub fn clean_staging(dest: &Path) {
    let _ = remove_db(&staging(dest));
}

/// What a database has: the columns of each table (generated ones too) and the text of each
/// trigger, view and index. What SQLite creates on its own does not count.
struct Schema {
    columns: BTreeSet<(String, String, String, bool, i64, i64)>,
    code: BTreeSet<(String, String, String)>,
    indexes: BTreeSet<(String, String, String)>,
    /// How it is written: the pages of a database cannot go to another that is not the same.
    format: (String, i64),
}

fn schema(c: &Connection) -> rusqlite::Result<Schema> {
    let columns = c
        .prepare(
            "SELECT m.name, x.name, upper(x.type), x.\"notnull\", x.pk, x.hidden
             FROM sqlite_schema m JOIN pragma_table_xinfo(m.name) x
             WHERE m.type = 'table'
               AND m.name NOT IN ('sqlite_sequence', 'sqlite_stat1', 'sqlite_stat4')",
        )?
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let (indexes, code) = c
        // The indexes of a key have no text.
        .prepare(
            "SELECT type, name, sql FROM sqlite_schema WHERE type <> 'table' AND sql IS NOT NULL",
        )?
        // Built on Windows, the other app may have saved the same text with other line ends.
        .query_map([], |r| {
            let sql: String = r.get(2)?;
            Ok((r.get(0)?, r.get(1)?, sql.replace("\r\n", "\n")))
        })?
        .collect::<Result<BTreeSet<(String, String, String)>, _>>()?
        .into_iter()
        .partition(|(kind, _, _)| kind == "index");
    let format = c.query_row(
        "SELECT encoding, page_size FROM pragma_encoding, pragma_page_size",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(Schema {
        columns,
        code,
        indexes,
        format,
    })
}

/// Version of the schema of a database that nobody has opened yet, without writing in it. `None`
/// if there is no file, or it was never used.
pub fn stored_version(path: &Path) -> rusqlite::Result<Option<i64>> {
    if size(path) == 0 {
        return Ok(None);
    }
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let found: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    Ok(Some(found).filter(|v| *v > 0))
}

/// Whether the structure of the file is broken, which is not the same as not being able to use
/// it now.
pub fn is_damaged(path: &Path) -> bool {
    let ok = || -> rusqlite::Result<bool> {
        let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let found: String = c.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        Ok(found == "ok")
    };
    match ok() {
        Ok(fine) => !fine,
        Err(e) => is_damage(&e),
    }
}

/// Whether an error of SQLite means that the file is broken or is not a database.
pub fn is_damage(e: &rusqlite::Error) -> bool {
    matches!(
        e.sqlite_error_code(),
        Some(rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase)
    )
}

/// Checks a database that comes from outside and migrates it. `c` is a copy of it: after an
/// error it may be half migrated. Tables and columns that this app does not know are kept: they
/// are data of the user and nothing reads them.
pub fn check(c: &mut Connection, migrate: Migrate, at: At) -> Result<(), Failure> {
    check_known(c, migrate, at, false, COPY_LIMIT)
}

/// The same, for a database that only this app has written: another table or another index is not
/// of ours either.
pub fn check_exact(c: &mut Connection, migrate: Migrate, at: At) -> Result<(), Failure> {
    check_known(c, migrate, at, true, COPY_LIMIT)
}

fn check_known(
    c: &mut Connection,
    migrate: Migrate,
    at: At,
    exact: bool,
    limit: Duration,
) -> Result<(), Failure> {
    c.pragma_update(None, "trusted_schema", false)?;
    stop_after(c, limit)?;
    check_in_time(c, migrate, at, exact)?;
    // Checked: what is done with it from now on can take as long as it needs.
    Ok(c.progress_handler(0, None::<fn() -> bool>)?)
}

fn check_in_time(c: &mut Connection, migrate: Migrate, at: At, exact: bool) -> Result<(), Failure> {
    let new = |build: &dyn Fn(&mut Connection) -> Result<(), Failure>| {
        let mut c = Connection::open_in_memory()?;
        build(&mut c)?;
        Ok::<_, Failure>(schema(&c)?)
    };
    let own = new(&|c| migrate(c))?;
    let check: String = c.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))?;
    if check != "ok" {
        return Err("integrity check failed".into());
    }
    // A trigger or a view of someone else would act inside this app. The ones a later version
    // took away are still ours.
    let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let then = new(&|c| at(c, version))?;
    let before = schema(c)?;
    if !before
        .code
        .iter()
        .all(|x| own.code.contains(x) || then.code.contains(x))
        || (exact && (before.columns != then.columns || before.indexes != then.indexes))
    {
        return Err("unknown tables, indexes, triggers or views".into());
    }
    if before.format != own.format {
        return Err("another encoding or page size".into());
    }
    migrate(c)?;
    let found = schema(c)?;
    if found.code != own.code
        || !own.columns.is_subset(&found.columns)
        || (exact && (own.columns != found.columns || own.indexes != found.indexes))
    {
        return Err("the schema is not the expected one".into());
    }
    Ok(())
}

impl Origin {
    fn refused(&self, message: impl Into<String>) -> Error {
        Error::Refused(message.into())
    }

    pub fn damaged(&self) -> String {
        format!(
            "Los datos de {} están dañados. No se ha copiado nada.",
            self.app
        )
    }

    fn explain(&self, e: impl std::fmt::Display) -> Error {
        eprintln!("[plan-os] copy of {}: {e}", self.app);
        self.refused(self.damaged())
    }

    /// `true` if `source` is a database of the app with its setup finished. It does not fail:
    /// one that cannot be read is offered too, and the copy explains why it is not possible.
    pub fn is_offered(&self, source: &Path) -> bool {
        if !is_plain_file(source) {
            return false;
        }
        let done = || -> Result<bool, Failure> {
            Ok(open_source(source, OFFER_LIMIT)?.query_row(self.finished, [], |r| r.get(0))?)
        };
        done().unwrap_or(true)
    }

    /// Copies `source` next to `dest`, checks it and migrates it. `dest` does not change until
    /// `install`.
    pub fn stage(&self, source: &Path, dest: &Path) -> Result<Staged, Error> {
        if !is_plain_file(source) {
            return Err(self.refused(format!("No se han encontrado los datos de {}.", self.app)));
        }
        if size(source) + size(&with_suffix(source, "-wal")) > MAX_SOURCE_BYTES {
            return Err(self.refused(format!(
                "Los datos de {} ocupan demasiado para copiarlos.",
                self.app
            )));
        }
        let unprepared = || self.refused("No se ha podido preparar la copia.");
        let tmp = staging(dest);
        remove_db(&tmp).map_err(|_| unprepared())?;
        let staged = Staged {
            tmp: tmp.clone(),
            dest: dest.to_path_buf(),
            module: self.module,
        };
        {
            let before = stamp(source);
            let src = open_source(source, COPY_LIMIT).map_err(|e| self.explain(e))?;
            let found: i64 = src
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .map_err(|e| self.explain(e))?;
            if found > self.supported {
                return Err(Error::Newer {
                    found,
                    supported: self.supported,
                });
            }
            if found < 1 {
                return Err(self.refused(self.damaged()));
            }
            let path = tmp.to_str().ok_or_else(unprepared)?;
            src.execute("VACUUM INTO ?1", [path])
                .map_err(|e| self.explain(e))?;
            // Without a journal nothing kept the other app from writing half way through, and a
            // copy of two different moments can pass the check.
            if before[1].is_none() && stamp(source) != before {
                return Err(self.refused(format!(
                    "{} ha cambiado mientras se copiaba. Ciérrala y vuelve a intentarlo.",
                    self.app
                )));
            }
        }
        if self.check(&tmp).map_err(|e| self.explain(e))? {
            Ok(staged)
        } else {
            Err(self.refused(format!(
                "En {} no terminaste la configuración inicial: no hay datos que traer.",
                self.app
            )))
        }
    }

    /// Checks and migrates a copy. Returns whether the setup was finished.
    fn check(&self, tmp: &Path) -> Result<bool, Failure> {
        // Never created here: without the file there is nothing to check. Closing the connection
        // leaves the file without a journal.
        let mut c = Connection::open_with_flags(tmp, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        check(&mut c, self.migrate, self.at)?;
        (self.adapt)(&mut c)?;
        Ok(c.query_row(self.finished, [], |r| r.get(0))?)
    }
}

/// A copy that is ready. Dropped without installing it, it disappears.
#[derive(Debug)]
pub struct Staged {
    tmp: PathBuf,
    dest: PathBuf,
    module: &'static str,
}

impl Staged {
    /// Puts the copy in the place of our database. The caller has closed its connections.
    pub fn install(self) -> Result<(), Error> {
        let replace = || -> std::io::Result<()> {
            // The journal of the previous database cannot stay next to the new one.
            for suffix in AUXILIARY {
                remove_if_any(&with_suffix(&self.dest, suffix))?;
            }
            std::fs::rename(&self.tmp, &self.dest)
        };
        replace().map_err(|_| {
            Error::Refused(format!(
                "No se han podido guardar los datos copiados. {} sigue como estaba.",
                self.module
            ))
        })
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = remove_db(&self.tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest app: one table and its setup. Each module tests the copy with its own data.
    const ORIGIN: Origin = Origin {
        app: "Otra app",
        module: "Módulo",
        supported: 1,
        finished: "SELECT done FROM setup",
        migrate: |c| {
            c.execute_batch(
                "CREATE TABLE IF NOT EXISTS setup (done INTEGER NOT NULL); PRAGMA user_version = 1;",
            )?;
            Ok(())
        },
        at: |_, _| Ok(()),
        adapt: |_| Ok(()),
    };

    fn source(dir: &Path, done: bool) -> PathBuf {
        let path = dir.join("other.db");
        let mut c = Connection::open(&path).unwrap();
        (ORIGIN.migrate)(&mut c).unwrap();
        c.execute("INSERT INTO setup VALUES (?1)", [done]).unwrap();
        path
    }

    #[test]
    fn a_copy_replaces_the_destination_only_when_installed() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (source(dir.path(), true), dir.path().join("own.db"));
        std::fs::write(&to, "lo de antes").unwrap();
        let staged = ORIGIN.stage(&from, &to).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), "lo de antes".as_bytes());
        staged.install().unwrap();
        let done: bool = Connection::open(&to)
            .unwrap()
            .query_row(ORIGIN.finished, [], |r| r.get(0))
            .unwrap();
        assert!(done && !staging(&to).exists());
    }

    /// Two versions: the second one takes away a trigger of the first.
    fn two_versions(c: &mut Connection, last: i64) -> Result<(), Failure> {
        let found: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if found < 1 && last >= 1 {
            c.execute_batch(
                "CREATE TABLE mark (x);
                 CREATE TRIGGER keep BEFORE DELETE ON mark BEGIN SELECT RAISE(ABORT, 'no'); END;
                 PRAGMA user_version = 1;",
            )?;
        }
        if found < 2 && last >= 2 {
            c.execute_batch("DROP TRIGGER keep; CREATE TABLE note (y); PRAGMA user_version = 2;")?;
        }
        Ok(())
    }

    fn at_version(version: i64, extra: &str) -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        two_versions(&mut c, version).unwrap();
        c.execute_batch(extra).unwrap();
        c
    }

    #[test]
    fn a_database_from_before_an_update_is_still_ours() {
        let latest: Migrate = |c| two_versions(c, 2);
        for version in [1, 2] {
            let mut c = at_version(version, "INSERT INTO mark VALUES (7)");
            check_exact(&mut c, latest, two_versions).unwrap();
            let n: i64 = c.query_row("SELECT x FROM mark", [], |r| r.get(0)).unwrap();
            assert_eq!(n, 7);
        }
        // The same trigger where that version no longer has it, or one of someone else.
        for (version, extra) in [
            (
                2,
                "CREATE TRIGGER keep BEFORE DELETE ON mark BEGIN SELECT RAISE(ABORT, 'no'); END;",
            ),
            (
                1,
                "CREATE TRIGGER t AFTER INSERT ON mark BEGIN DELETE FROM mark; END;",
            ),
            (1, "CREATE VIEW v AS SELECT x FROM mark;"),
        ] {
            assert!(check(&mut at_version(version, extra), latest, two_versions).is_err());
        }
    }

    #[test]
    fn another_table_is_kept_unless_the_schema_has_to_be_exact() {
        let latest: Migrate = |c| two_versions(c, 2);
        let other = "CREATE TABLE other (z);";
        for version in [1, 2] {
            check(&mut at_version(version, other), latest, two_versions).unwrap();
            assert!(check_exact(&mut at_version(version, other), latest, two_versions).is_err());
        }
    }

    #[test]
    fn a_database_written_in_another_way_is_refused() {
        let latest: Migrate = |c| two_versions(c, 2);
        for format in ["encoding = 'UTF-16le'", "page_size = 1024"] {
            let mut c = Connection::open_in_memory().unwrap();
            c.execute_batch(&format!("PRAGMA {format}")).unwrap();
            two_versions(&mut c, 1).unwrap();
            assert!(check(&mut c, latest, two_versions).is_err(), "{format}");
        }
    }

    #[test]
    fn what_would_break_later_is_not_in_an_exact_schema() {
        let latest: Migrate = |c| two_versions(c, 2);
        for extra in [
            "CREATE UNIQUE INDEX one ON mark (x);",
            "CREATE INDEX all_of_it ON mark (abs(x));",
            "ALTER TABLE mark ADD COLUMN twice AS (x * 2);",
        ] {
            let e = check_exact(&mut at_version(1, extra), latest, two_versions).unwrap_err();
            assert!(e.to_string().contains("unknown"), "{extra}: {e}");
        }
    }

    #[test]
    fn a_checked_database_has_no_time_limit() {
        let count = "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < 100000) SELECT count(*) FROM n";
        let ask = |c: &Connection| c.query_row(count, [], |r| r.get::<_, i64>(0));
        let (mut c, limit) = (at_version(1, ""), Duration::from_millis(300));
        check_known(&mut c, |c| two_versions(c, 2), two_versions, true, limit).unwrap();
        std::thread::sleep(limit);
        assert_eq!(ask(&c).unwrap(), 100_000);
        stop_after(&mut c, Duration::ZERO).unwrap();
        assert!(ask(&c).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_looks_inside_the_folder_of_the_copies() {
        use std::os::unix::fs::PermissionsExt;
        let mode = work_dir().unwrap().path().metadata().unwrap().permissions();
        assert_eq!(mode.mode() & 0o777, 0o700);
    }

    #[test]
    fn a_file_is_looked_at_without_changing_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.db");
        assert_eq!(stored_version(&path).unwrap(), None);
        assert!(!path.exists());
        std::fs::write(&path, "").unwrap();
        assert_eq!(stored_version(&path).unwrap(), None);
        std::fs::write(&path, "esto no es una base de datos").unwrap();
        assert!(stored_version(&path).is_err() && is_damaged(&path));
        std::fs::remove_file(&path).unwrap();
        two_versions(&mut Connection::open(&path).unwrap(), 1).unwrap();
        let before = std::fs::read(&path).unwrap();
        assert_eq!(stored_version(&path).unwrap(), Some(1));
        assert!(!is_damaged(&path));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert!(!is_damaged(&dir.path().join("no.db")));
    }

    #[test]
    fn a_change_of_the_other_app_is_noticed() {
        let dir = tempfile::tempdir().unwrap();
        let from = source(dir.path(), true);
        let before = stamp(&from);
        assert_eq!(stamp(&from), before);
        let c = Connection::open(&from).unwrap();
        c.execute_batch("CREATE TABLE more (x); INSERT INTO more VALUES (zeroblob(9000));")
            .unwrap();
        assert_ne!(stamp(&from), before);
        // With a journal, SQLite itself keeps the copy to one moment.
        c.pragma_update(None, "journal_mode", "wal").unwrap();
        c.execute("INSERT INTO more VALUES (1)", []).unwrap();
        assert!(stamp(&from)[1].is_some());
    }

    #[test]
    fn a_lost_temporary_file_is_not_taken_for_an_empty_copy() {
        let dir = tempfile::tempdir().unwrap();
        let tmp = dir.path().join("own.db-adopting");
        assert!(ORIGIN.check(&tmp).is_err());
        assert!(!tmp.exists());
    }

    #[test]
    fn what_cannot_be_copied_is_explained() {
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("own.db");
        let missing = ORIGIN.stage(&dir.path().join("no.db"), &to).unwrap_err();
        assert_eq!(
            missing,
            Error::Refused("No se han encontrado los datos de Otra app.".into())
        );
        let from = source(dir.path(), false);
        assert!(!ORIGIN.is_offered(&from));
        let Error::Refused(m) = ORIGIN.stage(&from, &to).unwrap_err() else {
            panic!("refused");
        };
        assert!(m.contains("no terminaste la configuración"), "{m}");
        Connection::open(&from)
            .unwrap()
            .pragma_update(None, "user_version", 2)
            .unwrap();
        assert_eq!(
            ORIGIN.stage(&from, &to).unwrap_err(),
            Error::Newer {
                found: 2,
                supported: 1
            }
        );
        assert!(!to.exists() && !staging(&to).exists());
    }
}
