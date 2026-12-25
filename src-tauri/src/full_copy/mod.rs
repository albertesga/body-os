//! A copy of everything in one file (Cuerpo and the week, Comida, Aprender, and the photos and
//! videos of the attempts) and the way back to it. Each database is still copied and checked by
//! its own engine; what is decided here is that all of them change or none does.

mod archive;
mod aside;
mod startup;
#[cfg(test)]
mod tests;

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use body_os_domain::civil_date::CivilDate;
use body_os_domain::ValidationError;
use body_os_food::db::backup as food_copy;
use body_os_learn::db::backup::{self as learn_copy, Source};
use body_os_storage::copy::{check_copy, Candidate};
use body_os_storage::{StorageError, CURRENT_SCHEMA_VERSION};
use serde::Serialize;
use tauri::{AppHandle, State, WebviewWindow};
use ts_rs::TS;

use crate::commands::{now_utc, AppState};
use crate::copies::{self, Reason};
use crate::error::AppError;
use crate::files::{ask_open, ask_save, invalid, name_of};
use archive::{media_files, newer, no_room, Archive, EXTENSION};
pub(crate) use aside::Aside;
pub(crate) use startup::open_state;

pub use archive::CopyPart;

/// What has to be written to go back to a copy.
const RESTORE_WORD: &str = "RESTAURAR";
const KIND: &str = "Copia de Plan OS";

/// Why a database is not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Closed {
    Damaged,
    /// A later version of the app wrote it.
    Newer,
    /// It had to change to this version and there is no copy of how it was.
    NotCopied,
}

/// Why a database is not in a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotSaved {
    /// It is closed or damaged: the copy goes on without it, and says so.
    Unreadable,
    /// The disk is full or cannot be written: there is no copy.
    Failed,
}

impl NotSaved {
    pub(crate) fn failed(e: impl std::fmt::Display) -> Self {
        eprintln!("[plan-os] cannot copy a database: {e}");
        Self::Failed
    }
}

impl From<body_os_food::rusqlite::Error> for NotSaved {
    fn from(e: body_os_food::rusqlite::Error) -> Self {
        if body_os_adopt::is_damage(&e) {
            eprintln!("[plan-os] damaged database: {e}");
            Self::Unreadable
        } else {
            Self::failed(e)
        }
    }
}

/// `left` says that the app chose not to open it.
pub(crate) fn why(path: &Path, latest: i64, left: Option<Closed>) -> Closed {
    left.unwrap_or_else(|| match body_os_adopt::stored_version(path) {
        Ok(Some(v)) if v > latest => Closed::Newer,
        _ => Closed::Damaged,
    })
}

/// Puts a checked database in the place of `db`, or changes nothing. With the file closed, it
/// returns where the previous one went; a `broken` one that is open is duplicated before.
pub(crate) fn install<C>(
    db: &mut Result<C, AppError>,
    path: &Path,
    broken: bool,
    stamp: &str,
    replace: impl FnOnce(&mut C) -> Result<(), AppError>,
    write: impl FnOnce(&Path) -> Result<(), AppError>,
    open: impl FnOnce(&Path) -> Result<C, AppError>,
) -> Result<Option<Aside>, AppError> {
    match db {
        Ok(c) => {
            if broken {
                Aside::duplicate(path, stamp).map_err(no_room)?;
            }
            replace(c)?;
            Ok(None)
        }
        Err(_) => {
            // Written whole before the other one moves: with half a database, or none, the app
            // would open as if it were new.
            let new = aside::beside(path);
            let _ = std::fs::remove_file(&new);
            let written = write(&new).and_then(|()| synced(&new).map_err(no_room));
            let done = written.and_then(|()| {
                let aside = Aside::take(path, stamp).map_err(no_room)?;
                let opened = std::fs::rename(&new, path).map_err(no_room);
                match opened.and_then(|()| open(path)) {
                    Ok(c) => {
                        *db = Ok(c);
                        Ok(Some(aside))
                    }
                    Err(e) => {
                        aside.put_back();
                        Err(e)
                    }
                }
            });
            if done.is_err() {
                let _ = std::fs::remove_file(&new);
            }
            done
        }
    }
}

/// Waits until a file is in the disk, not only on its way.
fn synced(path: &Path) -> std::io::Result<()> {
    File::options().write(true).open(path)?.sync_all()
}

