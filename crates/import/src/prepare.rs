//! From a reader to the set of rows that would be stored: counts, daily aggregates for
//! dense kinds, rejections by reason, preview and the file's SHA-256. The result is bounded
//! (`MAX_STORED_ROWS`), so the app keeps it in memory between "analyze" and "confirm"
//! without reading the file again.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::adapter::{detect, FormatAdapter, ReadOptions};
use crate::error::ImportError;
use crate::limits::{MAX_FILE_BYTES, MAX_RECORDS, MAX_SLEEP_INTERVALS, MAX_STORED_ROWS};
use crate::model::*;

pub const PREVIEW_ROWS: usize = 20;
const MAX_FIRST_AT: usize = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct DailyAgg {
    pub kind: Kind,
    pub local_day: String,
    pub source_name: String,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub n: u64,
    pub raw_unit: String,
}

impl DailyAgg {
    /// Value used for comparing duplicates and for series: mean for heart rate, sum for
    /// cumulative kinds.
    pub fn value(&self) -> f64 {
        if self.kind == Kind::HeartRate {
            self.sum / self.n as f64
        } else {
            self.sum
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewRow {
    pub kind: DataKind,
    pub when_utc: String,
    pub value: String,
    pub source_name: String,
}

#[derive(Debug, Clone)]
pub struct Prepared {
    pub adapter_id: &'static str,
    pub adapter_label: &'static str,
    pub sha256: String,
    pub size: u64,
    pub source_name: String,
    pub columns: Option<Vec<ColumnInfo>>,
    pub needs_mapping: bool,
    pub mapping_suggested: bool,
    pub mapping: Option<Mapping>,
    pub records_read: u64,
    /// Sparse measurements, one row per record.
    pub samples: Vec<SampleIn>,
    pub daily: Vec<DailyAgg>,
    pub activities: Vec<ActivityIn>,
    /// Sleep folded into nights (one row per night and source).
    pub sleep: Vec<SleepNight>,
    /// Records of types this app does not import.
    pub ignored: u64,
    /// Raw records folded into daily aggregates, per kind.
    pub folded: BTreeMap<Kind, u64>,
    pub rejects: Vec<RejectCount>,
    pub first_utc: Option<String>,
    pub last_utc: Option<String>,
    pub preview: Vec<PreviewRow>,
}

impl Prepared {
    pub fn stored_rows(&self) -> usize {
        self.samples.len() + self.daily.len() + self.activities.len() + self.sleep.len()
    }

    /// Rows that would be stored for each kind.
    pub fn rows_by_kind(&self) -> BTreeMap<DataKind, u64> {
        let mut m = BTreeMap::new();
        for s in &self.samples {
            *m.entry(DataKind::of(s.kind)).or_insert(0) += 1;
        }
        for d in &self.daily {
            *m.entry(DataKind::of(d.kind)).or_insert(0) += 1;
        }
        if !self.activities.is_empty() {
            m.insert(DataKind::Activity, self.activities.len() as u64);
        }
        if !self.sleep.is_empty() {
            m.insert(DataKind::Sleep, self.sleep.len() as u64);
        }
        m
    }
}

struct Collector<'a> {
    p: Prepared,
    agg: BTreeMap<(Kind, String, String), DailyAgg>,
    sleep_raw: Vec<SleepIn>,
    cancel: &'a AtomicBool,
}

fn fmt_value(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl Collector<'_> {
    fn note_time(&mut self, t: &str) {
        if self.p.first_utc.as_deref().is_none_or(|f| t < f) {
            self.p.first_utc = Some(t.to_string());
        }
        if self.p.last_utc.as_deref().is_none_or(|l| t > l) {
            self.p.last_utc = Some(t.to_string());
        }
    }

    fn preview(&mut self, row: PreviewRow) {
        if self.p.preview.len() < PREVIEW_ROWS {
            self.p.preview.push(row);
        }
    }

    fn reject(&mut self, reason: RejectReason, at: u64) {
        let rc = match self.p.rejects.iter_mut().find(|r| r.reason == reason) {
            Some(r) => r,
            None => {
                self.p.rejects.push(RejectCount {
                    reason,
                    count: 0,
                    first_at: vec![],
                });
                self.p.rejects.last_mut().expect("just pushed")
            }
        };
        rc.count += 1;
        if rc.first_at.len() < MAX_FIRST_AT && at > 0 {
            rc.first_at.push(at);
        }
    }
}

impl Sink for Collector<'_> {
    fn push(&mut self, item: Item) -> Result<(), ImportError> {
        match item {
            Item::Rejected { reason, at } => {
                self.reject(reason, at);
                Ok(())
            }
            Item::Record(r) => {
                self.p.records_read += 1;
                if self.p.records_read > MAX_RECORDS {
                    return Err(ImportError::TooManyRecords { max: MAX_RECORDS });
                }
                if self.p.records_read.is_multiple_of(16_384) && self.cancel.load(Ordering::Relaxed)
                {
                    return Err(ImportError::Cancelled);
                }
                match r {
                    Record::Sample(s) => {
                        self.note_time(&s.start_utc);
                        self.preview(PreviewRow {
                            kind: DataKind::of(s.kind),
                            when_utc: s.start_utc.clone(),
                            value: format!("{} {}", s.raw_value, s.raw_unit),
                            source_name: s.source_name.clone(),
                        });
                        if s.kind.is_dense() {
                            *self.p.folded.entry(s.kind).or_insert(0) += 1;
                            let key = (s.kind, s.local_day.clone(), s.source_name.clone());
                            let e = self.agg.entry(key).or_insert_with(|| DailyAgg {
                                kind: s.kind,
                                local_day: s.local_day.clone(),
                                source_name: s.source_name.clone(),
                                sum: 0.0,
                                min: f64::INFINITY,
                                max: f64::NEG_INFINITY,
                                n: 0,
                                raw_unit: s.raw_unit.clone(),
                            });
                            e.sum += s.value_si;
                            e.min = e.min.min(s.value_si);
                            e.max = e.max.max(s.value_si);
                            e.n += 1;
                        } else {
                            self.p.samples.push(s);
                        }
                    }
                    Record::Sleep(s) => {
                        if self.sleep_raw.len() >= MAX_SLEEP_INTERVALS {
                            return Err(ImportError::TooManyRows {
                                max: MAX_SLEEP_INTERVALS as u64,
                            });
                        }
                        if let Some(t) = crate::timestamps::from_unix(s.start, 0) {
                            self.note_time(&t.utc);
                        }
                        self.sleep_raw.push(s);
                    }
                    Record::Activity(a) => {
                        self.note_time(&a.start_utc);
                        self.preview(PreviewRow {
                            kind: DataKind::Activity,
                            when_utc: a.start_utc.clone(),
                            value: format!("{} · {} min", a.sport, fmt_value(a.duration_s / 60.0)),
                            source_name: a.source_name.clone(),
                        });
                        self.p.activities.push(a);
                    }
                }
                if self.p.samples.len() + self.agg.len() + self.p.activities.len() > MAX_STORED_ROWS
                {
                    return Err(ImportError::TooManyRows {
                        max: MAX_STORED_ROWS as u64,
                    });
                }
                Ok(())
            }
        }
    }
}

/// Reader that hashes, counts bytes, enforces the size limit and honours cancellation.
struct Guarded<'a, R: Read> {
    inner: R,
    hasher: Sha256,
    bytes: u64,
    limit: u64,
    cancel: &'a AtomicBool,
    fail: &'a Cell<Option<ImportError>>,
}

