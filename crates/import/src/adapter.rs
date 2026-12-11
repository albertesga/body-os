//! The format adapter interface and the registry. Adding a format = one new adapter and
//! one line in `adapters()`; the import flow does not change.

use std::io::Read;
use std::sync::atomic::AtomicBool;

use crate::error::ImportError;
use crate::model::{ColumnInfo, Mapping, Sink};

pub struct ReadOptions<'a> {
    /// Offset (minutes east of UTC) of the user's zone: for values without a zone and to
    /// assign a local day to absolute times (GPX, TCX, FIT).
    pub default_offset_min: i32,
    pub mapping: Option<&'a Mapping>,
    pub cancel: &'a AtomicBool,
    /// Base name only; used as a fallback for the source name.
    pub file_name: &'a str,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ReadSummary {
    /// Device or app that produced the file, when the file says so.
    pub source_name: Option<String>,
    /// Columns (tabular formats).
    pub columns: Option<Vec<ColumnInfo>>,
    /// A tabular file was read without a usable mapping: nothing was emitted.
    pub needs_mapping: bool,
    /// Mapping guessed from the headers, to be shown to the user and editable.
    pub suggested: Option<Mapping>,
    /// Records of types this app does not import (counted, never an error).
    pub ignored: u64,
}

pub trait FormatAdapter: Sync {
    /// Stable id, also stored in the batch (`csv`, `json`, `gpx`, `tcx`, `fit`).
    fn id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    /// Largest file this adapter reads.
    fn max_bytes(&self) -> u64;
    /// 0 = not this format; higher = surer. Looks only at the first bytes and the name.
    fn sniff(&self, head: &[u8], file_name: &str) -> u8;
    fn read(
        &self,
        src: &mut dyn Read,
        opts: &ReadOptions<'_>,
        sink: &mut dyn Sink,
    ) -> Result<ReadSummary, ImportError>;
    /// Adapters that need to seek (zip) return true: the whole file is read once to hash it
    /// and `read_seekable` then gets the source rewound to the start.
    fn hashes_first(&self) -> bool {
        false
    }
    fn read_seekable(
        &self,
        src: &mut dyn ReadSeek,
        opts: &ReadOptions<'_>,
        sink: &mut dyn Sink,
    ) -> Result<ReadSummary, ImportError> {
        self.read(src, opts, sink)
    }
}

pub trait ReadSeek: Read + std::io::Seek {}
impl<T: Read + std::io::Seek + ?Sized> ReadSeek for T {}

static CSV: crate::csv_fmt::CsvAdapter = crate::csv_fmt::CsvAdapter;
static JSON: crate::json_fmt::JsonAdapter = crate::json_fmt::JsonAdapter;
static GPX: crate::gpx::GpxAdapter = crate::gpx::GpxAdapter;
static TCX: crate::tcx::TcxAdapter = crate::tcx::TcxAdapter;
static FIT: crate::fit_fmt::FitAdapter = crate::fit_fmt::FitAdapter;
static APPLE: crate::apple::AppleHealthAdapter = crate::apple::AppleHealthAdapter;

pub fn adapters() -> [&'static dyn FormatAdapter; 6] {
    [&CSV, &JSON, &GPX, &TCX, &FIT, &APPLE]
}

/// Picks the adapter by content first and by extension second.
pub fn detect(head: &[u8], file_name: &str) -> Option<&'static dyn FormatAdapter> {
    adapters()
        .into_iter()
        .map(|a| (a.sniff(head, file_name), a))
        .filter(|(s, _)| *s > 0)
        .max_by_key(|(s, _)| *s)
        .map(|(_, a)| a)
}

pub(crate) fn extension(file_name: &str) -> String {
    file_name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// The text of the first ~512 bytes without BOM and leading spaces, lowercased.
pub(crate) fn head_text(head: &[u8]) -> String {
    let h = head.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(head);
    String::from_utf8_lossy(&h[..h.len().min(512)])
        .trim_start()
        .to_ascii_lowercase()
}
