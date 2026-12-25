//! Analysis periods: current window vs the previous window of the same length.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::review::local_midnight;

const SECS_PER_DAY: i64 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum Period {
    D7,
    D30,
    D90,
    M6,
    Y1,
    All,
}

impl Period {
    /// Length in days; `None` for all time (no previous period).
    pub fn days(self) -> Option<i64> {
        match self {
            Period::D7 => Some(7),
            Period::D30 => Some(30),
            Period::D90 => Some(90),
            Period::M6 => Some(182),
            Period::Y1 => Some(365),
            Period::All => None,
        }
    }
}

/// Half-open UTC windows `[start, end)` in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "PeriodWindows")]
pub struct Windows {
    pub current_start: i64,
    pub current_end: i64,
    pub previous_start: Option<i64>,
    pub previous_end: Option<i64>,
    /// Number of local days in the current window (for per-day rates); `None` for all time.
    pub days: Option<i64>,
}

/// Windows ending at `now` (exclusive) and aligned to local midnights: the current window covers
/// the `days` local days up to and including today; the previous window the `days` before.
/// For all time the window starts at the epoch and has no previous window.
pub fn windows(period: Period, now_secs: i64, offset_minutes: i32) -> Windows {
    let today = (now_secs + i64::from(offset_minutes) * 60).div_euclid(SECS_PER_DAY);
    let end = local_midnight(today + 1, offset_minutes);
    match period.days() {
        Some(d) => {
            let start = local_midnight(today + 1 - d, offset_minutes);
            let prev_start = local_midnight(today + 1 - 2 * d, offset_minutes);
            Windows {
                current_start: start,
                current_end: end,
                previous_start: Some(prev_start),
                previous_end: Some(start),
                days: Some(d),
            }
        }
        None => Windows {
            current_start: 0,
            current_end: end,
            previous_start: None,
            previous_end: None,
            days: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-10T12:00:00Z
    const NOW: i64 = 1_796_904_000;

    #[test]
    fn current_and_previous_are_adjacent_and_equal_length() {
        let w = windows(Period::D30, NOW, 0);
        assert_eq!(w.current_start, w.previous_end.unwrap());
        assert_eq!(w.current_end - w.current_start, 30 * SECS_PER_DAY);
        assert_eq!(
            w.previous_end.unwrap() - w.previous_start.unwrap(),
            30 * SECS_PER_DAY
        );
        assert!(w.current_end > NOW);
    }

    #[test]
    fn windows_align_to_local_midnight() {
        // Madrid in winter: UTC+1 => local midnight is 23:00Z the day before.
        let w = windows(Period::D7, NOW, 60);
        assert_eq!(w.current_end.rem_euclid(SECS_PER_DAY), 23 * 3600);
        assert_eq!(w.current_start.rem_euclid(SECS_PER_DAY), 23 * 3600);
    }

    #[test]
    fn all_time_has_no_previous_window() {
        let w = windows(Period::All, NOW, 0);
        assert_eq!(w.current_start, 0);
        assert!(w.previous_start.is_none() && w.days.is_none());
    }

    #[test]
    fn today_is_included_in_current_window() {
        let w = windows(Period::D7, NOW, 0);
        assert!(NOW >= w.current_start && NOW < w.current_end);
    }
}
