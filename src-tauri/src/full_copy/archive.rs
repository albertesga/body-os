//! The file of a copy of everything: a ZIP with `manifest.json` (size and SHA-256 of each file),
//! the database of Cuerpo, the copies of Comida and Aprender as their engines make them, and the
//! photos and videos of the attempts. Only the names this app writes are read, and none of them
//! decides where anything is saved.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use body_os_domain::goals::media::{
    is_stored_name, sniff, MediaType, MAX_VIDEO_BYTES, SNIFF_BYTES,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;
use ts_rs::TS;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::AppError;
use crate::files::invalid;

pub(crate) const EXTENSION: &str = "planosbackup";
const FORMAT: &str = "plan-os.backup";
const FORMAT_VERSION: u32 = 1;
const MANIFEST: &str = "manifest.json";
const MEDIA: &str = "media/";
/// How the name of a copy that is not complete yet starts.
const UNFINISHED: &str = ".plan-os-";
const MAX_MANIFEST_BYTES: u64 = 8 * 1024 * 1024;
/// What each database can take. Years of data do not reach 100 MB: this only stops a file that
/// is not what it says.
const MAX_PART_BYTES: u64 = 2 * 1024 * 1024 * 1024;

const NEWER: &str =
    "La copia es de una versión más nueva de Plan OS. Actualiza la app para restaurarla.";

/// What has a database of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CopyPart {
    /// Cuerpo and the week.
    Body,
    Food,
    Learn,
}

impl CopyPart {
    pub(super) const ALL: [Self; 3] = [Self::Body, Self::Food, Self::Learn];

    /// Its name inside the file.
    pub(super) fn entry(self) -> &'static str {
        match self {
            Self::Body => "body.sqlite",
            Self::Food => "comida.foodbackup",
            Self::Learn => "aprender.learnosbackup",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    name: String,
    sha256: String,
    bytes: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    format: String,
    format_version: u32,
    app_version: String,
    /// ISO 8601 in UTC.
    created_at: String,
    files: Vec<Entry>,
}

fn not_a_copy() -> AppError {
    invalid("El archivo no es una copia de Plan OS.")
}

fn damaged() -> AppError {
    invalid("La copia está dañada o la ha cambiado otro programa.")
}

pub(super) fn newer() -> AppError {
    invalid(NEWER)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Copies `r` to `w` and returns its SHA-256 and its size.
fn copy_hashed(r: &mut impl Read, w: &mut impl Write) -> io::Result<(String, u64)> {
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

/// Photos and videos of the attempts: only the files this app names.
pub(super) fn media_files(dir: &Path) -> Vec<(String, u64)> {
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.metadata().ok()?.len())))
        .filter(|(name, _)| is_stored_name(name))
        .collect();
    all.sort();
    all
}

