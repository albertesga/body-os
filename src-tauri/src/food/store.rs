//! The food database: opened once, filled in the background and replaced as a whole when the
//! user brings their Food OS data.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread::JoinHandle;

use body_os_food::db::{self, adopt, backup, foods_repo};
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::first_run::{first_run_import, is_complete, retry_failed, FIRST_RUN};
use body_os_food::rusqlite::Connection;
use serde::Serialize;
use ts_rs::TS;

use super::data::Choices;
use crate::error::AppError;
use crate::full_copy::{self, Aside, Closed, NotSaved};

const CANNOT_OPEN: &str =
    "No se han podido abrir los datos de Comida. El resto de Plan OS sigue funcionando.";
const NOT_COPIED: &str = "Esta versión tiene que actualizar los datos de Comida y no ha podido guardar antes una copia. Comprueba que hay sitio en el disco y vuelve a abrir Plan OS. No se ha cambiado nada.";
const REPLACING: &str = "Se están copiando tus datos de Food OS.";

/// Foods the recipes are calculated with: they are read from the app the first time it opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FoodDataStatus {
    Preparing,
    Ready,
    Failed,
}

pub(crate) struct FoodStore {
    path: PathBuf,
    /// Database of the Food OS app on this computer, if it can have one.
    source: Option<PathBuf>,
    /// The message explains why there is no connection.
    db: Mutex<Result<Connection, AppError>>,
    data: Arc<AtomicU8>,
    worker: Mutex<Option<JoinHandle<()>>>,
    adopting: Mutex<()>,
    choices: Mutex<Choices>,
    /// The app chose not to open it.
    left: Option<Closed>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // Transactions roll back on their own, so a panic leaves nothing half done.
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn open(path: &Path) -> Result<Connection, AppError> {
    db::open(path).map_err(|e| match e {
        EngineError::FutureSchema { .. } => e.into(),
        other => {
            eprintln!("[plan-os] cannot open the food database: {other}");
            AppError::unavailable(CANNOT_OPEN)
        }
    })
}

impl FoodStore {
    /// Opens the database and starts reading the foods. Never fails: a problem is told by the
    /// screens of this module and leaves the others alone.
    pub(crate) fn open(path: PathBuf, source: Option<PathBuf>) -> Self {
        adopt::clean_staging(&path);
        let s = Self::new(open(&path), path, source, FoodDataStatus::Failed);
        s.prepare();
        s
    }

    /// Leaves the database as it is, without opening it.
    pub(crate) fn left_closed(path: PathBuf, source: Option<PathBuf>, why: Closed) -> Self {
        let message = match why {
            Closed::NotCopied => NOT_COPIED,
            _ => CANNOT_OPEN,
        };
        let closed = Err(AppError::unavailable(message));
        Self {
            left: Some(why),
            ..Self::new(closed, path, source, FoodDataStatus::Failed)
        }
    }

    fn new(
        db: Result<Connection, AppError>,
        path: PathBuf,
        source: Option<PathBuf>,
        data: FoodDataStatus,
    ) -> Self {
        Self {
            db: Mutex::new(db),
            path,
            source,
            data: Arc::new(AtomicU8::new(data as u8)),
            worker: Mutex::new(None),
            adopting: Mutex::new(()),
            choices: Mutex::default(),
            left: None,
        }
    }

    /// Reads the foods in the background with its own connection, if they are not there yet.
    fn prepare(&self) {
        if lock(&self.db).is_err() {
            return;
        }
        self.data
            .store(FoodDataStatus::Preparing as u8, Ordering::SeqCst);
        let (path, data) = (self.path.clone(), self.data.clone());
        let run = std::thread::spawn(move || {
            let done = db::open(&path).and_then(|c| {
                // Here and not when opening: it writes, and can wait for another window.
                foods_repo::fail_stale_jobs(&c)?;
                retry_failed(&c, &FIRST_RUN)?;
                first_run_import(&c, &FIRST_RUN)?;
                is_complete(&c, &FIRST_RUN)
            });
            let status = match done {
                Ok(true) => FoodDataStatus::Ready,
                Ok(false) => FoodDataStatus::Failed,
                Err(e) => {
                    eprintln!("[plan-os] cannot prepare the foods: {e}");
                    FoodDataStatus::Failed
                }
            };
            data.store(status as u8, Ordering::SeqCst);
        });
        *lock(&self.worker) = Some(run);
    }

    /// Waits until the background work has closed its connection.
    pub(crate) fn wait(&self) {
        if let Some(w) = lock(&self.worker).take() {
            let _ = w.join();
        }
    }

