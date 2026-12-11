//! Mapping of tabular rows (CSV and generic JSON) to records.

use crate::error::ImportError;
use crate::model::*;
use crate::timestamps::parse_timestamp;
use crate::units::{is_accepted, plausible, to_si};

pub const MAX_SOURCE_NAME: usize = 120;

/// Parses a number written with the chosen decimal separator. Thousands separators of the
/// other kind are accepted and dropped.
pub fn parse_number(cell: &str, decimal: Decimal) -> Option<f64> {
    let c = cell.trim();
    if c.is_empty() || c.len() > 40 {
        return None;
    }
    let norm: String = match decimal {
        Decimal::Dot => c.replace(',', ""),
        Decimal::Comma => c.replace('.', "").replace(',', "."),
    };
    let ok = norm
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+' | b'e' | b'E'));
    if !ok {
        return None;
    }
    norm.parse::<f64>().ok().filter(|v| v.is_finite())
}

pub fn validate_mapping(m: &Mapping, headers: &[String]) -> Result<(), ImportError> {
    let bad = |reason: &str| ImportError::InvalidMapping {
        reason: reason.into(),
    };
    if m.timestamp_column.is_empty() {
        return Err(ImportError::MissingTimestampColumn);
    }
    if !headers.contains(&m.timestamp_column) {
        return Err(bad("la columna de fecha no existe en el archivo"));
    }
    if m.source_name.trim().is_empty() || m.source_name.chars().count() > MAX_SOURCE_NAME {
        return Err(bad(
            "el nombre de la fuente debe tener entre 1 y 120 caracteres",
        ));
    }
    if !(-14 * 60..=14 * 60).contains(&m.timezone_offset_min) {
        return Err(bad("desfase horario fuera de rango"));
    }
    if m.columns.is_empty() {
        return Err(ImportError::NothingMapped);
    }
    if m.columns.len() > 32 {
        return Err(bad("demasiadas columnas mapeadas"));
    }
    let mut seen = std::collections::HashSet::new();
    for c in &m.columns {
        if !headers.contains(&c.column) {
            return Err(bad("una columna mapeada no existe en el archivo"));
        }
        if c.column == m.timestamp_column {
            return Err(bad("la columna de fecha no puede ser también un dato"));
        }
        if !seen.insert(c.column.clone()) {
            return Err(bad("una columna está mapeada dos veces"));
        }
        if !is_accepted(c.kind, &c.unit) {
            return Err(bad("unidad no admitida para ese tipo de dato"));
        }
        if c.kind == Kind::Hrv && c.hrv_method.is_none() {
            return Err(bad("la HRV exige indicar el método (SDNN o RMSSD)"));
        }
        if c.kind != Kind::Hrv && c.hrv_method.is_some() {
            return Err(bad("el método de HRV solo aplica a la HRV"));
        }
    }
    Ok(())
}

/// Turns one row into items. `row` is aligned with `headers`; `at` is the 1-based row number.
pub fn map_row(headers: &[String], row: &[String], m: &Mapping, at: u64, out: &mut Vec<Item>) {
    let cell = |name: &str| -> Option<&str> {
        let i = headers.iter().position(|h| h == name)?;
        row.get(i).map(|s| s.trim())
    };
    let ts_text = cell(&m.timestamp_column).unwrap_or("");
    if ts_text.is_empty()
        && m.columns
            .iter()
            .all(|c| cell(&c.column).unwrap_or("").is_empty())
    {
        return; // empty row
    }
    let Some(stamp) = parse_timestamp(ts_text, m.timezone_offset_min) else {
        out.push(Item::Rejected {
            reason: RejectReason::InvalidTimestamp,
            at,
        });
        return;
    };
    for c in &m.columns {
        let text = cell(&c.column).unwrap_or("");
        if text.is_empty() {
            continue;
        }
        let Some(v) = parse_number(text, m.decimal) else {
            out.push(Item::Rejected {
                reason: RejectReason::InvalidValue,
                at,
            });
            continue;
        };
        let Some(si) = to_si(c.kind, &c.unit, v) else {
            out.push(Item::Rejected {
                reason: RejectReason::UnknownUnit,
                at,
            });
            continue;
        };
        if !plausible(c.kind, si) {
            out.push(Item::Rejected {
                reason: RejectReason::OutOfRange,
                at,
            });
            continue;
        }
        out.push(Item::Record(Record::Sample(SampleIn {
            kind: c.kind,
            start_utc: stamp.utc.clone(),
            end_utc: None,
            local_day: stamp.local_day.clone(),
            value_si: si,
            raw_value: text.chars().take(40).collect(),
            raw_unit: c.unit.trim().to_string(),
            source_name: m.source_name.trim().to_string(),
            hrv_method: c.hrv_method,
        })));
    }
}

