//! Body OS file import: streaming parsers and format adapters. No Tauri, no SQL and no
//! network: it only reads bytes from a `Read` and emits normalized records.
//!
//! Imported data is a copy of what another device or service exported. Every record keeps
//! the original value and unit next to the value normalized to SI, and carries its source
//! name. Nothing here touches manually entered data.

pub mod adapter;
pub mod apple;
pub mod csv_fmt;
pub mod error;
pub mod fit_fmt;
pub mod gpx;
pub mod json_fmt;
pub mod model;
pub mod prepare;
pub mod sleep;
pub mod table;
pub mod tcx;
pub mod timestamps;
pub mod units;
mod xmlutil;

pub use adapter::{adapters, detect, FormatAdapter, ReadOptions};
pub use error::ImportError;
pub use model::*;
pub use prepare::{
    activity_key, analyze, daily_key, sample_key, sleep_key, DailyAgg, Prepared, PreviewRow,
};

/// Product limits (not scientific ones): what the app is willing to read in one file.
pub mod limits {
    pub const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
    pub const MAX_CSV_BYTES: u64 = 256 * 1024 * 1024;
    pub const MAX_JSON_BYTES: u64 = 32 * 1024 * 1024;
    pub const MAX_FIT_BYTES: u64 = 16 * 1024 * 1024;
    pub const MAX_XML_BYTES: u64 = 256 * 1024 * 1024;
    /// Uncompressed size of the XML inside an Apple Health export (what is really read).
    pub const MAX_APPLE_XML_BYTES: u64 = 4 * 1024 * 1024 * 1024;
    /// Sleep intervals kept in memory before folding them into nights.
    pub const MAX_SLEEP_INTERVALS: usize = 2_000_000;
    /// Records read from one file (dense samples included).
    pub const MAX_RECORDS: u64 = 100_000_000;
    /// Rows that would be stored from one file (sparse samples, daily aggregates, activities).
    pub const MAX_STORED_ROWS: usize = 500_000;
    pub const MAX_XML_DEPTH: usize = 64;
    pub const MAX_TEXT: usize = 1_000;
    /// One XML node (text, tag) may not be larger than this.
    pub const MAX_XML_NODE: usize = 1 << 20;
}
