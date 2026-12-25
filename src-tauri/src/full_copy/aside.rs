//! Files of a database that cannot be used: they get another name and stay in the folder, for
//! whoever can rescue something from them. Nothing here deletes data of the user.

use std::io;
use std::path::{Path, PathBuf};

/// The file and the ones SQLite keeps next to it.
const FILES: [&str; 4] = ["", "-wal", "-shm", "-journal"];

/// Where the files of a database went.
#[derive(Debug)]
pub(crate) struct Aside {
    path: PathBuf,
    moved: Vec<(PathBuf, PathBuf)>,
}

/// Where a new database is written before it takes the place of another.
pub(super) fn beside(path: &Path) -> PathBuf {
    with_suffix(path, "-restoring")
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    s.into()
}

/// `food-damaged-20261225T082034Z.sqlite3`, or the next one that is free.
fn free_name(path: &Path, stamp: &str) -> PathBuf {
    let part = |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
    let (stem, ext) = (part(path.file_stem()), part(path.extension()));
    (1..)
        .map(|n| match n {
            1 => format!("{stem}-damaged-{stamp}.{ext}"),
            n => format!("{stem}-damaged-{stamp}-{n}.{ext}"),
        })
        .map(|name| path.with_file_name(name))
        .find(|p| FILES.iter().all(|s| !with_suffix(p, s).exists()))
        .expect("there is always a free name")
}

fn each(path: &Path, stamp: &str) -> Vec<(PathBuf, PathBuf)> {
    let to = free_name(path, stamp);
    FILES
        .iter()
        .map(|s| (with_suffix(path, s), with_suffix(&to, s)))
        .filter(|(from, _)| from.exists())
        .collect()
}

impl Aside {
    /// Leaves the place free. Nobody can have the database open.
    pub(crate) fn take(path: &Path, stamp: &str) -> io::Result<Self> {
        let mut done = Self {
            path: path.to_path_buf(),
            moved: Vec::new(),
        };
        for (from, to) in each(path, stamp) {
            if let Err(e) = std::fs::rename(&from, &to) {
                done.put_back();
                return Err(e);
            }
            done.moved.push((from, to));
        }
        Ok(done)
    }

    /// A duplicate of the files of a database that is open.
    pub(crate) fn duplicate(path: &Path, stamp: &str) -> io::Result<()> {
        for (from, to) in each(path, stamp) {
            std::fs::copy(from, to)?;
        }
        Ok(())
    }

    /// Everything as it was, without the database that took its place.
    pub(crate) fn put_back(self) {
        for s in FILES {
            let _ = std::fs::remove_file(with_suffix(&self.path, s));
        }
        for (from, to) in self.moved {
            if let Err(e) = std::fs::rename(to, from) {
                eprintln!("[plan-os] cannot put a database back: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(dir: &Path) -> Vec<String> {
        let mut all: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        all.sort();
        all
    }

    #[test]
    fn a_database_steps_aside_with_its_journal_and_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("food.sqlite3");
        std::fs::write(&db, "db").unwrap();
        std::fs::write(with_suffix(&db, "-wal"), "wal").unwrap();
        let aside = Aside::take(&db, "S").unwrap();
        assert_eq!(
            names(dir.path()),
            ["food-damaged-S.sqlite3", "food-damaged-S.sqlite3-wal"]
        );
        std::fs::write(&db, "new").unwrap();
        aside.put_back();
        assert_eq!(names(dir.path()), ["food.sqlite3", "food.sqlite3-wal"]);
        assert_eq!(std::fs::read_to_string(&db).unwrap(), "db");
        // Twice in the same second: the first one is kept.
        Aside::duplicate(&db, "S").unwrap();
        Aside::duplicate(&db, "S").unwrap();
        assert_eq!(names(dir.path()).len(), 6);
    }
}
