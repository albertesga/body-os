//! Timestamp parsing without a date library: ISO 8601 / RFC 3339, the Apple Health
//! form `2026-01-05 07:30:00 +0100`, and zone-less values with an explicit offset.

use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

/// A parsed instant: UTC in RFC 3339 (`…Z`, seconds precision) and the local calendar day
/// in the zone the file stated (or the one the user chose).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    pub utc: String,
    pub local_day: String,
}

fn num(s: &str) -> Option<i64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// `default_offset_min`: used when the text has no zone.
pub fn parse_timestamp(text: &str, default_offset_min: i32) -> Option<Stamp> {
    let t = text.trim();
    if t.len() < 10 || t.len() > 40 || !t.is_ascii() {
        return None;
    }
    let (y, rest) = (num(&t[0..4])?, &t[4..]);
    if !rest.starts_with('-') {
        return None;
    }
    let mo = num(&rest[1..3])?;
    if rest.as_bytes().get(3) != Some(&b'-') {
        return None;
    }
    let d = num(&rest[4..6])?;
    let tail = &rest[6..];
    let (h, mi, s, zone): (i64, i64, i64, &str) = if tail.is_empty() {
        (0, 0, 0, "")
    } else {
        let b = tail.as_bytes();
        if b[0] != b'T' && b[0] != b' ' {
            return None;
        }
        let tm = &tail[1..];
        if tm.len() < 5 || tm.as_bytes()[2] != b':' {
            return None;
        }
        let h = num(&tm[0..2])?;
        let mi = num(&tm[3..5])?;
        let mut idx = 5;
        let mut s = 0;
        if tm.as_bytes().get(5) == Some(&b':') {
            s = num(tm.get(6..8)?)?;
            idx = 8;
            // Fraction of a second: ignored (seconds precision).
            if tm.as_bytes().get(8) == Some(&b'.') {
                let mut j = 9;
                while tm.as_bytes().get(j).is_some_and(u8::is_ascii_digit) {
                    j += 1;
                }
                idx = j;
            }
        }
        (h, mi, s, tm[idx..].trim())
    };
    let offset_s: i32 = if zone.is_empty() {
        default_offset_min.checked_mul(60)?
    } else if zone == "Z" || zone == "z" {
        0
    } else {
        let sign = match zone.as_bytes()[0] {
            b'+' => 1,
            b'-' => -1,
            _ => return None,
        };
        let z = zone[1..].replace(':', "");
        if z.len() != 4 {
            return None;
        }
        let zh = num(&z[0..2])? as i32;
        let zm = num(&z[2..4])? as i32;
        if zh > 14 || zm > 59 {
            return None;
        }
        sign * (zh * 3600 + zm * 60)
    };
    let date = Date::from_calendar_date(y as i32, Month::try_from(mo as u8).ok()?, d as u8).ok()?;
    let time = Time::from_hms(h as u8, mi as u8, s as u8).ok()?;
    let offset = UtcOffset::from_whole_seconds(offset_s).ok()?;
    let local: OffsetDateTime = PrimitiveDateTime::new(date, time).assume_offset(offset);
    let utc = local.to_offset(UtcOffset::UTC);
    Some(Stamp {
        utc: fmt_utc(utc),
        local_day: format!("{:04}-{:02}-{:02}", y, mo, d),
    })
}

pub fn fmt_utc(t: OffsetDateTime) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        t.year(),
        t.month() as u8,
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

/// Unix seconds to a stamp in the given offset (used by FIT, whose times are absolute).
pub fn from_unix(secs: i64, offset_min: i32) -> Option<Stamp> {
    let utc = OffsetDateTime::from_unix_timestamp(secs).ok()?;
    let local = utc.to_offset(UtcOffset::from_whole_seconds(offset_min.checked_mul(60)?).ok()?);
    Some(Stamp {
        utc: fmt_utc(utc),
        local_day: format!(
            "{:04}-{:02}-{:02}",
            local.year(),
            local.month() as u8,
            local.day()
        ),
    })
}

/// Seconds since the Unix epoch of a stamp's UTC text.
pub fn unix_of(utc: &str) -> Option<i64> {
    parse_timestamp(utc, 0).and_then(|s| {
        let t = &s.utc;
        let d = Date::from_calendar_date(
            t[0..4].parse().ok()?,
            Month::try_from(t[5..7].parse::<u8>().ok()?).ok()?,
            t[8..10].parse().ok()?,
        )
        .ok()?;
        let tm = Time::from_hms(
            t[11..13].parse().ok()?,
            t[14..16].parse().ok()?,
            t[17..19].parse().ok()?,
        )
        .ok()?;
        Some(PrimitiveDateTime::new(d, tm).assume_utc().unix_timestamp())
    })
}

/// An absolute time (`…Z` or with offset) whose local day is the one in the user's zone.
/// Text without a zone is read as UTC (GPX and TCX specify UTC).
pub fn in_user_zone(text: &str, user_offset_min: i32) -> Option<Stamp> {
    let s = parse_timestamp(text, 0)?;
    from_unix(unix_of(&s.utc)?, user_offset_min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc3339_with_offset_to_utc_and_local_day() {
        let s = parse_timestamp("2026-03-01T23:30:00+02:00", 0).unwrap();
        assert_eq!(s.utc, "2026-03-01T21:30:00Z");
        assert_eq!(s.local_day, "2026-03-01");
    }

    #[test]
    fn apple_style_zone() {
        let s = parse_timestamp("2026-01-05 07:30:00 +0100", 0).unwrap();
        assert_eq!(s.utc, "2026-01-05T06:30:00Z");
    }

    #[test]
    fn naive_uses_default_offset_and_date_only_is_midnight() {
        let s = parse_timestamp("2026-03-01 08:00:00", 60).unwrap();
        assert_eq!(s.utc, "2026-03-01T07:00:00Z");
        let d = parse_timestamp("2026-03-01", -300).unwrap();
        assert_eq!(d.utc, "2026-03-01T05:00:00Z");
        assert_eq!(d.local_day, "2026-03-01");
    }

    #[test]
    fn fractions_ignored_and_garbage_rejected() {
        assert!(parse_timestamp("2026-03-01T08:00:00.123Z", 0).is_some());
        for bad in [
            "",
            "hoy",
            "2026-13-01",
            "2026-02-30",
            "2026-03-01T25:00",
            "2026-03-01T08:00:00+9900",
        ] {
            assert!(parse_timestamp(bad, 0).is_none(), "{bad}");
        }
    }

    #[test]
    fn unix_roundtrip() {
        let s = from_unix(1_772_000_000, 0).unwrap();
        assert_eq!(unix_of(&s.utc), Some(1_772_000_000));
    }
}
