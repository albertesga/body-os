//! Repository for the user's muscle selection on the body map.

use rusqlite::params;

use crate::{Db, Result};

impl Db {
    pub fn get_muscle_selection(&self) -> Result<Vec<String>> {
        let conn = self.conn();
        let mut stmt =
            conn.prepare("SELECT region_id FROM user_muscle_selection ORDER BY region_id")?;
        let ids = stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(ids)
    }

    /// Replaces the whole selection. `region_ids` must already be validated against
    /// the anatomy catalog. Regions that stay selected keep their `selected_at`.
    pub fn set_muscle_selection(&self, region_ids: &[String], now: &str) -> Result<Vec<String>> {
        {
            let mut conn = self.conn();
            let tx = conn.transaction()?;
            tx.execute(
                "CREATE TEMP TABLE IF NOT EXISTS keep (region_id TEXT PRIMARY KEY)",
                [],
            )?;
            tx.execute("DELETE FROM temp.keep", [])?;
            for id in region_ids {
                tx.execute("INSERT OR IGNORE INTO temp.keep VALUES (?1)", [id])?;
                tx.execute(
                    "INSERT OR IGNORE INTO user_muscle_selection (region_id, selected_at) VALUES (?1, ?2)",
                    params![id, now],
                )?;
            }
            tx.execute(
                "DELETE FROM user_muscle_selection WHERE region_id NOT IN (SELECT region_id FROM temp.keep)",
                [],
            )?;
            tx.commit()?;
        }
        self.get_muscle_selection()
    }
}

#[cfg(test)]
mod tests {
    use crate::Db;

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn empty_by_default() {
        assert!(Db::open_in_memory()
            .unwrap()
            .get_muscle_selection()
            .unwrap()
            .is_empty());
    }

    #[test]
    fn replaces_the_whole_set() {
        let db = Db::open_in_memory().unwrap();
        db.set_muscle_selection(&ids(&["quadriceps", "hamstrings"]), "t0")
            .unwrap();
        let out = db
            .set_muscle_selection(&ids(&["hamstrings", "soleus"]), "t1")
            .unwrap();
        assert_eq!(out, ids(&["hamstrings", "soleus"]));
        let at: String = db
            .conn()
            .query_row(
                "SELECT selected_at FROM user_muscle_selection WHERE region_id = 'hamstrings'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(at, "t0");
        assert!(db.set_muscle_selection(&[], "t2").unwrap().is_empty());
    }

    #[test]
    fn selection_survives_reopening_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.sqlite3");
        Db::open(&path)
            .unwrap()
            .set_muscle_selection(&ids(&["latissimus-dorsi", "rhomboids"]), "t0")
            .unwrap();
        assert_eq!(
            Db::open(&path).unwrap().get_muscle_selection().unwrap(),
            ids(&["latissimus-dorsi", "rhomboids"])
        );
    }
}