fn guess_unit(header: &str, kind: Kind) -> &'static str {
    let h = header.to_lowercase();
    let has = |s: &str| h.contains(s);
    match kind {
        Kind::BodyMass => {
            if has("lb") || has("pound") || has("libra") {
                "lb"
            } else {
                "kg"
            }
        }
        Kind::DistanceWalkRun => {
            if has("(mi") || has("mile") || has("milla") {
                "mi"
            } else if has("(km") || has("km") {
                "km"
            } else {
                "m"
            }
        }
        Kind::ActiveEnergy => {
            if has("kj") {
                "kJ"
            } else {
                "kcal"
            }
        }
        Kind::ExerciseTime => {
            if has("(h") || has("hour") || has("hora") {
                "h"
            } else if has("(s)") || has("sec") {
                "s"
            } else {
                "min"
            }
        }
        Kind::Hrv => "ms",
        Kind::Vo2maxEstimate => "ml/kg/min",
        Kind::Steps => "count",
        Kind::RestingHeartRate | Kind::HeartRate => "bpm",
    }
}

/// Guesses a mapping from header names (Spanish and English). The user always sees and
/// can edit it. Returns `None` when no date column or no data column is recognized.
pub fn suggest_mapping(
    headers: &[String],
    default_offset_min: i32,
    source: &str,
) -> Option<Mapping> {
    let ts = headers.iter().find(|h| {
        let l = h.to_lowercase();
        [
            "date",
            "time",
            "fecha",
            "hora",
            "timestamp",
            "start",
            "inicio",
        ]
        .iter()
        .any(|k| l.contains(k))
    })?;
    let mut columns = Vec::new();
    for h in headers {
        if h == ts {
            continue;
        }
        let l = h.to_lowercase();
        let kind = if l.contains("rest") && (l.contains("heart") || l.contains("hr"))
            || l.contains("reposo")
            || l.contains("rhr")
        {
            Some(Kind::RestingHeartRate)
        } else if l.contains("vo2") {
            Some(Kind::Vo2maxEstimate)
        } else if l.contains("hrv") || l.contains("rmssd") || l.contains("sdnn") {
            Some(Kind::Hrv)
        } else if l.contains("weight")
            || l.contains("peso")
            || l.contains("body mass")
            || l.contains("masa corporal")
        {
            Some(Kind::BodyMass)
        } else if l.contains("steps") || l.contains("pasos") {
            Some(Kind::Steps)
        } else if l.contains("distance") || l.contains("distancia") {
            Some(Kind::DistanceWalkRun)
        } else if l.contains("energy") || l.contains("calor") || l.contains("kcal") {
            Some(Kind::ActiveEnergy)
        } else if l.contains("exercise") || l.contains("ejercicio") {
            Some(Kind::ExerciseTime)
        } else if l.contains("heart") || l.contains("pulso") || l.contains("frecuencia") {
            Some(Kind::HeartRate)
        } else {
            None
        };
        let Some(kind) = kind else { continue };
        let hrv_method = (kind == Kind::Hrv).then(|| {
            if l.contains("sdnn") {
                Some(HrvMethod::Sdnn)
            } else if l.contains("rmssd") {
                Some(HrvMethod::Rmssd)
            } else {
                None
            }
        });
        // HRV without a stated method is left out: the user must choose it.
        let hrv_method = match hrv_method {
            Some(Some(m)) => Some(m),
            Some(None) => continue,
            None => None,
        };
        columns.push(ColumnMap {
            column: h.clone(),
            kind,
            unit: guess_unit(h, kind).to_string(),
            hrv_method,
        });
    }
    if columns.is_empty() {
        return None;
    }
    Some(Mapping {
        timestamp_column: ts.clone(),
        timezone_offset_min: default_offset_min,
        decimal: Decimal::Dot,
        source_name: source.to_string(),
        columns,
    })
}

