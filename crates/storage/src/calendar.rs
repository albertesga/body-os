//! Repositories for the weekly pattern and calendar entries. The pattern is expanded
//! into dated entries up to a horizon; what was moved, changed, removed, completed or
//! skipped by hand is never overwritten when the pattern changes.

use body_os_domain::calendar::{
    expand_pattern, CalendarEntry, EntryKind, EntryStatus, PatternSlot, HORIZON_WEEKS,
};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::plan::RoutineItem;
use body_os_domain::profile::Weekday;
use rusqlite::{params, OptionalExtension, Row, Transaction};

use std::collections::HashMap;

use crate::plan::{insert_items, read_items, ItemsOf};
use crate::{Db, Result, StorageError};

const ENTRY_COLS: &str =
    "id, date, kind, routine_id, routine_version_id, title, planned_duration_s, status,
    from_pattern, moved_manually, pattern_date, note, completed_at";

fn read_entry(r: &Row<'_>) -> rusqlite::Result<(CalendarEntry, String, String)> {
    let kind: String = r.get(2)?;
    let status: String = r.get(7)?;
    Ok((
        CalendarEntry {
            id: r.get(0)?,
            date: r.get(1)?,
            kind: EntryKind::Strength,
            routine_id: r.get(3)?,
            routine_version_id: r.get(4)?,
            title: r.get(5)?,
            planned_duration_s: r.get(6)?,
            status: EntryStatus::Pending,
            from_pattern: r.get(8)?,
            moved_manually: r.get(9)?,
            pattern_date: r.get(10)?,
            note: r.get(11)?,
            completed_at: r.get(12)?,
        },
        kind,
        status,
    ))
}

fn finish(rows: Vec<(CalendarEntry, String, String)>) -> Result<Vec<CalendarEntry>> {
    rows.into_iter()
        .map(|(mut e, kind, status)| {
            e.kind = EntryKind::from_id(&kind)
                .ok_or_else(|| StorageError::Corrupt(format!("kind: {kind}")))?;
            e.status = EntryStatus::from_id(&status)
                .ok_or_else(|| StorageError::Corrupt(format!("status: {status}")))?;
            Ok(e)
        })
        .collect()
}

fn iso(w: Weekday) -> u32 {
    Weekday::ALL.iter().position(|x| *x == w).unwrap() as u32 + 1
}

/// Strength titles resolve to the routine's current name.
fn pattern_title(tx: &Transaction<'_>, s: &PatternSlot) -> Result<String> {
    match (s.kind, s.routine_id) {
        (EntryKind::Strength, Some(id)) => Ok(tx.query_row(
            "SELECT name FROM routine_version WHERE routine_id = ?1 ORDER BY version DESC LIMIT 1",
            [id],
            |r| r.get(0),
        )?),
        _ => Ok(s.title.clone().unwrap_or_default()),
    }
}

/// Inserts pattern occurrences from `from` (inclusive) that are not there yet, and
/// records the horizon. An occurrence exists if an entry came from the pattern on
/// that date with the same kind, routine and title, wherever it was moved since; if that
/// date already has the same activity, put by hand; or if it was removed by hand.
fn expand(
    tx: &Transaction<'_>,
    pattern: &[PatternSlot],
    from: CivilDate,
    horizon: CivilDate,
    now: &str,
) -> Result<()> {
    for (date, slot) in expand_pattern(pattern, from)
        .into_iter()
        .filter(|(d, _)| *d <= horizon)
    {
        let title = pattern_title(tx, &slot)?;
        let d = date.to_string();
        let exists: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM calendar_entry WHERE (date = ?1 OR (from_pattern = 1 AND pattern_date = ?1))
               AND kind = ?2 AND routine_id IS ?3 AND (kind = 'strength' OR title = ?4))
             OR EXISTS (SELECT 1 FROM calendar_pattern_skip WHERE pattern_date = ?1
               AND kind = ?2 AND routine_id IS ?3 AND (kind = 'strength' OR title = ?4))",
            params![d, slot.kind.as_id(), slot.routine_id, title],
            |r| r.get(0),
        )?;
        if exists {
            continue;
        }
        tx.execute(
            "INSERT INTO calendar_entry (date, kind, routine_id, title, planned_duration_s, status, from_pattern,
               moved_manually, pattern_date, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'pending', 1, 0, ?1, ?6, ?6)",
            params![d, slot.kind.as_id(), slot.routine_id, title, slot.duration_s, now],
        )?;
    }
    tx.execute(
        "UPDATE plan_settings SET pattern_horizon = ?1 WHERE id = 1",
        [horizon.to_string()],
    )?;
    Ok(())
}

