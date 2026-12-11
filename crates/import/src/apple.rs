//! Apple Health export adapter: `export.zip` or `export.xml`.
//!
//! Apple publishes no schema for this file, so the structure is taken from community
//! documentation (see the change's `research.md`, marked P/NV) and must be checked against a
//! real export. Nothing is extracted to disk and the names of zip entries are never used as
//! paths. The entry is chosen by content (root element `HealthData`), not by name, because
//! the name varies. The size that counts is what is really decompressed.

use std::cell::Cell;
use std::io::{self, BufReader, Read, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::adapter::{extension, head_text, FormatAdapter, ReadOptions, ReadSeek, ReadSummary};
use crate::error::ImportError;
use crate::json_fmt::clean_sport;
use crate::limits::{MAX_APPLE_XML_BYTES, MAX_FILE_BYTES};
use crate::model::*;
use crate::timestamps::{parse_timestamp, unix_of};
use crate::units::{plausible, to_si};
use crate::xmlutil::{Ev, XmlEvents};

pub struct AppleHealthAdapter;

const SOURCE_FALLBACK: &str = "Apple Health";
const ZIP_MAGIC: &[u8; 4] = b"PK\x03\x04";

/// Record types that are imported, with the kind they become.
fn record_kind(t: &str) -> Option<Kind> {
    Some(match t {
        "HKQuantityTypeIdentifierRestingHeartRate" => Kind::RestingHeartRate,
        "HKQuantityTypeIdentifierVO2Max" => Kind::Vo2maxEstimate,
        "HKQuantityTypeIdentifierHeartRateVariabilitySDNN" => Kind::Hrv,
        "HKQuantityTypeIdentifierBodyMass" => Kind::BodyMass,
        "HKQuantityTypeIdentifierHeartRate" => Kind::HeartRate,
        "HKQuantityTypeIdentifierStepCount" => Kind::Steps,
        "HKQuantityTypeIdentifierDistanceWalkingRunning" => Kind::DistanceWalkRun,
        "HKQuantityTypeIdentifierActiveEnergyBurned" => Kind::ActiveEnergy,
        "HKQuantityTypeIdentifierAppleExerciseTime" => Kind::ExerciseTime,
        _ => return None,
    })
}

const SLEEP_TYPE: &str = "HKCategoryTypeIdentifierSleepAnalysis";

fn sleep_category(v: &str) -> Option<SleepCategory> {
    Some(match v.strip_prefix("HKCategoryValueSleepAnalysis")? {
        "InBed" => SleepCategory::InBed,
        "Awake" => SleepCategory::Awake,
        "AsleepCore" => SleepCategory::Core,
        "AsleepDeep" => SleepCategory::Deep,
        "AsleepREM" => SleepCategory::Rem,
        // `Asleep` is deprecated by Apple: asleep without a known stage.
        "AsleepUnspecified" | "Asleep" => SleepCategory::Unspecified,
        _ => return None,
    })
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

fn source_of(attrs: &[(String, String)]) -> String {
    attr(attrs, "sourceName")
        .map(|s| s.trim().chars().take(120).collect::<String>())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| SOURCE_FALLBACK.to_string())
}

/// Counts what is really read, stops at the limit and honours cancellation. The error that
/// explains the stop is left in `fail` because an `io::Error` cannot carry it.
struct Limited<'a, R: Read> {
    inner: R,
    n: u64,
    limit: u64,
    cancel: &'a AtomicBool,
    fail: &'a Cell<Option<ImportError>>,
}

impl<R: Read> Read for Limited<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            self.fail.set(Some(ImportError::Cancelled));
            return Err(io::Error::other("cancelled"));
        }
        let k = self.inner.read(buf)?;
        self.n += k as u64;
        if self.n > self.limit {
            self.fail.set(Some(ImportError::TooLarge {
                limit_mib: self.limit / (1024 * 1024),
            }));
            return Err(io::Error::other("too large"));
        }
        Ok(k)
    }
}

fn is_health_head(head: &[u8]) -> bool {
    let t = head_text(head);
    t.contains("<healthdata") || t.contains("<!doctype healthdata")
}

