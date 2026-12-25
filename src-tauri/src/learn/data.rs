//! The data of Aprender in files of the user: importing cards, exporting, copies, bringing a
//! copy back and deleting everything. Only `learn.sqlite3` is ever touched.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use body_os_learn::db::backup::{self, Source};
use body_os_learn::db::knowledge_import::{
    self as import, CardDecision, ImportPreview, ImportSummary,
};
use body_os_learn::db::{export, schema_version};
use body_os_learn::domain::backup::{Manifest, EXTENSION};
use body_os_learn::domain::knowledge_import::{ImportFormat, MAX_IMPORT_BYTES};
use body_os_learn::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_learn::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::files::{ask_open, ask_save, chosen, invalid, name_of, read_text, save};
use super::sources::off_main;
use crate::commands::AppState;
use crate::error::AppError;
use body_os_domain::ValidationError;

/// What has to be written to bring a copy back and to delete everything.
const RESTORE_WORD: &str = "RESTAURAR";
const DELETE_WORDS: &str = "BORRAR TODO";

/// A file with cards, read but not saved.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ImportChoice {
    pub choice: u32,
    pub preview: ImportPreview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum DataFormat {
    /// Everything, table by table.
    Json,
    /// Everything, one CSV for each table in a ZIP.
    Csv,
    /// The cards, to read them.
    Markdown,
    /// The cards, to import them again.
    Cards,
}

/// Why the app made a copy by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum CopyReason {
    Restore,
    Delete,
}

/// A copy the app made before replacing or deleting the data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct AutomaticCopy {
    pub name: String,
    pub reason: CopyReason,
    /// ISO 8601 in UTC.
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct DataStatus {
    /// Newest first.
    pub copies: Vec<AutomaticCopy>,
    pub restore_word: &'static str,
    pub delete_words: &'static str,
}

/// A copy already checked, waiting for the word.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct BackupChoice {
    pub choice: u32,
    pub name: String,
    /// ISO 8601 in UTC.
    pub created_at: String,
}

fn wrong_word(field: &'static str, word: &str) -> AppError {
    ValidationError::new(field, format!("Escribe {word} para confirmarlo.")).into()
}

/// `before-restore-20261224T115255Z.learnosbackup`. Any other file of the folder is not a copy
/// of the app, whoever put it there.
fn parse_copy(name: &str) -> Option<AutomaticCopy> {
    let rest = name.strip_suffix(&format!(".{EXTENSION}"))?;
    let (reason, stamp) = match rest.strip_prefix("before-restore-") {
        Some(s) => (CopyReason::Restore, s),
        None => (CopyReason::Delete, rest.strip_prefix("before-delete-")?),
    };
    let b = stamp.as_bytes();
    let shape = b.len() == 16
        && b.iter().enumerate().all(|(i, x)| match i {
            8 => *x == b'T',
            15 => *x == b'Z',
            _ => x.is_ascii_digit(),
        });
    shape.then(|| AutomaticCopy {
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

fn copies_in(dir: &Path) -> Vec<AutomaticCopy> {
    let mut all: Vec<AutomaticCopy> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| parse_copy(e.file_name().to_str()?))
        .collect();
    all.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    all
}

fn copy_path(c: &Connection, dir: &Path, reason: CopyReason) -> EngineResult<PathBuf> {
    let stamp: String =
        c.query_row("SELECT strftime('%Y%m%dT%H%M%SZ', 'now')", [], |r| r.get(0))?;
    std::fs::create_dir_all(dir)
        .map_err(|e| EngineError::Internal(format!("cannot create the folder of copies: {e}")))?;
    let why = match reason {
        CopyReason::Restore => "restore",
        CopyReason::Delete => "delete",
    };
    Ok(dir.join(format!("before-{why}-{stamp}.{EXTENSION}")))
}

fn format_of(path: &Path) -> Result<ImportFormat, AppError> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "md" | "markdown" | "txt" => Ok(ImportFormat::Markdown),
        "csv" => Ok(ImportFormat::Csv),
        "json" => Ok(ImportFormat::Json),
        _ => Err(invalid("Elige un archivo Markdown, CSV o JSON.")),
    }
}