/// Date change of an entry that is not completed. Its island follows at the same hour.
pub(crate) fn move_entry(tx: &Transaction<'_>, id: u32, date: CivilDate, now: &str) -> Result<()> {
    let moved = tx.execute(
        "UPDATE calendar_entry SET date = ?2, moved_manually = 1, updated_at = ?3 WHERE id = ?1 AND status <> 'completed'",
        params![id, date.to_string(), now],
    )?;
    if moved == 1 {
        tx.execute(
            "UPDATE plan_island SET date = ?2, updated_at = ?3 WHERE calendar_entry_id = ?1",
            params![id, date.to_string(), now],
        )?;
    }
    Ok(())
}

/// A new entry put by hand, pending.
#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_entry(
    tx: &Transaction<'_>,
    date: CivilDate,
    kind: EntryKind,
    routine_id: Option<u32>,
    title: &str,
    planned_duration_s: Option<u32>,
    note: Option<&str>,
    now: &str,
) -> Result<u32> {
    // Put back by hand: it is no longer something removed from that day.
    tx.execute(
        "DELETE FROM calendar_pattern_skip WHERE pattern_date = ?1 AND kind = ?2 AND routine_id IS ?3
           AND (kind = 'strength' OR title = ?4)",
        params![date.to_string(), kind.as_id(), routine_id, title],
    )?;
    tx.execute(
        "INSERT INTO calendar_entry (date, kind, routine_id, title, planned_duration_s, status, from_pattern,
           moved_manually, note, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'pending', 0, 0, ?6, ?7, ?7)",
        params![date.to_string(), kind.as_id(), routine_id, title, planned_duration_s, note, now],
    )?;
    Ok(tx.last_insert_rowid() as u32)
}

/// Notes that an entry of the pattern was removed by hand, so that it does not come back.
pub(crate) fn skip_in_pattern(tx: &Transaction<'_>, id: u32) -> Result<()> {
    tx.execute(
        "INSERT INTO calendar_pattern_skip (pattern_date, kind, routine_id, title)
         SELECT pattern_date, kind, routine_id, title FROM calendar_entry
         WHERE id = ?1 AND from_pattern = 1 AND pattern_date IS NOT NULL",
        [id],
    )?;
    Ok(())
}

/// Entries as the pattern left them.
const UNTOUCHED: &str = "from_pattern = 1 AND moved_manually = 0 AND status = 'pending'";

/// Condition: the pattern row `p` puts that activity of `table` on the weekday of its date
/// (weekly_pattern counts from 1, Monday; SQLite's `%w`, from 0, Sunday).
fn in_pattern(table: &str, date: &str) -> String {
    format!(
        "p.weekday = (CAST(strftime('%w', {table}.{date}) AS INTEGER) + 6) % 7 + 1 AND p.kind = {table}.kind
           AND p.routine_id IS {table}.routine_id AND (p.kind = 'strength' OR coalesce(p.title, '') = {table}.title)"
    )
}

/// Last day materialized: Sunday of the 12th week after today's week.
fn horizon_for(today: CivilDate) -> CivilDate {
    today.week_start().add_days(7 * (HORIZON_WEEKS + 1) - 1)
}

