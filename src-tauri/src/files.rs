//! Files the user chooses in the dialogs of the system. The WebView never sends nor receives a
//! path: it gets the name of the file and a number that stands for the choice, valid until the
//! next one of the same kind.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use body_os_domain::ValidationError;
use tauri_plugin_dialog::DialogExt;

use crate::error::AppError;
use crate::report::write_atomic;

static BUSY: AtomicBool = AtomicBool::new(false);

/// Only one dialog at a time: a second one would open behind the first.
struct Dialog;

impl Dialog {
    fn open() -> Result<Self, AppError> {
        BUSY.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| Self)
            .map_err(|_| invalid("Ya hay una ventana de archivos abierta."))
    }
}

impl Drop for Dialog {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

pub(crate) fn invalid(message: impl Into<String>) -> AppError {
    ValidationError::new("file", message).into()
}

fn local(picked: tauri_plugin_dialog::FilePath) -> Result<PathBuf, AppError> {
    picked
        .into_path()
        .map_err(|_| invalid("Ubicación no admitida."))
}

/// Asks for a file. It blocks, so only commands off the main thread can call it.
pub(crate) fn ask_open(
    window: &tauri::WebviewWindow,
    title: &str,
    kind: &str,
    extensions: &[&str],
) -> Result<Option<PathBuf>, AppError> {
    let _one = Dialog::open()?;
    window
        .dialog()
        .file()
        .set_parent(window)
        .set_title(title)
        .add_filter(kind, extensions)
        .blocking_pick_file()
        .map(local)
        .transpose()
}

/// Asks where to save. The extension is always the one of the content.
pub(crate) fn ask_save(
    window: &tauri::WebviewWindow,
    title: &str,
    kind: &str,
    name: &str,
    extension: &str,
) -> Result<Option<PathBuf>, AppError> {
    let _one = Dialog::open()?;
    let picked = window
        .dialog()
        .file()
        .set_parent(window)
        .set_title(title)
        .set_file_name(name)
        .add_filter(kind, &[extension])
        .blocking_save_file();
    match picked {
        Some(p) => with_extension(local(p)?, extension).map(Some),
        None => Ok(None),
    }
}

/// The dialog asked about replacing the name the user typed, not about the one that results from
/// adding the extension: if that one exists, nothing is written over it.
fn with_extension(path: PathBuf, extension: &str) -> Result<PathBuf, AppError> {
    let has = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension));
    if has {
        return Ok(path);
    }
    let mut name = path
        .file_name()
        .ok_or_else(|| invalid("Ubicación no admitida."))?
        .to_os_string();
    name.push(format!(".{extension}"));
    let path = path.with_file_name(name);
    if path.exists() {
        return Err(invalid("Ya existe un archivo con ese nombre. Elige otro."));
    }
    Ok(path)
}

pub(crate) fn save(path: &Path, bytes: &[u8]) -> Result<String, AppError> {
    let mut random = [0u8; 8];
    getrandom::fill(&mut random).map_err(|_| AppError::internal())?;
    write_atomic(path, bytes, random).map_err(|e| {
        eprintln!("[plan-os] export write failed: {e}");
        invalid("No se ha podido guardar el archivo en esa ubicación.")
    })?;
    Ok(name_of(path))
}

pub(crate) fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Text of a chosen file, up to `max` bytes. Only regular files: a pipe or a device never ends.
pub(crate) fn read_text(path: &Path, max: u64) -> Result<String, AppError> {
    let unreadable = |e: std::io::Error| {
        eprintln!("[plan-os] cannot read the chosen file: {e}");
        invalid("No se ha podido leer el archivo.")
    };
    // Looked at before opening it, because opening a pipe already waits.
    if !std::fs::metadata(path).map_err(unreadable)?.is_file() {
        return Err(invalid("Eso no es un archivo."));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(unreadable)?
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    if bytes.len() as u64 > max {
        return Err(invalid(format!(
            "El archivo es demasiado grande: el máximo son {} MB.",
            max / (1024 * 1024)
        )));
    }
    let text = String::from_utf8(bytes)
        .map_err(|_| invalid("El archivo no es de texto o no está en UTF-8."))?;
    Ok(text.trim_start_matches('\u{feff}').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_text_of_a_reasonable_size_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let p = dir.path().join(name);
            std::fs::write(&p, bytes).unwrap();
            p
        };
        assert_eq!(
            read_text(&file("a.srt", "\u{feff}Hola".as_bytes()), 1024).unwrap(),
            "Hola"
        );
        let fails = |p: &Path| read_text(p, 1024).unwrap_err().message;
        assert!(fails(&file("b.srt", &[b'a'; 1025])).contains("demasiado grande"));
        assert!(fails(&file("c.srt", &[0xff, 0xfe, 0x00])).contains("no es de texto"));
        assert!(fails(dir.path()).contains("no es un archivo"));
        let gone = fails(&dir.path().join("no-existe.srt"));
        assert!(!gone.contains("no-existe"), "no dice la ruta: {gone}");
    }

    #[test]
    fn the_extension_is_added_without_replacing_another_file() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join(n);
        assert_eq!(with_extension(at("a.JSON"), "json").unwrap(), at("a.JSON"));
        assert_eq!(with_extension(at("a"), "json").unwrap(), at("a.json"));
        std::fs::write(at("a.json"), "x").unwrap();
        assert!(with_extension(at("a"), "json").is_err());
    }
}
