//! Complete backup, validated restoration and reset of the local database.
//!
//! A backup is a ZIP with `manifest.json` (format, schema version, SHA-256 of every file),
//! `db.sqlite` (a consistent `VACUUM INTO` snapshot taken while the app is open) and `audio/…`.
//! Restoring never merges: the archive is fully verified (names, sizes, hashes, SQLite integrity,
//! schema version), the current data is saved to a pre-restore backup, and only then the live
//! database is replaced in a single atomic SQLite backup step.
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use rusqlite::backup::{Backup, StepResult};
use rusqlite::Connection;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::{knowledge_search, migrations, schema_version};
use crate::domain::backup::{
    self as bk, FileEntry, Manifest, AUDIO_PREFIX, DB_NAME, FORMAT, FORMAT_VERSION, MANIFEST_NAME,
};
use crate::error::{AppError, AppResult};

const MAX_MANIFEST_BYTES: u64 = 5 * 1024 * 1024;

fn io_err(e: impl std::fmt::Display) -> AppError {
    AppError::Internal(format!("Error de archivo: {e}"))
}

fn invalid(msg: impl Into<String>) -> AppError {
    AppError::validation(msg)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Copies `r` to `w` returning the SHA-256 (hex) and the byte count.
fn copy_hashed<R: Read, W: Write>(r: &mut R, w: &mut W) -> io::Result<(String, u64)> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        w.write_all(&buf[..n])?;
        total += n as u64;
    }
    Ok((hex(&hasher.finalize()), total))
}

