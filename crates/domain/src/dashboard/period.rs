//! Dashboard periods on local calendar dates: the last 1, 3, 6 or 12 months up to
//! today (inclusive), or the whole history. The previous period has the same length
//! and ends the day before the current one starts.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::assessment::compare::months_before;
use crate::civil_date::CivilDate;

vocabulary!(
    PeriodKind {
        OneMonth => "one-month",
        ThreeMonths => "three-months",
        SixMonths => "six-months",
        OneYear => "one-year",
        All => "all",
    }
);

impl PeriodKind {
    fn months(self) -> Option<u32> {
        match self {
            PeriodKind::OneMonth => Some(1),
            PeriodKind::ThreeMonths => Some(3),
            PeriodKind::SixMonths => Some(6),
            PeriodKind::OneYear => Some(12),
            PeriodKind::All => None,
        }
    }
}

/// Inclusive range of local dates. `from = None`: since the first record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PeriodRange {
    pub kind: PeriodKind,
    pub from: Option<String>,
    pub to: String,
}

impl PeriodRange {
    pub fn current(kind: PeriodKind, today: CivilDate) -> Self {
        Self {
            kind,
            from: kind.months().map(|m| months_before(today, m).to_string()),
            to: today.to_string(),
        }
    }

    /// Same length, just before `current`. None for the whole history.
    pub fn previous(&self) -> Option<Self> {
        let months = self.kind.months()?;
        let start = CivilDate::parse(self.from.as_deref()?)?;
        let to = start.add_days(-1);
        Some(Self {
            kind: self.kind,
            from: Some(months_before(start, months).to_string()),
            to: to.to_string(),
        })
    }

    /// `date` is `YYYY-MM-DD`; ISO strings compare like dates.
    pub fn contains(&self, date: &str) -> bool {
        self.from.as_deref().is_none_or(|f| date >= f) && date <= self.to.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> CivilDate {
        CivilDate::parse(s).unwrap()
    }

    #[test]
    fn three_months_up_to_today() {
        let p = PeriodRange::current(PeriodKind::ThreeMonths, d("2026-12-10"));
        assert_eq!(p.from.as_deref(), Some("2026-09-10"));
        assert_eq!(p.to, "2026-12-10");
        assert!(p.contains("2026-09-10") && p.contains("2026-12-10"));
        assert!(!p.contains("2026-09-09") && !p.contains("2026-12-11"));
    }

    #[test]
    fn previous_period_has_the_same_length() {
        let p = PeriodRange::current(PeriodKind::ThreeMonths, d("2026-12-10"));
        let prev = p.previous().unwrap();
        assert_eq!(prev.from.as_deref(), Some("2026-06-10"));
        assert_eq!(prev.to, "2026-09-09");
    }

    #[test]
    fn whole_history() {
        let p = PeriodRange::current(PeriodKind::All, d("2026-12-10"));
        assert!(p.from.is_none() && p.contains("2001-01-01"));
        assert!(p.previous().is_none());
    }

    #[test]
    fn one_month_clamps_the_day() {
        let p = PeriodRange::current(PeriodKind::OneMonth, d("2027-03-31"));
        assert_eq!(p.from.as_deref(), Some("2027-02-28"));
    }
}
