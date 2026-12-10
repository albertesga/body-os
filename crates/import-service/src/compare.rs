//! Imported values next to the ones the user measured in Body OS. Both stay as they are:
//! the view pairs them by date, shows each with its origin and the plain difference, and
//! never combines them into one value.

use std::collections::BTreeSet;

use body_os_domain::civil_date::CivilDate;
use body_os_import::Kind;
use body_os_storage::Db;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ServiceError;

/// Days between a manual value and an imported one for them to be paired.
pub const MAX_DAYS_APART: i64 = 3;
const MAX_UNPAIRED: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonMetric {
    BodyMass,
    RestingHeartRate,
    /// Device estimate against the app's wearable VO2max metric only, never the lab one.
    Vo2maxEstimate,
}

impl ComparisonMetric {
    fn assessment_metric(self) -> &'static str {
        match self {
            ComparisonMetric::BodyMass => "body-mass",
            ComparisonMetric::RestingHeartRate => "resting-heart-rate",
            ComparisonMetric::Vo2maxEstimate => "vo2max-wearable",
        }
    }
    fn kind(self) -> Kind {
        match self {
            ComparisonMetric::BodyMass => Kind::BodyMass,
            ComparisonMetric::RestingHeartRate => Kind::RestingHeartRate,
            ComparisonMetric::Vo2maxEstimate => Kind::Vo2maxEstimate,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ComparisonPair {
    pub manual_day: String,
    pub manual_value: f64,
    pub imported_day: String,
    pub imported_value: f64,
    pub imported_source: String,
    pub batch_id: u32,
    /// Imported − manual, SI.
    pub difference: f64,
    pub days_apart: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct UnpairedPoint {
    pub day: String,
    pub value: f64,
    /// Source name for imported points; empty for manual ones.
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ComparisonView {
    pub metric: ComparisonMetric,
    pub unit: String,
    pub max_days_apart: u32,
    pub pairs: Vec<ComparisonPair>,
    pub manual_only: Vec<UnpairedPoint>,
    pub imported_only: Vec<UnpairedPoint>,
    pub notes: Vec<String>,
}

/// Days since a fixed anchor (only differences matter).
fn day_number(day: &str) -> Option<i64> {
    let anchor = CivilDate::parse("2000-01-01")?;
    Some(anchor.days_until(CivilDate::parse(day)?))
}

pub fn get_comparison(db: &Db, metric: ComparisonMetric) -> Result<ComparisonView, ServiceError> {
    let kind = metric.kind();
    // Manual: scored value of the whole body, not corrected away.
    let manual: Vec<(String, f64)> = db
        .list_measurements(metric.assessment_metric())?
        .into_iter()
        .filter(|m| m.superseded_by.is_none())
        .filter_map(|m| {
            let v = m
                .sides
                .iter()
                .find(|s| s.side == body_os_domain::assessment::Side::None)
                .and_then(|s| s.value)?;
            Some((m.performed_on, v))
        })
        .collect();
    let imported = db.imported_samples(kind.as_str(), 2000)?;
    let mut used: BTreeSet<usize> = BTreeSet::new();
    let mut pairs = Vec::new();
    let mut manual_only = Vec::new();
    for (mday, mv) in &manual {
        let Some(mn) = day_number(mday) else { continue };
        let best = imported
            .iter()
            .enumerate()
            .filter(|(i, _)| !used.contains(i))
            .filter_map(|(i, s)| Some((i, s, (day_number(&s.local_day)? - mn).abs())))
            .filter(|(_, _, d)| *d <= MAX_DAYS_APART)
            .min_by_key(|(_, _, d)| *d);
        match best {
            Some((i, s, _)) => {
                used.insert(i);
                let apart = (day_number(&s.local_day).unwrap_or(mn) - mn) as i32;
                pairs.push(ComparisonPair {
                    manual_day: mday.clone(),
                    manual_value: *mv,
                    imported_day: s.local_day.clone(),
                    imported_value: s.value_si,
                    imported_source: s.source_name.clone(),
                    batch_id: s.batch_id,
                    difference: s.value_si - mv,
                    days_apart: apart,
                });
            }
            None => {
                if manual_only.len() < MAX_UNPAIRED {
                    manual_only.push(UnpairedPoint {
                        day: mday.clone(),
                        value: *mv,
                        source: String::new(),
                    });
                }
            }
        }
    }
    let imported_only = imported
        .iter()
        .enumerate()
        .filter(|(i, _)| !used.contains(i))
        .take(MAX_UNPAIRED)
        .map(|(_, s)| UnpairedPoint {
            day: s.local_day.clone(),
            value: s.value_si,
            source: s.source_name.clone(),
        })
        .collect();
    pairs.sort_by(|a, b| b.manual_day.cmp(&a.manual_day));
    let mut notes = vec![format!(
        "Se emparejan valores con hasta {MAX_DAYS_APART} días de diferencia. Cada valor conserva su origen; no se combinan."
    )];
    if metric == ComparisonMetric::Vo2maxEstimate {
        notes.push("El VO2max importado es una estimación del dispositivo. Solo se compara con tu métrica de VO2max de wearable, nunca con la de laboratorio.".into());
    }
    if metric == ComparisonMetric::RestingHeartRate {
        notes.push("Cada dispositivo calcula la frecuencia cardíaca en reposo a su manera: las diferencias pueden venir del método, no de ti.".into());
    }
    Ok(ComparisonView {
        metric,
        unit: kind.si_unit().to_string(),
        max_days_apart: MAX_DAYS_APART as u32,
        pairs,
        manual_only,
        imported_only,
        notes,
    })
}
