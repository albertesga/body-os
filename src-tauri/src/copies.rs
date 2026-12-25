//! Copies a module makes by itself before replacing or deleting its data, in a folder of its own.

use std::path::{Path, PathBuf};

use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

/// Why the copy was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reason {
    Restore,
    Delete,
    /// A new version was going to change the data.
    Update,
}

impl Reason {
    const ALL: [Self; 3] = [Self::Restore, Self::Delete, Self::Update];

    fn name(self) -> &'static str {
        match self {
            Self::Restore => "restore",
            Self::Delete => "delete",
            Self::Update => "update",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SafetyCopy {
    pub(crate) name: String,
    pub(crate) reason: Reason,
    /// ISO 8601 in UTC.
    pub(crate) created_at: String,
}

/// `before-restore-20261224T115255Z.learnosbackup`. Any other file of the folder is not a copy
/// of the app, whoever put it there.
fn parse(name: &str, extension: &str) -> Option<SafetyCopy> {
    let rest = name
        .strip_suffix(&format!(".{extension}"))?
        .strip_prefix("before-")?;
    let (reason, stamp) = Reason::ALL.into_iter().find_map(|r| {
        let stamp = rest.strip_prefix(r.name())?.strip_prefix('-')?;
        Some((r, stamp))
    })?;
    let b = stamp.as_bytes();
    let shape = b.len() == 16
        && b.iter().enumerate().all(|(i, x)| match i {
            8 => *x == b'T',
            15 => *x == b'Z',
            _ => x.is_ascii_digit(),
        });
    shape.then(|| SafetyCopy {
        name: name.into(),
        reason,
        created_at: format!(
            "{}-{}-{}T{}:{}:{}Z",
            &stamp[..4],
            &stamp[4..6],
            &stamp[6..8],
            &stamp[9..11],
            &stamp[11..13],
            &stamp[13..15]
        ),
    })
}

/// Newest first.
pub(crate) fn list(dir: &Path, extension: &str) -> Vec<SafetyCopy> {
    let mut all: Vec<SafetyCopy> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| parse(e.file_name().to_str()?, extension))
        .collect();
    all.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    all
}

/// Where the next one goes. `now` is ISO 8601 in UTC.
pub(crate) fn next(
    dir: &Path,
    reason: Reason,
    now: &str,
    extension: &str,
) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let mut at = OffsetDateTime::parse(now, &Rfc3339).map_err(std::io::Error::other)?;
    // Two in the same second, or a clock that went back: the copy that was there is kept.
    loop {
        let stamp = format!(
            "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
            at.year(),
            u8::from(at.month()),
            at.day(),
            at.hour(),
            at.minute(),
            at.second()
        );
        let path = dir.join(format!("before-{}-{stamp}.{extension}", reason.name()));
        if !path.try_exists()? {
            return Ok(path);
        }
        at += Duration::SECOND;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_copies_of_the_app_are_listed_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("copies");
        assert!(list(&folder, "x").is_empty());
        for (reason, now) in [
            (Reason::Restore, "2026-12-24T11:52:55Z"),
            (Reason::Delete, "2026-12-25T01:02:03.456Z"),
        ] {
            std::fs::write(next(&folder, reason, now, "x").unwrap(), "").unwrap();
        }
        for other in [
            "before-restore-hoy.x",
            "mia.x",
            "before-restore-20261224T115255Z.y",
        ] {
            std::fs::write(folder.join(other), "").unwrap();
        }
        let all = list(&folder, "x");
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].reason, Reason::Delete);
        assert_eq!(all[0].created_at, "2026-12-25T01:02:03Z");
        assert_eq!(all[1].name, "before-restore-20261224T115255Z.x");
        let again = next(&folder, Reason::Restore, "2026-12-24T11:52:55Z", "x").unwrap();
        assert_eq!(
            again.file_name().unwrap(),
            "before-restore-20261224T115256Z.x"
        );
    }
}