/// Folder of the data and what is being done with its copies.
pub(crate) struct FullCopy {
    dir: PathBuf,
    /// The database of Cuerpo was left closed.
    body: Option<Closed>,
    /// Only one copy is saved or restored at a time.
    busy: Mutex<()>,
    choice: Mutex<Choice>,
}

#[derive(Default)]
struct Choice {
    last: u32,
    copy: Option<(PathBuf, Source)>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl FullCopy {
    fn new(dir: PathBuf, body: Option<Closed>) -> Self {
        Self {
            dir,
            body,
            busy: Mutex::new(()),
            choice: Mutex::default(),
        }
    }

    fn copies_dir(&self) -> PathBuf {
        startup::copies_dir(&self.dir)
    }

    fn start(&self) -> Result<MutexGuard<'_, ()>, AppError> {
        match self.busy.try_lock() {
            Ok(x) => Ok(x),
            Err(TryLockError::Poisoned(e)) => Ok(e.into_inner()),
            Err(TryLockError::WouldBlock) => Err(AppError::stale(
                "Ya se está guardando o restaurando una copia. Espera a que termine.",
            )),
        }
    }

    fn choose(&self, path: PathBuf, source: Source) -> u32 {
        let mut c = lock(&self.choice);
        c.last = c.last.wrapping_add(1);
        c.copy = Some((path, source));
        c.last
    }

    /// The copy of `choice`, if no other was chosen since.
    fn chosen(&self, choice: u32) -> Result<(PathBuf, Source), AppError> {
        let c = lock(&self.choice);
        c.copy
            .clone()
            .filter(|_| c.last == choice)
            .ok_or_else(|| AppError::stale("Vuelve a elegir la copia."))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AppCopyReason {
    /// Before a new version changed the data.
    Update,
    /// Before going back to another copy.
    Restore,
}

/// A copy the app made by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AppCopy {
    pub name: String,
    pub reason: AppCopyReason,
    /// ISO 8601 in UTC.
    pub created_at: String,
    #[ts(type = "number")]
    pub bytes: u64,
}

/// Photos and videos of the attempts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct CopyMedia {
    pub files: u32,
    #[ts(type = "number")]
    pub bytes: u64,
}