/// Regular files under `dir` (symlinks are not followed), as `/`-separated relative paths.
fn list_files(dir: &Path) -> AppResult<Vec<String>> {
    fn walk(base: &Path, cur: &Path, out: &mut Vec<String>) -> AppResult<()> {
        for entry in fs::read_dir(cur).map_err(io_err)? {
            let entry = entry.map_err(io_err)?;
            let ft = entry.file_type().map_err(io_err)?;
            let path = entry.path();
            if ft.is_dir() {
                walk(base, &path, out)?;
            } else if ft.is_file() {
                let rel = path.strip_prefix(base).map_err(io_err)?;
                out.push(
                    rel.components()
                        .map(|c| c.as_os_str().to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("/"),
                );
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    if dir.is_dir() {
        walk(dir, dir, &mut out)?;
    }
    out.sort();
    Ok(out)
}

fn now(conn: &Connection) -> AppResult<String> {
    Ok(
        conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |r| {
            r.get(0)
        })?,
    )
}

pub fn log_event(conn: &Connection, kind: &str, detail: Value) -> AppResult<()> {
    conn.execute(
        "INSERT INTO data_event (kind, detail_json) VALUES (?1, ?2)",
        rusqlite::params![kind, detail.to_string()],
    )?;
    Ok(())
}

/// Creates a complete backup at `dest` (written to a temporary file and renamed).
pub fn create_backup(
    conn: &Connection,
    audio_dir: Option<&Path>,
    dest: &Path,
) -> AppResult<Manifest> {
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let work = tempfile::tempdir().map_err(io_err)?;
    let snapshot = work.path().join(DB_NAME);
    conn.execute("VACUUM INTO ?1", [snapshot.to_string_lossy().as_ref()])?;

    let tmp = tempfile::NamedTempFile::new_in(parent).map_err(io_err)?;
    let mut zip = ZipWriter::new(tmp.reopen().map_err(io_err)?);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut files = Vec::new();

    let mut add = |name: &str, src: &Path, compress: bool| -> AppResult<()> {
        let o = if compress {
            opts
        } else {
            opts.compression_method(CompressionMethod::Stored)
        };
        zip.start_file(name, o.large_file(true)).map_err(io_err)?;
        let mut f = File::open(src).map_err(io_err)?;
        let (sha256, bytes) = copy_hashed(&mut f, &mut zip).map_err(io_err)?;
        files.push(FileEntry {
            path: name.into(),
            sha256,
            bytes,
        });
        Ok(())
    };
    add(DB_NAME, &snapshot, true)?;
    if let Some(dir) = audio_dir {
        for rel in list_files(dir)? {
            // Audio is already compressed: store it as is.
            add(&format!("{AUDIO_PREFIX}{rel}"), &dir.join(&rel), false)?;
        }
    }
    let manifest = Manifest {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        app_version: env!("CARGO_PKG_VERSION").into(),
        schema_version: schema_version(conn)?,
        created_at: now(conn)?,
        files,
    };
    zip.start_file(MANIFEST_NAME, opts).map_err(io_err)?;
    zip.write_all(&serde_json::to_vec_pretty(&manifest)?)
        .map_err(io_err)?;
    zip.finish().map_err(io_err)?;
    tmp.persist(dest).map_err(|e| io_err(e.error))?;
    Ok(manifest)
}

fn open_archive(path: &Path) -> AppResult<ZipArchive<File>> {
    let file = File::open(path).map_err(io_err)?;
    ZipArchive::new(file).map_err(|_| invalid(bk::ManifestError::UnknownFormat.message()))
}

fn read_manifest(zip: &mut ZipArchive<File>) -> AppResult<Manifest> {
    let entry = zip
        .by_name(MANIFEST_NAME)
        .map_err(|_| invalid(bk::ManifestError::UnknownFormat.message()))?;
    let mut buf = Vec::new();
    entry
        .take(MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(io_err)?;
    if buf.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(invalid("El manifiesto de la copia es demasiado grande."));
    }
    serde_json::from_slice(&buf).map_err(|_| invalid(bk::ManifestError::UnknownFormat.message()))
}

/// Verifies the archive completely (manifest, names, sizes and SHA-256 of every file) without
/// touching any data. `app_schema` is the schema version this app understands.
pub fn inspect_backup(path: &Path, app_schema: i64) -> AppResult<Manifest> {
    let mut zip = open_archive(path)?;
    let manifest = read_manifest(&mut zip)?;
    bk::validate(&manifest, app_schema).map_err(|e| invalid(e.message()))?;
    // Nothing may be in the archive that the manifest does not list.
    for i in 0..zip.len() {
        let name = zip
            .by_index(i)
            .map_err(io_err)?
            .name()
            .map(|n| n.to_string())
            .unwrap_or_default();
        if name != MANIFEST_NAME && !manifest.files.iter().any(|f| f.path == name) {
            return Err(invalid(format!(
                "La copia contiene un archivo no declarado: {name}"
            )));
        }
    }
    for f in &manifest.files {
        let entry = zip
            .by_name(&f.path)
            .map_err(|_| invalid(format!("Falta el archivo {} en la copia.", f.path)))?;
        let (sha, bytes) =
            copy_hashed(&mut entry.take(f.bytes + 1), &mut io::sink()).map_err(io_err)?;
        if bytes != f.bytes || sha != f.sha256 {
            return Err(invalid(format!(
                "El archivo {} está dañado o ha sido modificado.",
                f.path
            )));
        }
    }
    Ok(manifest)
}

/// Extracts one verified entry to `out`, re-checking its hash while writing.
fn extract(zip: &mut ZipArchive<File>, entry: &FileEntry, out: &Path) -> AppResult<()> {
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent).map_err(io_err)?;
    }
    let src = zip.by_name(&entry.path).map_err(io_err)?;
    let mut dst = File::create(out).map_err(io_err)?;
    let (sha, bytes) = copy_hashed(&mut src.take(entry.bytes + 1), &mut dst).map_err(io_err)?;
    if bytes != entry.bytes || sha != entry.sha256 {
        return Err(invalid(format!("El archivo {} está dañado.", entry.path)));
    }
    dst.sync_all().map_err(io_err)
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreOutcome {
    pub manifest: Manifest,
    pub pre_restore_file: String,
    pub audio_files: usize,
}

/// Replaces the live database with the one in a verified backup (and the audio folder).
pub fn restore_backup(
    conn: &mut Connection,
    backup_path: &Path,
    audio_dir: Option<&Path>,
    pre_restore_path: &Path,
) -> AppResult<RestoreOutcome> {
    let manifest = inspect_backup(backup_path, schema_version(conn)?)?;
    let work = tempfile::tempdir().map_err(io_err)?;
    let mut zip = open_archive(backup_path)?;

    // 1. Everything is extracted and checked away from the live data.
    let db_entry = manifest
        .files
        .iter()
        .find(|f| f.path == DB_NAME)
        .ok_or_else(|| invalid("Falta la base de datos."))?;
    let db_tmp = work.path().join(DB_NAME);
    extract(&mut zip, db_entry, &db_tmp)?;
    let mut candidate = Connection::open(&db_tmp)?;
    let integrity: String = candidate.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if integrity != "ok" {
        return Err(invalid("La base de datos de la copia está dañada."));
    }
    // An older backup is upgraded on the copy, never on the live data.
    migrations::migrations().to_latest(&mut candidate)?;
    let fk_problems: i64 =
        candidate.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })?;
    if fk_problems > 0 {
        return Err(invalid(
            "La base de datos de la copia tiene referencias rotas.",
        ));
    }
    let audio_entries: Vec<&FileEntry> = manifest
        .files
        .iter()
        .filter(|f| f.path.starts_with(AUDIO_PREFIX))
        .collect();
    let audio_tmp = work.path().join("audio");
    for f in &audio_entries {
        extract(&mut zip, f, &work.path().join(&f.path))?;
    }

    // 2. A safety copy of what exists now.
    create_backup(conn, audio_dir, pre_restore_path)?;

    // 3. Atomic replacement of the database (one SQLite backup step for all pages).
    {
        let b = Backup::new(&candidate, conn)?;
        match b.step(-1)? {
            StepResult::Done => {}
            other => {
                return Err(AppError::Internal(format!(
                    "No se pudo completar la restauración: {other:?}"
                )))
            }
        }
    }
    knowledge_search::ensure_index(conn)?;

    // 4. Audio folder: the previous one is kept aside (it is also inside the pre-restore backup).
    if let Some(dir) = audio_dir {
        if dir.exists() {
            let stamp: String = now(conn)?.chars().filter(char::is_ascii_digit).collect();
            let aside = dir.with_file_name(format!("audio.replaced-{stamp}"));
            fs::rename(dir, aside).map_err(io_err)?;
        }
        if audio_tmp.exists() {
            fs::rename(&audio_tmp, dir).map_err(io_err)?;
        }
    }
    log_event(
        conn,
        "restore",
        json!({ "backupCreatedAt": manifest.created_at, "schemaVersion": manifest.schema_version, "audioFiles": audio_entries.len() }),
    )?;
    Ok(RestoreOutcome {
        manifest: manifest.clone(),
        pre_restore_file: pre_restore_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        audio_files: audio_entries.len(),
    })
}