impl FormatAdapter for AppleHealthAdapter {
    fn id(&self) -> &'static str {
        "apple_health_export"
    }
    fn label(&self) -> &'static str {
        "Apple Health (exportación)"
    }
    fn max_bytes(&self) -> u64 {
        MAX_FILE_BYTES
    }
    fn sniff(&self, head: &[u8], file_name: &str) -> u8 {
        if head.starts_with(ZIP_MAGIC) {
            // Any zip may be it; the entry is checked when reading.
            return match extension(file_name).as_str() {
                "zip" => 60,
                _ => 30,
            };
        }
        if is_health_head(head) {
            90
        } else {
            0
        }
    }

    fn hashes_first(&self) -> bool {
        true
    }

    /// Plain XML (an `export.xml` that was already extracted).
    fn read(
        &self,
        src: &mut dyn Read,
        opts: &ReadOptions<'_>,
        sink: &mut dyn Sink,
    ) -> Result<ReadSummary, ImportError> {
        let fail = Cell::new(None);
        let lim = Limited {
            inner: src,
            n: 0,
            limit: MAX_APPLE_XML_BYTES,
            cancel: opts.cancel,
            fail: &fail,
        };
        let r = parse_health_xml(lim, opts, sink);
        match fail.take() {
            Some(e) => Err(e),
            None => r,
        }
    }

    fn read_seekable(
        &self,
        src: &mut dyn ReadSeek,
        opts: &ReadOptions<'_>,
        sink: &mut dyn Sink,
    ) -> Result<ReadSummary, ImportError> {
        let mut magic = [0u8; 4];
        let n = read_up_to(src, &mut magic)?;
        src.seek(SeekFrom::Start(0)).map_err(|_| ImportError::Io)?;
        if n < 4 || &magic != ZIP_MAGIC {
            return self.read(src, opts, sink);
        }
        let mut zip = zip::ZipArchive::new(&mut *src).map_err(|_| ImportError::CorruptFile)?;
        let idx = pick_entry(&mut zip)?;
        let entry = zip.by_index(idx).map_err(|e| match e {
            zip::result::ZipError::UnsupportedArchive(_) => ImportError::UnsupportedFormat,
            _ => ImportError::CorruptFile,
        })?;
        // The declared size is only a first check; what counts is what is decompressed.
        if entry.size() > MAX_APPLE_XML_BYTES {
            return Err(ImportError::TooLarge {
                limit_mib: MAX_APPLE_XML_BYTES / (1024 * 1024),
            });
        }
        let fail = Cell::new(None);
        let lim = Limited {
            inner: entry,
            n: 0,
            limit: MAX_APPLE_XML_BYTES,
            cancel: opts.cancel,
            fail: &fail,
        };
        let r = parse_health_xml(lim, opts, sink);
        match fail.take() {
            Some(e) => Err(e),
            None => r,
        }
    }
}

fn read_up_to(src: &mut dyn Read, buf: &mut [u8]) -> Result<usize, ImportError> {
    let mut got = 0;
    while got < buf.len() {
        match src.read(&mut buf[got..]) {
            Ok(0) => break,
            Ok(k) => got += k,
            Err(_) => return Err(ImportError::Io),
        }
    }
    Ok(got)
}

/// The entry that holds the Health data: an `.xml` at most one folder deep whose root is
/// `HealthData`. `*_cda.xml` (clinical documents) is not it. Names are only compared, never
/// used as paths.
fn pick_entry<R: Read + std::io::Seek>(zip: &mut zip::ZipArchive<R>) -> Result<usize, ImportError> {
    let mut found: Option<usize> = None;
    for i in 0..zip.len() {
        let mut f = match zip.by_index(i) {
            Ok(f) => f,
            // An encrypted or unsupported entry cannot be the data: skip it.
            Err(_) => continue,
        };
        let Ok(name) = f.name().map(|n| n.to_ascii_lowercase()) else {
            continue;
        };
        if !f.is_file()
            || !name.ends_with(".xml")
            || name.ends_with("_cda.xml")
            || name.matches('/').count() > 1
        {
            continue;
        }
        let mut head = vec![0u8; 512];
        let n = read_up_to(&mut f, &mut head)?;
        head.truncate(n);
        if is_health_head(&head) {
            if found.is_some() {
                // Two candidates: not guessing which one is the user's data.
                return Err(ImportError::UnsupportedFormat);
            }
            found = Some(i);
        }
    }
    found.ok_or(ImportError::UnsupportedFormat)
}

struct PendingWorkout {
    depth: usize,
    activity: ActivityIn,
}

