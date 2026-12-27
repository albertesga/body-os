//! Repository of padel matches. A match is a calendar entry with a row of its own: the entry keeps
//! the day, the status and the description, and its island of the week, the hour.

use body_os_domain::calendar::{EntryKind, EntryStatus};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::padel::{
    parse_sets, section_of, sets_text, MatchOutcome, MatchResult, PadelMatch, ValidMatch,
    PADEL_TITLE,
};
use body_os_domain::week::session_minutes;
use rusqlite::{params, OptionalExtension, Row};

use crate::calendar::{insert_entry, skip_in_pattern};
use crate::{Db, Result, StorageError};

const SELECT: &str =
    "SELECT e.id, e.date, i.start_min, i.duration_min, e.planned_duration_s, m.opponents, e.note,
        m.outcome, m.sets, e.status, m.calendar_entry_id IS NOT NULL
     FROM calendar_entry e
     LEFT JOIN plan_island i ON i.calendar_entry_id = e.id
     LEFT JOIN padel_match m ON m.calendar_entry_id = e.id";

struct Raw {
    m: PadelMatch,
    outcome: Option<String>,
    sets: Option<String>,
    status: String,
}

fn read(r: &Row<'_>) -> rusqlite::Result<Raw> {
    let island: Option<u32> = r.get(3)?;
    Ok(Raw {
        m: PadelMatch {
            calendar_entry_id: r.get(0)?,
            date: r.get(1)?,
            start_min: r.get(2)?,
            duration_min: island.unwrap_or(session_minutes(r.get(4)?)),
            opponents: r.get(5)?,
            description: r.get(6)?,
            result: None,
            status: EntryStatus::Pending,
            section: body_os_domain::padel::MatchSection::Upcoming,
            saved: r.get(10)?,
        },
        outcome: r.get(7)?,
        sets: r.get(8)?,
        status: r.get(9)?,
    })
}

/// What cannot be read is named, never quoted: the error reaches the log.
fn finish(raw: Raw, today: CivilDate) -> Result<PadelMatch> {
    let Raw {
        mut m,
        outcome,
        sets,
        status,
    } = raw;
    m.status = EntryStatus::from_id(&status)
        .ok_or_else(|| StorageError::Corrupt("calendar_entry.status".into()))?;
    if let Some(o) = outcome {
        m.result = Some(MatchResult {
            outcome: MatchOutcome::from_id(&o)
                .ok_or_else(|| StorageError::Corrupt("padel_match.outcome".into()))?,
            sets: sets
                .map(|s| {
                    parse_sets(&s).ok_or_else(|| StorageError::Corrupt("padel_match.sets".into()))
                })
                .transpose()?
                .unwrap_or_default(),
        });
    }
    m.section = section_of(&m.date, m.status, m.result.is_some(), today);
    Ok(m)
}

