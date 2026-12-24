//! Historical dates: exact, approximate, uncertain or disputed; single point or range; BCE years.
//! Years are signed with no year zero: −490 = 490 BCE.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatePoint {
    pub year: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DatePrecision {
    Day,
    Month,
    Year,
    Decade,
    Century,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateCertainty {
    Certain,
    Approximate,
    Uncertain,
    Disputed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoricalDate {
    pub start: DatePoint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<DatePoint>,
    pub precision: DatePrecision,
    pub certainty: DateCertainty,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

pub const YEAR_LIMIT: i32 = 100_000;

pub fn is_leap(year: i32) -> bool {
    // Proleptic Gregorian on astronomical years (1 BCE = year 0 astronomically).
    let y = if year < 0 { year + 1 } else { year };
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

impl DatePoint {
    fn problems(&self, which: &str) -> Vec<String> {
        let mut out = vec![];
        if self.year == 0 {
            out.push(format!("{which}: no existe el año 0 (usa −1 para 1 a.C.)"));
        }
        if self.year.abs() > YEAR_LIMIT {
            out.push(format!("{which}: año fuera de rango"));
        }
        match (self.month, self.day) {
            (None, Some(_)) => out.push(format!("{which}: no hay día sin mes")),
            (Some(m), d) if !(1..=12).contains(&m) => {
                let _ = d;
                out.push(format!("{which}: mes no válido"));
            }
            (Some(m), Some(d)) if d == 0 || d > days_in_month(self.year, m) => {
                out.push(format!("{which}: día no válido"))
            }
            _ => {}
        }
        out
    }

    /// Chronological sort key (year, month, day), missing parts count as the start of the period.
    pub fn sort_key(&self) -> i64 {
        i64::from(self.year) * 10_000
            + i64::from(self.month.unwrap_or(1)) * 100
            + i64::from(self.day.unwrap_or(1))
    }
}

impl HistoricalDate {
    pub fn problems(&self) -> Vec<String> {
        let mut out = self.start.problems("Inicio");
        if let Some(end) = &self.end {
            out.extend(end.problems("Fin"));
            if end.sort_key() < self.start.sort_key() {
                out.push("el final del rango es anterior al inicio".into());
            }
        }
        for (name, v) in [("texto", &self.display), ("notas", &self.notes)] {
            if let Some(s) = v {
                if s.chars().count() > 1_000 || super::profile_rules::has_unsafe_chars(s) {
                    out.push(format!("{name} no válido"));
                }
            }
        }
        out
    }

    pub fn sort_key(&self) -> i64 {
        self.start.sort_key()
    }

    /// Default human-readable text, e.g. "c. 490 a.C." or "1450–1460 (disputada)".
    pub fn default_display(&self) -> String {
        let point = |p: &DatePoint| {
            let y = if p.year < 0 {
                format!("{} a.C.", -p.year)
            } else {
                p.year.to_string()
            };
            match (self.precision, p.month, p.day) {
                (DatePrecision::Day, Some(m), Some(d)) => format!("{d}/{m}/{y}"),
                (DatePrecision::Day | DatePrecision::Month, Some(m), _) => format!("{m}/{y}"),
                (DatePrecision::Decade, ..) => format!("década de {y}"),
                (DatePrecision::Century, ..) => format!("siglo de {y}"),
                _ => y,
            }
        };
        let mut s = point(&self.start);
        if let Some(end) = &self.end {
            s = format!("{s}–{}", point(end));
        }
        match self.certainty {
            DateCertainty::Certain => s,
            DateCertainty::Approximate => format!("c. {s}"),
            DateCertainty::Uncertain => format!("{s} (incierta)"),
            DateCertainty::Disputed => format!("{s} (disputada)"),
        }
    }
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = i64::from((m + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Parses the `YYYY-MM-DD` prefix of an ISO date/datetime into a day number.
pub fn iso_day_number(s: &str) -> Option<i64> {
    let y: i64 = s.get(0..4)?.parse().ok()?;
    let m: u32 = s.get(5..7)?.parse().ok()?;
    let d: u32 = s.get(8..10)?.parse().ok()?;
    Some(days_from_civil(y, m, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(start: i32, end: Option<i32>, c: DateCertainty) -> HistoricalDate {
        HistoricalDate {
            start: DatePoint {
                year: start,
                month: None,
                day: None,
            },
            end: end.map(|y| DatePoint {
                year: y,
                month: None,
                day: None,
            }),
            precision: DatePrecision::Year,
            certainty: c,
            display: None,
            notes: None,
        }
    }

    #[test]
    fn approximate_bce_date() {
        let d = date(-490, None, DateCertainty::Approximate);
        assert!(d.problems().is_empty());
        assert_eq!(d.default_display(), "c. 490 a.C.");
        assert!(d.sort_key() < date(-44, None, DateCertainty::Certain).sort_key());
    }

    #[test]
    fn disputed_range_sorts_by_start() {
        let d = date(1450, Some(1460), DateCertainty::Disputed);
        assert!(d.problems().is_empty());
        assert_eq!(d.default_display(), "1450–1460 (disputada)");
        assert_eq!(d.sort_key(), 1450 * 10_000 + 101);
    }

    #[test]
    fn invalid_dates() {
        assert!(!date(1460, Some(1450), DateCertainty::Certain)
            .problems()
            .is_empty());
        assert!(!date(0, None, DateCertainty::Certain).problems().is_empty());
        let mut d = date(2023, None, DateCertainty::Certain);
        d.start.month = Some(2);
        d.start.day = Some(29);
        assert!(!d.problems().is_empty());
        d.start.year = 2024;
        assert!(d.problems().is_empty());
        d.start.month = None;
        assert!(!d.problems().is_empty());
    }

    #[test]
    fn day_numbers() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(
            iso_day_number("2026-01-22").unwrap() - iso_day_number("2026-01-01").unwrap(),
            21
        );
        assert_eq!(
            iso_day_number("2024-03-01T00:00:00Z").unwrap() - iso_day_number("2024-02-28").unwrap(),
            2
        );
    }
}