    pub(crate) fn data(&self) -> FoodDataStatus {
        match self.data.load(Ordering::SeqCst) {
            x if x == FoodDataStatus::Preparing as u8 => FoodDataStatus::Preparing,
            x if x == FoodDataStatus::Ready as u8 => FoodDataStatus::Ready,
            _ => FoodDataStatus::Failed,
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
        self.path.with_file_name("food-backups")
    }

    /// Changes all the data at once with `f`, with nobody else writing. Afterwards the foods of
    /// the app are read again if they are not there.
    pub(super) fn replace(
        &self,
        f: impl FnOnce(&mut Connection) -> EngineResult<()>,
    ) -> Result<(), AppError> {
        let _one = lock(&self.adopting);
        self.wait();
        let done = self.with(f);
        self.prepare();
        done
    }

    /// Why it is closed, with the message for the user.
    pub(crate) fn closed(&self) -> Option<(Closed, String)> {
        let e = lock(&self.db).as_ref().err()?.message.clone();
        let latest = db::schema_version();
        Some((full_copy::why(&self.path, latest, self.left), e))
    }

    /// How much has been written since it was opened.
    pub(crate) fn written(&self) -> u64 {
        lock(&self.db).as_ref().map_or(0, |c| c.total_changes())
    }

    /// Its part of a copy of everything.
    pub(crate) fn copy_to(&self, dest: &Path) -> Result<(), NotSaved> {
        match &*lock(&self.db) {
            Ok(c) => backup::create(c, dest).map(drop).map_err(|e| match e {
                EngineError::Db(e) => NotSaved::from(e),
                other => NotSaved::failed(other),
            }),
            Err(_) => Err(NotSaved::Unreadable),
        }
    }

    /// Changes all the data for the ones of a copy. A file that cannot be read whole (`broken`)
    /// stays in the folder with another name.
    pub(crate) fn install(
        &self,
        ready: &backup::Ready,
        broken: bool,
        stamp: &str,
    ) -> Result<Option<Aside>, AppError> {
        let _one = lock(&self.adopting);
        self.wait();
        let done = full_copy::install(
            &mut lock(&self.db),
            &self.path,
            broken,
            stamp,
            |c| Ok(ready.replace(c)?),
            |path| Ok(ready.save_as(path)?),
            open,
        );
        self.choices().forget();
        self.prepare();
        done
    }

    /// Undoes an `install` that took the place of a file that did not open.
    pub(crate) fn put_back(&self, aside: Aside) {
        let _one = lock(&self.adopting);
        self.wait();
        let mut db = lock(&self.db);
        *db = Err(AppError::unavailable(CANNOT_OPEN));
        aside.put_back();
    }

    pub(crate) fn can_adopt(&self) -> bool {
        self.source.as_deref().is_some_and(adopt::is_offered)
    }

    /// Replaces the database with a checked copy of the Food OS one, which is only read.
    /// `ready` says whether the current one can be replaced. Whatever fails, it stays as it was.
    pub(crate) fn adopt(
        &self,
        ready: impl Fn(&Connection) -> Result<(), AppError>,
    ) -> Result<(), AppError> {
        let source = self
            .source
            .as_deref()
            .filter(|s| s.is_file())
            .ok_or_else(|| AppError::stale("No hay datos de Food OS en este equipo."))?;
        // Only one copy at a time, and the screens keep reading while it is prepared.
        let _one = match self.adopting.try_lock() {
            Ok(x) => x,
            // A panic in a previous copy left nothing behind.
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(AppError::stale(REPLACING)),
        };
        let check = |db: &Result<Connection, AppError>| ready(db.as_ref().map_err(Clone::clone)?);
        check(&lock(&self.db))?;
        let staged = adopt::stage(source, &self.path)?;
        self.wait();
        let mut db = lock(&self.db);
        // Something may have been saved here in the meantime.
        check(&db)?;
        // Two connections to a file that is being replaced would write in the old one.
        *db = Err(AppError::unavailable(REPLACING));
        let installed = staged.install();
        *db = open(&self.path);
        let opened = db.as_ref().map(|_| ()).map_err(Clone::clone);
        drop(db);
        self.prepare();
        installed.map_err(EngineError::from)?;
        opened
    }

    /// A database with a Food OS one to copy, without reading the foods.
    #[cfg(test)]
    pub(crate) fn with_source(path: PathBuf, source: PathBuf) -> Self {
        Self::new(open(&path), path, Some(source), FoodDataStatus::Ready)
    }

    /// A database that is already prepared, for the tests of the use cases.
    #[cfg(test)]
    pub(crate) fn from_connection(c: Connection) -> Self {
        Self::new(Ok(c), PathBuf::new(), None, FoodDataStatus::Ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppErrorKind;

    fn foods(s: &FoodStore) -> i64 {
        s.with(|c| {
            Ok(c.query_row(
                "SELECT count(*) FROM food WHERE kind <> 'concept'",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap()
    }

    /// The whole first run reads two large files: this is the only test that does it.
    #[test]
    fn the_first_time_the_foods_are_read_in_the_background() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("food.sqlite3");
        let s = FoodStore::open(path.clone(), None);
        assert_eq!(s.data(), FoodDataStatus::Preparing);
        // Meanwhile the database answers.
        assert!(s
            .with(|c| Ok(c.query_row("SELECT 1", [], |r| r.get::<_, i64>(0))?))
            .is_ok());
        s.wait();
        assert_eq!(s.data(), FoodDataStatus::Ready);
        let n = foods(&s);
        assert!(n > 7000, "{n}");
        drop(s);
        // The second time there is nothing to read.
        let s = FoodStore::open(path, None);
        s.wait();
        assert_eq!((s.data(), foods(&s)), (FoodDataStatus::Ready, n));
    }

    #[test]
    fn a_damaged_file_is_explained_and_not_touched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("food.sqlite3");
        std::fs::write(&path, "esto no es una base de datos, ni de lejos").unwrap();
        let s = FoodStore::open(path.clone(), None);
        s.wait();
        let e = s.with(|_| Ok(())).unwrap_err();
        assert_eq!(e.kind, AppErrorKind::Unavailable);
        assert_eq!(e.message, CANNOT_OPEN);
        assert_eq!(s.data(), FoodDataStatus::Failed);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "esto no es una base de datos, ni de lejos"
        );
    }

    #[test]
    fn a_newer_database_asks_to_update() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("food.sqlite3");
        Connection::open(&path)
            .unwrap()
            .pragma_update(None, "user_version", 999)
            .unwrap();
        let s = FoodStore::open(path, None);
        let e = s.with(|_| Ok(())).unwrap_err();
        assert!(e.message.contains("Actualiza Plan OS"), "{e:?}");
    }
}
