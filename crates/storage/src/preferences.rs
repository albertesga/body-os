//! App preferences: one row per key; a missing row is the default.

use body_os_domain::preferences::AppPreferences;
use rusqlite::{params, OptionalExtension};

use crate::{Db, Result};

const ONLINE_VIDEOS: &str = "online-videos";

impl Db {
    pub fn app_preferences(&self) -> Result<AppPreferences> {
        let value: Option<String> = self
            .conn()
            .query_row(
                "SELECT value FROM app_preference WHERE key = ?1",
                [ONLINE_VIDEOS],
                |r| r.get(0),
            )
            .optional()?;
        let default = AppPreferences::default();
        Ok(AppPreferences {
            // A value that is not understood turns the internet off, never on.
            online_videos: value.map_or(default.online_videos, |v| v == "on"),
        })
    }

    pub fn save_app_preferences(&self, p: &AppPreferences, now: &str) -> Result<()> {
        self.conn().execute(
            "INSERT INTO app_preference (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![
                ONLINE_VIDEOS,
                if p.online_videos { "on" } else { "off" },
                now
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_then_saved_and_changed() {
        let db = Db::open_in_memory().unwrap();
        assert!(db.app_preferences().unwrap().online_videos);
        for on in [false, true, false] {
            let p = AppPreferences { online_videos: on };
            db.save_app_preferences(&p, "2026-12-23T10:00:00Z").unwrap();
            assert_eq!(db.app_preferences().unwrap(), p);
        }
    }

    #[test]
    fn an_unknown_value_keeps_the_internet_off() {
        let db = Db::open_in_memory().unwrap();
        db.execute_raw("INSERT INTO app_preference VALUES ('online-videos', 'maybe', 't')")
            .unwrap();
        assert!(!db.app_preferences().unwrap().online_videos);
    }

    #[test]
    fn migrating_adds_the_table_and_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db.sqlite3");
        {
            let mut conn = rusqlite::Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &crate::MIGRATIONS[..13] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 13).unwrap();
            tx.execute_batch(
                "INSERT INTO workout_session (id, title, status, started_at) VALUES (1, 'A', 'in-progress', '2026-12-07T10:00:00Z');",
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), crate::CURRENT_SCHEMA_VERSION);
        assert!(db.app_preferences().unwrap().online_videos);
        assert_eq!(db.workout(1).unwrap().unwrap().title, "A");
    }
}
