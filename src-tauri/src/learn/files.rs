//! What the user has chosen in the dialogs of the system and is still waiting for an answer.

use std::path::PathBuf;

use body_os_learn::db::backup::Source;
use body_os_learn::db::knowledge_import::PendingImport;
use serde::Serialize;
use ts_rs::TS;

use crate::error::AppError;
pub(super) use crate::files::{ask_open, ask_save, invalid, name_of, read_text, save};

/// A file waiting for the user to do something with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ChosenFile {
    pub choice: u32,
    pub name: String,
}

/// The last thing chosen of each kind.
#[derive(Default)]
pub(crate) struct Choices {
    last: u32,
    pub(super) video: Option<(u32, PathBuf)>,
    pub(super) import: Option<(u32, PendingImport)>,
    pub(super) backup: Option<(u32, (PathBuf, Source))>,
}

impl Choices {
    pub(super) fn next(&mut self) -> u32 {
        self.last = self.last.wrapping_add(1);
        self.last
    }

    /// The numbers go on: one from before the change never means something else.
    pub(super) fn forget(&mut self) {
        self.video = None;
        self.import = None;
        self.backup = None;
    }
}

/// What was chosen with `choice`, if nothing else was chosen since.
pub(super) fn chosen<T>(slot: &Option<(u32, T)>, choice: u32) -> Result<&T, AppError> {
    slot.as_ref()
        .filter(|(n, _)| *n == choice)
        .map(|(_, x)| x)
        .ok_or_else(|| AppError::stale("Vuelve a elegir el archivo."))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn a_choice_lasts_until_the_next_one() {
        let mut c = Choices::default();
        let first = c.next();
        c.video = Some((first, "a.mp4".into()));
        assert!(chosen(&c.video, first).is_ok());
        let second = c.next();
        c.video = Some((second, "b.mp4".into()));
        assert!(chosen(&c.video, first).is_err());
        assert_eq!(chosen(&c.video, second).unwrap(), Path::new("b.mp4"));
        assert!(chosen(&c.backup, second).is_err());
    }
}
