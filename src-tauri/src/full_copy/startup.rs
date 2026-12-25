//! Opening the data: before a new version changes a database, all of them are copied. If the
//! copy cannot be made, that database is not opened, and the previous version still can.

use std::io;
use std::path::{Path, PathBuf};

use body_os_adopt::{is_damage, is_damaged, stored_version, work_dir};
use body_os_food::rusqlite::{Connection, OpenFlags};
use body_os_storage::{Db, CURRENT_SCHEMA_VERSION};

use super::archive::{self, CopyPart, EXTENSION};
use super::{aside, Closed, FullCopy};
use crate::commands::{now_utc, AppState};
use crate::copies::{self, Reason};
use crate::food::FoodStore;
use crate::learn::LearnStore;

const COPIES_DIR: &str = "backups";
const MEDIA_DIR: &str = "goal-media";
/// Copies from before an update that are kept.
const KEEP: usize = 3;
/// Folder (next to ours) and file of the Food OS app. Only read: until Comida is set up, to know
/// whether there is something to bring, and once more if the user asks for the copy.
const FOOD_OS: [&str; 2] = ["app.foodos.desktop", "food-os.sqlite3"];
/// The same with Learn OS and Aprender.
const LEARN_OS: [&str; 2] = ["com.learnos.app", "learn-os.db"];

/// The database of each part inside the folder of the data.
pub(super) fn file(dir: &Path, part: CopyPart) -> PathBuf {
    dir.join(match part {
        CopyPart::Body => "body-os.sqlite3",
        CopyPart::Food => "food.sqlite3",
        CopyPart::Learn => "learn.sqlite3",
    })
}

pub(super) fn copies_dir(dir: &Path) -> PathBuf {
    dir.join(COPIES_DIR)
}

fn latest(part: CopyPart) -> i64 {
    match part {
        CopyPart::Body => i64::from(CURRENT_SCHEMA_VERSION),
        CopyPart::Food => body_os_food::db::schema_version(),
        CopyPart::Learn => body_os_learn::db::migrations::latest_version() as i64,
    }
}

/// Copies a database nobody has opened, as it is.
fn copy_closed(part: CopyPart, from: &Path, to: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let open = || Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_ONLY);
    match part {
        CopyPart::Body => body_os_storage::copy::copy_file(from, to)?,
        CopyPart::Food => drop(body_os_food::db::backup::create(&open()?, to)?),
        CopyPart::Learn => {
            drop(body_os_learn::db::backup::create_backup(
                &open()?,
                None,
                to,
            )?);
        }
    }
    Ok(())
}

/// Copies everything if a database is of an earlier version. Returns the ones that cannot be
/// opened, because they would change without a copy.
fn before_update(dir: &Path, now: &str) -> Vec<(CopyPart, Closed)> {
    let old: Vec<CopyPart> = CopyPart::ALL
        .into_iter()
        .filter(|p| match stored_version(&file(dir, *p)) {
            Ok(v) => v.is_some_and(|v| v < latest(*p)),
            // It may open in a moment, and be of an earlier version.
            Err(e) => !is_damage(&e),
        })
        .collect();
    if old.is_empty() {
        return Vec::new();
    }
    let copied = copy_all(dir, &old, now).unwrap_or_else(|e| {
        eprintln!("[plan-os] no copy before the update: {e}");
        Vec::new()
    });
    old.into_iter()
        .filter(|p| !copied.contains(p))
        .map(|p| {
            let why = if is_damaged(&file(dir, p)) {
                Closed::Damaged
            } else {
                Closed::NotCopied
            };
            (p, why)
        })
        .collect()
}

/// Returns what is in the copy. Without any of the `old` ones there is none: nothing is going to
/// change, and it would be made again each time the app opens.
fn copy_all(dir: &Path, old: &[CopyPart], now: &str) -> io::Result<Vec<CopyPart>> {
    let copies = copies_dir(dir);
    let dest = copies::next(&copies, Reason::Update, now, EXTENSION)?;
    let work = work_dir()?;
    let mut parts = Vec::new();
    let mut whole = true;
    for part in CopyPart::ALL {
        let (from, to) = (file(dir, part), work.path().join(part.entry()));
        if !from.exists() {
            continue;
        }
        match copy_closed(part, &from, &to) {
            Ok(()) => parts.push((part, to)),
            Err(e) => {
                whole = false;
                eprintln!("[plan-os] {part:?} is not in the copy: {e}");
            }
        }
    }
    if !parts.iter().any(|(p, _)| old.contains(p)) {
        return Ok(Vec::new());
    }
    // The update does not touch the photos nor the videos.
    archive::write(&dest, &parts, None, now)?;
    // One that lacks something does not take the place of a whole one.
    if whole {
        prune(&copies, &dest);
    }
    Ok(parts.into_iter().map(|(p, _)| p).collect())
}

/// Keeps `newest`, whatever the clock says, and the ones before it.
fn prune(copies: &Path, newest: &Path) {
    let all = copies::list(copies, EXTENSION);
    let others = all
        .iter()
        .filter(|c| c.reason == Reason::Update)
        .map(|c| copies.join(&c.name))
        .filter(|p| p != newest);
    for old in others.skip(KEEP - 1) {
        if let Err(e) = std::fs::remove_file(old) {
            eprintln!("[plan-os] cannot delete an old copy: {e}");
        }
    }
}

/// Opens everything in `dir`. Never fails: what cannot be opened explains why in its screens.
pub(crate) fn open_state(dir: &Path) -> io::Result<AppState> {
    let media = dir.join(MEDIA_DIR);
    std::fs::create_dir_all(&media)?;
    archive::clean(&copies_dir(dir));
    for part in CopyPart::ALL {
        let _ = std::fs::remove_file(aside::beside(&file(dir, part)));
    }
    let other = |[folder, file]: [&str; 2]| dir.parent().map(|p| p.join(folder).join(file));
    let left = before_update(dir, &now_utc());
    let left = |part| left.iter().find(|(p, _)| *p == part).map(|(_, why)| *why);
    let at = |part| file(dir, part);
    let body = left(CopyPart::Body);
    let state = match body {
        Some(why) => AppState::closed_body(why),
        None => AppState::new(Db::open(&at(CopyPart::Body))),
    };
    let food = (at(CopyPart::Food), other(FOOD_OS));
    let learn = (at(CopyPart::Learn), other(LEARN_OS));
    let mut state = state
        .with_media_dir(media)
        .with_food(match left(CopyPart::Food) {
            Some(why) => FoodStore::left_closed(food.0, food.1, why),
            None => FoodStore::open(food.0, food.1),
        })
        .with_learn(match left(CopyPart::Learn) {
            Some(why) => LearnStore::left_closed(learn.0, learn.1, why),
            None => LearnStore::open(learn.0, learn.1),
        });
    state.full = Some(FullCopy::new(dir.to_path_buf(), body));
    Ok(state)
}