use crate::adapter::{ReadOptions, ReadSummary};
use std::sync::atomic::Ordering;

/// Reads rows of a table: with no mapping, it gathers examples and a suggestion and stops;
/// with a mapping, it emits every record. `rows` yields already-split cells.
pub fn drive_table<I>(
    headers: Vec<String>,
    rows: I,
    opts: &ReadOptions<'_>,
    sink: &mut dyn Sink,
) -> Result<ReadSummary, ImportError>
where
    I: Iterator<Item = Result<Vec<String>, ImportError>>,
{
    if headers.len() > 200 {
        return Err(ImportError::InvalidMapping {
            reason: "hay demasiadas columnas (máximo 200)".into(),
        });
    }
    let mut seen = std::collections::HashSet::new();
    if headers.iter().any(|h| !seen.insert(h.as_str())) {
        return Err(ImportError::InvalidMapping {
            reason: "hay columnas con el mismo nombre".into(),
        });
    }
    if let Some(m) = opts.mapping {
        validate_mapping(m, &headers)?;
    }
    let mut examples: Vec<Vec<String>> = vec![Vec::new(); headers.len()];
    let mut out = Vec::new();
    for (i, row) in rows.enumerate() {
        let row = row?;
        let at = i as u64 + 2; // the header is row 1
        if i < 3 {
            for (c, cell) in row.iter().enumerate().take(headers.len()) {
                examples[c].push(cell.chars().take(60).collect());
            }
        }
        match opts.mapping {
            None => {
                if i >= 2 {
                    break;
                }
            }
            Some(m) => {
                if i % 4096 == 0 && opts.cancel.load(Ordering::Relaxed) {
                    return Err(ImportError::Cancelled);
                }
                out.clear();
                map_row(&headers, &row, m, at, &mut out);
                for it in out.drain(..) {
                    sink.push(it)?;
                }
            }
        }
    }
    let columns = headers
        .iter()
        .cloned()
        .zip(examples)
        .map(|(name, examples)| ColumnInfo { name, examples })
        .collect();
    let stem = opts
        .file_name
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(opts.file_name);
    let default_source: String = stem.chars().take(MAX_SOURCE_NAME).collect();
    let default_source = if default_source.trim().is_empty() {
        "Archivo".to_string()
    } else {
        default_source
    };
    let suggested = if opts.mapping.is_none() {
        suggest_mapping(&headers, opts.default_offset_min, &default_source)
    } else {
        None
    };
    Ok(ReadSummary {
        source_name: opts.mapping.map(|m| m.source_name.clone()),
        columns: Some(columns),
        needs_mapping: opts.mapping.is_none(),
        suggested,
        ignored: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_by_decimal_separator() {
        assert_eq!(parse_number("72,5", Decimal::Comma), Some(72.5));
        assert_eq!(parse_number("1.234,5", Decimal::Comma), Some(1234.5));
        assert_eq!(parse_number("1,234.5", Decimal::Dot), Some(1234.5));
        assert_eq!(parse_number("abc", Decimal::Dot), None);
        assert_eq!(parse_number("inf", Decimal::Dot), None);
        assert_eq!(parse_number("", Decimal::Dot), None);
    }
}
