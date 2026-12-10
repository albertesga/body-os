//! JSON adapter: `body-os-import/v1` (own schema) or a generic array of flat objects
//! mapped like a CSV. Read as a tree, so the file is limited to 64 MiB.

use std::io::Read;
use std::sync::atomic::Ordering;

use serde::Deserialize;
use serde_json::Value;

use crate::adapter::{extension, head_text, FormatAdapter, ReadOptions, ReadSummary};
use crate::error::ImportError;
use crate::limits::MAX_JSON_BYTES;
use crate::model::*;
use crate::table::{drive_table, MAX_SOURCE_NAME};
use crate::timestamps::{from_unix, parse_timestamp, unix_of};
use crate::units::{plausible, to_si};

pub const SCHEMA_V1: &str = "body-os-import/v1";

pub struct JsonAdapter;

#[derive(Deserialize)]
struct V1 {
    schema: String,
    source: Option<V1Source>,
    #[serde(default)]
    samples: Vec<V1Sample>,
    #[serde(default)]
    activities: Vec<V1Activity>,
}
#[derive(Deserialize)]
struct V1Source {
    name: String,
}
#[derive(Deserialize)]
struct V1Sample {
    kind: String,
    start: String,
    end: Option<String>,
    value: f64,
    unit: String,
    hrv_method: Option<String>,
}
#[derive(Deserialize)]
struct V1Activity {
    sport: String,
    start: String,
    duration_s: f64,
    distance_m: Option<f64>,
    energy_kj: Option<f64>,
    avg_hr: Option<f64>,
    max_hr: Option<f64>,
    ascent_m: Option<f64>,
}

/// A timestamp must say its zone in this schema: parsing with two different default
/// offsets gives different instants only when the text has none.
fn zoned(text: &str) -> Option<crate::timestamps::Stamp> {
    let a = parse_timestamp(text, 0)?;
    let b = parse_timestamp(text, 60)?;
    (a.utc == b.utc).then_some(a)
}

impl FormatAdapter for JsonAdapter {
    fn id(&self) -> &'static str {
        "json"
    }
    fn label(&self) -> &'static str {
        "JSON"
    }
    fn max_bytes(&self) -> u64 {
        MAX_JSON_BYTES
    }
    fn sniff(&self, head: &[u8], file_name: &str) -> u8 {
        let t = head_text(head);
        let looks = t.starts_with('{') || t.starts_with('[');
        match (extension(file_name).as_str(), looks) {
            ("json", true) => 70,
            (_, true) => 30,
            _ => 0,
        }
    }

    fn read(
        &self,
        src: &mut dyn Read,
        opts: &ReadOptions<'_>,
        sink: &mut dyn Sink,
    ) -> Result<ReadSummary, ImportError> {
        let value: Value = serde_json::from_reader(src).map_err(|e| {
            if e.is_io() {
                ImportError::Io
            } else if e.is_syntax() && e.to_string().contains("UTF-8") {
                ImportError::NotUtf8
            } else {
                ImportError::CorruptFile
            }
        })?;
        match &value {
            Value::Object(o) => {
                let schema = o.get("schema").and_then(Value::as_str).unwrap_or("");
                if schema == SCHEMA_V1 {
                    read_v1(value, opts, sink)
                } else if schema.starts_with("body-os-import/") {
                    Err(ImportError::UnsupportedSchemaVersion)
                } else {
                    Err(ImportError::UnsupportedFormat)
                }
            }
            Value::Array(items) => {
                let (headers, rows) = flatten(items)?;
                drive_table(headers, rows.into_iter().map(Ok), opts, sink)
            }
            _ => Err(ImportError::UnsupportedFormat),
        }
    }
}

/// Array of flat objects to a table: columns are the keys of the first 200 objects;
/// nested values are ignored.
fn flatten(items: &[Value]) -> Result<(Vec<String>, Vec<Vec<String>>), ImportError> {
    let mut headers: Vec<String> = Vec::new();
    for it in items.iter().take(200) {
        let Value::Object(o) = it else {
            return Err(ImportError::UnsupportedFormat);
        };
        for k in o.keys() {
            if !headers.contains(k) && headers.len() < 64 {
                headers.push(k.clone());
            }
        }
    }
    if headers.is_empty() {
        return Err(ImportError::UnsupportedFormat);
    }
    let rows = items
        .iter()
        .map(|it| {
            headers
                .iter()
                .map(|h| match it.get(h) {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Number(n)) => n.to_string(),
                    Some(Value::Bool(b)) => b.to_string(),
                    _ => String::new(),
                })
                .collect()
        })
        .collect();
    Ok((headers, rows))
}