impl CopyMedia {
    fn of(files: &[(String, u64)]) -> Self {
        Self {
            files: u32::try_from(files.len()).unwrap_or(u32::MAX),
            bytes: files.iter().map(|(_, n)| n).sum(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FullCopies {
    /// Newest first.
    pub copies: Vec<AppCopy>,
    pub media: CopyMedia,
    /// What cannot be opened now, so a copy would not have it.
    pub closed: Vec<CopyPart>,
    pub restore_word: &'static str,
    /// Whether going back to a copy would solve that Plan OS does not open. Not with data of a
    /// newer version, nor when the only thing missing is room in the disk.
    pub can_restore: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SavedCopy {
    pub file: String,
    /// What could not be read and is not in it.
    pub missing: Vec<CopyPart>,
}

/// A copy already checked, waiting for the word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FullCopyChoice {
    pub choice: u32,
    pub name: String,
    /// ISO 8601 in UTC.
    pub created_at: String,
    pub parts: Vec<CopyPart>,
    pub media: CopyMedia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RestoredCopy {
    /// The app closes and opens again by itself, with the data of the copy.
    pub restarting: bool,
}

/// A database of a copy, checked and up to date, away from the live ones.
enum Ready {
    Body(Candidate),
    Food(food_copy::Ready),
    Learn(learn_copy::Ready),
}

impl Ready {
    fn part(&self) -> CopyPart {
        match self {
            Self::Body(_) => CopyPart::Body,
            Self::Food(_) => CopyPart::Food,
            Self::Learn(_) => CopyPart::Learn,
        }
    }
}

/// Photos and videos of a copy on their way to their folder. Unless they are kept, the ones that
/// were not there disappear.
struct NewMedia {
    dir: PathBuf,
    /// The ones already unpacked, with their size.
    names: Vec<(String, u64)>,
    placed: Vec<String>,
    keep: bool,
}

fn part_name(name: &str) -> String {
    // The app deletes the ones an interruption leaves behind when it opens.
    format!("{name}.part")
}

impl NewMedia {
    fn unpack(copy: &mut Archive, dir: &Path) -> Result<Self, AppError> {
        std::fs::create_dir_all(dir).map_err(no_room)?;
        let mut new = Self {
            dir: dir.to_path_buf(),
            names: Vec::new(),
            placed: Vec::new(),
            keep: false,
        };
        for (name, bytes) in copy.media() {
            let to = dir.join(part_name(&name));
            let mut out = File::create(&to).map_err(no_room)?;
            new.names.push((name.clone(), bytes));
            if copy.extract_media(&name, &mut out)? {
                out.sync_all().map_err(no_room)?;
            } else {
                eprintln!("[plan-os] a photo or video of the copy is not one: left out");
                new.names.pop();
                let _ = std::fs::remove_file(&to);
            }
        }
        Ok(new)
    }

    /// Names are random: the same name is the same file. With another size, the one that is here
    /// is not whole, and the one of the copy has just been checked.
    fn place(&mut self) -> Result<(), AppError> {
        for (name, bytes) in std::mem::take(&mut self.names) {
            let (from, to) = (self.dir.join(part_name(&name)), self.dir.join(&name));
            let here = std::fs::metadata(&to).map(|m| m.len()).ok();
            if here == Some(bytes) {
                let _ = std::fs::remove_file(from);
                continue;
            }
            std::fs::rename(&from, &to).map_err(|e| {
                let _ = std::fs::remove_file(&from);
                no_room(e)
            })?;
            if here.is_none() {
                self.placed.push(name);
            }
        }
        Ok(())
    }
}

impl Drop for NewMedia {
    fn drop(&mut self) {
        for (name, _) in &self.names {
            let _ = std::fs::remove_file(self.dir.join(part_name(name)));
        }
        if !self.keep {
            for name in &self.placed {
                let _ = std::fs::remove_file(self.dir.join(name));
            }
        }
    }
}

fn body_refused(e: StorageError) -> AppError {
    match e {
        StorageError::FutureSchema { .. } => newer(),
        other => {
            eprintln!("[plan-os] copy of Cuerpo refused: {other}");
            invalid("Los datos de Cuerpo de la copia están dañados o no son de Plan OS.")
        }
    }
}

fn copies_in(dir: &Path) -> Vec<AppCopy> {
    copies::list(dir, EXTENSION)
        .into_iter()
        .filter_map(|c| {
            Some(AppCopy {
                reason: match c.reason {
                    Reason::Update => AppCopyReason::Update,
                    Reason::Restore => AppCopyReason::Restore,
                    // Each module deletes its own data, with its own copy.
                    Reason::Delete => return None,
                },
                bytes: std::fs::metadata(dir.join(&c.name)).map_or(0, |m| m.len()),
                name: c.name,
                created_at: c.created_at,
            })
        })
        .collect()
}

impl AppState {
    fn full(&self) -> Result<&FullCopy, AppError> {
        self.full.as_ref().ok_or_else(AppError::internal)
    }

    /// Why a part is closed, with the message for the user.
    fn closed(&self, part: CopyPart) -> Option<(Closed, String)> {
        let off = || Some((Closed::Damaged, String::new()));
        match part {
            CopyPart::Body => {
                let message = self.db.as_ref().err()?.clone();
                let full = self.full.as_ref()?;
                let path = startup::file(&full.dir, part);
                let latest = i64::from(CURRENT_SCHEMA_VERSION);
                Some((why(&path, latest, full.body), message))
            }
            CopyPart::Food => self.food.as_ref().map_or_else(off, |s| s.closed()),
            CopyPart::Learn => self.learn.as_ref().map_or_else(off, |s| s.closed()),
        }
    }

    fn copy_part(&self, part: CopyPart, dest: &Path) -> Result<(), NotSaved> {
        match part {
            CopyPart::Body => match &self.db {
                Ok(db) => db.copy_to(dest).map_err(|e| match e {
                    StorageError::Sqlite(e) => e.into(),
                    other => NotSaved::failed(other),
                }),
                Err(_) => Err(NotSaved::Unreadable),
            },
            CopyPart::Food => match &self.food {
                Some(s) => s.copy_to(dest),
                None => Err(NotSaved::Unreadable),
            },
            CopyPart::Learn => match &self.learn {
                Some(s) => s.copy_to(dest),
                None => Err(NotSaved::Unreadable),
            },
        }
    }

    /// How much has been written in each database since it was opened.
    fn written(&self) -> [u64; 3] {
        [
            self.db.as_ref().map_or(0, |db| db.written()),
            self.food.as_ref().map_or(0, |s| s.written()),
            self.learn.as_ref().map_or(0, |s| s.written()),
        ]
    }

    /// Writes a copy of what there is now. Returns what is not in it.
    fn write_copy(
        &self,
        dest: &Path,
        media: Option<&Path>,
        now: &str,
    ) -> Result<Vec<CopyPart>, AppError> {
        let work = body_os_adopt::work_dir().map_err(no_room)?;
        let (mut parts, mut missing) = (Vec::new(), Vec::new());
        for part in CopyPart::ALL {
            let to = work.path().join(part.entry());
            match self.copy_part(part, &to) {
                Ok(()) => parts.push((part, to)),
                Err(NotSaved::Unreadable) => missing.push(part),
                Err(NotSaved::Failed) => return Err(no_room("a database was not copied")),
            }
        }
        archive::write(dest, &parts, media, now).map_err(no_room)?;
        Ok(missing)
    }

    pub fn full_copies(&self) -> Result<FullCopies, AppError> {
        let full = self.full()?;
        let media = self.media_dir.as_deref().map(media_files);
        let body = self.closed(CopyPart::Body).map(|(why, _)| why);
        Ok(FullCopies {
            copies: copies_in(&full.copies_dir()),
            media: CopyMedia::of(&media.unwrap_or_default()),
            closed: CopyPart::ALL
                .into_iter()
                .filter(|p| self.closed(*p).is_some())
                .collect(),
            restore_word: RESTORE_WORD,
            can_restore: body.is_none_or(|why| why == Closed::Damaged),
        })
    }

    fn save_full_copy(&self, dest: &Path, media: bool) -> Result<SavedCopy, AppError> {
        let _one = self.full()?.start()?;
        let media = self.media_dir.as_deref().filter(|_| media);
        let missing = self.write_copy(dest, media, &now_utc())?;
        Ok(SavedCopy {
            file: name_of(dest),
            missing,
        })
    }

    /// Checks the databases of a copy, in files of their own inside `work`.
    fn check_parts(
        &self,
        copy: &mut Archive,
        work: &Path,
        source: Source,
    ) -> Result<Vec<Ready>, AppError> {
        copy.parts()
            .into_iter()
            .map(|part| {
                let file = work.join(part.entry());
                copy.extract_part(part, &file)?;
                Ok(match part {
                    CopyPart::Body => Ready::Body(check_copy(&file).map_err(body_refused)?),
                    CopyPart::Food => Ready::Food(food_copy::prepare(&file)?),
                    CopyPart::Learn => Ready::Learn(match &self.learn {
                        Some(s) => s.check_copy(&file, source)?,
                        None => learn_copy::prepare_backup(&file, source, None)?,
                    }),
                })
            })
            .collect()
    }

    fn check_full_copy(&self, path: PathBuf, source: Source) -> Result<FullCopyChoice, AppError> {
        let full = self.full()?;
        let _one = full.start()?;
        let mut copy = Archive::open(&path)?;
        let work = body_os_adopt::work_dir().map_err(no_room)?;
        // Whole, before asking for the word: what is not good is said now.
        self.check_parts(&mut copy, work.path(), source)?;
        for (name, _) in copy.media() {
            copy.extract_media(&name, std::io::sink())?;
        }
        Ok(FullCopyChoice {
            name: name_of(&path),
            created_at: copy.created_at().to_string(),
            parts: copy.parts(),
            media: CopyMedia::of(&copy.media()),
            choice: full.choose(path, source),
        })
    }

    /// A copy of the app, by the name `full_copies` gives.
    fn app_copy(&self, name: &str) -> Result<PathBuf, AppError> {
        let dir = self.full()?.copies_dir();
        // Only a name of the list, so it cannot lead out of the folder.
        if !copies_in(&dir).iter().any(|c| c.name == name) {
            return Err(AppError::stale("Esa copia ya no está."));
        }
        Ok(dir.join(name))
    }

    /// The same with a copy of the app.
    pub fn open_full_copy(&self, name: &str) -> Result<FullCopyChoice, AppError> {
        self.check_full_copy(self.app_copy(name)?, Source::App)
    }

    /// Deletes a copy of the app. The user asks for it: they can take a lot of room, and they
    /// keep what was deleted in the modules.
    pub fn delete_full_copy(&self, name: &str) -> Result<FullCopies, AppError> {
        let full = self.full()?;
        {
            let _one = full.start()?;
            std::fs::remove_file(self.app_copy(name)?).map_err(|e| {
                eprintln!("[plan-os] cannot delete a copy: {e}");
                AppError::unavailable("No se ha podido borrar la copia.")
            })?;
        }
        self.full_copies()
    }

    /// Whether the data there are now can be replaced by the ones of a copy.
    fn can_replace(&self, parts: &[CopyPart]) -> Result<(), AppError> {
        for part in CopyPart::ALL {
            match self.closed(part) {
                Some((Closed::Damaged, _)) if part == CopyPart::Body && !parts.contains(&part) => {
                    return Err(invalid(
                        "Esa copia no lleva los datos de Cuerpo, y sin ellos Plan OS no puede abrirse. Elige otra.",
                    ));
                }
                Some((Closed::Newer | Closed::NotCopied, message))
                    if part == CopyPart::Body || parts.contains(&part) =>
                {
                    return Err(AppError::unavailable(message));
                }
                _ => {}
            }
        }
        if let Ok(db) = &self.db {
            // A database that cannot be read has no workout to finish either.
            if matches!(db.active_workout(), Ok(Some(_))) {
                return Err(AppError::stale(
                    "Tienes un entrenamiento a medias. Termínalo o descártalo antes de restaurar la copia.",
                ));
            }
        }
        Ok(())
    }

    fn install(&self, ready: &Ready, broken: bool, stamp: &str) -> Result<Option<Aside>, AppError> {
        match ready {
            Ready::Body(copy) => {
                let path = startup::file(&self.full()?.dir, CopyPart::Body);
                // A closed one stays closed until the app opens again.
                let mut db = self.db.as_ref().map(Some).map_err(AppError::unavailable);
                install(
                    &mut db,
                    &path,
                    broken,
                    stamp,
                    |db| Ok(db.map_or(Ok(()), |db| db.replace_with(copy))?),
                    |path| Ok(copy.save_as(path)?),
                    |_| Ok(None),
                )
            }
            Ready::Food(copy) => match &self.food {
                Some(s) => s.install(copy, broken, stamp),
                None => Err(AppError::internal()),
            },
            Ready::Learn(copy) => match &self.learn {
                Some(s) => s.install(copy, broken, stamp),
                None => Err(AppError::internal()),
            },
        }
    }

    /// Changes all the databases, or leaves all of them as they were.
    fn replace_all(
        &self,
        mut ready: Vec<Ready>,
        broken: &[CopyPart],
        before: &Path,
        stamp: &str,
    ) -> Result<(), AppError> {
        // The ones that have no way back in `before`, last.
        ready.sort_by_key(|r| broken.contains(&r.part()));
        let mut done = Vec::new();
        for r in &ready {
            let part = r.part();
            match self.install(r, broken.contains(&part), stamp) {
                Ok(aside) => done.push((part, aside)),
                Err(e) => {
                    eprintln!("[plan-os] copy not restored: {e:?}");
                    return Err(match self.go_back(done, before, stamp) {
                        Ok(()) => AppError::unavailable(
                            "No se ha podido restaurar la copia. Todo sigue como estaba.",
                        ),
                        Err(e) => {
                            eprintln!("[plan-os] cannot undo the restored copy: {e:?}");
                            AppError::unavailable(
                                "No se ha podido terminar y parte de los datos ha cambiado. Lo que tenías está en la primera copia de Ajustes, Copias.",
                            )
                        }
                    });
                }
            }
        }
        Ok(())
    }

    fn go_back(
        &self,
        done: Vec<(CopyPart, Option<Aside>)>,
        before: &Path,
        stamp: &str,
    ) -> Result<(), AppError> {
        let mut replaced = Vec::new();
        for (part, aside) in done {
            let Some(aside) = aside else {
                replaced.push(part);
                continue;
            };
            match part {
                // Nobody has it open.
                CopyPart::Body => aside.put_back(),
                CopyPart::Food => match &self.food {
                    Some(s) => s.put_back(aside),
                    None => aside.put_back(),
                },
                CopyPart::Learn => match &self.learn {
                    Some(s) => s.put_back(aside),
                    None => aside.put_back(),
                },
            }
        }
        if replaced.is_empty() {
            return Ok(());
        }
        let work = body_os_adopt::work_dir().map_err(no_room)?;
        let mut copy = Archive::open(before)?;
        // One that could not be read whole is not in the copy: there is nothing to go back to.
        if !replaced.iter().all(|p| copy.parts().contains(p)) {
            return Err(AppError::internal());
        }
        for r in self.check_parts(&mut copy, work.path(), Source::App)? {
            if replaced.contains(&r.part()) {
                self.install(&r, false, stamp)?;
            }
        }
        Ok(())
    }

    pub fn restore_full_copy(&self, choice: u32, word: &str) -> Result<RestoredCopy, AppError> {
        if word.trim() != RESTORE_WORD {
            let message = format!("Escribe {RESTORE_WORD} para confirmarlo.");
            return Err(ValidationError::new("word", message).into());
        }
        let full = self.full()?;
        let _one = full.start()?;
        let (path, source) = full.chosen(choice)?;
        // 1. Everything is checked again and unpacked next to the data, without changing them:
        // the file may not be the one that was chosen any more.
        let mut copy = Archive::open(&path)?;
        self.can_replace(&copy.parts())?;
        let work = body_os_adopt::work_dir().map_err(no_room)?;
        let ready = self.check_parts(&mut copy, work.path(), source)?;
        let mut media = match &self.media_dir {
            Some(dir) => Some(NewMedia::unpack(&mut copy, dir)?),
            None => None,
        };
        // 2. A copy of what there is, with the photos and videos: the ones the other data do not
        // have are deleted the next time the app opens.
        let now = now_utc();
        // No sync while the data change: it would write in them, or mix the old with the new.
        let mut synced = self.calendar.memory();
        let then = self.written();
        let before =
            copies::next(&full.copies_dir(), Reason::Restore, &now, EXTENSION).map_err(no_room)?;
        let broken = self.write_copy(&before, self.media_dir.as_deref(), &now)?;
        // With many videos that takes minutes. What was saved meanwhile would be lost: it is not
        // in that copy.
        if self.written() != then {
            let _ = std::fs::remove_file(&before);
            return Err(AppError::stale(
                "Algo ha cambiado mientras se preparaba la copia, así que no se ha tocado nada. Vuelve a intentarlo.",
            ));
        }
        // 3. The change.
        if let Some(m) = &mut media {
            m.place()?;
        }
        let stamp = now.replace(['-', ':'], "");
        self.replace_all(ready, &broken, &before, &stamp)?;
        if let Some(m) = &mut media {
            m.keep = true;
        }
        lock(&full.choice).copy = None;
        // What was being done with the previous data makes no sense with these.
        *synced = Default::default();
        self.imports.cancel();
        if self.db.is_ok() {
            let _ = self.seed_goal_plans(&now);
        }
        Ok(RestoredCopy {
            restarting: self.db.is_err(),
        })
    }
}

#[tauri::command(async)]
pub fn get_full_copies(state: State<'_, AppState>) -> Result<FullCopies, AppError> {
    state.full_copies()
}

/// Saves everything where the user says. `None` if they cancel.
#[tauri::command(async)]
pub fn save_full_copy(
    window: WebviewWindow,
    state: State<'_, AppState>,
    media: bool,
    today: String,
) -> Result<Option<SavedCopy>, AppError> {
    let day = CivilDate::parse_field(&today, "today")?;
    ask_save(
        &window,
        "Guardar una copia de Plan OS",
        KIND,
        &format!("plan-os-{day}.{EXTENSION}"),
        EXTENSION,
    )?
    .map(|path| state.save_full_copy(&path, media))
    .transpose()
}

/// Checks a copy whole. The data stay as they are until the user confirms.
#[tauri::command(async)]
pub fn pick_full_copy(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<FullCopyChoice>, AppError> {
    ask_open(&window, "Elegir una copia de Plan OS", KIND, &[EXTENSION])?
        .map(|path| state.check_full_copy(path, Source::File))
        .transpose()
}

#[tauri::command(async)]
pub fn open_full_copy(
    state: State<'_, AppState>,
    name: String,
) -> Result<FullCopyChoice, AppError> {
    state.open_full_copy(&name)
}

#[tauri::command(async)]
pub fn delete_full_copy(state: State<'_, AppState>, name: String) -> Result<FullCopies, AppError> {
    state.delete_full_copy(&name)
}

#[tauri::command(async)]
pub fn restore_full_copy(
    app: AppHandle,
    state: State<'_, AppState>,
    choice: u32,
    word: String,
) -> Result<RestoredCopy, AppError> {
    let done = state.restore_full_copy(choice, &word)?;
    if done.restarting {
        // The database of Cuerpo is only opened when the app starts.
        app.request_restart();
    }
    Ok(done)
}
