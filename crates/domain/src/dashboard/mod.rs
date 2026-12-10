//! Performance dashboard: five dimensions, one card per metric, period filters, a
//! descriptive summary and the per-muscle status of the body map.
//!
//! Ground rules (prompt 6, performance-analytics skill):
//! - No global score: no type here has a score, a mean across metrics or a ranking.
//! - No invented data: cards only carry stored points; nothing is interpolated.
//! - No false precision: values are compared at display precision, % without decimals,
//!   trends are words, never slopes.
//!
//! - `dimensions`: versioned map metric → dimension/subdimension.
//! - `period`: 1m/3m/6m/1y/all windows on local dates.
//! - `card`: series, card values and change classification.
//! - `summary`: the five descriptive lists.
//! - `targets`: per-metric targets and progress.
//! - `muscle`: activity and strength trend per region, done volume per week.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub mod card;
pub mod dimensions;
pub mod muscle;
pub mod period;
pub mod summary;
pub mod targets;

pub use card::{build_card, CardInput, ChangeClass, MetricCard, SeriesPoint};
pub use dimensions::{DimensionId, DimensionMap};
pub use period::{PeriodKind, PeriodRange};
pub use summary::{summarize, Summary};
pub use targets::{MetricTarget, TargetInput, TargetKind, TargetState, TargetStatus};

/// Version of the dashboard rules (classification, trend, near-target threshold).
pub const METRIC_VERSION: u32 = 1;

vocabulary!(
    /// Where a card's values come from. Tests and training are never mixed.
    CardSource { Assessment => "assessment", Training => "training" }
);

/// Local date (`YYYY-MM-DD`) of a UTC instant (`YYYY-MM-DDTHH:MM:SSZ`, or with
/// fractional seconds) for a zone `offset_min` minutes east of UTC.
pub fn local_date(utc: &str, offset_min: i32) -> Option<crate::civil_date::CivilDate> {
    let date = crate::civil_date::CivilDate::parse(utc.get(..10)?)?;
    let hh: i64 = utc.get(11..13)?.parse().ok()?;
    let mm: i64 = utc.get(14..16)?.parse().ok()?;
    let minutes = hh * 60 + mm + i64::from(offset_min);
    Some(date.add_days(minutes.div_euclid(24 * 60)))
}

/// Offsets beyond ±14 h do not exist.
pub fn validate_offset(offset_min: i32) -> Result<i32, crate::ValidationError> {
    if (-14 * 60..=14 * 60).contains(&offset_min) {
        Ok(offset_min)
    } else {
        Err(crate::ValidationError::new(
            "utc_offset_min",
            "Zona horaria no válida.",
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DashboardMeta {
    pub metric_version: u32,
    /// Shown next to "objetivos cerca": a product threshold without a reference.
    pub near_target_pct: u32,
}

impl Default for DashboardMeta {
    fn default() -> Self {
        Self {
            metric_version: METRIC_VERSION,
            near_target_pct: targets::NEAR_TARGET_PCT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_date_crosses_midnight_both_ways() {
        assert_eq!(
            local_date("2026-12-09T23:30:00Z", 60).unwrap().to_string(),
            "2026-12-10"
        );
        assert_eq!(
            local_date("2026-12-10T00:30:00Z", -60).unwrap().to_string(),
            "2026-12-09"
        );
        assert_eq!(
            local_date("2026-12-10T12:00:00.123Z", 0)
                .unwrap()
                .to_string(),
            "2026-12-10"
        );
        assert!(local_date("bad", 0).is_none());
    }

    #[test]
    fn offset_limits() {
        assert!(validate_offset(840).is_ok());
        assert!(validate_offset(-841).is_err());
    }
}
