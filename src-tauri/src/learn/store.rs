//! The learning database: opened once and replaced as a whole when the user brings their Learn OS
//! data.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use body_os_learn::db::{self, adopt, lesson, migrations};
use body_os_learn::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_learn::rusqlite::Connection;

use super::files::Choices;
use crate::error::AppError;

const CANNOT_OPEN: &str =
    "No se han podido abrir los datos de Aprender. El resto de Plan OS sigue funcionando.";
const NEWER: &str = "Los datos de Aprender son de una versión más nueva. Actualiza Plan OS para abrirlos; no se ha modificado nada.";
const NEWER_SOURCE: &str = "Tus datos son de una versión de Learn OS más nueva que la que conoce Plan OS. Actualiza Plan OS para traerlos; no se ha copiado nada.";
const REPLACING: &str = "Se están copiando tus datos de Learn OS.";

pub(crate) struct LearnStore {
    path: PathBuf,
    /// Database of the Learn OS app on this computer, if it can have one.
    source: Option<PathBuf>,
    /// The message explains why there is no connection.
    db: Mutex<Result<Connection, AppError>>,
    adopting: Mutex<()>,
    /// Files the user chose and has not used yet.
    choices: Mutex<Choices>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // Transactions roll back on their own, so a panic leaves nothing half done.
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the file has a schema this version does not know.
fn is_newer(path: &Path) -> bool {
    Connection::open(path)
        .map_err(EngineError::from)
        .and_then(|c| db::schema_version(&c))
        .is_ok_and(|v| v > migrations::latest_version() as i64)
}

fn open(path: &Path) -> Result<Connection, AppError> {
    let mut c = db::open(path).map_err(|e| {
        eprintln!("[plan-os] cannot open the learning database: {e}");
        AppError::unavailable(if is_newer(path) { NEWER } else { CANNOT_OPEN })
    })?;
    // The app was closed in the middle of a session: it ends at its last answer.
    if let Err(e) = lesson::close_abandoned(&mut c) {
        eprintln!("[plan-os] cannot close the last session: {e}");
    }
    Ok(c)
}

impl LearnStore {
    /// Never fails: a problem is told by the screens of this module and leaves the others alone.
    pub(crate) fn open(path: PathBuf, source: Option<PathBuf>) -> Self {
        adopt::clean_staging(&path);
        Self {
            db: Mutex::new(open(&path)),
            path,
            source,
            adopting: Mutex::new(()),
            choices: Mutex::default(),
        }
    }

    pub(crate) fn with<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> EngineResult<T>,
    ) -> Result<T, AppError> {
        match &mut *lock(&self.db) {
            Ok(c) => Ok(f(c)?),
            Err(e) => Err(e.clone()),
        }
    }

    pub(super) fn choices(&self) -> MutexGuard<'_, Choices> {
        lock(&self.choices)
    }

    /// Folder of the copies made before replacing or deleting the data.
    pub(super) fn copies_dir(&self) -> PathBuf {
        self.path.with_file_name("learn-backups")
    }

    pub(crate) fn can_adopt(&self) -> bool {
        self.source.as_deref().is_some_and(adopt::is_offered)
    }

    /// Replaces the database with a checked copy of the Learn OS one, which is only read.
    /// `ready` says whether the current one can be replaced. Whatever fails, it stays as it was.
    pub(crate) fn adopt(
        &self,
        ready: impl Fn(&Connection) -> Result<(), AppError>,
    ) -> Result<(), AppError> {
        let source = self
            .source
            .as_deref()
            .filter(|s| s.is_file())
            .ok_or_else(|| AppError::stale("No hay datos de Learn OS en este equipo."))?;
        // Only one copy at a time, and the screens keep reading while it is prepared.
        let _one = match self.adopting.try_lock() {
            Ok(x) => x,
            // A panic in a previous copy left nothing behind.
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(AppError::stale(REPLACING)),
        };
        let refused = |e| match e {
            adopt::Error::Refused(message) => EngineError::validation(message).into(),
            adopt::Error::Newer { .. } => AppError::unavailable(NEWER_SOURCE),
        };
        let check = |db: &Result<Connection, AppError>| ready(db.as_ref().map_err(Clone::clone)?);
        check(&lock(&self.db))?;
        let staged = adopt::stage(source, &self.path).map_err(refused)?;
        let mut db = lock(&self.db);
        // Something may have been saved here in the meantime.
        check(&db)?;
        // Two connections to a file that is being replaced would write in the old one.
        *db = Err(AppError::unavailable(REPLACING));
        let installed = staged.install();
        *db = open(&self.path);
        let opened = db.as_ref().map(|_| ()).map_err(Clone::clone);
        drop(db);
        installed.map_err(refused)?;
        opened
    }

    /// A database that is already prepared, for the tests of the use cases.
    #[cfg(test)]
    pub(crate) fn from_connection(c: Connection) -> Self {
        Self {
            path: PathBuf::new(),
            source: None,
            db: Mutex::new(Ok(c)),
            adopting: Mutex::new(()),
            choices: Mutex::default(),
        }
    }

    #[cfg(test)]
    pub(crate) fn failed() -> Self {
        Self {
            path: PathBuf::new(),
            source: None,
            db: Mutex::new(Err(AppError::unavailable(CANNOT_OPEN))),
            adopting: Mutex::new(()),
            choices: Mutex::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppErrorKind;

    #[test]
    fn a_damaged_file_is_explained_and_not_touched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("learn.sqlite3");
        let text = "esto no es una base de datos, ni de lejos";
        std::fs::write(&path, text).unwrap();
        let s = LearnStore::open(path.clone(), None);
        let e = s.with(|_| Ok(())).unwrap_err();
        assert_eq!(e.kind, AppErrorKind::Unavailable);
        assert_eq!(e.message, CANNOT_OPEN);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }

    #[test]
    fn a_newer_database_asks_to_update() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("learn.sqlite3");
        Connection::open(&path)
            .unwrap()
            .pragma_update(None, "user_version", 999)
            .unwrap();
        let e = LearnStore::open(path, None).with(|_| Ok(())).unwrap_err();
        assert_eq!(e.message, NEWER);
    }
}
