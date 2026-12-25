//! Repository of the week planner: themes and time islands. A linked island and its
//! calendar entry change together, in one transaction.

use body_os_domain::calendar::{EntryKind, EntryStatus};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::week::{
    IslandSession, PlanIsland, PlanTheme, ThemeColor, ThemeInput, ThemeKey, ValidIsland,
};
use rusqlite::{params, OptionalExtension, Row, Transaction};

use crate::calendar::move_entry;
use crate::{Db, Result, StorageError};

/// An entry with a workout that was not cancelled stays where it happened.
const ISLAND_SELECT: &str = "SELECT i.id, i.date, i.start_min, i.duration_min, i.theme_id,
      coalesce(i.title, e.title), i.note, i.done, e.id, e.kind, e.status,
      EXISTS (SELECT 1 FROM workout_session w WHERE w.calendar_entry_id = e.id AND w.status <> 'cancelled')
    FROM plan_island i LEFT JOIN calendar_entry e ON e.id = i.calendar_entry_id";

type RawIsland = (
    PlanIsland,
    Option<u32>,
    Option<String>,
    Option<String>,
    bool,
);

fn read_island(r: &Row<'_>) -> rusqlite::Result<RawIsland> {
    Ok((
        PlanIsland {
            id: r.get(0)?,
            date: r.get(1)?,
            start_min: r.get(2)?,
            duration_min: r.get(3)?,
            theme_id: r.get(4)?,
            title: r.get(5)?,
            note: r.get(6)?,
            done: r.get(7)?,
            session: None,
        },
        r.get(8)?,
        r.get(9)?,
        r.get(10)?,
        r.get(11)?,
    ))
}

fn finish((mut island, entry, kind, status, logged): RawIsland) -> Result<PlanIsland> {
    if let (Some(calendar_entry_id), Some(kind), Some(status)) = (entry, kind, status) {
        let kind = EntryKind::from_id(&kind)
            .ok_or_else(|| StorageError::Corrupt(format!("kind: {kind}")))?;
        let status = EntryStatus::from_id(&status)
            .ok_or_else(|| StorageError::Corrupt(format!("status: {status}")))?;
        island.done = status == EntryStatus::Completed;
        island.session = Some(IslandSession {
            calendar_entry_id,
            kind,
            status,
            movable: !logged && status != EntryStatus::Completed,
        });
    }
    Ok(island)
}

fn insert(tx: &Transaction<'_>, i: &ValidIsland, now: &str) -> Result<u32> {
    if let Some(entry) = i.calendar_entry_id {
        follow(tx, entry, i.date, now)?;
    }
    tx.execute(
        "INSERT INTO plan_island (date, start_min, duration_min, theme_id, title, note, done, calendar_entry_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        params![i.date.to_string(), i.start_min, i.duration_min, i.theme_id, i.title, i.note, i.done, i.calendar_entry_id, now],
    )?;
    Ok(tx.last_insert_rowid() as u32)
}

/// Moves the entry only if the date is another one, so that placing a session on its
/// own day does not mark it as moved by hand.
fn follow(tx: &Transaction<'_>, entry: u32, date: CivilDate, now: &str) -> Result<()> {
    let current: String = tx.query_row(
        "SELECT date FROM calendar_entry WHERE id = ?1",
        [entry],
        |r| r.get(0),
    )?;
    if current != date.to_string() {
        move_entry(tx, entry, date, now)?;
    }
    Ok(())
}

