//! Civil (calendar) dates without time zone, `YYYY-MM-DD`. The calendar stores these
//! on purpose: a session "on Tuesday" is a local calendar day, not an instant. The UI
//! decides which day is "today" in the user's zone; instants stay in UTC elsewhere.
//!
//! Day arithmetic uses Howard Hinnant's `days_from_civil` / `civil_from_days`
//! algorithms (public domain), valid for the proleptic Gregorian calendar.

use std::fmt;

use crate::profile::Weekday;
use crate::ValidationError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CivilDate {
    days: i64,
}

/// Dates accepted from the UI: enough for any realistic plan.
pub const MIN_YEAR: i32 = 2000;
pub const MAX_YEAR: i32 = 2200;

impl CivilDate {
    pub fn from_ymd(y: i32, m: u32, d: u32) -> Option<Self> {
        if !(MIN_YEAR..=MAX_YEAR).contains(&y) || !(1..=12).contains(&m) {
            return None;
        }
        if d == 0 || d > days_in_month(y, m) {
            return None;
        }
        Some(Self {
            days: days_from_civil(y, m, d),
        })
    }

    /// Parses `YYYY-MM-DD` strictly.
    pub fn parse(s: &str) -> Option<Self> {
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let num = |r: std::ops::Range<usize>| -> Option<u32> {
            let part = &s[r];
            part.bytes()
                .all(|c| c.is_ascii_digit())
                .then(|| part.parse().ok())
                .flatten()
        };
        Self::from_ymd(num(0..4)? as i32, num(5..7)?, num(8..10)?)
    }

    /// Like [`parse`](Self::parse) but with a Spanish validation error for `field`.
    pub fn parse_field(s: &str, field: &str) -> Result<Self, ValidationError> {
        Self::parse(s).ok_or_else(|| {
            ValidationError::new(field, "Fecha no válida: usa el formato AAAA-MM-DD.")
        })
    }

    /// Validates the local "today" sent by the UI against the current UTC instant
    /// (RFC 3339). Local time is at most 14 h away from UTC, so a valid local date
    /// is the UTC date or the day before or after; anything else is rejected so the
    /// WebView cannot regenerate the pattern from an arbitrary date.
    pub fn parse_local_today(today: &str, now_utc: &str) -> Result<Self, ValidationError> {
        let t = Self::parse_field(today, "today")?;
        let utc = now_utc.get(..10).and_then(Self::parse);
        match utc {
            Some(u) if t.days_until(u).abs() <= 1 => Ok(t),
            Some(_) => Err(ValidationError::new(
                "today",
                "La fecha de hoy no coincide con el reloj del sistema.",
            )),
            // Clock unreadable: keep working with the UI's date.
            None => Ok(t),
        }
    }

    pub fn ymd(self) -> (i32, u32, u32) {
        civil_from_days(self.days)
    }

    pub fn add_days(self, n: i64) -> Self {
        Self {
            days: self.days + n,
        }
    }

    pub fn days_until(self, other: Self) -> i64 {
        other.days - self.days
    }

    /// ISO weekday: Monday = 1 … Sunday = 7.
    pub fn iso_weekday(self) -> u32 {
        // 1970-01-01 was a Thursday (4).
        ((self.days + 3).rem_euclid(7) + 1) as u32
    }

    pub fn weekday(self) -> Weekday {
        Weekday::ALL[(self.iso_weekday() - 1) as usize]
    }

    /// Monday of this date's ISO week.
    pub fn week_start(self) -> Self {
        self.add_days(-(self.iso_weekday() as i64 - 1))
    }

    pub fn first_of_month(self) -> Self {
        let (y, m, _) = self.ymd();
        Self {
            days: days_from_civil(y, m, 1),
        }
    }
}

impl fmt::Display for CivilDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (y, m, d) = self.ymd();
        write!(f, "{y:04}-{m:02}-{d:02}")
    }
}

pub fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((y + i64::from(m <= 2)) as i32, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> CivilDate {
        CivilDate::parse(s).unwrap()
    }

    #[test]
    fn local_today_must_be_within_a_day_of_utc() {
        let now = "2026-12-10T23:30:00Z";
        for ok in ["2026-12-09", "2026-12-10", "2026-12-11"] {
            assert_eq!(CivilDate::parse_local_today(ok, now).unwrap(), d(ok));
        }
        for bad in ["2026-12-12", "2025-12-10", "2030-01-01"] {
            assert_eq!(
                CivilDate::parse_local_today(bad, now).unwrap_err().field,
                "today"
            );
        }
        assert!(CivilDate::parse_local_today("x", now).is_err());
    }

    #[test]
    fn parse_and_format_round_trip() {
        for s in ["2026-12-10", "2000-01-01", "2024-02-29", "2199-12-31"] {
            assert_eq!(d(s).to_string(), s);
        }
    }

    #[test]
    fn rejects_invalid() {
        for s in [
            "2026-2-10",
            "2026-02-30",
            "2025-02-29",
            "1999-12-31",
            "2026-13-01",
            "abcd-ef-gh",
            "+026-12-10",
        ] {
            assert!(CivilDate::parse(s).is_none(), "{s}");
        }
        assert!(CivilDate::parse_field("x", "date").is_err());
    }

    #[test]
    fn leap_years() {
        assert_eq!(d("2024-02-28").add_days(1).to_string(), "2024-02-29");
        assert_eq!(d("2100-02-28").add_days(1).to_string(), "2100-03-01");
        assert_eq!(d("2000-02-28").add_days(1).to_string(), "2000-02-29");
    }

    #[test]
    fn year_change_and_weeks() {
        assert_eq!(d("2026-12-31").add_days(1).to_string(), "2027-01-01");
        // 2026-12-10 is a Thursday.
        assert_eq!(d("2026-12-10").iso_weekday(), 4);
        assert_eq!(d("2026-12-10").weekday(), Weekday::Thursday);
        assert_eq!(d("2026-12-10").week_start().to_string(), "2026-12-07");
        // ISO week crossing the year: 2027-01-01 is a Friday.
        assert_eq!(d("2027-01-01").week_start().to_string(), "2026-12-28");
        assert_eq!(d("2026-12-10").first_of_month().to_string(), "2026-12-01");
        assert_eq!(d("2026-12-07").days_until(d("2026-12-14")), 7);
    }
}