/// Deletes the audio recordings (files). Returns how many files were removed.
pub fn delete_audio(conn: &Connection, audio_dir: &Path) -> AppResult<usize> {
    let files = list_files(audio_dir)?;
    for rel in &files {
        fs::remove_file(audio_dir.join(rel)).map_err(io_err)?;
    }
    if audio_dir.is_dir() {
        // Empty sub-folders can go; the root folder stays.
        for entry in fs::read_dir(audio_dir).map_err(io_err)?.flatten() {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
    log_event(conn, "audio_deleted", json!({ "files": files.len() }))?;
    Ok(files.len())
}

/// Deletes all learning data: the live database is replaced by a pristine, fully migrated one
/// (append-only triggers forbid row-by-row deletes) and the audio files are removed. Only a
/// content-free event remains. `safety_copy` (if given) is written first.
pub fn reset_all(
    conn: &mut Connection,
    audio_dir: Option<&Path>,
    safety_copy: Option<&Path>,
) -> AppResult<()> {
    if let Some(p) = safety_copy {
        create_backup(conn, audio_dir, p)?;
    }
    let mut fresh = Connection::open_in_memory()?;
    migrations::migrations().to_latest(&mut fresh)?;
    {
        let b = Backup::new(&fresh, conn)?;
        match b.step(-1)? {
            StepResult::Done => {}
            other => {
                return Err(AppError::Internal(format!(
                    "No se pudo borrar los datos: {other:?}"
                )))
            }
        }
    }
    knowledge_search::ensure_index(conn)?;
    let removed_audio = match audio_dir {
        Some(dir) if dir.is_dir() => {
            let files = list_files(dir)?;
            fs::remove_dir_all(dir).map_err(io_err)?;
            files.len()
        }
        _ => 0,
    };
    log_event(
        conn,
        "data_reset",
        json!({ "audioFiles": removed_audio, "safetyCopy": safety_copy.is_some() }),
    )?;
    Ok(())
}

pub fn default_backup_name(conn: &Connection) -> AppResult<String> {
    let stamp: String = now(conn)?
        .chars()
        .filter(char::is_ascii_digit)
        .take(12)
        .collect();
    Ok(format!("learn-os-{stamp}.{}", bk::EXTENSION))
}

pub fn path_in(dir: &Path, name: &str) -> PathBuf {
    dir.join(name)
}

#[cfg(test)]
#[path = "backup_tests.rs"]
mod tests;