impl Db {
    /// Every match, by day and hour.
    pub fn padel_matches(&self, today: CivilDate) -> Result<Vec<PadelMatch>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "{SELECT} WHERE m.calendar_entry_id IS NOT NULL ORDER BY e.date, i.start_min, e.id"
        ))?;
        let rows = stmt
            .query_map([], read)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().map(|r| finish(r, today)).collect()
    }

    /// An entry as a match, also if nobody has filled it in as one yet.
    pub fn padel_match(&self, entry_id: u32, today: CivilDate) -> Result<Option<PadelMatch>> {
        self.conn()
            .query_row(&format!("{SELECT} WHERE e.id = ?1"), [entry_id], read)
            .optional()?
            .map(|r| finish(r, today))
            .transpose()
    }

    /// Padel already in the plan that day and still not a match, without an hour or at this one.
    /// Also if it was already marked as done.
    pub fn padel_to_fill(&self, date: CivilDate, start_min: Option<u32>) -> Result<Option<u32>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT e.id FROM calendar_entry e
                 LEFT JOIN plan_island i ON i.calendar_entry_id = e.id
                 WHERE e.date = ?1 AND e.kind = ?2 AND e.title = ?3 AND e.status <> 'skipped'
                   AND (i.id IS NULL OR i.start_min = ?4)
                   AND NOT EXISTS (SELECT 1 FROM padel_match m WHERE m.calendar_entry_id = e.id)
                 ORDER BY i.id IS NULL, e.id LIMIT 1",
                params![
                    date.to_string(),
                    EntryKind::Sport.as_id(),
                    PADEL_TITLE,
                    start_min
                ],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Saves the entry, its hour and the match, or nothing. `theme_id` is the one of a new island.
    /// The entry counts as changed by hand: a new weekly pattern leaves it alone.
    pub fn save_padel_match(
        &self,
        entry: Option<u32>,
        m: &ValidMatch,
        status: EntryStatus,
        theme_id: u32,
        now: &str,
    ) -> Result<u32> {
        let date = m.date.to_string();
        let seconds = m.duration_min * 60;
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let id = match entry {
            Some(id) => id,
            None => insert_entry(
                &tx,
                m.date,
                EntryKind::Sport,
                None,
                PADEL_TITLE,
                Some(seconds),
                None,
                now,
            )?,
        };
        tx.execute(
            "UPDATE calendar_entry SET date = ?2, planned_duration_s = ?3, note = ?4, status = ?5, moved_manually = 1,
               completed_at = CASE WHEN ?5 = 'completed' THEN coalesce(completed_at, ?6) END, updated_at = ?6
             WHERE id = ?1",
            params![id, date, seconds, m.description, status.as_id(), now],
        )?;
        match m.start_min {
            Some(start) => tx.execute(
                "INSERT INTO plan_island (date, start_min, duration_min, theme_id, title, note, done, calendar_entry_id, created_at, updated_at)
                 VALUES (?2, ?3, ?4, ?5, NULL, NULL, 0, ?1, ?6, ?6)
                 ON CONFLICT (calendar_entry_id) DO UPDATE SET date = ?2, start_min = ?3, duration_min = ?4, updated_at = ?6",
                params![id, date, start, m.duration_min, theme_id, now],
            )?,
            None => tx.execute("DELETE FROM plan_island WHERE calendar_entry_id = ?1", [id])?,
        };
        let result = m.result.as_ref();
        tx.execute(
            "INSERT INTO padel_match (calendar_entry_id, opponents, outcome, sets, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)
             ON CONFLICT (calendar_entry_id) DO UPDATE SET opponents = ?2, outcome = ?3, sets = ?4, updated_at = ?5",
            params![
                id,
                m.opponents,
                result.map(|r| r.outcome.as_id()),
                result.and_then(|r| sets_text(&r.sets)),
                now
            ],
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// Removes a match with its entry and its hour, played or not.
    pub fn delete_padel_match(&self, entry_id: u32) -> Result<bool> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        skip_in_pattern(&tx, entry_id)?;
        let deleted = tx.execute(
            "DELETE FROM calendar_entry WHERE id = ?1
               AND EXISTS (SELECT 1 FROM padel_match m WHERE m.calendar_entry_id = ?1)",
            [entry_id],
        )? == 1;
        // Dropping the transaction undoes the note of an entry that could not go.
        if deleted {
            tx.commit()?;
        }
        Ok(deleted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migrations::{migrate, migrate_to};
    use body_os_domain::calendar::PatternSlot;
    use body_os_domain::padel::{MatchSection, SetScore};
    use body_os_domain::profile::Weekday;
    use rusqlite::Connection;

    fn d(s: &str) -> CivilDate {
        CivilDate::parse(s).unwrap()
    }
    fn today() -> CivilDate {
        d("2026-12-08")
    }
    fn valid(date: &str, start_min: Option<u32>, won: bool) -> ValidMatch {
        ValidMatch {
            date: d(date),
            start_min,
            duration_min: 90,
            opponents: Some("Ana y Luis".into()),
            description: Some("Pista 3".into()),
            result: won.then(|| MatchResult {
                outcome: MatchOutcome::Won,
                sets: vec![
                    SetScore { own: 6, theirs: 4 },
                    SetScore { own: 7, theirs: 5 },
                ],
            }),
        }
    }

    #[test]
    fn a_match_round_trips_with_its_entry_and_island() {
        let db = Db::open_in_memory().unwrap();
        let m = valid("2026-12-07", Some(1140), true);
        let id = db
            .save_padel_match(None, &m, EntryStatus::Completed, 1, "t")
            .unwrap();
        let read = db.padel_match(id, today()).unwrap().unwrap();
        assert_eq!(read.result, m.result);
        assert_eq!(
            (read.start_min, read.duration_min, read.section, read.saved),
            (Some(1140), 90, MatchSection::Played, true)
        );
        let e = db.calendar_entry(id).unwrap().unwrap();
        assert_eq!(
            (
                e.title.as_str(),
                e.note.as_deref(),
                e.completed_at.as_deref()
            ),
            (PADEL_TITLE, Some("Pista 3"), Some("t"))
        );
        // Without an hour or a result, on another day.
        let later = valid("2026-12-12", None, false);
        db.save_padel_match(Some(id), &later, EntryStatus::Pending, 1, "t2")
            .unwrap();
        let read = db.padel_matches(today()).unwrap();
        assert_eq!(read.len(), 1);
        assert_eq!((read[0].start_min, &read[0].result), (None, &None));
        assert_eq!(read[0].section, MatchSection::Upcoming);
        assert_eq!(db.island_of_entry(id).unwrap(), None);
        assert_eq!(db.calendar_entry(id).unwrap().unwrap().completed_at, None);
    }

    #[test]
    fn saving_is_all_or_nothing() {
        let db = Db::open_in_memory().unwrap();
        let before = db.dump_tables_except(&[]).unwrap();
        // That theme does not exist: the island fails after the entry.
        let m = valid("2026-12-12", Some(600), false);
        assert!(db
            .save_padel_match(None, &m, EntryStatus::Pending, 99, "t")
            .is_err());
        assert_eq!(db.dump_tables_except(&[]).unwrap(), before);
    }

    #[test]
    fn only_free_padel_of_that_day_is_filled() {
        let db = Db::open_in_memory().unwrap();
        let add = |title: &str| {
            db.insert_calendar_entry(today(), EntryKind::Sport, None, title, None, None, "t")
                .unwrap()
        };
        add("Tenis");
        assert_eq!(db.padel_to_fill(today(), None).unwrap(), None);
        let id = add("Pádel");
        assert_eq!(db.padel_to_fill(today(), Some(600)).unwrap(), Some(id));
        db.save_padel_match(
            Some(id),
            &valid("2026-12-08", Some(600), false),
            EntryStatus::Pending,
            1,
            "t",
        )
        .unwrap();
        assert_eq!(db.padel_to_fill(today(), Some(600)).unwrap(), None);
    }

    #[test]
    fn the_pattern_leaves_matches_alone_and_deleted_ones_do_not_return() {
        let db = Db::open_in_memory().unwrap();
        let slot = |weekday| PatternSlot {
            weekday,
            kind: EntryKind::Sport,
            routine_id: None,
            title: Some("Pádel".into()),
            duration_s: Some(3600),
        };
        db.save_weekly_pattern(&[slot(Weekday::Tuesday)], today(), "t")
            .unwrap();
        let on = |day: &str| {
            db.calendar_entries(d(day), d(day).add_days(1))
                .unwrap()
                .iter()
                .map(|e| e.id)
                .collect::<Vec<_>>()
        };
        let (first, second) = (on("2026-12-08")[0], on("2026-12-15")[0]);
        for (id, day) in [(first, "2026-12-08"), (second, "2026-12-15")] {
            db.save_padel_match(
                Some(id),
                &valid(day, None, false),
                EntryStatus::Pending,
                1,
                "t",
            )
            .unwrap();
        }
        assert!(db.delete_padel_match(second).unwrap());
        db.save_weekly_pattern(
            &[slot(Weekday::Tuesday), slot(Weekday::Friday)],
            today(),
            "t",
        )
        .unwrap();
        assert_eq!(on("2026-12-08"), vec![first]);
        assert!(on("2026-12-15").is_empty());
        assert_eq!(
            db.padel_match(first, today())
                .unwrap()
                .unwrap()
                .duration_min,
            90
        );
        db.save_weekly_pattern(&[], today(), "t").unwrap();
        assert_eq!(db.padel_matches(today()).unwrap().len(), 1);
    }

    #[test]
    fn deleting_takes_the_island_and_only_matches() {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .save_padel_match(
                None,
                &valid("2026-12-07", Some(600), true),
                EntryStatus::Completed,
                1,
                "t",
            )
            .unwrap();
        let plain = db
            .insert_calendar_entry(today(), EntryKind::Sport, None, "Pádel", None, None, "t")
            .unwrap();
        assert!(!db.delete_padel_match(plain).unwrap());
        assert!(db.delete_padel_match(id).unwrap());
        assert!(!db.delete_padel_match(id).unwrap());
        assert!(db.padel_match(id, today()).unwrap().is_none());
        assert!(db
            .plan_islands(d("2026-12-07"), d("2026-12-14"))
            .unwrap()
            .is_empty());
        assert!(db.calendar_entry(plain).unwrap().is_some());
    }

    #[test]
    fn migration_19_keeps_the_padel_already_there() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate_to(&mut conn, 18).unwrap();
        conn.execute_batch(
            "INSERT INTO calendar_entry (id, date, kind, title, status, from_pattern, moved_manually, created_at, updated_at)
             VALUES (7, '2026-12-08', 'sport', 'Pádel', 'pending', 0, 0, 't', 't');",
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        let (entries, matches): (u32, u32) = conn
            .query_row(
                "SELECT (SELECT count(*) FROM calendar_entry WHERE id = 7), (SELECT count(*) FROM padel_match)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((entries, matches), (1, 0));
        // Sets without an outcome are impossible.
        assert!(conn
            .execute(
                "INSERT INTO padel_match VALUES (7, NULL, NULL, '6-4', 't', 't')",
                []
            )
            .is_err());
    }
}
