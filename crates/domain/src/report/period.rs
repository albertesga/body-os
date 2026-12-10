//! Report periods on local calendar dates: a natural month (`YYYY-MM`) or year
//! (`YYYY`), the same month N months earlier, and the Monday–Sunday weeks that touch a
//! month, clipped to it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::civil_date::{days_in_month, CivilDate};
use crate::ValidationError;

/// Oldest period a report can be generated for (product limit).
pub const MIN_YEAR: i32 = 2000;

vocabulary!(
    ReportKind { Monthly => "monthly", Annual => "annual" }
);

/// Inclusive local-date range of a report period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub from: CivilDate,
    pub to: CivilDate,
}

impl Span {
    pub fn contains(&self, on: &str) -> bool {
        CivilDate::parse(on).is_some_and(|d| d >= self.from && d <= self.to)
    }
}

/// A month as (year, month 1–12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Month {
    pub year: i32,
    pub month: u32,
}

impl Month {
    pub fn parse(s: &str) -> Option<Self> {
        if s.len() != 7 || s.as_bytes()[4] != b'-' {
            return None;
        }
        let year: i32 = s.get(..4)?.parse().ok()?;
        let month: u32 = s.get(5..)?.parse().ok()?;
        (1..=12).contains(&month).then_some(Self { year, month })
    }

    pub fn of(d: CivilDate) -> Self {
        let (year, month, _) = d.ymd();
        Self { year, month }
    }

    pub fn minus(self, months: u32) -> Self {
        let total = self.year * 12 + self.month as i32 - 1 - months as i32;
        Self {
            year: total.div_euclid(12),
            month: total.rem_euclid(12) as u32 + 1,
        }
    }

    pub fn span(self) -> Span {
        Span {
            from: CivilDate::from_ymd(self.year, self.month, 1).expect("valid month"),
            to: CivilDate::from_ymd(self.year, self.month, days_in_month(self.year, self.month))
                .expect("valid month"),
        }
    }

    /// `on` (`YYYY-MM-DD`) falls in this month.
    pub fn contains(self, on: &str) -> bool {
        on.get(..7) == Some(self.to_string().as_str())
    }
}

impl std::fmt::Display for Month {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

pub fn year_span(year: i32) -> Span {
    Span {
        from: CivilDate::from_ymd(year, 1, 1).expect("valid year"),
        to: CivilDate::from_ymd(year, 12, 31).expect("valid year"),
    }
}

/// A month `YYYY-MM` from `MIN_YEAR` up to the month of `today`.
pub fn check_month(s: &str, today: CivilDate) -> Result<Month, ValidationError> {
    let m = Month::parse(s)
        .filter(|m| m.year >= MIN_YEAR && *m <= Month::of(today))
        .ok_or_else(|| {
            ValidationError::new("month", "Mes no válido: usa AAAA-MM, hasta el mes actual.")
        })?;
    Ok(m)
}

/// A year from `MIN_YEAR` up to the year of `today`.
pub fn check_year(year: i32, today: CivilDate) -> Result<i32, ValidationError> {
    if (MIN_YEAR..=today.ymd().0).contains(&year) {
        Ok(year)
    } else {
        Err(ValidationError::new(
            "year",
            "Año no válido: desde 2000 hasta el año actual.",
        ))
    }
}

/// Monday–Sunday weeks that touch `span`, each clipped to it.
pub fn clipped_weeks(span: Span) -> Vec<Span> {
    let mut out = Vec::new();
    let mut start = span.from.week_start();
    while start <= span.to {
        let end = start.add_days(6);
        out.push(Span {
            from: start.max(span.from),
            to: end.min(span.to),
        });
        start = start.add_days(7);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> CivilDate {
        CivilDate::parse(s).unwrap()
    }

    #[test]
    fn month_arithmetic_crosses_years() {
        let m = Month::parse("2026-02").unwrap();
        assert_eq!(m.minus(1).to_string(), "2026-01");
        assert_eq!(m.minus(3).to_string(), "2025-11");
        assert_eq!(m.minus(12).to_string(), "2025-02");
        assert_eq!(m.span().to.to_string(), "2026-02-28");
        assert!(m.contains("2026-02-14"));
        assert!(!m.contains("2026-03-01"));
    }

    #[test]
    fn month_validation() {
        let today = d("2026-12-10");
        assert!(check_month("2026-12", today).is_ok());
        assert!(check_month("2027-01", today).is_err());
        assert!(check_month("1999-12", today).is_err());
        assert!(check_month("2026-13", today).is_err());
        assert!(check_month("2026-1", today).is_err());
        assert!(check_year(2026, today).is_ok());
        assert!(check_year(2027, today).is_err());
    }

    #[test]
    fn partial_first_week_is_clipped() {
        // October 2026 starts on a Thursday.
        let w = clipped_weeks(Month::parse("2026-10").unwrap().span());
        assert_eq!(w[0].from.to_string(), "2026-10-01");
        assert_eq!(w[0].to.to_string(), "2026-10-04");
        assert_eq!(w[1].from.to_string(), "2026-10-05");
        assert_eq!(w.last().unwrap().to.to_string(), "2026-10-31");
        assert_eq!(w.len(), 5);
    }
}
