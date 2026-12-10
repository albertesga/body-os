//! Weekly adherence: planned calendar sessions (not rest days) completed against
//! planned, per Monday–Sunday week clipped to the period. Sessions planned after the
//! data date are "upcoming", never missed. A week without planned sessions has no
//! adherence ("sin plan"), never 0 %.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::period::{clipped_weeks, Span};
use crate::calendar::{EntryKind, EntryStatus};
use crate::civil_date::CivilDate;

pub struct PlannedEntry {
    pub date: CivilDate,
    pub kind: EntryKind,
    pub status: EntryStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WeekAdherence {
    pub from: String,
    pub to: String,
    /// Planned up to the data date.
    pub planned: u32,
    pub completed: u32,
    pub skipped: u32,
    /// Planned after the data date.
    pub upcoming: u32,
    /// No planned session in the week at all.
    pub no_plan: bool,
}

pub fn count(entries: &[PlannedEntry], span: Span, data_until: CivilDate) -> WeekAdherence {
    let mut w = WeekAdherence {
        from: span.from.to_string(),
        to: span.to.to_string(),
        planned: 0,
        completed: 0,
        skipped: 0,
        upcoming: 0,
        no_plan: false,
    };
    for e in entries
        .iter()
        .filter(|e| e.kind != EntryKind::Rest && e.date >= span.from && e.date <= span.to)
    {
        // Still pending today: it can be done later today, so it is not missed yet.
        let not_yet = (e.date > data_until && e.status != EntryStatus::Completed)
            || (e.date == data_until && e.status == EntryStatus::Pending);
        if not_yet {
            w.upcoming += 1;
            continue;
        }
        w.planned += 1;
        match e.status {
            EntryStatus::Completed => w.completed += 1,
            EntryStatus::Skipped => w.skipped += 1,
            EntryStatus::Pending => {}
        }
    }
    w.no_plan = w.planned == 0 && w.upcoming == 0;
    w
}

pub fn weekly_adherence(
    entries: &[PlannedEntry],
    period: Span,
    data_until: CivilDate,
) -> Vec<WeekAdherence> {
    clipped_weeks(period)
        .into_iter()
        .map(|w| count(entries, w, data_until))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::period::Month;

    fn e(on: &str, kind: EntryKind, status: EntryStatus) -> PlannedEntry {
        PlannedEntry {
            date: CivilDate::parse(on).unwrap(),
            kind,
            status,
        }
    }

    #[test]
    fn partial_week_counts_only_days_of_the_month() {
        // October 2026 starts on Thursday; Tuesday 29 Sept is outside.
        let entries = vec![
            e("2026-09-29", EntryKind::Strength, EntryStatus::Completed),
            e("2026-10-01", EntryKind::Strength, EntryStatus::Completed),
            e("2026-10-03", EntryKind::Strength, EntryStatus::Pending),
            e("2026-10-04", EntryKind::Rest, EntryStatus::Pending),
        ];
        let w = weekly_adherence(
            &entries,
            Month::parse("2026-10").unwrap().span(),
            CivilDate::parse("2026-10-31").unwrap(),
        );
        assert_eq!((w[0].planned, w[0].completed), (2, 1));
        assert_eq!(w[0].from, "2026-10-01");
        assert!(!w[0].no_plan);
        assert!(w[1].no_plan);
        assert_eq!(w[1].planned, 0);
    }

    #[test]
    fn future_sessions_are_upcoming() {
        let entries = vec![
            e("2026-12-08", EntryKind::Strength, EntryStatus::Completed),
            e("2026-12-12", EntryKind::Cardio, EntryStatus::Pending),
            e("2026-12-10", EntryKind::Strength, EntryStatus::Pending),
        ];
        let w = weekly_adherence(
            &entries,
            Month::parse("2026-12").unwrap().span(),
            CivilDate::parse("2026-12-10").unwrap(),
        );
        let week = w.iter().find(|w| w.from == "2026-12-07").unwrap();
        assert_eq!((week.planned, week.completed, week.upcoming), (1, 1, 2));
    }
}