impl<R: Read> Read for Guarded<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            self.fail.set(Some(ImportError::Cancelled));
            return Err(io::Error::other("cancelled"));
        }
        let n = self.inner.read(buf)?;
        self.bytes += n as u64;
        if self.bytes > self.limit {
            self.fail.set(Some(ImportError::TooLarge {
                limit_mib: self.limit / (1024 * 1024),
            }));
            return Err(io::Error::other("too large"));
        }
        self.hasher.update(&buf[..n]);
        Ok(n)
    }
}

/// Reads the whole source once with the adapter that matches it.
///
/// `head` is the first bytes of the file (for detection); `src` yields the whole file again
/// from the start. The cancel flag is honoured by the reader and by the adapters.
pub fn analyze<R: Read + Seek>(
    head: &[u8],
    file_name: &str,
    src: R,
    default_offset_min: i32,
    mapping: Option<&Mapping>,
    cancel: &AtomicBool,
) -> Result<Prepared, ImportError> {
    let adapter = detect(head, file_name).ok_or(ImportError::UnsupportedFormat)?;
    run(adapter, src, file_name, default_offset_min, mapping, cancel)
}

fn run<R: Read + Seek>(
    adapter: &'static dyn FormatAdapter,
    src: R,
    file_name: &str,
    default_offset_min: i32,
    mapping: Option<&Mapping>,
    cancel: &AtomicBool,
) -> Result<Prepared, ImportError> {
    let fail = Cell::new(None);
    let limit = adapter.max_bytes().min(MAX_FILE_BYTES);
    let mut guarded = Guarded {
        inner: src,
        hasher: Sha256::new(),
        bytes: 0,
        limit,
        cancel,
        fail: &fail,
    };
    let opts = ReadOptions {
        default_offset_min,
        mapping,
        cancel,
        file_name,
    };
    let mut col = Collector {
        p: Prepared {
            adapter_id: adapter.id(),
            adapter_label: adapter.label(),
            sha256: String::new(),
            size: 0,
            source_name: String::new(),
            columns: None,
            needs_mapping: false,
            mapping_suggested: false,
            mapping: mapping.cloned(),
            records_read: 0,
            samples: vec![],
            daily: vec![],
            activities: vec![],
            sleep: vec![],
            ignored: 0,
            folded: BTreeMap::new(),
            rejects: vec![],
            first_utc: None,
            last_utc: None,
            preview: vec![],
        },
        agg: BTreeMap::new(),
        sleep_raw: Vec::new(),
        cancel,
    };
    let mut res = if adapter.hashes_first() {
        // Hash and size-check the whole file first, then rewind for the adapter.
        let mut buf = [0u8; 64 * 1024];
        let drained = loop {
            match guarded.read(&mut buf) {
                Ok(0) => break true,
                Ok(_) => {}
                Err(_) => break false,
            }
        };
        if !drained || guarded.inner.seek(SeekFrom::Start(0)).is_err() {
            Err(ImportError::Io)
        } else {
            adapter.read_seekable(&mut guarded.inner, &opts, &mut col)
        }
    } else {
        adapter.read(&mut guarded, &opts, &mut col)
    };
    // Drain what the adapter did not read so the hash covers the whole file.
    if res.is_ok() && !adapter.hashes_first() {
        let mut sink = [0u8; 64 * 1024];
        loop {
            match guarded.read(&mut sink) {
                Ok(0) => break,
                Ok(_) => {}
                Err(_) => {
                    res = Err(ImportError::Io);
                    break;
                }
            }
        }
    }
    if let Some(e) = fail.take() {
        return Err(e);
    }
    let summary = res?;
    // Tabular file read without a mapping: retry with the suggestion, if any.
    if summary.needs_mapping && mapping.is_none() {
        if let Some(sug) = summary.suggested.clone() {
            // The first read consumed `src`; the caller re-opens the file for the retry.
            let mut p = col.p;
            p.columns = summary.columns;
            p.needs_mapping = true;
            p.mapping = Some(sug);
            p.mapping_suggested = true;
            p.size = guarded.bytes;
            p.sha256 = hex(guarded.hasher.finalize().as_slice());
            return Ok(p);
        }
    }
    let mut p = col.p;
    p.columns = summary.columns;
    p.needs_mapping = summary.needs_mapping;
    p.source_name = summary
        .source_name
        .unwrap_or_else(|| adapter.label().to_string());
    p.size = guarded.bytes;
    p.sha256 = hex(guarded.hasher.finalize().as_slice());
    p.daily = col.agg.into_values().collect();
    p.ignored = summary.ignored;
    p.sleep = crate::sleep::build_nights(col.sleep_raw);
    for n in &p.sleep {
        if p.preview.len() >= PREVIEW_ROWS {
            break;
        }
        p.preview.push(PreviewRow {
            kind: DataKind::Sleep,
            when_utc: format!("{}T00:00:00Z", n.local_day),
            value: format!(
                "{} dormido · {} en cama",
                fmt_hm(n.asleep_s),
                fmt_hm(n.in_bed_s)
            ),
            source_name: n.source_name.clone(),
        });
    }
    if p.stored_rows() > MAX_STORED_ROWS {
        return Err(ImportError::TooManyRows {
            max: MAX_STORED_ROWS as u64,
        });
    }
    Ok(p)
}

/// `7 h 05 min`.
pub fn fmt_hm(s: i64) -> String {
    let m = s / 60;
    format!("{} h {:02} min", m / 60, m % 60)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn key_hash(s: &str) -> String {
    hex(Sha256::digest(s.as_bytes()).as_slice())
}

/// Natural keys decide what counts as the same record. They never include the value:
/// the same key with another value is a conflict, not a new row.
pub fn sample_key(s: &SampleIn) -> String {
    key_hash(&format!(
        "s|{}|{}|{}|{}",
        s.kind.as_str(),
        s.hrv_method.map(HrvMethod::as_str).unwrap_or(""),
        s.start_utc,
        s.source_name
    ))
}

pub fn daily_key(d: &DailyAgg) -> String {
    key_hash(&format!(
        "d|{}|{}|{}",
        d.kind.as_str(),
        d.local_day,
        d.source_name
    ))
}

pub fn sleep_key(n: &SleepNight) -> String {
    key_hash(&format!("sl|{}|{}", n.local_day, n.source_name))
}

pub fn activity_key(a: &ActivityIn) -> String {
    key_hash(&format!("a|{}|{}|{}", a.sport, a.start_utc, a.source_name))
}
