//! FIT adapter on `fitparser`: header and CRC are verified by the decoder; a corrupt or
//! truncated file is refused. One activity per `session` message.

use std::io::Read;

use fitparser::profile::MesgNum;
use fitparser::{FitDataRecord, Value};

use crate::adapter::{extension, FormatAdapter, ReadOptions, ReadSummary};
use crate::error::ImportError;
use crate::json_fmt::clean_sport;
use crate::limits::MAX_FIT_BYTES;
use crate::model::*;
use crate::timestamps::from_unix;
use crate::units::plausible;

pub struct FitAdapter;

const KJ_PER_KCAL: f64 = 4.184;

fn num(v: &Value) -> Option<f64> {
    let f = match v {
        Value::Byte(x) | Value::UInt8(x) | Value::UInt8z(x) | Value::Enum(x) => *x as f64,
        Value::SInt8(x) => *x as f64,
        Value::SInt16(x) => *x as f64,
        Value::UInt16(x) | Value::UInt16z(x) => *x as f64,
        Value::SInt32(x) => *x as f64,
        Value::UInt32(x) | Value::UInt32z(x) => *x as f64,
        Value::Float32(x) => *x as f64,
        Value::Float64(x) => *x,
        Value::SInt64(x) => *x as f64,
        Value::UInt64(x) | Value::UInt64z(x) => *x as f64,
        _ => return None,
    };
    f.is_finite().then_some(f)
}

fn field<'a>(r: &'a FitDataRecord, name: &str) -> Option<&'a Value> {
    r.fields()
        .iter()
        .find(|f| f.name() == name)
        .map(|f| f.value())
}

impl FormatAdapter for FitAdapter {
    fn id(&self) -> &'static str {
        "fit"
    }
    fn label(&self) -> &'static str {
        "FIT"
    }
    fn max_bytes(&self) -> u64 {
        MAX_FIT_BYTES
    }
    fn sniff(&self, head: &[u8], file_name: &str) -> u8 {
        // Header: size (12 or 14), protocol, profile (2), data size (4), ".FIT".
        let sig = head.len() >= 12 && &head[8..12] == b".FIT" && (head[0] == 12 || head[0] == 14);
        match (sig, extension(file_name).as_str()) {
            (true, _) => 95,
            (false, "fit") => 30,
            _ => 0,
        }
    }

    fn read(
        &self,
        src: &mut dyn Read,
        opts: &ReadOptions<'_>,
        sink: &mut dyn Sink,
    ) -> Result<ReadSummary, ImportError> {
        // The decoder needs the whole file; the reader wrapper has already capped it.
        let mut bytes = Vec::new();
        src.read_to_end(&mut bytes)?;
        validate_envelope(&bytes)?;
        // The decoder has panicked on hostile input before (found by the fuzz test), so
        // a panic is treated as a corrupt file.
        let records = std::panic::catch_unwind(|| fitparser::from_bytes(&bytes))
            .map_err(|_| ImportError::CorruptFile)?
            .map_err(|_| ImportError::CorruptFile)?;
        let mut source = "FIT".to_string();
        if let Some(fid) = records.iter().find(|r| r.kind() == MesgNum::FileId) {
            if let Some(m) = field(fid, "manufacturer") {
                let s = m.to_string();
                if !s.trim().is_empty() {
                    source = format!("FIT ({})", s.trim().chars().take(60).collect::<String>());
                }
            }
        }
        let mut at = 0u64;
        let mut sessions = 0;
        for r in records.iter().filter(|r| r.kind() == MesgNum::Session) {
            sessions += 1;
            at += 1;
            sink.push(session_item(r, &source, opts, at))?;
        }
        if sessions == 0 {
            sink.push(Item::Rejected {
                reason: RejectReason::NoSession,
                at: 0,
            })?;
        }
        Ok(ReadSummary {
            source_name: Some(source),
            ..Default::default()
        })
    }
}