fn parse_health_xml<R: Read>(
    src: R,
    opts: &ReadOptions<'_>,
    sink: &mut dyn Sink,
) -> Result<ReadSummary, ImportError> {
    let mut xml = XmlEvents::new(BufReader::with_capacity(256 * 1024, src));
    let (mut depth, mut events, mut at, mut ignored) = (0usize, 0u64, 0u64, 0u64);
    let mut saw_root = false;
    let mut workout: Option<PendingWorkout> = None;
    loop {
        let ev = match xml.next_event() {
            Ok(Some(e)) => e,
            Ok(None) => break,
            Err(e) => return Err(e),
        };
        events += 1;
        if events % 16_384 == 0 && opts.cancel.load(Ordering::Relaxed) {
            return Err(ImportError::Cancelled);
        }
        match ev {
            Ev::Start { name, attrs } => {
                depth += 1;
                match name.as_str() {
                    "HealthData" if depth == 1 => saw_root = true,
                    "Record" if depth == 2 => {
                        at += 1;
                        record(&attrs, opts, sink, at, &mut ignored)?;
                    }
                    "Workout" if depth == 2 => {
                        at += 1;
                        match workout_of(&attrs, opts) {
                            Ok(a) => workout = Some(PendingWorkout { depth, activity: a }),
                            Err(reason) => sink.push(Item::Rejected { reason, at })?,
                        }
                    }
                    "WorkoutStatistics" => {
                        if let Some(w) = workout.as_mut() {
                            heart_stats(&attrs, &mut w.activity);
                        }
                    }
                    _ => {}
                }
            }
            Ev::End => {
                if workout.as_ref().is_some_and(|w| w.depth == depth) {
                    let w = workout.take().expect("checked");
                    sink.push(Item::Record(Record::Activity(w.activity)))?;
                }
                depth = depth.saturating_sub(1);
            }
            Ev::Text(_) => {}
        }
    }
    if !saw_root {
        return Err(ImportError::UnsupportedFormat);
    }
    if xml.ignored_entities > 0 {
        sink.push(Item::Rejected {
            reason: RejectReason::EntityIgnored,
            at: 0,
        })?;
    }
    Ok(ReadSummary {
        source_name: Some(SOURCE_FALLBACK.into()),
        ignored,
        ..Default::default()
    })
}

fn record(
    attrs: &[(String, String)],
    opts: &ReadOptions<'_>,
    sink: &mut dyn Sink,
    at: u64,
    ignored: &mut u64,
) -> Result<(), ImportError> {
    let Some(ty) = attr(attrs, "type") else {
        return sink.push(Item::Rejected {
            reason: RejectReason::MissingField,
            at,
        });
    };
    let rej = |reason| Item::Rejected { reason, at };
    if ty == SLEEP_TYPE {
        let (Some(v), Some(s), Some(e)) = (
            attr(attrs, "value"),
            attr(attrs, "startDate"),
            attr(attrs, "endDate"),
        ) else {
            return sink.push(rej(RejectReason::MissingField));
        };
        let Some(category) = sleep_category(v) else {
            return sink.push(rej(RejectReason::UnknownKind));
        };
        let (Some(st), Some(en)) = (
            parse_timestamp(s, opts.default_offset_min),
            parse_timestamp(e, opts.default_offset_min),
        ) else {
            return sink.push(rej(RejectReason::InvalidTimestamp));
        };
        let (Some(a), Some(b)) = (unix_of(&st.utc), unix_of(&en.utc)) else {
            return sink.push(rej(RejectReason::InvalidTimestamp));
        };
        return sink.push(Item::Record(Record::Sleep(SleepIn {
            category,
            start: a,
            end: b,
            end_day: en.local_day,
            source_name: source_of(attrs),
        })));
    }
    let Some(kind) = record_kind(ty) else {
        *ignored += 1;
        return Ok(());
    };
    let (Some(raw), Some(unit), Some(start)) = (
        attr(attrs, "value"),
        attr(attrs, "unit"),
        attr(attrs, "startDate"),
    ) else {
        return sink.push(rej(RejectReason::MissingField));
    };
    let Ok(v) = raw.trim().parse::<f64>() else {
        return sink.push(rej(RejectReason::InvalidValue));
    };
    let Some(si) = to_si(kind, unit, v) else {
        return sink.push(rej(RejectReason::UnknownUnit));
    };
    if !plausible(kind, si) {
        return sink.push(rej(RejectReason::OutOfRange));
    }
    let Some(stamp) = parse_timestamp(start, opts.default_offset_min) else {
        return sink.push(rej(RejectReason::InvalidTimestamp));
    };
    let end_utc = attr(attrs, "endDate")
        .and_then(|e| parse_timestamp(e, opts.default_offset_min))
        .map(|s| s.utc);
    sink.push(Item::Record(Record::Sample(SampleIn {
        kind,
        start_utc: stamp.utc,
        end_utc,
        local_day: stamp.local_day,
        value_si: si,
        raw_value: raw.trim().chars().take(40).collect(),
        raw_unit: unit.trim().to_string(),
        source_name: source_of(attrs),
        hrv_method: (kind == Kind::Hrv).then_some(HrvMethod::Sdnn),
    })))
}