impl Db {
    pub fn weekly_pattern(&self) -> Result<Vec<PatternSlot>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT weekday, kind, routine_id, title, duration_s FROM weekly_pattern ORDER BY weekday, position",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    r.get::<_, String>(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(wd, kind, routine_id, title, duration_s)| {
                Ok(PatternSlot {
                    weekday: *Weekday::ALL
                        .get((wd as usize).wrapping_sub(1))
                        .ok_or_else(|| StorageError::Corrupt(format!("weekday: {wd}")))?,
                    kind: EntryKind::from_id(&kind)
                        .ok_or_else(|| StorageError::Corrupt(format!("kind: {kind}")))?,
                    routine_id,
                    title,
                    duration_s,
                })
            })
            .collect()
    }

    /// Replaces the pattern: future pending entries that no longer belong to it go away
    /// and the missing ones appear. Those moved, with a record or with their own
    /// exercises stay, and those removed by hand do not come back while the pattern
    /// keeps that activity on that day.
    pub fn save_weekly_pattern(
        &self,
        slots: &[PatternSlot],
        today: CivilDate,
        now: &str,
    ) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM weekly_pattern", [])?;
        for (pos, s) in slots.iter().enumerate() {
            tx.execute(
                "INSERT INTO weekly_pattern (weekday, position, kind, routine_id, title, duration_s) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![iso(s.weekday), pos as u32, s.kind.as_id(), s.routine_id, s.title, s.duration_s],
            )?;
        }
        let from = today.to_string();
        tx.execute(
            &format!(
                "DELETE FROM calendar_entry WHERE {UNTOUCHED} AND date >= ?1
                   AND NOT EXISTS (SELECT 1 FROM workout_session w WHERE w.calendar_entry_id = calendar_entry.id)
                   AND NOT EXISTS (SELECT 1 FROM calendar_entry_item i WHERE i.entry_id = calendar_entry.id)
                   AND NOT EXISTS (SELECT 1 FROM weekly_pattern p WHERE {})",
                in_pattern("calendar_entry", "date")
            ),
            [&from],
        )?;
        tx.execute(
            &format!(
                "UPDATE calendar_entry SET planned_duration_s =
                   (SELECT p.duration_s FROM weekly_pattern p WHERE {0} LIMIT 1)
                 WHERE {UNTOUCHED} AND date >= ?1 AND EXISTS (SELECT 1 FROM weekly_pattern p WHERE {0})",
                in_pattern("calendar_entry", "date")
            ),
            [&from],
        )?;
        tx.execute(
            &format!(
                "DELETE FROM calendar_pattern_skip WHERE NOT EXISTS (SELECT 1 FROM weekly_pattern p WHERE {})",
                in_pattern("calendar_pattern_skip", "pattern_date")
            ),
            [],
        )?;
        expand(&tx, slots, today, horizon_for(today), now)?;
        tx.commit()?;
        Ok(())
    }

    /// Keeps the pattern materialized HORIZON_WEEKS ahead as time passes. Only dates
    /// after the stored horizon are added, so deleted entries do not come back.
    pub fn extend_pattern(&self, today: CivilDate, now: &str) -> Result<()> {
        let pattern = self.weekly_pattern()?;
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let horizon: Option<String> = tx.query_row(
            "SELECT pattern_horizon FROM plan_settings WHERE id = 1",
            [],
            |r| r.get(0),
        )?;
        let Some(horizon) = horizon.as_deref().and_then(CivilDate::parse) else {
            return Ok(());
        };
        let wanted = horizon_for(today);
        if horizon >= wanted || pattern.is_empty() {
            return Ok(());
        }
        expand(&tx, &pattern, horizon.add_days(1).max(today), wanted, now)?;
        tx.commit()?;
        Ok(())
    }

    /// Entries with `from <= date < to`, by date.
    pub fn calendar_entries(&self, from: CivilDate, to: CivilDate) -> Result<Vec<CalendarEntry>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {ENTRY_COLS} FROM calendar_entry WHERE date >= ?1 AND date < ?2 ORDER BY date, id"
        ))?;
        let rows = stmt
            .query_map([from.to_string(), to.to_string()], read_entry)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        finish(rows)
    }

    pub fn calendar_entry(&self, id: u32) -> Result<Option<CalendarEntry>> {
        let conn = self.conn();
        let row = conn
            .query_row(
                &format!("SELECT {ENTRY_COLS} FROM calendar_entry WHERE id = ?1"),
                [id],
                read_entry,
            )
            .optional()?;
        Ok(finish(row.into_iter().collect())?.pop())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_calendar_entry(
        &self,
        date: CivilDate,
        kind: EntryKind,
        routine_id: Option<u32>,
        title: &str,
        planned_duration_s: Option<u32>,
        note: Option<&str>,
        now: &str,
    ) -> Result<u32> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let id = insert_entry(
            &tx,
            date,
            kind,
            routine_id,
            title,
            planned_duration_s,
            note,
            now,
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// Moves the entry and, if it has one, its island of the week at the same hour.
    pub fn move_calendar_entry(&self, id: u32, date: CivilDate, now: &str) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        move_entry(&tx, id, date, now)?;
        tx.commit()?;
        Ok(())
    }

    /// Sets the status. Completing a strength session fixes the routine version that
    /// applied on the entry's date (the latest one created on or before it, else the
    /// first one); going back to pending or skipped clears it. `created_at` is UTC and
    /// the entry date is local, so the match is to the day, not to the hour.
    pub fn set_calendar_status(&self, id: u32, status: EntryStatus, now: &str) -> Result<()> {
        let completed = status == EntryStatus::Completed;
        self.conn().execute(
            "UPDATE calendar_entry SET status = ?2, updated_at = ?3,
               completed_at = CASE WHEN ?4 THEN ?3 ELSE NULL END,
               routine_version_id = CASE WHEN ?4 AND routine_id IS NOT NULL THEN
                 (SELECT id FROM routine_version v WHERE v.routine_id = calendar_entry.routine_id
                    ORDER BY substr(v.created_at, 1, 10) > calendar_entry.date,
                      CASE WHEN substr(v.created_at, 1, 10) <= calendar_entry.date THEN -v.version ELSE v.version END
                    LIMIT 1)
                 ELSE NULL END
             WHERE id = ?1",
            params![id, status.as_id(), now, completed],
        )?;
        Ok(())
    }

    pub fn set_calendar_note(&self, id: u32, note: Option<&str>, now: &str) -> Result<()> {
        self.conn().execute(
            "UPDATE calendar_entry SET note = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, note, now],
        )?;
        Ok(())
    }

    /// Exercises of the entries changed for their day only, by entry id.
    pub fn entry_routines(&self) -> Result<HashMap<u32, Vec<RoutineItem>>> {
        let conn = self.conn();
        let ids = conn
            .prepare_cached("SELECT DISTINCT entry_id FROM calendar_entry_item")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<u32>>>()?;
        ids.into_iter()
            .map(|id| Ok((id, read_items(&conn, ItemsOf::Entry, id)?)))
            .collect()
    }

    /// Changes the exercises of one entry only; `None` goes back to those of its routine.
    pub fn save_entry_routine(
        &self,
        id: u32,
        items: Option<&[RoutineItem]>,
        now: &str,
    ) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM calendar_entry_item WHERE entry_id = ?1", [id])?;
        insert_items(&tx, ItemsOf::Entry, id, items.unwrap_or_default())?;
        tx.execute(
            "UPDATE calendar_entry SET updated_at = ?2 WHERE id = ?1",
            params![id, now],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Removes an entry. If the weekly pattern put it there, it is remembered so that
    /// it does not come back that day.
    pub fn delete_calendar_entry(&self, id: u32) -> Result<bool> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        skip_in_pattern(&tx, id)?;
        let deleted = tx.execute(
            "DELETE FROM calendar_entry WHERE id = ?1 AND status <> 'completed' AND NOT EXISTS (SELECT 1 FROM workout_session w WHERE w.calendar_entry_id = calendar_entry.id)",
            [id],
        )? == 1;
        // Dropping the transaction undoes the note of an entry that could not go.
        if deleted {
            tx.commit()?;
        }
        Ok(deleted)
    }

    /// Number of entries on one date (to cap them).
    pub fn entries_on(&self, date: CivilDate) -> Result<u32> {
        Ok(self.conn().query_row(
            "SELECT count(*) FROM calendar_entry WHERE date = ?1",
            [date.to_string()],
            |r| r.get(0),
        )?)
    }

    /// Takes an archived routine out of the weekly pattern and drops its future
    /// pending sessions that came from the pattern and were not touched by hand.
    /// Completed, skipped, moved, changed and manually placed entries are kept.
    pub fn remove_routine_from_pattern(&self, routine_id: u32, today: CivilDate) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM weekly_pattern WHERE routine_id = ?1",
            [routine_id],
        )?;
        tx.execute(
            "DELETE FROM calendar_entry WHERE routine_id = ?1 AND from_pattern = 1 AND moved_manually = 0
               AND status = 'pending' AND date >= ?2 AND NOT EXISTS (SELECT 1 FROM workout_session w WHERE w.calendar_entry_id = calendar_entry.id)
               AND NOT EXISTS (SELECT 1 FROM calendar_entry_item i WHERE i.entry_id = calendar_entry.id)",
            params![routine_id, today.to_string()],
        )?;
        tx.execute(
            "DELETE FROM calendar_pattern_skip WHERE routine_id = ?1",
            [routine_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Strength sessions of a routine that are still pending (to warn on archive).
    pub fn pending_sessions_of(&self, routine_id: u32, from: CivilDate) -> Result<u32> {
        Ok(self.conn().query_row(
            "SELECT count(*) FROM calendar_entry WHERE routine_id = ?1 AND status = 'pending' AND date >= ?2",
            params![routine_id, from.to_string()],
            |r| r.get(0),
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use body_os_domain::plan::RoutineKind;
    use body_os_domain::profile::GoalId;

    fn d(s: &str) -> CivilDate {
        CivilDate::parse(s).unwrap()
    }

    fn setup() -> (Db, u32, u32) {
        let db = Db::open_in_memory().unwrap();
        let mut a = crate::plan::tests::input(0, 3);
        let a_id = db
            .create_routine(RoutineKind::A, None, &a, GoalId::Strength, "t")
            .unwrap();
        a.name = "Workout B".into();
        let b_id = db
            .create_routine(RoutineKind::B, None, &a, GoalId::Strength, "t")
            .unwrap();
        (db, a_id, b_id)
    }

    fn strength(w: Weekday, id: u32) -> PatternSlot {
        PatternSlot {
            weekday: w,
            kind: EntryKind::Strength,
            routine_id: Some(id),
            title: None,
            duration_s: None,
        }
    }

    #[test]
    fn pattern_fills_twelve_weeks_and_round_trips() {
        let (db, a, b) = setup();
        let p = vec![
            strength(Weekday::Monday, a),
            strength(Weekday::Thursday, b),
            PatternSlot {
                weekday: Weekday::Tuesday,
                kind: EntryKind::Sport,
                routine_id: None,
                title: Some("Pádel".into()),
                duration_s: Some(5400),
            },
        ];
        db.save_weekly_pattern(&p, d("2026-12-07"), "t").unwrap();
        let mut sorted = p.clone();
        sorted.sort_by_key(|s| iso(s.weekday));
        assert_eq!(db.weekly_pattern().unwrap(), sorted);
        let all = db
            .calendar_entries(d("2026-12-07"), d("2027-06-01"))
            .unwrap();
        assert_eq!(all.len(), 13 * 3);
        let first = &all[0];
        assert_eq!(
            (first.date.as_str(), first.title.as_str()),
            ("2026-12-07", "Workout A")
        );
        assert!(all
            .iter()
            .any(|e| e.title == "Pádel" && e.planned_duration_s == Some(5400)));
    }

    #[test]
    fn moved_entries_survive_pattern_changes() {
        let (db, a, b) = setup();
        db.save_weekly_pattern(
            &[
                strength(Weekday::Monday, a),
                strength(Weekday::Wednesday, b),
            ],
            d("2026-12-07"),
            "t",
        )
        .unwrap();
        let week = db
            .calendar_entries(d("2026-12-07"), d("2026-12-14"))
            .unwrap();
        let b_entry = week.iter().find(|e| e.routine_id == Some(b)).unwrap();
        db.move_calendar_entry(b_entry.id, d("2026-12-11"), "t1")
            .unwrap();
        // Change the pattern: A on Tuesday instead of Monday, B still Wednesday.
        db.save_weekly_pattern(
            &[
                strength(Weekday::Tuesday, a),
                strength(Weekday::Wednesday, b),
            ],
            d("2026-12-07"),
            "t2",
        )
        .unwrap();
        let week = db
            .calendar_entries(d("2026-12-07"), d("2026-12-14"))
            .unwrap();
        let dates: Vec<(&str, Option<u32>)> = week
            .iter()
            .map(|e| (e.date.as_str(), e.routine_id))
            .collect();
        assert_eq!(
            dates,
            vec![("2026-12-08", Some(a)), ("2026-12-11", Some(b))]
        );
    }

    #[test]
    fn completing_fixes_the_version_and_blocks_moves() {
        let (db, a, _) = setup();
        let id = db
            .insert_calendar_entry(
                d("2026-12-07"),
                EntryKind::Strength,
                Some(a),
                "Workout A",
                None,
                None,
                "t",
            )
            .unwrap();
        db.set_calendar_status(id, EntryStatus::Completed, "t1")
            .unwrap();
        let v1 = db
            .calendar_entry(id)
            .unwrap()
            .unwrap()
            .routine_version_id
            .unwrap();
        db.save_routine_version(&crate::plan::tests::input(a, 5), GoalId::Strength, "t2")
            .unwrap();
        let e = db.calendar_entry(id).unwrap().unwrap();
        assert_eq!(e.routine_version_id, Some(v1));
        assert_eq!(db.routine_version(v1).unwrap().unwrap().items[0].sets, 3);
        db.move_calendar_entry(id, d("2026-12-08"), "t3").unwrap();
        assert_eq!(db.calendar_entry(id).unwrap().unwrap().date, "2026-12-07");
        db.set_calendar_status(id, EntryStatus::Skipped, "t4")
            .unwrap();
        let e = db.calendar_entry(id).unwrap().unwrap();
        assert_eq!(
            (e.status, e.routine_version_id, e.completed_at),
            (EntryStatus::Skipped, None, None)
        );
    }

    #[test]
    fn completion_uses_the_version_of_the_entry_date() {
        let db = Db::open_in_memory().unwrap();
        let a = db
            .create_routine(
                RoutineKind::A,
                None,
                &crate::plan::tests::input(0, 3),
                GoalId::Strength,
                "2026-12-01T10:00:00Z",
            )
            .unwrap();
        db.save_routine_version(
            &crate::plan::tests::input(a, 4),
            GoalId::Strength,
            "2026-12-09T10:00:00Z",
        )
        .unwrap();
        let sets_on = |date: &str| {
            let id = db
                .insert_calendar_entry(d(date), EntryKind::Strength, Some(a), "A", None, None, "t")
                .unwrap();
            db.set_calendar_status(id, EntryStatus::Completed, "t")
                .unwrap();
            let v = db.calendar_entry(id).unwrap().unwrap().routine_version_id;
            db.routine_version(v.unwrap()).unwrap().unwrap().items[0].sets
        };
        assert_eq!(sets_on("2026-12-07"), 3);
        assert_eq!(sets_on("2026-12-09"), 4);
        // Before any version: the first one.
        assert_eq!(sets_on("2026-11-20"), 3);
    }

    #[test]
    fn completed_entries_are_not_deleted_and_archive_cleans_the_pattern() {
        let (db, a, b) = setup();
        db.save_weekly_pattern(
            &[strength(Weekday::Monday, a), strength(Weekday::Thursday, b)],
            d("2026-12-07"),
            "t",
        )
        .unwrap();
        let week = db
            .calendar_entries(d("2026-12-07"), d("2026-12-14"))
            .unwrap();
        let first_a = week.iter().find(|e| e.routine_id == Some(a)).unwrap().id;
        db.set_calendar_status(first_a, EntryStatus::Completed, "t")
            .unwrap();
        assert!(!db.delete_calendar_entry(first_a).unwrap());
        assert_eq!(db.entries_on(d("2026-12-07")).unwrap(), 1);

        db.remove_routine_from_pattern(a, d("2026-12-08")).unwrap();
        assert!(db
            .weekly_pattern()
            .unwrap()
            .iter()
            .all(|p| p.routine_id == Some(b)));
        let left = db
            .calendar_entries(d("2026-12-07"), d("2027-03-01"))
            .unwrap();
        let of_a: Vec<_> = left.iter().filter(|e| e.routine_id == Some(a)).collect();
        assert_eq!(of_a.len(), 1);
        assert_eq!(of_a[0].status, EntryStatus::Completed);
        assert!(left.iter().filter(|e| e.routine_id == Some(b)).count() >= 12);
    }

    #[test]
    fn horizon_extends_without_resurrecting_deleted_entries() {
        let (db, a, _) = setup();
        db.save_weekly_pattern(&[strength(Weekday::Monday, a)], d("2026-12-07"), "t")
            .unwrap();
        let first = db
            .calendar_entries(d("2026-12-07"), d("2026-12-08"))
            .unwrap()[0]
            .id;
        assert!(db.delete_calendar_entry(first).unwrap());
        db.extend_pattern(d("2026-12-21"), "t1").unwrap();
        assert!(db
            .calendar_entries(d("2026-12-07"), d("2026-12-08"))
            .unwrap()
            .is_empty());
        // Two weeks later the horizon moved two Mondays further.
        assert_eq!(
            db.calendar_entries(d("2026-12-07"), d("2027-12-31"))
                .unwrap()
                .len(),
            12 + 2
        );
        assert_eq!(db.pending_sessions_of(a, d("2026-12-01")).unwrap(), 14);
    }

    #[test]
    fn notes_and_schema_checks() {
        let (db, _, _) = setup();
        let id = db
            .insert_calendar_entry(
                d("2026-12-08"),
                EntryKind::Sport,
                None,
                "Pádel",
                Some(5400),
                None,
                "t",
            )
            .unwrap();
        db.set_calendar_note(id, Some("Partido"), "t").unwrap();
        assert_eq!(
            db.calendar_entry(id).unwrap().unwrap().note.as_deref(),
            Some("Partido")
        );
        assert!(db
            .insert_calendar_entry(
                d("2026-12-08"),
                EntryKind::Strength,
                None,
                "x",
                None,
                None,
                "t"
            )
            .is_err());
    }

    fn padel(w: Weekday) -> PatternSlot {
        PatternSlot {
            weekday: w,
            kind: EntryKind::Sport,
            routine_id: None,
            title: Some("Pádel".into()),
            duration_s: Some(5400),
        }
    }

    fn titles(db: &Db, day: &str) -> Vec<String> {
        let day = d(day);
        db.calendar_entries(day, day.add_days(1))
            .unwrap()
            .into_iter()
            .map(|e| e.title)
            .collect()
    }

    #[test]
    fn what_was_removed_by_hand_does_not_come_back() {
        let (db, a, _) = setup();
        let today = d("2026-12-07");
        let mut p = vec![strength(Weekday::Monday, a), padel(Weekday::Tuesday)];
        db.save_weekly_pattern(&p, today, "t").unwrap();
        let tuesday = &db
            .calendar_entries(d("2026-12-08"), d("2026-12-09"))
            .unwrap()[0];
        assert!(db.delete_calendar_entry(tuesday.id).unwrap());

        // Another change of the pattern: this Tuesday stays free, the rest keep theirs.
        p.push(padel(Weekday::Sunday));
        db.save_weekly_pattern(&p, today, "t").unwrap();
        assert!(titles(&db, "2026-12-08").is_empty());
        assert_eq!(titles(&db, "2026-12-15"), ["Pádel"]);
        assert_eq!(titles(&db, "2026-12-13"), ["Pádel"]);

        // Taken out of the pattern and put back: it is on every Tuesday again.
        let without: Vec<_> = p
            .iter()
            .filter(|s| s.weekday != Weekday::Tuesday)
            .cloned()
            .collect();
        db.save_weekly_pattern(&without, today, "t").unwrap();
        assert!(titles(&db, "2026-12-15").is_empty());
        db.save_weekly_pattern(&p, today, "t").unwrap();
        assert_eq!(titles(&db, "2026-12-08"), ["Pádel"]);
    }

    /// The natural way: padel put on this Tuesday, then on every Tuesday.
    #[test]
    fn a_failed_addition_does_not_bring_back_what_was_removed() {
        let (db, a, _) = setup();
        db.execute_raw(&format!(
            "INSERT INTO calendar_pattern_skip (pattern_date, kind, routine_id, title)
             VALUES ('2026-12-14', 'strength', {a}, 'Workout A')"
        ))
        .unwrap();
        let add = |duration| {
            db.insert_calendar_entry(
                d("2026-12-14"),
                EntryKind::Strength,
                Some(a),
                "Workout A",
                duration,
                None,
                "t",
            )
        };
        let skips = || -> u32 {
            db.conn()
                .query_row("SELECT count(*) FROM calendar_pattern_skip", [], |r| {
                    r.get(0)
                })
                .unwrap()
        };
        assert!(add(Some(0)).is_err());
        assert_eq!(skips(), 1);
        assert!(add(None).is_ok());
        assert_eq!(skips(), 0);
    }

    #[test]
    fn a_day_never_gets_the_same_activity_twice() {
        let (db, a, _) = setup();
        let today = d("2026-12-07");
        let by_hand = |day: &str| {
            db.insert_calendar_entry(
                d(day),
                EntryKind::Sport,
                None,
                "Pádel",
                Some(3600),
                None,
                "t",
            )
            .unwrap()
        };
        by_hand("2026-12-08");
        db.save_weekly_pattern(&[padel(Weekday::Tuesday)], today, "t")
            .unwrap();
        assert_eq!(titles(&db, "2026-12-08"), ["Pádel"]);
        assert_eq!(titles(&db, "2026-12-15"), ["Pádel"]);

        // Removed and put back by hand, and then the typical week is saved again.
        let next = db
            .calendar_entries(d("2026-12-15"), d("2026-12-16"))
            .unwrap()[0]
            .id;
        assert!(db.delete_calendar_entry(next).unwrap());
        let again = by_hand("2026-12-15");
        db.save_weekly_pattern(
            &[padel(Weekday::Tuesday), strength(Weekday::Monday, a)],
            today,
            "t",
        )
        .unwrap();
        assert_eq!(titles(&db, "2026-12-15"), ["Pádel"]);
        // It was not left as "removed": without the one put by hand, the pattern's comes.
        assert!(db.delete_calendar_entry(again).unwrap());
        db.save_weekly_pattern(&[padel(Weekday::Tuesday)], today, "t")
            .unwrap();
        assert_eq!(titles(&db, "2026-12-15"), ["Pádel"]);

        // Moved by hand to Thursday, and then every week on Thursday.
        let this = db
            .calendar_entries(d("2026-12-22"), d("2026-12-23"))
            .unwrap()[0]
            .id;
        db.move_calendar_entry(this, d("2026-12-24"), "t").unwrap();
        db.save_weekly_pattern(&[padel(Weekday::Thursday)], today, "t")
            .unwrap();
        assert_eq!(titles(&db, "2026-12-24"), ["Pádel"]);
        assert!(titles(&db, "2026-12-22").is_empty());
    }

    #[test]
    fn archiving_forgets_what_was_removed_and_keeps_what_was_changed() {
        let (db, a, _) = setup();
        let today = d("2026-12-07");
        let p = [strength(Weekday::Monday, a)];
        db.save_weekly_pattern(&p, today, "t").unwrap();
        let monday = |from: &str| {
            db.calendar_entries(d(from), d(from).add_days(1))
                .unwrap()
                .into_iter()
                .map(|e| e.id)
                .collect::<Vec<_>>()
        };
        assert!(db.delete_calendar_entry(monday("2026-12-07")[0]).unwrap());
        let changed = monday("2026-12-14")[0];
        let own = crate::plan::tests::input(0, 2).items;
        db.save_entry_routine(changed, Some(&own), "t").unwrap();
        db.remove_routine_from_pattern(a, today).unwrap();
        assert_eq!(monday("2026-12-14"), [changed]);
        assert!(monday("2026-12-21").is_empty());
        // Recovered and put back on Mondays: also the one that had been removed.
        db.save_weekly_pattern(&p, today, "t").unwrap();
        assert_eq!(monday("2026-12-07").len(), 1);
        assert_eq!(monday("2026-12-14"), [changed]);
    }

    #[test]
    fn entries_that_still_fit_are_kept_with_the_new_duration() {
        let (db, a, _) = setup();
        let today = d("2026-12-07");
        db.save_weekly_pattern(
            &[strength(Weekday::Monday, a), padel(Weekday::Tuesday)],
            today,
            "t",
        )
        .unwrap();
        let before = db
            .calendar_entries(d("2026-12-07"), d("2026-12-14"))
            .unwrap();
        let mut longer = padel(Weekday::Tuesday);
        longer.duration_s = Some(7200);
        db.save_weekly_pattern(&[strength(Weekday::Monday, a), longer], today, "t")
            .unwrap();
        let after = db
            .calendar_entries(d("2026-12-07"), d("2026-12-14"))
            .unwrap();
        let ids = |es: &[CalendarEntry]| es.iter().map(|e| e.id).collect::<Vec<_>>();
        assert_eq!(ids(&before), ids(&after));
        assert_eq!(after[1].planned_duration_s, Some(7200));
        assert_eq!(after[0].planned_duration_s, None);
    }

    #[test]
    fn exercises_of_one_day_survive_the_pattern_and_can_go_back() {
        let (db, a, b) = setup();
        let today = d("2026-12-07");
        db.save_weekly_pattern(&[strength(Weekday::Monday, a)], today, "t")
            .unwrap();
        let entry = db
            .calendar_entries(d("2026-12-07"), d("2026-12-08"))
            .unwrap()[0]
            .clone();
        let mut own = crate::plan::tests::input(0, 2).items;
        own.truncate(1);
        own[0].sets = 5;
        db.save_entry_routine(entry.id, Some(&own), "t1").unwrap();
        assert_eq!(db.entry_routines().unwrap()[&entry.id], own);
        // Monday goes to B: the changed one stays, the untouched ones follow the pattern.
        db.save_weekly_pattern(&[strength(Weekday::Monday, b)], today, "t2")
            .unwrap();
        let first = db
            .calendar_entries(d("2026-12-07"), d("2026-12-08"))
            .unwrap();
        assert!(first.iter().any(|e| e.id == entry.id));
        let next = db
            .calendar_entries(d("2026-12-14"), d("2026-12-15"))
            .unwrap();
        assert_eq!(
            next.iter().map(|e| e.routine_id).collect::<Vec<_>>(),
            [Some(b)]
        );
        db.save_entry_routine(entry.id, None, "t3").unwrap();
        assert!(db.entry_routines().unwrap().is_empty());
        // Removing the entry takes its exercises with it.
        db.save_entry_routine(entry.id, Some(&own), "t4").unwrap();
        assert!(db.delete_calendar_entry(entry.id).unwrap());
        assert!(db.entry_routines().unwrap().is_empty());
    }
}