fn session_item(r: &FitDataRecord, source: &str, opts: &ReadOptions<'_>, at: u64) -> Item {
    let start = match field(r, "start_time") {
        Some(Value::Timestamp(t)) => from_unix(t.timestamp(), opts.default_offset_min),
        _ => None,
    };
    let Some(start) = start else {
        return Item::Rejected {
            reason: RejectReason::InvalidTimestamp,
            at,
        };
    };
    let duration = field(r, "total_elapsed_time")
        .or_else(|| field(r, "total_timer_time"))
        .and_then(num);
    let Some(duration) = duration.filter(|d| *d > 0.0 && *d <= 7.0 * 86_400.0) else {
        return Item::Rejected {
            reason: RejectReason::OutOfRange,
            at,
        };
    };
    let get = |n: &str| field(r, n).and_then(num);
    let hr = |n: &str| get(n).filter(|v| plausible(Kind::HeartRate, *v));
    let sport = match field(r, "sport") {
        Some(Value::String(s)) => clean_sport(s),
        _ => "unknown".into(),
    };
    Item::Record(Record::Activity(ActivityIn {
        sport,
        start_utc: start.utc,
        local_day: start.local_day,
        duration_s: duration,
        distance_m: get("total_distance").filter(|d| *d >= 0.0),
        energy_kj: get("total_calories")
            .filter(|c| *c >= 0.0)
            .map(|c| c * KJ_PER_KCAL),
        avg_hr: hr("avg_heart_rate"),
        max_hr: hr("max_heart_rate"),
        ascent_m: get("total_ascent").filter(|a| *a >= 0.0),
        source_name: source.to_string(),
        origin_note: None,
    }))
}

/// CRC-16 of the FIT protocol (table from the SDK's `fit_crc.c`).
fn crc16(data: &[u8]) -> u16 {
    const T: [u16; 16] = [
        0x0000, 0xCC01, 0xD801, 0x1400, 0xF001, 0x3C00, 0x2800, 0xE401, 0xA001, 0x6C00, 0x7800,
        0xB401, 0x5000, 0x9C01, 0x8801, 0x4400,
    ];
    let mut crc = 0u16;
    for &b in data {
        let mut tmp = T[(crc & 0xF) as usize];
        crc = (crc >> 4) & 0x0FFF;
        crc = crc ^ tmp ^ T[(b & 0xF) as usize];
        tmp = T[(crc & 0xF) as usize];
        crc = (crc >> 4) & 0x0FFF;
        crc = crc ^ tmp ^ T[((b >> 4) & 0xF) as usize];
    }
    crc
}

/// Checks every chained file's header, declared size and CRCs before decoding, so the
/// decoder only sees well-formed envelopes. Trailing bytes are refused.
fn validate_envelope(b: &[u8]) -> Result<(), ImportError> {
    let bad = ImportError::CorruptFile;
    let mut pos = 0usize;
    if b.is_empty() {
        return Err(bad);
    }
    while pos < b.len() {
        let rest = &b[pos..];
        if rest.len() < 12 {
            return Err(bad);
        }
        let hs = rest[0] as usize;
        if (hs != 12 && hs != 14) || &rest[8..12] != b".FIT" || rest.len() < hs + 2 {
            return Err(bad);
        }
        let data = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]) as usize;
        let total = hs
            .checked_add(data)
            .and_then(|v| v.checked_add(2))
            .ok_or(ImportError::CorruptFile)?;
        if total > rest.len() {
            return Err(bad);
        }
        if hs == 14 {
            let hc = u16::from_le_bytes([rest[12], rest[13]]);
            if hc != 0 && crc16(&rest[..12]) != hc {
                return Err(bad);
            }
        }
        let fc = u16::from_le_bytes([rest[total - 2], rest[total - 1]]);
        if crc16(&rest[..total - 2]) != fc {
            return Err(bad);
        }
        pos += total;
    }
    Ok(())
}