fn workout_of(
    attrs: &[(String, String)],
    opts: &ReadOptions<'_>,
) -> Result<ActivityIn, RejectReason> {
    let start = attr(attrs, "startDate").ok_or(RejectReason::MissingField)?;
    let stamp =
        parse_timestamp(start, opts.default_offset_min).ok_or(RejectReason::InvalidTimestamp)?;
    // Duration from the attribute; if it is missing, from the start and end dates.
    let duration_s = match (attr(attrs, "duration"), attr(attrs, "durationUnit")) {
        (Some(d), unit) => d
            .trim()
            .parse::<f64>()
            .ok()
            .and_then(|v| to_si(Kind::ExerciseTime, unit.unwrap_or("min"), v)),
        _ => None,
    }
    .or_else(|| {
        let end = parse_timestamp(attr(attrs, "endDate")?, opts.default_offset_min)?;
        Some((unix_of(&end.utc)? - unix_of(&stamp.utc)?) as f64)
    })
    .filter(|d| *d > 0.0 && *d <= 86_400.0)
    .ok_or(RejectReason::InvalidValue)?;
    let distance_m = attr(attrs, "totalDistance")
        .and_then(|d| d.trim().parse::<f64>().ok())
        .and_then(|v| to_si(Kind::DistanceWalkRun, attr(attrs, "totalDistanceUnit")?, v))
        .filter(|v| plausible(Kind::DistanceWalkRun, *v));
    let energy_kj = attr(attrs, "totalEnergyBurned")
        .and_then(|d| d.trim().parse::<f64>().ok())
        .and_then(|v| to_si(Kind::ActiveEnergy, attr(attrs, "totalEnergyBurnedUnit")?, v))
        .filter(|v| plausible(Kind::ActiveEnergy, *v));
    let sport = attr(attrs, "workoutActivityType")
        .map(|t| clean_sport(t.strip_prefix("HKWorkoutActivityType").unwrap_or(t)))
        .unwrap_or_else(|| "unknown".into());
    Ok(ActivityIn {
        sport,
        start_utc: stamp.utc,
        local_day: stamp.local_day,
        duration_s,
        distance_m,
        energy_kj,
        avg_hr: None,
        max_hr: None,
        ascent_m: None,
        source_name: source_of(attrs),
        origin_note: None,
    })
}

/// Average and maximum heart rate from `WorkoutStatistics`, when the file has them (NV).
fn heart_stats(attrs: &[(String, String)], a: &mut ActivityIn) {
    if attr(attrs, "type") != Some("HKQuantityTypeIdentifierHeartRate") {
        return;
    }
    let ok = |name: &str| {
        attr(attrs, name)
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| plausible(Kind::HeartRate, *v))
    };
    a.avg_hr = ok("average");
    a.max_hr = ok("maximum");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_really_decompressed_is_counted_against_the_limit() {
        let cancel = AtomicBool::new(false);
        let fail = Cell::new(None);
        let mut lim = Limited {
            inner: io::repeat(b'x'),
            n: 0,
            limit: 10 * 1024 * 1024,
            cancel: &cancel,
            fail: &fail,
        };
        let e = io::copy(&mut lim, &mut io::sink());
        assert!(e.is_err());
        assert_eq!(fail.take(), Some(ImportError::TooLarge { limit_mib: 10 }));
    }

    #[test]
    fn categories_and_the_deprecated_value() {
        assert_eq!(
            sleep_category("HKCategoryValueSleepAnalysisAsleepREM"),
            Some(SleepCategory::Rem)
        );
        assert_eq!(
            sleep_category("HKCategoryValueSleepAnalysisAsleep"),
            Some(SleepCategory::Unspecified)
        );
        assert_eq!(
            sleep_category("HKCategoryValueSleepAnalysisSomethingNew"),
            None
        );
        assert_eq!(sleep_category("otro"), None);
    }
}
