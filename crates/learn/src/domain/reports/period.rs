//! Calendar month and year windows in the user's local time, with the previous one for comparison.
use crate::domain::analytics::period::Windows;
use crate::domain::historical_date::days_from_civil;
use crate::domain::review::local_midnight;

fn start_of(y: i64, m: u32, off: i32) -> i64 {
    local_midnight(days_from_civil(y, m, 1), off)
}

fn days_in_month(y: i64, m: u32) -> i64 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    days_from_civil(ny, nm, 1) - days_from_civil(y, m, 1)
}

/// Windows of calendar month `(year, month)` and of the month before it.
pub fn month_windows(year: i64, month: u32, off: i32) -> Option<Windows> {
    if !(1..=12).contains(&month) || !(1970..=9999).contains(&year) {
        return None;
    }
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let (py, pm) = if month == 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    };
    Some(Windows {
        current_start: start_of(year, month, off),
        current_end: start_of(ny, nm, off),
        previous_start: Some(start_of(py, pm, off)),
        previous_end: Some(start_of(year, month, off)),
        days: Some(days_in_month(year, month)),
    })
}

/// Windows of calendar year `year` and of the year before it.
pub fn year_windows(year: i64, off: i32) -> Option<Windows> {
    if !(1970..=9999).contains(&year) {
        return None;
    }
    Some(Windows {
        current_start: start_of(year, 1, off),
        current_end: start_of(year + 1, 1, off),
        previous_start: Some(start_of(year - 1, 1, off)),
        previous_end: Some(start_of(year, 1, off)),
        days: Some(days_from_civil(year + 1, 1, 1) - days_from_civil(year, 1, 1)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_windows_are_adjacent_and_cover_the_month() {
        let w = month_windows(2026, 2, 0).unwrap();
        assert_eq!(w.days, Some(28));
        assert_eq!((w.current_end - w.current_start) / 86_400, 28);
        assert_eq!(w.previous_end, Some(w.current_start));
        assert_eq!((w.current_start - w.previous_start.unwrap()) / 86_400, 31);
    }

    #[test]
    fn december_rolls_into_next_year_and_january_into_previous() {
        let dec = month_windows(2026, 12, 0).unwrap();
        assert_eq!(dec.days, Some(31));
        let jan = month_windows(2027, 1, 0).unwrap();
        assert_eq!(jan.current_start, dec.current_end);
        assert_eq!(jan.previous_start, Some(dec.current_start));
    }

    #[test]
    fn leap_year_has_366_days() {
        assert_eq!(year_windows(2028, 0).unwrap().days, Some(366));
        assert_eq!(year_windows(2026, 0).unwrap().days, Some(365));
    }

    #[test]
    fn local_offset_shifts_the_boundaries() {
        let utc = month_windows(2026, 5, 0).unwrap();
        let madrid = month_windows(2026, 5, 120).unwrap();
        assert_eq!(utc.current_start - madrid.current_start, 120 * 60);
    }

    #[test]
    fn invalid_input_is_rejected() {
        assert!(month_windows(2026, 13, 0).is_none());
        assert!(month_windows(1800, 1, 0).is_none());
        assert!(year_windows(0, 0).is_none());
    }
}
