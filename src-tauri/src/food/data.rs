//! The data of Comida in files of the user: importing, exporting, copies, bringing a copy back
//! and deleting everything. Only `food.sqlite3` is ever touched.

use std::collections::{BTreeSet, VecDeque};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use body_os_food::db::backup;
use body_os_food::db::data_import_repo::{
    self as records, Candidates, DataKind, Decisions, Parsed,
};
use body_os_food::db::export_repo::{self, ExportRequest};
use body_os_food::db::foods_repo::{self, ConflictPolicy, ImportSpec};
use body_os_food::db::planner_repo::RemovedEntry;
use body_os_food::domain::export::{Dataset, ExportFormat, SCHEMA};
use body_os_food::import::{self, ImportFormat};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{State, WebviewWindow};
use ts_rs::TS;

use super::{small, EngineError, EngineResult};
use crate::commands::{now_utc, AppState};
use crate::copies::{self, Reason, SafetyCopy};
use crate::error::AppError;
use crate::files::{ask_open, ask_save, invalid, name_of, read_text, save};
use body_os_domain::ValidationError;

/// What has to be written to bring a copy back and to delete everything.
const RESTORE_WORD: &str = "RESTAURAR";
const DELETE_WORDS: &str = "BORRAR TODO";
const MAX_IMPORT_BYTES: u64 = 32 * 1024 * 1024;
/// Looking at the foods of a file never takes longer than this; then it says it has not read all of it.
const LOOK_FOR: Duration = Duration::from_secs(20);
/// Problems shown one by one. All of them are counted.
const MAX_ISSUES: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum FoodDataset {
    MyFoods,
    AllFoods,
    Dishes,
    Plans,
    Log,
    Targets,
    /// All of them in a ZIP, one JSON for each.
    Everything,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum FoodFileFormat {
    Csv,
    Json,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodExport {
    pub what: FoodDataset,
    pub format: FoodFileFormat,
    /// Both dates or none. Only for the plan and the log.
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum FoodImportKind {
    Foods,
    Dishes,
    Log,
    /// A product of Open Food Facts.
    Product,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodImportIssue {
    /// Where in the file: "fila 3".
    pub place: String,
    pub message: String,
    /// It does not come in. Otherwise it is only a warning.
    pub blocks: bool,
}

/// Conditions of the source, to be accepted before anything comes in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodImportLicense {
    pub source: String,
    pub license: String,
    pub attribution: String,
}

/// What a file would bring. Nothing is saved yet.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodImportChoice {
    pub choice: u32,
    pub file: String,
    pub kind: FoodImportKind,
    /// What comes in if nothing is changed.
    pub new: u32,
    pub already: u32,
    pub issues: Vec<FoodImportIssue>,
    pub errors: u32,
    pub warnings: u32,
    /// Some of the names, as they will be saved.
    pub sample: Vec<String>,
    /// Days that already have something logged: they are left out unless the user says so.
    pub busy_days: Vec<String>,
    pub license: Option<FoodImportLicense>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodAdded {
    pub kind: FoodImportKind,
    pub created: u32,
    pub skipped: u32,
    pub errors: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum FoodCopyReason {
    Restore,
    Delete,
}

/// A copy the app made before replacing or deleting the data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodCopy {
    pub name: String,
    pub reason: FoodCopyReason,
    /// ISO 8601 in UTC.
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodDataFiles {
    /// Newest first.
    pub copies: Vec<FoodCopy>,
    pub restore_word: &'static str,
    pub delete_words: &'static str,
}

/// A copy already checked, waiting for the word.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "food/")]
pub struct FoodBackupChoice {
    pub choice: u32,
    pub name: String,
    /// ISO 8601 in UTC.
    pub created_at: String,
}

/// What a file has, already told apart.
#[derive(Debug, Clone)]
enum Content {
    Foods(ImportFormat, &'static str),
    Records(Box<Parsed>),
}

#[derive(Debug, Clone)]
struct PendingImport {
    path: PathBuf,
    text: String,
    content: Content,
}

/// Meals taken off the plan that can still come back.
const REMOVED: usize = 20;

/// The last file chosen of each kind, waiting for an answer, and the last meals taken off.
#[derive(Default)]
pub(super) struct Choices {
    last: u32,
    import: Option<(u32, PendingImport)>,
    backup: Option<(u32, PathBuf)>,
    removed: VecDeque<RemovedEntry>,
}

impl Choices {
    fn next(&mut self) -> u32 {
        self.last = self.last.wrapping_add(1);
        self.last
    }

    /// The numbers go on: one from before the change never means something else.
    pub(super) fn forget(&mut self) {
        self.import = None;
        self.backup = None;
        self.removed.clear();
    }

    pub(super) fn keep_removed(&mut self, meal: RemovedEntry) {
        if self.removed.len() == REMOVED {
            self.removed.pop_front();
        }
        self.removed.push_back(meal);
    }

    pub(super) fn removed(&self, id: i64) -> Option<RemovedEntry> {
        self.removed.iter().find(|m| m.id() == id).cloned()
    }

    pub(super) fn drop_removed(&mut self, id: i64) {
        self.removed.retain(|m| m.id() != id);
    }
}

/// What was chosen with `choice`, if nothing else was chosen since.
fn chosen<T: Clone>(slot: &Option<(u32, T)>, choice: u32) -> Result<T, AppError> {
    slot.as_ref()
        .filter(|(n, _)| *n == choice)
        .map(|(_, x)| x.clone())
        .ok_or_else(choose_again)
}

fn choose_again() -> AppError {
    AppError::stale("El archivo ha cambiado. Vuelve a elegirlo.")
}

fn refused(message: &str) -> EngineError {
    EngineError::validation("file", message)
}

fn wrong_word(field: &'static str, word: &str) -> AppError {
    ValidationError::new(field, format!("Escribe {word} para confirmarlo.")).into()
}

fn copies_in(dir: &Path) -> Vec<FoodCopy> {
    copies::list(dir, backup::EXTENSION)
        .into_iter()
        .filter_map(|c: SafetyCopy| {
            Some(FoodCopy {
                reason: match c.reason {
                    Reason::Restore => FoodCopyReason::Restore,
                    Reason::Delete => FoodCopyReason::Delete,
                    // Before an update, all the data go in one copy (`full_copy`).
                    Reason::Update => return None,
                },
                name: c.name,
                created_at: c.created_at,
            })
        })
        .collect()
}

fn forget_copies(dir: &Path) -> Result<(), AppError> {
    for copy in copies_in(dir) {
        std::fs::remove_file(dir.join(&copy.name)).map_err(|e| {
            eprintln!("[plan-os] cannot delete a copy: {e}");
            AppError::unavailable(
                "Se han borrado los datos, pero no todas las copias que hizo la app.",
            )
        })?;
    }
    Ok(())
}

fn next_copy(dir: &Path, reason: Reason) -> EngineResult<PathBuf> {
    copies::next(dir, reason, &now_utc(), backup::EXTENSION)
        .map_err(|e| EngineError::State(format!("cannot create the folder of copies: {e}")))
}

/// Says what a file is by what it has inside, so the user does not have to.
enum Shape {
    Foods(ImportFormat, &'static str),
    Records(DataKind),
}

const UNKNOWN: &str = "Ese archivo no tiene alimentos, platos ni registros que la app sepa leer.";
const OWN_FOODS: &str =
    "Ese archivo trae los alimentos que la app ya tiene. Exporta solo «Mis alimentos».";

fn is_csv(path: &Path) -> bool {
    path.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("csv"))
}

fn shape_of(path: &Path, text: &str) -> EngineResult<Shape> {
    if path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("json"))
    {
        let v: Value =
            serde_json::from_str(text).map_err(|_| refused("El archivo no es un JSON válido."))?;
        if v["schema"] == SCHEMA {
            return match v["dataset"].as_str() {
                Some("meals") => Ok(Shape::Records(DataKind::Meals)),
                Some("intake") => Ok(Shape::Records(DataKind::Intake)),
                Some("custom_foods") => Ok(Shape::Foods(ImportFormat::CanonicalJson, "user")),
                Some("foods") => Err(refused(OWN_FOODS)),
                _ => Err(refused(
                    "Los planes y los objetivos se exportan para mirarlos, pero no se pueden importar. \
                     Para llevarte todo a otro equipo, usa una copia.",
                )),
            };
        }
        if v["product"].is_object() || v["nutriments"].is_object() {
            return Ok(Shape::Foods(ImportFormat::OffProductJson, "off"));
        }
        let first = v.as_array().and_then(|a| a.first());
        if first.is_some_and(|x| x["name"].is_string()) {
            return Ok(Shape::Foods(ImportFormat::CanonicalJson, "user"));
        }
        return Err(refused(UNKNOWN));
    }
    if !is_csv(path) {
        return Err(refused("Elige un archivo CSV o JSON."));
    }
    let head = text.lines().next().unwrap_or_default().to_lowercase();
    let columns: BTreeSet<&str> = head
        .split([',', ';', '\t'])
        .map(|c| c.trim().trim_matches('"'))
        .collect();
    let has = |c: &str| columns.contains(c);
    if has("entry_id") || (has("date") && has("food")) {
        return Ok(Shape::Records(DataKind::Intake));
    }
    if !has("name") {
        return Err(refused(UNKNOWN));
    }
    if has("serving_g") || has("serving_ml") {
        return Ok(Shape::Foods(ImportFormat::LabelCsv, "user"));
    }
    // The whole list of foods, not only those of the user: all of it would come in again as theirs.
    if has("source_id") && (text.contains("usda-fdc-") || text.contains("foodos-catalog")) {
        return Err(refused(OWN_FOODS));
    }
    Ok(Shape::Foods(ImportFormat::CanonicalCsv, "user"))
}

fn spec_of(p: &PendingImport, format: ImportFormat, source: &str) -> ImportSpec {
    ImportSpec {
        source_id: source.into(),
        format: format.label().into(),
        file_name: name_of(&p.path),
        conflict_policy: ConflictPolicy::Skip,
        license_accepted: true,
    }
}

fn kind_of(c: &Content) -> FoodImportKind {
    match c {
        Content::Foods(ImportFormat::OffProductJson, _) => FoodImportKind::Product,
        Content::Foods(..) => FoodImportKind::Foods,
        Content::Records(p) if matches!(p.candidates, Candidates::Meals(_)) => {
            FoodImportKind::Dishes
        }
        Content::Records(_) => FoodImportKind::Log,
    }
}

impl AppState {
    pub fn food_data_files(&self) -> Result<FoodDataFiles, AppError> {
        Ok(FoodDataFiles {
            copies: copies_in(&self.food_store()?.copies_dir()),
            restore_word: RESTORE_WORD,
            delete_words: DELETE_WORDS,
        })
    }

    fn prepare_food_import(&self, path: PathBuf) -> Result<FoodImportChoice, AppError> {
        self.require_food()?;
        let text = read_text(&path, MAX_IMPORT_BYTES)?;
        let content = self.food(|c| {
            Ok(match shape_of(&path, &text)? {
                Shape::Foods(f, source) => Content::Foods(f, source),
                Shape::Records(kind) => {
                    let csv = is_csv(&path);
                    Content::Records(Box::new(records::parse_text(c, kind, &text, csv)?))
                }
            })
        })?;
        let p = PendingImport {
            path,
            text,
            content,
        };
        let mut out = self.food(|c| match &p.content {
            Content::Foods(format, source) => {
                let spec = spec_of(&p, *format, source);
                let v = foods_repo::preview_import(
                    c,
                    &spec,
                    None,
                    Instant::now() + LOOK_FOR,
                    |sink| import::read(*format, p.text.as_bytes(), sink),
                )?;
                if v.partial {
                    return Err(refused(
                        "El archivo tiene demasiados alimentos para leerlos de una vez. Divídelo.",
                    ));
                }
                let license = if *source == "user" {
                    None
                } else {
                    Some(c.query_row(
                        "SELECT name, license, attribution FROM food_source WHERE id = ?1",
                        [source],
                        |r| {
                            Ok(FoodImportLicense {
                                source: r.get(0)?,
                                license: r.get(1)?,
                                attribution: r.get(2)?,
                            })
                        },
                    )?)
                };
                Ok(FoodImportChoice {
                    choice: 0,
                    file: spec.file_name,
                    kind: kind_of(&p.content),
                    new: small(v.counts.imported)?,
                    already: small(v.counts.duplicates + v.counts.conflicts)?,
                    errors: small(v.counts.errors)?,
                    warnings: small(v.counts.warnings)?,
                    issues: v
                        .issues
                        .into_iter()
                        .take(MAX_ISSUES)
                        .map(|i| FoodImportIssue {
                            blocks: i.kind == "error",
                            place: i.row_ref,
                            message: i.message,
                        })
                        .collect(),
                    sample: v.sample.into_iter().map(|f| f.name).collect(),
                    busy_days: vec![],
                    license,
                })
            }
            Content::Records(parsed) => {
                let file = name_of(&p.path);
                let v = records::preview(c, parsed, &file)?;
                Ok(FoodImportChoice {
                    choice: 0,
                    file,
                    kind: kind_of(&p.content),
                    new: v.to_import,
                    already: v.duplicates,
                    errors: v.errors,
                    warnings: v.warnings,
                    issues: v
                        .issues
                        .into_iter()
                        .take(MAX_ISSUES)
                        .map(|i| FoodImportIssue {
                            blocks: i.kind == "error",
                            place: i.row_ref,
                            message: i.message,
                        })
                        .collect(),
                    sample: v
                        .sample
                        .iter()
                        .filter_map(|s| s["name"].as_str().or(s["label"].as_str()))
                        .map(str::to_string)
                        .collect(),
                    busy_days: v.conflict_days,
                    license: None,
                })
            }
        })?;
        let mut choices = self.food_store()?.choices();
        out.choice = choices.next();
        choices.import = Some((out.choice, p));
        Ok(out)
    }

    pub fn commit_food_import(
        &self,
        choice: u32,
        busy_days: Vec<String>,
        accept_license: bool,
    ) -> Result<FoodAdded, AppError> {
        let store = self.food_store()?;
        let p = chosen(&store.choices().import, choice)?;
        // What comes in is what was shown.
        if read_text(&p.path, MAX_IMPORT_BYTES).ok().as_ref() != Some(&p.text) {
            store.choices().import = None;
            return Err(choose_again());
        }
        let kind = kind_of(&p.content);
        if kind == FoodImportKind::Product && !accept_license {
            return Err(ValidationError::new(
                "accept_license",
                "Acepta la licencia de Open Food Facts para añadirlo.",
            )
            .into());
        }
        let done = self.food(|c| match &p.content {
            Content::Foods(format, source) => {
                let spec = spec_of(&p, *format, source);
                let job = foods_repo::create_job(c, &spec)?;
                let j = foods_repo::run_import(c, job, spec.conflict_policy, |sink| {
                    import::read(*format, p.text.as_bytes(), sink)
                })?;
                if let Some(why) = j.failure {
                    return Err(refused(&why));
                }
                Ok(FoodAdded {
                    kind,
                    created: small(j.imported)?,
                    skipped: small(j.skipped)?,
                    errors: small(j.errors)?,
                })
            }
            Content::Records(parsed) => {
                let j = records::commit(
                    c,
                    parsed,
                    &name_of(&p.path),
                    p.text.len() as u64,
                    &Decisions {
                        include_days: busy_days,
                    },
                )?;
                Ok(FoodAdded {
                    kind,
                    created: small(j.imported)?,
                    skipped: small(j.skipped)?,
                    errors: small(j.errors)?,
                })
            }
        })?;
        // Pressing twice must not import twice.
        store.choices().import = None;
        Ok(done)
    }

    pub(super) fn food_export_bytes(&self, e: &FoodExport) -> Result<Vec<u8>, AppError> {
        let format = match e.format {
            FoodFileFormat::Csv => ExportFormat::Csv,
            FoodFileFormat::Json => ExportFormat::Json,
        };
        let dataset = match e.what {
            FoodDataset::MyFoods => Dataset::CustomFoods,
            FoodDataset::AllFoods => Dataset::Foods,
            FoodDataset::Dishes => Dataset::Meals,
            FoodDataset::Plans => Dataset::Plans,
            FoodDataset::Log => Dataset::Intake,
            FoodDataset::Targets => Dataset::Targets,
            FoodDataset::Everything => {
                return self.food(|c| {
                    let mut out = Cursor::new(Vec::new());
                    export_repo::write_backup(c, &mut out)?;
                    Ok(out.into_inner())
                })
            }
        };
        self.food(|c| {
            let (from, to) = export_repo::range(&ExportRequest {
                dataset,
                format,
                from: e.from.clone(),
                to: e.to.clone(),
            })?;
            let mut out = Vec::new();
            if format == ExportFormat::Csv {
                // So a spreadsheet reads the accents.
                out.extend_from_slice("\u{feff}".as_bytes());
            }
            export_repo::write_dataset(c, dataset, format, &from, &to, &mut out)?;
            Ok(out)
        })
    }

    fn check_food_backup(&self, path: PathBuf) -> Result<FoodBackupChoice, AppError> {
        // A pipe or a folder with that name never ends or has nothing to read.
        if !path.is_file() {
            return Err(invalid("No se ha podido leer el archivo."));
        }
        // Reading it whole can take a while: the rest of Comida does not wait for it.
        let m = backup::inspect(&path)?;
        let mut choices = self.food_store()?.choices();
        let choice = choices.next();
        let name = name_of(&path);
        choices.backup = Some((choice, path));
        Ok(FoodBackupChoice {
            choice,
            name,
            created_at: m.created_at,
        })
    }

    pub fn open_food_copy(&self, name: &str) -> Result<FoodBackupChoice, AppError> {
        let dir = self.food_store()?.copies_dir();
        // Only a name of the list, so it cannot lead out of the folder.
        if !copies_in(&dir).iter().any(|c| c.name == name) {
            return Err(AppError::stale("Esa copia ya no está."));
        }
        self.check_food_backup(dir.join(name))
    }

    pub fn restore_food_backup(&self, choice: u32, word: &str) -> Result<FoodDataFiles, AppError> {
        if word.trim() != RESTORE_WORD {
            return Err(wrong_word("word", RESTORE_WORD));
        }
        let store = self.food_store()?;
        let path = chosen(&store.choices().backup, choice)?;
        let dir = store.copies_dir();
        store.replace(|c| {
            // Checks it whole again: the file may have changed since it was chosen.
            backup::restore(c, &path, &next_copy(&dir, Reason::Restore)?)
        })?;
        store.choices().forget();
        self.food_data_files()
    }

    pub fn delete_food_data(
        &self,
        words: &str,
        keep_copy: bool,
    ) -> Result<FoodDataFiles, AppError> {
        if words.trim() != DELETE_WORDS {
            return Err(wrong_word("words", DELETE_WORDS));
        }
        let store = self.food_store()?;
        let dir = store.copies_dir();
        store.replace(|c| {
            let before = keep_copy
                .then(|| next_copy(&dir, Reason::Delete))
                .transpose()?;
            backup::reset(c, before.as_deref())
        })?;
        store.choices().forget();
        if !keep_copy {
            forget_copies(&dir)?;
        }
        self.food_data_files()
    }
}

#[tauri::command(async)]
pub fn food_get_data_files(state: State<'_, AppState>) -> Result<FoodDataFiles, AppError> {
    state.food_data_files()
}

/// Reads a file and says what would come out of it. Nothing is saved.
#[tauri::command(async)]
pub fn food_pick_import(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<FoodImportChoice>, AppError> {
    ask_open(
        &window,
        "Importar en Comida",
        "Alimentos, platos o registros (CSV o JSON)",
        &["csv", "json"],
    )?
    .map(|p| state.prepare_food_import(p))
    .transpose()
}

#[tauri::command(async)]
pub fn food_commit_import(
    state: State<'_, AppState>,
    choice: u32,
    busy_days: Vec<String>,
    accept_license: bool,
) -> Result<FoodAdded, AppError> {
    state.commit_food_import(choice, busy_days, accept_license)
}

/// Saves the data where the user says. Returns the name of the file, or `null` if they cancel.
#[tauri::command(async)]
pub fn food_export_data(
    window: WebviewWindow,
    state: State<'_, AppState>,
    export: FoodExport,
) -> Result<Option<String>, AppError> {
    let name = match export.what {
        FoodDataset::MyFoods => "mis-alimentos",
        FoodDataset::AllFoods => "alimentos",
        FoodDataset::Dishes => "platos",
        FoodDataset::Plans => "planes-de-comidas",
        FoodDataset::Log => "registros-de-comida",
        FoodDataset::Targets => "objetivos-de-comida",
        FoodDataset::Everything => "comida",
    };
    let (kind, ext) = match (export.what, export.format) {
        (FoodDataset::Everything, _) => ("Datos JSON en un ZIP", "zip"),
        (_, FoodFileFormat::Csv) => ("Tabla (CSV)", "csv"),
        (_, FoodFileFormat::Json) => ("Datos (JSON)", "json"),
    };
    // First the data, so a wrong date is said before asking where.
    let bytes = state.food_export_bytes(&export)?;
    ask_save(
        &window,
        "Exportar Comida",
        kind,
        &format!("{name}.{ext}"),
        ext,
    )?
    .map(|p| save(&p, &bytes))
    .transpose()
}

#[tauri::command(async)]
pub fn food_create_backup(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<String>, AppError> {
    let picked = ask_save(
        &window,
        "Guardar una copia de Comida",
        "Copia de Comida",
        &format!("comida.{}", backup::EXTENSION),
        backup::EXTENSION,
    )?;
    picked
        .map(|p| {
            state.food(|c| backup::create(c, &p))?;
            Ok(name_of(&p))
        })
        .transpose()
}

/// Checks a copy whole. The data stay as they are until the user confirms.
#[tauri::command(async)]
pub fn food_pick_backup(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<FoodBackupChoice>, AppError> {
    ask_open(
        &window,
        "Elegir una copia de Comida",
        "Copia de Comida",
        &[backup::EXTENSION],
    )?
    .map(|p| state.check_food_backup(p))
    .transpose()
}

/// The same with a copy the app made, by the name `food_get_data_files` gives.
#[tauri::command(async)]
pub fn food_open_copy(
    state: State<'_, AppState>,
    name: String,
) -> Result<FoodBackupChoice, AppError> {
    state.open_food_copy(&name)
}

#[tauri::command(async)]
pub fn food_restore_backup(
    state: State<'_, AppState>,
    choice: u32,
    word: String,
) -> Result<FoodDataFiles, AppError> {
    state.restore_food_backup(choice, &word)
}

/// Deletes everything of Comida. Without `keep_copy`, the copies the app made go too.
#[tauri::command(async)]
pub fn food_delete_data(
    state: State<'_, AppState>,
    words: String,
    keep_copy: bool,
) -> Result<FoodDataFiles, AppError> {
    state.delete_food_data(&words, keep_copy)
}

#[cfg(test)]
mod tests {
    use body_os_domain::calendar::EntryKind;
    use body_os_domain::profile::GoalId;
    use body_os_food::db::fixtures::imported_copy;

    use super::super::testing::{
        answers, day, eating_foods, food_id, plan, ready, save as save_dish, train, MONDAY, TUESDAY,
    };
    use super::super::FoodStore;
    use super::*;
    use crate::error::AppErrorKind;
    use crate::plan::tests::state_with_profile;

    /// Comida ready in a folder of its own, with the foods already read.
    fn on_disk() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("food.sqlite3");
        imported_copy()
            .execute("VACUUM INTO ?1", [path.to_str().unwrap()])
            .unwrap();
        let s = state_with_profile(GoalId::Strength, 5400).with_food(FoodStore::open(path, None));
        s.food_store().unwrap().wait();
        s.complete_food_setup(answers()).unwrap();
        (dir, s)
    }

    fn write(dir: &tempfile::TempDir, name: &str, text: &str) -> PathBuf {
        let p = dir.path().join(name);
        std::fs::write(&p, text).unwrap();
        p
    }

    fn export(s: &AppState, what: FoodDataset, format: FoodFileFormat) -> String {
        let e = FoodExport {
            what,
            format,
            from: None,
            to: None,
        };
        String::from_utf8(s.food_export_bytes(&e).unwrap()).unwrap()
    }

    const FOODS: &str = "\u{feff}name;protein;energy_kcal\nPan de mi pueblo;9,5;260\n;1;2\n";

    #[test]
    fn a_file_is_looked_at_before_anything_is_saved() {
        let s = ready();
        let dir = tempfile::tempdir().unwrap();
        let p = write(&dir, "alimentos.csv", FOODS);
        let count = |s: &AppState| {
            s.food(|c| {
                Ok(c.query_row(
                    "SELECT count(*) FROM food WHERE source_id = 'user'",
                    [],
                    |r| r.get::<_, i64>(0),
                )?)
            })
            .unwrap()
        };
        let base = count(&s);
        let c = s.prepare_food_import(p.clone()).unwrap();
        assert_eq!(c.kind, FoodImportKind::Foods);
        assert_eq!((c.new, c.errors), (1, 1), "{c:?}");
        assert_eq!(c.sample, ["Pan de mi pueblo"]);
        assert!(c.issues.iter().any(|i| i.blocks));
        assert_eq!(count(&s), base, "mirarlo no guarda nada");

        // The file changes after looking at it.
        std::fs::write(&p, FOODS.replace("260", "26")).unwrap();
        let e = s.commit_food_import(c.choice, vec![], false).unwrap_err();
        assert_eq!(e.kind, AppErrorKind::Stale);
        assert_eq!(count(&s), base);

        let c = s.prepare_food_import(p).unwrap();
        let done = s.commit_food_import(c.choice, vec![], false).unwrap();
        assert_eq!((done.created, done.errors), (1, 1));
        assert_eq!(count(&s), base + 1);
        assert!(
            s.commit_food_import(c.choice, vec![], false).is_err(),
            "solo una vez"
        );
    }

    #[test]
    fn a_product_asks_for_its_license() {
        let s = ready();
        let dir = tempfile::tempdir().unwrap();
        let p = write(
            &dir,
            "producto.json",
            r#"{"code":"4006381333931","product":{"code":"4006381333931","product_name":"Galletas de prueba",
                "nutrition_data_per":"100g","nutriments":{"energy-kcal_100g":450,"proteins_100g":7,"carbohydrates_100g":65,"fat_100g":18}}}"#,
        );
        let c = s.prepare_food_import(p).unwrap();
        assert_eq!((c.kind, c.new), (FoodImportKind::Product, 1), "{c:?}");
        assert!(c.license.unwrap().license.contains("ODbL"));
        assert!(s.commit_food_import(c.choice, vec![], false).is_err());
        assert_eq!(
            s.commit_food_import(c.choice, vec![], true)
                .unwrap()
                .created,
            1
        );
    }

    #[test]
    fn dishes_and_log_come_back_without_touching_what_is_there() {
        let s = ready();
        let oats = food_id(&s, "rolled-oats");
        save_dish(&s, "Bol de avena", &[(&oats, 60.0)]).unwrap();
        s.log_food(eating_foods(&[(&oats, 40.0)]), day(TUESDAY))
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let dishes = write(
            &dir,
            "platos.json",
            &export(&s, FoodDataset::Dishes, FoodFileFormat::Json),
        );
        let c = s.prepare_food_import(dishes).unwrap();
        assert_eq!((c.kind, c.new), (FoodImportKind::Dishes, 1), "{c:?}");
        s.commit_food_import(c.choice, vec![], false).unwrap();
        let names: Vec<String> = s
            .list_dishes()
            .unwrap()
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert_eq!(names.len(), 2);
        assert!(
            names.contains(&"Bol de avena (importada)".to_string()),
            "{names:?}"
        );

        for (name, format) in [
            ("log.csv", FoodFileFormat::Csv),
            ("log.json", FoodFileFormat::Json),
        ] {
            let log = write(&dir, name, &export(&s, FoodDataset::Log, format));
            let c = s.prepare_food_import(log).unwrap();
            assert_eq!(c.kind, FoodImportKind::Log);
            // That day already has something: it stays out until they say so.
            assert_eq!(c.busy_days, [MONDAY], "{c:?}");
            let done = s.commit_food_import(c.choice, vec![], false).unwrap();
            assert_eq!(done.created, 0);
        }
        let c = s.prepare_food_import(dir.path().join("log.csv")).unwrap();
        let done = s
            .commit_food_import(c.choice, vec![MONDAY.into()], false)
            .unwrap();
        assert_eq!(done.created, 1);
    }

    #[test]
    fn what_the_app_cannot_read_is_explained() {
        let s = ready();
        let dir = tempfile::tempdir().unwrap();
        for (name, text, why) in [
            ("a.txt", "hola", "CSV o JSON"),
            ("a.json", "{", "JSON válido"),
            ("b.json", r#"{"a":1}"#, "sepa leer"),
            ("a.csv", "uno,dos\n1,2\n", "sepa leer"),
            (
                "todos.csv",
                "name,source_id\nAvena,usda-fdc-foundation\n",
                "Mis alimentos",
            ),
            (
                "planes.json",
                r#"{"schema":"foodos.export.v1","dataset":"plans","records":[]}"#,
                "usa una copia",
            ),
        ] {
            let e = s
                .prepare_food_import(write(&dir, name, text))
                .unwrap_err()
                .message;
            assert!(e.contains(why), "{name}: {e}");
            assert!(!e.contains(dir.path().to_str().unwrap()));
        }
    }

    #[test]
    fn a_name_is_never_a_formula_and_what_is_missing_is_empty() {
        let s = ready();
        let oats = food_id(&s, "rolled-oats");
        save_dish(&s, "=1+1", &[(&oats, 60.0)]).unwrap();
        let csv = export(&s, FoodDataset::Dishes, FoodFileFormat::Csv);
        assert!(csv.contains("'=1+1"), "{csv}");
        assert!(!csv.contains(",=1+1"));
        let dir = tempfile::tempdir().unwrap();
        let p = write(&dir, "a.csv", "name,protein,fiber\n=2+2,9,\n");
        let c = s.prepare_food_import(p).unwrap();
        s.commit_food_import(c.choice, vec![], false).unwrap();
        // Our own protection does not stay in the name when it comes back.
        let mine = export(&s, FoodDataset::MyFoods, FoodFileFormat::Csv);
        let mut r = csv_rows(&mine);
        let head = r.remove(0);
        let at = |c: &str| head.iter().position(|h| h.starts_with(c)).unwrap();
        assert_eq!(r[0][at("name")], "'=2+2");
        assert_eq!(r[0][at("fiber")], "");
        let p = write(&dir, "b.csv", &mine);
        assert_eq!(
            s.prepare_food_import(p).unwrap().sample,
            Vec::<String>::new()
        );
        let wrong = FoodExport {
            what: FoodDataset::Log,
            format: FoodFileFormat::Csv,
            from: Some(TUESDAY.into()),
            to: Some(MONDAY.into()),
        };
        assert!(s.food_export_bytes(&wrong).is_err());
    }

    /// Enough for a file without line breaks inside its cells.
    fn csv_rows(text: &str) -> Vec<Vec<String>> {
        text.trim_start_matches('\u{feff}')
            .lines()
            .map(|l| l.split(',').map(str::to_string).collect())
            .collect()
    }

    #[test]
    fn a_copy_comes_back_with_the_word_and_only_touches_comida() {
        let (dir, s) = on_disk();
        let meal = plan(&s, MONDAY, 2, "lentil-stew", 1.0);
        train(&s, MONDAY, EntryKind::Cardio);
        let copy = dir.path().join("mia.foodbackup");
        s.food(|c| backup::create(c, &copy)).unwrap();
        s.remove_meal(meal.id).unwrap();
        let meals = |s: &AppState| s.get_food_day(MONDAY).unwrap().meals.len();
        assert_eq!(meals(&s), 0);

        let c = s.check_food_backup(copy.clone()).unwrap();
        assert_eq!(c.name, "mia.foodbackup");
        assert!(s.restore_food_backup(c.choice, "restaurar").is_err());
        assert_eq!(meals(&s), 0, "sin la palabra no cambia nada");
        let f = s.restore_food_backup(c.choice, "RESTAURAR").unwrap();
        assert_eq!(meals(&s), 1);
        assert_eq!(f.copies.len(), 1);
        assert_eq!(f.copies[0].reason, FoodCopyReason::Restore);
        assert!(s.restore_food_backup(c.choice, "RESTAURAR").is_err());

        // The one the app made, only by a name of its list.
        assert!(s.open_food_copy("../mia.foodbackup").is_err());
        let c = s.open_food_copy(&f.copies[0].name).unwrap();
        s.restore_food_backup(c.choice, "RESTAURAR").unwrap();
        assert_eq!(meals(&s), 0);

        assert!(s.delete_food_data("borrar todo", false).is_err());
        let f = s.delete_food_data("BORRAR TODO", true).unwrap();
        assert!(f.copies.iter().any(|c| c.reason == FoodCopyReason::Delete));
        assert!(s.get_food_state().unwrap().settings.is_none());
        // Deleting them again would first wait until the foods are read.
        let dir = s.food_store().unwrap().copies_dir();
        std::fs::write(dir.join("notas.txt"), "mías").unwrap();
        forget_copies(&dir).unwrap();
        assert!(s.food_data_files().unwrap().copies.is_empty());
        assert!(dir.join("notas.txt").is_file());
        // A file of the user is theirs.
        assert!(copy.is_file());
        let c = s
            .get_calendar(MONDAY, TUESDAY, MONDAY, "2026-12-14T07:00:00Z")
            .unwrap();
        assert_eq!(c.entries.len(), 1, "los entrenos siguen");
    }
}