fn clean_name(s: &str) -> String {
    s.trim().chars().take(MAX_SOURCE_NAME).collect()
}

fn read_v1(
    value: Value,
    opts: &ReadOptions<'_>,
    sink: &mut dyn Sink,
) -> Result<ReadSummary, ImportError> {
    let doc: V1 = serde_json::from_value(value).map_err(|_| ImportError::CorruptFile)?;
    debug_assert_eq!(doc.schema, SCHEMA_V1);
    let source = doc
        .source
        .map(|s| clean_name(&s.name))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Archivo JSON".to_string());
    let mut at = 0u64;
    for s in doc.samples {
        at += 1;
        if at.is_multiple_of(4096) && opts.cancel.load(Ordering::Relaxed) {
            return Err(ImportError::Cancelled);
        }
        let reject = |reason| Item::Rejected { reason, at };
        let Some(kind) = Kind::parse(&s.kind) else {
            sink.push(reject(RejectReason::UnknownKind))?;
            continue;
        };
        let Some(stamp) = zoned(&s.start) else {
            sink.push(reject(RejectReason::InvalidTimestamp))?;
            continue;
        };
        let end_utc = match s.end.as_deref() {
            None => None,
            Some(e) => match zoned(e) {
                Some(st) => Some(st.utc),
                None => {
                    sink.push(reject(RejectReason::InvalidTimestamp))?;
                    continue;
                }
            },
        };
        let Some(si) = to_si(kind, &s.unit, s.value) else {
            sink.push(reject(RejectReason::UnknownUnit))?;
            continue;
        };
        if !plausible(kind, si) {
            sink.push(reject(RejectReason::OutOfRange))?;
            continue;
        }
        let hrv_method = s.hrv_method.as_deref().and_then(HrvMethod::parse);
        if (kind == Kind::Hrv) != hrv_method.is_some() {
            sink.push(reject(RejectReason::MissingField))?;
            continue;
        }
        sink.push(Item::Record(Record::Sample(SampleIn {
            kind,
            start_utc: stamp.utc,
            end_utc,
            local_day: stamp.local_day,
            value_si: si,
            raw_value: s.value.to_string(),
            raw_unit: s.unit.trim().chars().take(32).collect(),
            source_name: source.clone(),
            hrv_method,
        })))?;
    }
    for a in doc.activities {
        at += 1;
        let reject = |reason| Item::Rejected { reason, at };
        let Some(stamp) = zoned(&a.start) else {
            sink.push(reject(RejectReason::InvalidTimestamp))?;
            continue;
        };
        let ok_nonneg =
            |v: Option<f64>, max: f64| v.is_none_or(|x| x.is_finite() && (0.0..=max).contains(&x));
        if !(a.duration_s.is_finite() && a.duration_s > 0.0 && a.duration_s <= 7.0 * 86_400.0)
            || !ok_nonneg(a.distance_m, 5_000_000.0)
            || !ok_nonneg(a.energy_kj, 200_000.0)
            || !ok_nonneg(a.ascent_m, 20_000.0)
            || !a.avg_hr.is_none_or(|x| plausible(Kind::HeartRate, x))
            || !a.max_hr.is_none_or(|x| plausible(Kind::HeartRate, x))
        {
            sink.push(reject(RejectReason::OutOfRange))?;
            continue;
        }
        // The local day follows the user's zone like the other activity formats.
        let day = unix_of(&stamp.utc)
            .and_then(|u| from_unix(u, opts.default_offset_min))
            .map(|s| s.local_day)
            .unwrap_or(stamp.local_day);
        sink.push(Item::Record(Record::Activity(ActivityIn {
            sport: clean_sport(&a.sport),
            start_utc: stamp.utc,
            local_day: day,
            duration_s: a.duration_s,
            distance_m: a.distance_m,
            energy_kj: a.energy_kj,
            avg_hr: a.avg_hr,
            max_hr: a.max_hr,
            ascent_m: a.ascent_m,
            source_name: source.clone(),
            origin_note: None,
        })))?;
    }
    Ok(ReadSummary {
        source_name: Some(source),
        ..Default::default()
    })
}

pub fn clean_sport(s: &str) -> String {
    let t: String = s
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    if t.is_empty() {
        "unknown".into()
    } else {
        t
    }
}