/// Removes what an interruption while a copy was being written left in the folder of the app.
pub(super) fn clean(dir: &Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let ours = e
            .file_name()
            .to_str()
            .is_some_and(|n| n.starts_with(UNFINISHED));
        if ours && e.file_type().is_ok_and(|t| t.is_file()) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Writes a copy: aside, and with its name only when it is complete.
pub(super) fn write(
    dest: &Path,
    parts: &[(CopyPart, PathBuf)],
    media: Option<&Path>,
    created_at: &str,
) -> io::Result<()> {
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let tmp = tempfile::Builder::new()
        .prefix(UNFINISHED)
        .tempfile_in(parent)?;
    let mut zip = ZipWriter::new(tmp.reopen()?);
    let mut files = Vec::new();
    let mut add = |name: String, from: &Path, how: CompressionMethod| -> io::Result<()> {
        let opts = SimpleFileOptions::default()
            .compression_method(how)
            .large_file(true);
        let mut file = File::open(from)?;
        zip.start_file(name.as_str(), opts)?;
        let (sha256, bytes) = copy_hashed(&mut file, &mut zip)?;
        files.push(Entry {
            name,
            sha256,
            bytes,
        });
        Ok(())
    };
    for (part, from) in parts {
        // The other two are already compressed.
        let how = match part {
            CopyPart::Body => CompressionMethod::Deflated,
            _ => CompressionMethod::Stored,
        };
        add(part.entry().into(), from, how)?;
    }
    if let Some(dir) = media {
        for (name, _) in media_files(dir) {
            add(
                format!("{MEDIA}{name}"),
                &dir.join(&name),
                CompressionMethod::Stored,
            )?;
        }
    }
    let manifest = Manifest {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        app_version: env!("CARGO_PKG_VERSION").into(),
        created_at: created_at.into(),
        files,
    };
    zip.start_file(
        MANIFEST,
        SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
    )?;
    zip.write_all(&serde_json::to_vec_pretty(&manifest)?)?;
    zip.finish()?.sync_all()?;
    tmp.persist(dest).map_err(|e| e.error)?;
    Ok(())
}

/// A copy whose list of files is one this app could have written.
#[derive(Debug)]
pub(super) struct Archive {
    zip: ZipArchive<File>,
    manifest: Manifest,
}

impl Archive {
    pub(super) fn open(path: &Path) -> Result<Self, AppError> {
        // A pipe or a folder with that name never ends or has nothing to read.
        if !path.is_file() {
            return Err(invalid("No se ha podido leer el archivo."));
        }
        let file = File::open(path).map_err(|_| invalid("No se ha podido leer el archivo."))?;
        let mut zip = ZipArchive::new(file).map_err(|_| not_a_copy())?;
        // Many names for the same bytes: a small file that would fill the disk when unpacked.
        if zip.has_overlapping_files().unwrap_or(true) {
            return Err(not_a_copy());
        }
        let mut text = Vec::new();
        zip.by_name(MANIFEST)
            .map_err(|_| not_a_copy())?
            .take(MAX_MANIFEST_BYTES)
            .read_to_end(&mut text)
            .map_err(|_| damaged())?;
        let manifest: Manifest = serde_json::from_slice(&text).map_err(|_| not_a_copy())?;
        if manifest.format != FORMAT {
            return Err(not_a_copy());
        }
        if manifest.format_version > FORMAT_VERSION {
            return Err(newer());
        }
        // It is shown to the user.
        if OffsetDateTime::parse(&manifest.created_at, &Rfc3339).is_err() {
            return Err(not_a_copy());
        }
        let names: BTreeSet<&str> = manifest.files.iter().map(|f| f.name.as_str()).collect();
        let known = manifest.files.iter().all(|f| match media_name(&f.name) {
            Some(_) => f.bytes <= MAX_VIDEO_BYTES,
            None => CopyPart::ALL.iter().any(|p| p.entry() == f.name) && f.bytes <= MAX_PART_BYTES,
        });
        // Nothing twice, and nothing that the list does not say.
        if !known || names.len() != manifest.files.len() || zip.len() != names.len() + 1 {
            return Err(not_a_copy());
        }
        let a = Self { zip, manifest };
        if a.parts().is_empty() {
            return Err(not_a_copy());
        }
        Ok(a)
    }

    pub(super) fn created_at(&self) -> &str {
        &self.manifest.created_at
    }

    pub(super) fn parts(&self) -> Vec<CopyPart> {
        CopyPart::ALL
            .into_iter()
            .filter(|p| self.manifest.files.iter().any(|f| f.name == p.entry()))
            .collect()
    }

    /// Names and sizes of the photos and videos.
    pub(super) fn media(&self) -> Vec<(String, u64)> {
        self.manifest
            .files
            .iter()
            .filter_map(|f| Some((media_name(&f.name)?.to_string(), f.bytes)))
            .collect()
    }

    pub(super) fn extract_part(&mut self, part: CopyPart, to: &Path) -> Result<(), AppError> {
        let mut out = File::create(to).map_err(no_room)?;
        self.extract(part.entry(), &mut out)
    }

    /// Checks a photo or a video while it is written. `false` if it is not what its name says:
    /// that one is left out, and the attempt says that it is not available.
    pub(super) fn extract_media(&mut self, name: &str, w: impl Write) -> Result<bool, AppError> {
        let mut out = Head {
            w,
            head: Vec::new(),
        };
        self.extract(&format!("{MEDIA}{name}"), &mut out)?;
        let found = sniff(&out.head).map(MediaType::extension);
        Ok(found.is_some_and(|ext| name.ends_with(ext)))
    }

    fn extract(&mut self, name: &str, w: &mut impl Write) -> Result<(), AppError> {
        let entry = self
            .manifest
            .files
            .iter()
            .find(|f| f.name == name)
            .ok_or_else(not_a_copy)?;
        let from = self.zip.by_name(name).map_err(|_| not_a_copy())?;
        // The same, by compressing them.
        if name != CopyPart::Body.entry() && from.compression() != CompressionMethod::Stored {
            return Err(not_a_copy());
        }
        let mut out = Checked { w, failed: false };
        let copied = copy_hashed(&mut from.take(entry.bytes.saturating_add(1)), &mut out);
        match copied {
            Ok((sha, bytes)) if bytes == entry.bytes && sha == entry.sha256 => Ok(()),
            Err(e) if out.failed => Err(no_room(e)),
            _ => Err(damaged()),
        }
    }
}

fn media_name(entry: &str) -> Option<&str> {
    entry.strip_prefix(MEDIA).filter(|n| is_stored_name(n))
}

pub(super) fn no_room(e: impl std::fmt::Display) -> AppError {
    eprintln!("[plan-os] copy: {e}");
    invalid("No se ha podido escribir en el disco. Comprueba que hay sitio y vuelve a intentarlo; no se ha cambiado nada.")
}

/// Tells a disk that cannot be written from a copy that cannot be read.
struct Checked<'a, W> {
    w: &'a mut W,
    failed: bool,
}

impl<W: Write> Write for Checked<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.w.write(buf).inspect_err(|_| self.failed = true)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.w.flush()
    }
}

/// Keeps the first bytes, which say what the file is.
struct Head<W> {
    w: W,
    head: Vec<u8>,
}

impl<W: Write> Write for Head<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.w.write(buf)?;
        let missing = SNIFF_BYTES.saturating_sub(self.head.len()).min(n);
        self.head.extend_from_slice(&buf[..missing]);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.w.flush()
    }
}