#[tauri::command(async)]
pub fn learn_get_data_status(state: State<'_, AppState>) -> Result<DataStatus, AppError> {
    state.learn_data_status()
}

/// Reads a file with cards and says what would come out of it. Nothing is saved.
#[tauri::command]
pub async fn learn_pick_import(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
) -> Result<Option<ImportChoice>, AppError> {
    let picked = ask_open(
        &window,
        "Importar tarjetas",
        "Tarjetas (Markdown, CSV o JSON)",
        &["md", "markdown", "txt", "csv", "json"],
    )?;
    match picked {
        Some(path) => off_main(app, move |s| s.learn_prepare_import(&path).map(Some)).await,
        None => Ok(None),
    }
}

#[tauri::command(async)]
pub fn learn_commit_import(
    state: State<'_, AppState>,
    choice: u32,
    decisions: Vec<CardDecision>,
) -> Result<ImportSummary, AppError> {
    state.learn_commit_import(choice, &decisions)
}

/// Saves the data where the user says. Returns the name of the file, or `null` if they cancel.
#[tauri::command]
pub async fn learn_export_data(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    format: DataFormat,
) -> Result<Option<String>, AppError> {
    let (name, kind, extension) = match format {
        DataFormat::Json => ("aprender.json", "Datos (JSON)", "json"),
        DataFormat::Csv => ("aprender-csv.zip", "Tablas CSV en un ZIP", "zip"),
        DataFormat::Markdown => ("aprender.md", "Texto (Markdown)", "md"),
        DataFormat::Cards => ("tarjetas.json", "Tarjetas (JSON)", "json"),
    };
    let picked = ask_save(&window, "Exportar Aprender", kind, name, extension)?;
    match picked {
        Some(path) => {
            off_main(app, move |s| {
                save(&path, &s.learn_export_bytes(format)?).map(Some)
            })
            .await
        }
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn learn_create_backup(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
) -> Result<Option<String>, AppError> {
    let picked = ask_save(
        &window,
        "Guardar una copia de Aprender",
        "Copia de Aprender",
        &format!("aprender.{EXTENSION}"),
        EXTENSION,
    )?;
    match picked {
        Some(path) => off_main(app, move |s| s.learn_backup_to(&path).map(Some)).await,
        None => Ok(None),
    }
}

/// Checks a copy whole. The data stay as they are until the user confirms.
#[tauri::command]
pub async fn learn_pick_backup(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
) -> Result<Option<BackupChoice>, AppError> {
    let picked = ask_open(
        &window,
        "Elegir una copia de Aprender",
        "Copia de Aprender",
        &[EXTENSION],
    )?;
    match picked {
        Some(path) => {
            off_main(app, move |s| {
                s.learn_check_backup(path, Source::File).map(Some)
            })
            .await
        }
        None => Ok(None),
    }
}

/// The same with a copy the app made, by the name `learn_get_data_status` gives.
#[tauri::command(async)]
pub fn learn_open_copy(state: State<'_, AppState>, name: String) -> Result<BackupChoice, AppError> {
    state.learn_open_copy(&name)
}

#[tauri::command(async)]
pub fn learn_restore_backup(
    state: State<'_, AppState>,
    choice: u32,
    word: String,
) -> Result<DataStatus, AppError> {
    state.learn_restore_backup(choice, &word)
}

/// Deletes everything of Aprender. Without `keep_copy`, the copies the app made go too.
#[tauri::command(async)]
pub fn learn_delete_data(
    state: State<'_, AppState>,
    words: String,
    keep_copy: bool,
) -> Result<DataStatus, AppError> {
    state.learn_delete_data(&words, keep_copy)
}

impl AppState {
    pub fn learn_data_status(&self) -> Result<DataStatus, AppError> {
        Ok(DataStatus {
            copies: copies_in(&self.learn_store()?.copies_dir()),
            restore_word: RESTORE_WORD,
            delete_words: DELETE_WORDS,
        })
    }

    fn learn_prepare_import(&self, path: &Path) -> Result<ImportChoice, AppError> {
        let format = format_of(path)?;
        let content = read_text(path, MAX_IMPORT_BYTES)?;
        let pending = self.learn(|c| import::prepare(c, format, &name_of(path), content))?;
        let mut choices = self.learn_store()?.choices();
        let choice = choices.next();
        let preview = pending.preview(&choice.to_string());
        choices.import = Some((choice, pending));
        Ok(ImportChoice { choice, preview })
    }

    pub fn learn_commit_import(
        &self,
        choice: u32,
        decisions: &[CardDecision],
    ) -> Result<ImportSummary, AppError> {
        let mut choices = self.learn_store()?.choices();
        let pending = chosen(&choices.import, choice)?;
        let done = self.learn(|c| import::commit(c, pending, decisions))?;
        // Pressing twice must not import twice.
        choices.import = None;
        Ok(done)
    }

    pub(super) fn learn_export_bytes(&self, format: DataFormat) -> Result<Vec<u8>, AppError> {
        self.learn(|c| {
            Ok(match format {
                DataFormat::Json => export::export_json(c)?.into_bytes(),
                DataFormat::Csv => {
                    let mut out = Cursor::new(Vec::new());
                    export::export_csv_zip(c, &mut out)?;
                    out.into_inner()
                }
                DataFormat::Markdown => export::export_markdown(c)?.into_bytes(),
                DataFormat::Cards => serde_json::to_vec_pretty(&import::export_file(c, None)?)
                    .map_err(EngineError::from)?,
            })
        })
    }

    fn learn_backup_to(&self, path: &Path) -> Result<String, AppError> {
        self.learn(|c| backup::create_backup(c, None, path))?;
        Ok(name_of(path))
    }

    fn learn_check_backup(&self, path: PathBuf, source: Source) -> Result<BackupChoice, AppError> {
        // A pipe or a folder with that name never ends or has nothing to read.
        if !path.is_file() {
            return Err(invalid("No se ha podido leer el archivo."));
        }
        // Reading it whole can take a while: the rest of Aprender does not wait for it.
        let version = self.learn(|c| schema_version(c))?;
        let Manifest { created_at, .. } = backup::inspect_backup(&path, version)?;
        let mut choices = self.learn_store()?.choices();
        let choice = choices.next();
        let name = name_of(&path);
        choices.backup = Some((choice, (path, source)));
        Ok(BackupChoice {
            choice,
            name,
            created_at,
        })
    }

    pub fn learn_open_copy(&self, name: &str) -> Result<BackupChoice, AppError> {
        let dir = self.learn_store()?.copies_dir();
        // Only a name of the list, so it cannot lead out of the folder.
        if !copies_in(&dir).iter().any(|c| c.name == name) {
            return Err(AppError::stale("Esa copia ya no está."));
        }
        self.learn_check_backup(dir.join(name), Source::App)
    }

    pub fn learn_restore_backup(&self, choice: u32, word: &str) -> Result<DataStatus, AppError> {
        if word.trim() != RESTORE_WORD {
            return Err(wrong_word("word", RESTORE_WORD));
        }
        let store = self.learn_store()?;
        let (path, source) = chosen(&store.choices().backup, choice)?.clone();
        let dir = store.copies_dir();
        self.learn(|c| {
            let before = copy_path(c, &dir, CopyReason::Restore)?;
            // Checks it whole again: the file may have changed since it was chosen.
            backup::restore_backup(c, &path, source, None, &before)
        })?;
        store.choices().backup = None;
        self.learn_data_status()
    }

    pub fn learn_delete_data(&self, words: &str, keep_copy: bool) -> Result<DataStatus, AppError> {
        if words.trim() != DELETE_WORDS {
            return Err(wrong_word("words", DELETE_WORDS));
        }
        let dir = self.learn_store()?.copies_dir();
        self.learn(|c| {
            let before = keep_copy
                .then(|| copy_path(c, &dir, CopyReason::Delete))
                .transpose()?;
            backup::reset_all(c, None, before.as_deref())
        })?;
        if !keep_copy {
            for copy in copies_in(&dir) {
                std::fs::remove_file(dir.join(&copy.name)).map_err(|e| {
                    eprintln!("[plan-os] cannot delete a copy: {e}");
                    AppError::unavailable(
                        "Se han borrado los datos, pero no todas las copias que hizo la app.",
                    )
                })?;
            }
        }
        self.learn_data_status()
    }
}

#[cfg(test)]
mod tests {
    use body_os_domain::profile::GoalId;
    use body_os_learn::db::knowledge;
    use body_os_learn::db::knowledge_search::{search, SearchQuery};
    use serde_json::json;

    use super::super::organize::tests::card;
    use super::super::testing::{answers, ready};
    use super::super::week::StudyBlockInput;
    use super::super::LearnStore;
    use super::*;
    use crate::error::AppErrorKind;
    use crate::plan::tests::state_with_profile;

    /// Aprender ready in a folder of its own.
    fn on_disk() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let s = state_with_profile(GoalId::Strength, 5400)
            .with_learn(LearnStore::open(dir.path().join("learn.sqlite3"), None));
        s.learn_save_settings(&answers(), true).unwrap();
        (dir, s)
    }

    fn mine(s: &AppState) -> Vec<String> {
        let q: SearchQuery = serde_json::from_value(json!({"own": true, "sort": "title"})).unwrap();
        let hits = s.learn(|c| search(c, &q)).unwrap().items;
        hits.into_iter().map(|h| h.item.title).collect()
    }

    const FILE: &str = "\u{feff}title,domain,type,short_definition\ngive up,english,note,rendirse\nlook into,english,note,investigar\n,english,note,sin título\n";

    #[test]
    fn a_file_is_looked_at_before_anything_is_saved() {
        let s = ready();
        card(&s, "Give up", "english", json!({}));
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("tarjetas.csv");
        std::fs::write(&file, FILE).unwrap();
        let ImportChoice { choice, preview } = s.learn_prepare_import(&file).unwrap();
        assert_eq!(preview.file_name, "tarjetas.csv");
        assert_eq!(preview.errors.len(), 1, "{:?}", preview.errors);
        let sent = serde_json::to_value(&preview).unwrap();
        let decided: Vec<_> = sent["cards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                (
                    c["title"].as_str().unwrap(),
                    c["defaultDecision"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(decided, [("give up", "skip"), ("look into", "create")]);
        assert_eq!(mine(&s), ["Give up"], "mirarlo no guarda nada");

        assert!(s.learn_commit_import(choice + 1, &[]).is_err());
        let done = s.learn_commit_import(choice, &[]).unwrap();
        assert_eq!(done.created, 1);
        assert_eq!(mine(&s), ["Give up", "look into"]);
        assert!(s.learn_commit_import(choice, &[]).is_err(), "solo una vez");
        assert!(s.learn_prepare_import(&dir.path().join("a.exe")).is_err());
    }

    /// Learned is something the answers say, not a file.
    #[test]
    fn a_file_cannot_say_that_something_is_learned() {
        let s = ready();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("t.csv");
        std::fs::write(
            &file,
            "title,domain,type,short_definition,status\ngive up,english,note,rendirse,mastered\n",
        )
        .unwrap();
        let c = s.learn_prepare_import(&file).unwrap();
        s.learn_commit_import(c.choice, &[]).unwrap();
        let status: String = s
            .learn(|c| {
                Ok(c.query_row(
                    "SELECT status FROM knowledge_item WHERE title = 'give up'",
                    [],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(status, "captured");
    }

    #[test]
    fn every_format_has_the_cards_and_the_one_of_cards_comes_back() {
        let s = ready();
        card(&s, "to cut corners", "english", json!({}));
        for f in [DataFormat::Json, DataFormat::Markdown, DataFormat::Cards] {
            let text = String::from_utf8(s.learn_export_bytes(f).unwrap()).unwrap();
            assert!(text.contains("to cut corners"), "{f:?}");
        }
        let zip = s.learn_export_bytes(DataFormat::Csv).unwrap();
        assert!(zip.starts_with(b"PK"));

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("tarjetas.json");
        save(&file, &s.learn_export_bytes(DataFormat::Cards).unwrap()).unwrap();
        let other = ready();
        let c = other.learn_prepare_import(&file).unwrap();
        assert!(c.preview.errors.is_empty());
        other.learn_commit_import(c.choice, &[]).unwrap();
        assert!(mine(&other).contains(&"to cut corners".to_string()));
    }

    /// The samples the import screen shows, as they are written there.
    #[test]
    fn the_samples_on_screen_can_be_imported() {
        let screen = include_str!("../../../src/features/learn/data/ImportCards.tsx");
        let sample = |name: &str| {
            let from = screen.split(&format!("const {name} = `")).nth(1).unwrap();
            from.split('`').next().unwrap()
        };
        let dir = tempfile::tempdir().unwrap();
        for (name, file) in [("MARKDOWN", "muestra.md"), ("CSV", "muestra.csv")] {
            let s = ready();
            let path = dir.path().join(file);
            save(&path, sample(name).as_bytes()).unwrap();
            let p = s.learn_prepare_import(&path).unwrap().preview;
            assert!(
                p.errors.is_empty() && p.warnings.is_empty(),
                "{:?}",
                p.errors
            );
            assert_eq!(p.cards.len(), 1);
            let c = &p.cards[0];
            assert_eq!(
                (c.title.as_str(), c.domain_id.as_str()),
                ("Break the ice", "english")
            );
            assert!(
                !c.new_card_type && c.warnings.is_empty(),
                "{:?}",
                c.warnings
            );
        }
    }

    #[test]
    fn a_copy_brings_everything_back_and_what_was_there_is_kept() {
        let (dir, s) = on_disk();
        let made = card(&s, "to cut corners", "english", json!({}));
        let file = dir.path().join("copia.learnosbackup");
        assert_eq!(s.learn_backup_to(&file).unwrap(), "copia.learnosbackup");
        s.learn(|c| knowledge::set_archived(c, made.card.id, true))
            .unwrap();
        card(&s, "posterior", "english", json!({}));

        let c = s.learn_check_backup(file.clone(), Source::File).unwrap();
        assert_eq!(c.name, "copia.learnosbackup");
        for word in ["", "restaurar", "BORRAR TODO"] {
            let e = s.learn_restore_backup(c.choice, word).unwrap_err();
            assert_eq!(e.field.as_deref(), Some("word"), "{word}");
        }
        assert_eq!(mine(&s), ["posterior"]);
        let after = s.learn_restore_backup(c.choice, "RESTAURAR").unwrap();
        assert_eq!(mine(&s), ["to cut corners"]);
        assert!(s.learn_restore_backup(c.choice, "RESTAURAR").is_err());

        // And back again, from the copy that was made by itself.
        let copy = &after.copies[0];
        assert_eq!(copy.reason, CopyReason::Restore);
        assert_eq!(copy.created_at.len(), 20);
        for bad in ["../copia.learnosbackup", "copia.learnosbackup", ""] {
            assert!(s.learn_open_copy(bad).is_err(), "{bad}");
        }
        let c = s.learn_open_copy(&copy.name).unwrap();
        s.learn_restore_backup(c.choice, "RESTAURAR").unwrap();
        assert_eq!(mine(&s), ["posterior"]);
    }

    #[test]
    fn a_damaged_copy_changes_nothing() {
        let (dir, s) = on_disk();
        card(&s, "to cut corners", "english", json!({}));
        let file = dir.path().join("copia.learnosbackup");
        s.learn_backup_to(&file).unwrap();
        let mut bytes = std::fs::read(&file).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xff;
        let bad = dir.path().join("mala.learnosbackup");
        std::fs::write(&bad, &bytes).unwrap();
        assert!(s.learn_check_backup(bad.clone(), Source::File).is_err());
        std::fs::write(&bad, "nada").unwrap();
        let e = s.learn_check_backup(bad, Source::File).unwrap_err();
        assert_eq!(e.kind, AppErrorKind::Validation);

        // Damaged between choosing it and confirming.
        let c = s.learn_check_backup(file.clone(), Source::File).unwrap();
        std::fs::write(&file, &bytes).unwrap();
        assert!(s.learn_restore_backup(c.choice, "RESTAURAR").is_err());
        assert_eq!(mine(&s), ["to cut corners"]);
    }

    #[test]
    fn only_the_study_of_the_week_goes_and_comes_back() {
        use crate::food::testing::{plan, ready, MONDAY, TUESDAY};
        use body_os_domain::week::IslandInput;
        let dir = tempfile::tempdir().unwrap();
        let s = ready().with_learn(LearnStore::open(dir.path().join("learn.sqlite3"), None));
        s.learn_save_settings(&answers(), true).unwrap();
        plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        let theme = s.get_week(MONDAY, MONDAY, "t").unwrap().themes[0].id;
        let island = IslandInput {
            id: None,
            date: TUESDAY.into(),
            start_min: 600,
            duration_min: 60,
            theme_id: theme,
            title: Some("Leer".into()),
            note: None,
            done: false,
            calendar_entry_id: None,
        };
        assert!(s.save_island(island, false, "t").unwrap().applied);
        let study = StudyBlockInput {
            id: None,
            domain_id: Some("english".into()),
            date: TUESDAY.into(),
            start_min: Some(1140),
            duration_min: 15,
        };
        s.learn_save_study(&study).unwrap();
        let week = || {
            let w = s.get_week(MONDAY, MONDAY, "t").unwrap();
            (w.study.blocks.len(), w.islands, w.meals)
        };
        let before = week();
        assert_eq!((before.0, before.1.len(), before.2.len()), (1, 1, 1));

        let after = s.learn_delete_data("BORRAR TODO", true).unwrap();
        assert_eq!(week(), (0, before.1.clone(), before.2.clone()));
        let c = s.learn_open_copy(&after.copies[0].name).unwrap();
        s.learn_restore_backup(c.choice, "RESTAURAR").unwrap();
        assert_eq!(week(), before);
    }

    #[test]
    fn deleting_needs_the_words_and_leaves_the_rest_of_the_app() {
        let (dir, s) = on_disk();
        card(&s, "to cut corners", "english", json!({}));
        let profile = s.get_user_profile().unwrap();
        let e = s.learn_delete_data("BORRAR", true).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("words"));
        assert_eq!(mine(&s), ["to cut corners"]);

        let after = s.learn_delete_data("BORRAR TODO", true).unwrap();
        assert!(mine(&s).is_empty());
        assert_eq!(s.get_user_profile().unwrap(), profile);
        assert_eq!(after.copies[0].reason, CopyReason::Delete);
        let c = s.learn_open_copy(&after.copies[0].name).unwrap();
        s.learn_restore_backup(c.choice, "RESTAURAR").unwrap();
        assert_eq!(mine(&s), ["to cut corners"]);

        // Without a copy nothing of it is left, and other files of the folder are not touched.
        let foreign = dir.path().join("learn-backups/notas.txt");
        std::fs::write(&foreign, "mías").unwrap();
        let after = s.learn_delete_data("BORRAR TODO", false).unwrap();
        assert!(after.copies.is_empty());
        assert!(foreign.exists());
    }
}
