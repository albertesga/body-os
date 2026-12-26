//! Repository of the calendar sync: its settings, the calendars shown and the events written.

use body_os_domain::calendar_sync::{CalendarLink, ItemKind, Slot};
use rusqlite::{params, OptionalExtension};

use crate::{Db, Result, StorageError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarSyncRow {
    pub connected: bool,
    pub target_calendar_id: Option<String>,
    /// Calendars shown in the week.
    pub read_calendar_ids: Vec<String>,
    pub publish_study: bool,
    pub publish_meals: bool,
    pub paused_reason: Option<String>,
    pub last_sync_at: Option<String>,
    /// An event that is not there is published again until a whole sync is done.
    pub relinking: bool,
    /// Time zone of the last sync.
    pub zone: Option<String>,
}

impl Default for CalendarSyncRow {
    fn default() -> Self {
        Self {
            connected: false,
            target_calendar_id: None,
            read_calendar_ids: vec![],
            publish_study: true,
            publish_meals: false,
            paused_reason: None,
            last_sync_at: None,
            relinking: false,
            zone: None,
        }
    }
}

impl Db {
    /// The default, not connected, if it was never set up.
    pub fn calendar_sync(&self) -> Result<CalendarSyncRow> {
        let conn = self.conn();
        let row = conn
            .query_row(
                "SELECT connected, target_calendar_id, publish_study, publish_meals, paused_reason, last_sync_at, relinking, zone
                 FROM calendar_sync WHERE id = 1",
                [],
                |r| {
                    Ok(CalendarSyncRow {
                        connected: r.get(0)?,
                        target_calendar_id: r.get(1)?,
                        read_calendar_ids: vec![],
                        publish_study: r.get(2)?,
                        publish_meals: r.get(3)?,
                        paused_reason: r.get(4)?,
                        last_sync_at: r.get(5)?,
                        relinking: r.get(6)?,
                        zone: r.get(7)?,
                    })
                },
            )
            .optional()?;
        let Some(mut row) = row else {
            return Ok(CalendarSyncRow::default());
        };
        row.read_calendar_ids = conn
            .prepare("SELECT calendar_id FROM calendar_read ORDER BY calendar_id")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(row)
    }

    pub fn save_calendar_sync(&self, s: &CalendarSyncRow, now: &str) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO calendar_sync (id, connected, target_calendar_id, publish_study, publish_meals, paused_reason, last_sync_at, relinking, zone, updated_at)
             VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (id) DO UPDATE SET connected = excluded.connected, target_calendar_id = excluded.target_calendar_id,
               publish_study = excluded.publish_study, publish_meals = excluded.publish_meals,
               paused_reason = excluded.paused_reason, last_sync_at = excluded.last_sync_at, relinking = excluded.relinking,
               zone = excluded.zone, updated_at = excluded.updated_at",
            params![s.connected, s.target_calendar_id, s.publish_study, s.publish_meals, s.paused_reason, s.last_sync_at, s.relinking, s.zone, now],
        )?;
        tx.execute("DELETE FROM calendar_read", [])?;
        for id in &s.read_calendar_ids {
            tx.execute(
                "INSERT OR IGNORE INTO calendar_read (calendar_id) VALUES (?1)",
                [id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn calendar_links(&self) -> Result<Vec<CalendarLink>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT kind, item_id, event_id, external_id, title, date, start_min, duration_min, muted
             FROM calendar_link ORDER BY id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    CalendarLink {
                        kind: ItemKind::Island,
                        item_id: r.get(1)?,
                        event_id: r.get(2)?,
                        external_id: r.get(3)?,
                        title: r.get(4)?,
                        slot: Slot {
                            date: r.get(5)?,
                            start_min: r.get(6)?,
                            duration_min: r.get(7)?,
                        },
                        muted: r.get(8)?,
                    },
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(kind, link)| {
                let kind = ItemKind::from_id(&kind)
                    .ok_or_else(|| StorageError::Corrupt(format!("link kind: {kind}")))?;
                Ok(CalendarLink { kind, ..link })
            })
            .collect()
    }

    /// Creates the link of an item or replaces the one it had.
    pub fn save_calendar_link(&self, l: &CalendarLink, now: &str) -> Result<()> {
        self.conn().execute(
            "INSERT INTO calendar_link (kind, item_id, event_id, external_id, title, date, start_min, duration_min, muted, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT (kind, item_id) DO UPDATE SET event_id = excluded.event_id, external_id = excluded.external_id,
               title = excluded.title, date = excluded.date, start_min = excluded.start_min,
               duration_min = excluded.duration_min, muted = excluded.muted, updated_at = excluded.updated_at",
            params![
                l.kind.as_id(), l.item_id, l.event_id, l.external_id, l.title,
                l.slot.date, l.slot.start_min, l.slot.duration_min, l.muted, now
            ],
        )?;
        Ok(())
    }

    pub fn delete_calendar_link(&self, kind: ItemKind, item_id: u32) -> Result<()> {
        self.conn().execute(
            "DELETE FROM calendar_link WHERE kind = ?1 AND item_id = ?2",
            params![kind.as_id(), item_id],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(kind: ItemKind, item_id: u32) -> CalendarLink {
        CalendarLink {
            kind,
            item_id,
            event_id: format!("e{item_id}"),
            external_id: None,
            title: "Leer".into(),
            slot: Slot {
                date: "2026-12-29".into(),
                start_min: 600,
                duration_min: 60,
            },
            muted: false,
        }
    }

    #[test]
    fn starts_disconnected_and_keeps_what_is_saved() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.calendar_sync().unwrap(), CalendarSyncRow::default());
        let mut s = CalendarSyncRow {
            connected: true,
            target_calendar_id: Some("own".into()),
            read_calendar_ids: vec!["a".into(), "b".into()],
            publish_meals: true,
            ..Default::default()
        };
        db.save_calendar_sync(&s, "t").unwrap();
        assert_eq!(db.calendar_sync().unwrap(), s);
        s.read_calendar_ids = vec!["b".into()];
        s.paused_reason = Some("missing".into());
        s.relinking = true;
        s.zone = Some("Europe/Madrid".into());
        db.save_calendar_sync(&s, "t").unwrap();
        assert_eq!(db.calendar_sync().unwrap(), s);
    }

    #[test]
    fn an_item_has_one_link() {
        let db = Db::open_in_memory().unwrap();
        for kind in [ItemKind::Island, ItemKind::Study, ItemKind::Meal] {
            db.save_calendar_link(&link(kind, 1), "t").unwrap();
        }
        let mut again = link(ItemKind::Study, 1);
        again.event_id = "new".into();
        again.muted = true;
        db.save_calendar_link(&again, "t").unwrap();
        assert_eq!(
            db.calendar_links().unwrap(),
            [link(ItemKind::Island, 1), again, link(ItemKind::Meal, 1)]
        );
        db.delete_calendar_link(ItemKind::Study, 1).unwrap();
        assert_eq!(db.calendar_links().unwrap().len(), 2);
    }
}
