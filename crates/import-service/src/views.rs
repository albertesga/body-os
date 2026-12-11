//! Read-only views of what has been imported.

use std::collections::BTreeMap;

use body_os_import::{DataKind, Kind};
use body_os_storage::Db;
use serde::Serialize;
use ts_rs::TS;

use crate::{invalid, ServiceError};

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct BatchMeta {
    pub id: u32,
    pub adapter_id: String,
    pub file_name: String,
    pub sha256: String,
    pub size_bytes: f64,
    pub source_name: String,
    pub consent: Vec<DataKind>,
    /// Rows inserted per kind when the batch was imported.
    pub inserted: BTreeMap<String, f64>,
    pub imported_at: String,
    pub first_at: Option<String>,
    pub last_at: Option<String>,
    pub deleted_at: Option<String>,
    /// Rows still stored.
    pub live_rows: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SeriesPointView {
    pub day: String,
    /// SI value (kg, bpm, ml/kg/min, ms, count, m, kJ, s).
    pub value: f64,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// Records behind a daily aggregate.
    pub records: Option<f64>,
    pub raw: String,
    pub source_name: String,
    pub batch_id: u32,
    pub hrv_method: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SeriesView {
    pub kind: DataKind,
    pub unit: String,
    pub daily: bool,
    /// Newest first.
    pub points: Vec<SeriesPointView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ActivityView {
    pub id: u32,
    pub batch_id: u32,
    pub sport: String,
    pub start_utc: String,
    pub local_day: String,
    pub duration_s: f64,
    pub distance_m: Option<f64>,
    pub energy_kj: Option<f64>,
    pub avg_hr: Option<f64>,
    pub max_hr: Option<f64>,
    pub ascent_m: Option<f64>,
    pub source_name: String,
    pub origin_note: Option<String>,
}

/// One night of one source. Durations in seconds; stage fields are zero when the source
/// does not record stages. These are device estimates; nothing here is scored.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SleepNightView {
    pub batch_id: u32,
    pub local_day: String,
    pub source_name: String,
    pub in_bed_s: f64,
    pub asleep_s: f64,
    pub core_s: f64,
    pub deep_s: f64,
    pub rem_s: f64,
    pub unspecified_s: f64,
    pub awake_s: f64,
    pub sessions: u32,
}

pub const MAX_POINTS: u32 = 500;

pub fn batch_metas(db: &Db) -> Result<Vec<BatchMeta>, ServiceError> {
    Ok(db
        .list_import_batches()?
        .into_iter()
        .map(|b| {
            let consent: Vec<String> = serde_json::from_str(&b.consent_json).unwrap_or_default();
            let counts: serde_json::Value =
                serde_json::from_str(&b.counts_json).unwrap_or_default();
            let inserted = counts["per_kind"]
                .as_object()
                .map(|o| {
                    o.iter()
                        .map(|(k, v)| (k.clone(), v["inserted"].as_u64().unwrap_or(0) as f64))
                        .collect()
                })
                .unwrap_or_default();
            BatchMeta {
                id: b.id,
                adapter_id: b.adapter_id,
                file_name: b.file_name,
                sha256: b.file_sha256,
                size_bytes: b.file_bytes as f64,
                source_name: b.source_name,
                consent: consent.iter().filter_map(|c| kind_of(c)).collect(),
                inserted,
                imported_at: b.imported_at,
                first_at: b.first_at,
                last_at: b.last_at,
                deleted_at: b.deleted_at,
                live_rows: b.live_rows as f64,
            }
        })
        .collect())
}

pub(crate) fn kind_of(id: &str) -> Option<DataKind> {
    if id == "activity" {
        Some(DataKind::Activity)
    } else if id == "sleep" {
        Some(DataKind::Sleep)
    } else {
        Kind::parse(id).map(DataKind::of)
    }
}

pub fn imported_series(
    db: &Db,
    kind: DataKind,
    limit: Option<u32>,
) -> Result<SeriesView, ServiceError> {
    let limit = limit.unwrap_or(MAX_POINTS).clamp(1, MAX_POINTS);
    let Some(k) = (!matches!(kind, DataKind::Activity | DataKind::Sleep))
        .then(|| Kind::parse(kind.as_str()))
        .flatten()
    else {
        return Err(invalid(
            "kind",
            "Las actividades y el sueño se consultan aparte.",
        ));
    };
    let points = if k.is_dense() {
        db.imported_daily(k.as_str(), limit)?
            .into_iter()
            .map(|d| SeriesPointView {
                day: d.local_day,
                value: d.value_si,
                min: d.min_si,
                max: d.max_si,
                records: Some(d.sample_count as f64),
                raw: d.raw_unit,
                source_name: d.source_name,
                batch_id: d.batch_id,
                hrv_method: None,
            })
            .collect()
    } else {
        db.imported_samples(k.as_str(), limit)?
            .into_iter()
            .map(|s| SeriesPointView {
                day: s.local_day,
                value: s.value_si,
                min: None,
                max: None,
                records: None,
                raw: format!("{} {}", s.raw_value, s.raw_unit),
                source_name: s.source_name,
                batch_id: s.batch_id,
                hrv_method: s.hrv_method,
            })
            .collect()
    };
    Ok(SeriesView {
        kind,
        unit: k.si_unit().to_string(),
        daily: k.is_dense(),
        points,
    })
}

pub fn imported_sleep(db: &Db, limit: Option<u32>) -> Result<Vec<SleepNightView>, ServiceError> {
    Ok(db
        .imported_sleep(limit.unwrap_or(MAX_POINTS).clamp(1, MAX_POINTS))?
        .into_iter()
        .map(|n| SleepNightView {
            batch_id: n.batch_id,
            local_day: n.local_day,
            source_name: n.source_name,
            in_bed_s: n.in_bed_s as f64,
            asleep_s: n.asleep_s as f64,
            core_s: n.core_s as f64,
            deep_s: n.deep_s as f64,
            rem_s: n.rem_s as f64,
            unspecified_s: n.unspecified_s as f64,
            awake_s: n.awake_s as f64,
            sessions: n.sessions,
        })
        .collect())
}

pub fn imported_activities(db: &Db, limit: Option<u32>) -> Result<Vec<ActivityView>, ServiceError> {
    Ok(db
        .imported_activities(limit.unwrap_or(MAX_POINTS).clamp(1, MAX_POINTS))?
        .into_iter()
        .map(|a| ActivityView {
            id: a.id,
            batch_id: a.batch_id,
            sport: a.sport,
            start_utc: a.start_at,
            local_day: a.local_day,
            duration_s: a.duration_s,
            distance_m: a.distance_m,
            energy_kj: a.energy_kj,
            avg_hr: a.avg_hr,
            max_hr: a.max_hr,
            ascent_m: a.ascent_m,
            source_name: a.source_name,
            origin_note: a.origin_note,
        })
        .collect())
}