impl Db {
    pub fn plan_themes(&self) -> Result<Vec<PlanTheme>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, key, name, color, weekly_goal_min, archived FROM plan_theme ORDER BY position, id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get(2)?,
                    r.get::<_, String>(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(id, key, name, color, weekly_goal_min, archived)| {
                Ok(PlanTheme {
                    id,
                    key: key
                        .map(|k| {
                            ThemeKey::from_id(&k)
                                .ok_or_else(|| StorageError::Corrupt(format!("theme key: {k}")))
                        })
                        .transpose()?,
                    name,
                    color: ThemeColor::from_id(&color)
                        .ok_or_else(|| StorageError::Corrupt(format!("theme color: {color}")))?,
                    weekly_goal_min,
                    archived,
                })
            })
            .collect()
    }

    /// Creates or updates a theme and returns its id. New ones go last.
    pub fn save_plan_theme(&self, t: &ThemeInput, now: &str) -> Result<u32> {
        let conn = self.conn();
        if let Some(id) = t.id {
            conn.execute(
                "UPDATE plan_theme SET name = ?2, color = ?3, weekly_goal_min = ?4, updated_at = ?5 WHERE id = ?1",
                params![id, t.name, t.color.as_id(), t.weekly_goal_min, now],
            )?;
            return Ok(id);
        }
        conn.execute(
            "INSERT INTO plan_theme (name, color, weekly_goal_min, position, created_at, updated_at)
             VALUES (?1, ?2, ?3, (SELECT coalesce(max(position), -1) + 1 FROM plan_theme), ?4, ?4)",
            params![t.name, t.color.as_id(), t.weekly_goal_min, now],
        )?;
        Ok(conn.last_insert_rowid() as u32)
    }

    pub fn set_plan_theme_archived(&self, id: u32, archived: bool, now: &str) -> Result<()> {
        self.conn().execute(
            "UPDATE plan_theme SET archived = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, archived, now],
        )?;
        Ok(())
    }

    /// Islands with `from <= date < to`, by date and hour.
    pub fn plan_islands(&self, from: CivilDate, to: CivilDate) -> Result<Vec<PlanIsland>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "{ISLAND_SELECT} WHERE i.date >= ?1 AND i.date < ?2 ORDER BY i.date, i.start_min, i.id"
        ))?;
        let rows = stmt
            .query_map([from.to_string(), to.to_string()], read_island)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().map(finish).collect()
    }

    pub fn plan_island(&self, id: u32) -> Result<Option<PlanIsland>> {
        self.conn()
            .query_row(
                &format!("{ISLAND_SELECT} WHERE i.id = ?1"),
                [id],
                read_island,
            )
            .optional()?
            .map(finish)
            .transpose()
    }

    pub fn island_of_entry(&self, entry_id: u32) -> Result<Option<u32>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT id FROM plan_island WHERE calendar_entry_id = ?1",
                [entry_id],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Inserts every island, or none if one fails. A linked session goes to its island's day.
    pub fn insert_plan_islands(&self, islands: &[ValidIsland], now: &str) -> Result<Vec<u32>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let ids = islands
            .iter()
            .map(|i| insert(&tx, i, now))
            .collect::<Result<Vec<_>>>()?;
        tx.commit()?;
        Ok(ids)
    }

    /// Updates an island and, if it is linked and changes day, its session. The link itself
    /// never changes.
    pub fn update_plan_island(&self, id: u32, i: &ValidIsland, now: &str) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        if let Some(entry) = i.calendar_entry_id {
            follow(&tx, entry, i.date, now)?;
        }
        tx.execute(
            "UPDATE plan_island SET date = ?2, start_min = ?3, duration_min = ?4, theme_id = ?5, title = ?6,
               note = ?7, done = ?8, updated_at = ?9 WHERE id = ?1",
            params![id, i.date.to_string(), i.start_min, i.duration_min, i.theme_id, i.title, i.note, i.done, now],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Removes the island. The session it stood for stays in the calendar.
    pub fn delete_plan_island(&self, id: u32) -> Result<bool> {
        Ok(self
            .conn()
            .execute("DELETE FROM plan_island WHERE id = ?1", [id])?
            == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use body_os_domain::calendar::PatternSlot;
    use body_os_domain::profile::Weekday;

    fn d(s: &str) -> CivilDate {
        CivilDate::parse(s).unwrap()
    }

    fn own(date: &str, start_min: u32) -> ValidIsland {
        ValidIsland {
            date: d(date),
            start_min,
            duration_min: 60,
            theme_id: 1,
            title: Some("Leer".into()),
            note: None,
            done: false,
            calendar_entry_id: None,
        }
    }

    fn linked(date: &str, entry: u32) -> ValidIsland {
        ValidIsland {
            title: None,
            calendar_entry_id: Some(entry),
            ..own(date, 1080)
        }
    }

    fn padel(db: &Db, date: &str) -> u32 {
        db.insert_calendar_entry(
            d(date),
            EntryKind::Sport,
            None,
            "Pádel",
            Some(5400),
            None,
            "t",
        )
        .unwrap()
    }

    fn week(db: &Db) -> Vec<PlanIsland> {
        db.plan_islands(d("2026-12-07"), d("2026-12-14")).unwrap()
    }

    #[test]
    fn brings_four_themes_and_keeps_user_ones() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.sqlite3");
        {
            let db = Db::open(&path).unwrap();
            let names: Vec<_> = db
                .plan_themes()
                .unwrap()
                .into_iter()
                .map(|t| (t.key, t.name, t.archived))
                .collect();
            assert_eq!(
                names,
                vec![
                    (Some(ThemeKey::Body), "Cuerpo".into(), false),
                    (Some(ThemeKey::Food), "Comida".into(), false),
                    (Some(ThemeKey::Learn), "Aprender".into(), false),
                    (Some(ThemeKey::Family), "Familia".into(), false),
                ]
            );
            let t = ThemeInput {
                id: None,
                name: "Lectura".into(),
                color: ThemeColor::Violet,
                weekly_goal_min: Some(90),
            };
            let id = db.save_plan_theme(&t, "t").unwrap();
            db.set_plan_theme_archived(id, true, "t").unwrap();
            db.insert_plan_islands(&[own("2026-12-08", 600)], "t")
                .unwrap();
        }
        let db = Db::open(&path).unwrap();
        let themes = db.plan_themes().unwrap();
        let last = themes.last().unwrap();
        assert_eq!(
            (
                themes.len(),
                last.name.as_str(),
                last.color,
                last.weekly_goal_min,
                last.archived
            ),
            (5, "Lectura", ThemeColor::Violet, Some(90), true)
        );
        assert_eq!(week(&db).len(), 1);
    }

    #[test]
    fn linked_islands_read_title_and_status_from_the_entry() {
        let db = Db::open_in_memory().unwrap();
        let e = padel(&db, "2026-12-08");
        let id = db
            .insert_plan_islands(&[linked("2026-12-08", e)], "t")
            .unwrap()[0];
        let i = db.plan_island(id).unwrap().unwrap();
        assert_eq!((i.title.as_str(), i.done), ("Pádel", false));
        // Same day: the entry does not count as moved by hand.
        assert!(!db.calendar_entry(e).unwrap().unwrap().moved_manually);
        db.set_calendar_status(e, EntryStatus::Completed, "t")
            .unwrap();
        let i = db.plan_island(id).unwrap().unwrap();
        assert!(i.done && !i.session.unwrap().movable);
        assert_eq!(db.island_of_entry(e).unwrap(), Some(id));
    }

    #[test]
    fn island_and_entry_move_together_both_ways() {
        let db = Db::open_in_memory().unwrap();
        let e = padel(&db, "2026-12-08");
        let id = db
            .insert_plan_islands(&[linked("2026-12-09", e)], "t")
            .unwrap()[0];
        assert_eq!(db.calendar_entry(e).unwrap().unwrap().date, "2026-12-09");
        db.update_plan_island(id, &linked("2026-12-10", e), "t")
            .unwrap();
        assert_eq!(db.calendar_entry(e).unwrap().unwrap().date, "2026-12-10");
        db.move_calendar_entry(e, d("2026-12-11"), "t").unwrap();
        let i = db.plan_island(id).unwrap().unwrap();
        assert_eq!((i.date.as_str(), i.start_min), ("2026-12-11", 1080));
    }

    #[test]
    fn one_island_per_entry_and_all_or_nothing() {
        let db = Db::open_in_memory().unwrap();
        let e = padel(&db, "2026-12-08");
        assert!(db
            .insert_plan_islands(
                &[
                    own("2026-12-08", 0),
                    linked("2026-12-08", e),
                    linked("2026-12-09", e)
                ],
                "t"
            )
            .is_err());
        assert!(week(&db).is_empty());
        assert_eq!(db.calendar_entry(e).unwrap().unwrap().date, "2026-12-08");
    }

    #[test]
    fn deleting_cascades_one_way_only() {
        let db = Db::open_in_memory().unwrap();
        let (a, b) = (padel(&db, "2026-12-08"), padel(&db, "2026-12-09"));
        let ids = db
            .insert_plan_islands(&[linked("2026-12-08", a), linked("2026-12-09", b)], "t")
            .unwrap();
        assert!(db.delete_plan_island(ids[0]).unwrap());
        assert!(!db.delete_plan_island(ids[0]).unwrap());
        assert!(db.calendar_entry(a).unwrap().is_some());
        assert!(db.delete_calendar_entry(b).unwrap());
        assert!(week(&db).is_empty());
    }

    #[test]
    fn schema_rejects_impossible_islands() {
        let db = Db::open_in_memory().unwrap();
        let mut late = own("2026-12-08", 1410);
        assert!(db.insert_plan_islands(&[late.clone()], "t").is_err());
        late.start_min = 600;
        late.theme_id = 99;
        assert!(db.insert_plan_islands(&[late.clone()], "t").is_err());
        late.theme_id = 1;
        late.title = None;
        assert!(db.insert_plan_islands(&[late], "t").is_err());
    }

    #[test]
    fn a_new_pattern_keeps_the_hours_already_given() {
        let db = Db::open_in_memory().unwrap();
        let slot = |weekday, title: &str| PatternSlot {
            weekday,
            kind: EntryKind::Sport,
            routine_id: None,
            title: Some(title.into()),
            duration_s: None,
        };
        let (padel, bike) = (
            slot(Weekday::Tuesday, "Pádel"),
            slot(Weekday::Thursday, "Bici"),
        );
        db.save_weekly_pattern(&[padel.clone(), bike], d("2026-12-07"), "t")
            .unwrap();
        let entries = db
            .calendar_entries(d("2026-12-07"), d("2026-12-14"))
            .unwrap();
        let ids = db
            .insert_plan_islands(
                &[
                    linked("2026-12-08", entries[0].id),
                    linked("2026-12-10", entries[1].id),
                    own("2026-12-08", 600),
                ],
                "t",
            )
            .unwrap();
        // Bike goes away, padel stays and swimming is new.
        let swim = slot(Weekday::Friday, "Nadar");
        db.save_weekly_pattern(&[padel, swim], d("2026-12-07"), "t2")
            .unwrap();
        let w = week(&db);
        assert_eq!(
            w.iter()
                .map(|i| (i.id, i.title.as_str(), i.start_min))
                .collect::<Vec<_>>(),
            vec![(ids[2], "Leer", 600), (ids[0], "Pádel", 1080)]
        );
        let entry = w[1].session.as_ref().unwrap().calendar_entry_id;
        assert_eq!(
            db.calendar_entry(entry).unwrap().unwrap().date,
            "2026-12-08"
        );
    }
}
