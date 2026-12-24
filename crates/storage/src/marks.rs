//! Marks written down by hand, one row per mark. Values come validated from the domain.

use body_os_domain::workout::marks::{ExerciseMark, NewMark};
use rusqlite::{params, OptionalExtension, Row};

use crate::{Db, Result};

const COLS: &str = "id, exercise_id, performed_at, performed_on, load_kg, reps, duration_s, rir";

fn mark_row(r: &Row) -> rusqlite::Result<ExerciseMark> {
    Ok(ExerciseMark {
        id: r.get(0)?,
        exercise_id: r.get(1)?,
        performed_at: r.get(2)?,
        performed_on: r.get(3)?,
        load_kg: r.get(4)?,
        reps: r.get(5)?,
        duration_s: r.get(6)?,
        rir: r.get(7)?,
    })
}

impl Db {
    /// Marks of one exercise, oldest first, optionally within `[from, to)` UTC instants.
    pub fn exercise_marks(
        &self,
        exercise_id: &str,
        from: Option<&str>,
        to: Option<&str>,
    ) -> Result<Vec<ExerciseMark>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLS} FROM exercise_mark
             WHERE exercise_id = ?1 AND (?2 IS NULL OR performed_at >= ?2) AND (?3 IS NULL OR performed_at < ?3)
             ORDER BY performed_at, id"
        ))?;
        let rows = stmt.query_map(params![exercise_id, from, to], mark_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Exercises with some mark written by hand.
    pub fn marked_exercise_ids(&self) -> Result<Vec<String>> {
        let conn = self.conn();
        let mut stmt =
            conn.prepare("SELECT DISTINCT exercise_id FROM exercise_mark ORDER BY exercise_id")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Inserts a mark, or replaces the values of `id`; `None` when that exercise has no mark
    /// with that id: a mark never moves to another exercise.
    pub fn save_exercise_mark(
        &self,
        id: Option<u32>,
        m: &NewMark,
        now: &str,
    ) -> Result<Option<ExerciseMark>> {
        let conn = self.conn();
        let values = params![
            id,
            m.exercise_id,
            m.performed_at,
            m.performed_on,
            m.load_kg,
            m.reps,
            m.duration_s,
            m.rir,
            now
        ];
        let sql = if id.is_some() {
            format!(
                "UPDATE exercise_mark SET performed_at = ?3, performed_on = ?4, load_kg = ?5,
                 reps = ?6, duration_s = ?7, rir = ?8, updated_at = ?9 WHERE id = ?1 AND exercise_id = ?2 RETURNING {COLS}"
            )
        } else {
            format!(
                "INSERT INTO exercise_mark (id, exercise_id, performed_at, performed_on, load_kg, reps, duration_s,
                 rir, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9) RETURNING {COLS}"
            )
        };
        Ok(conn.query_row(&sql, values, mark_row).optional()?)
    }

    pub fn delete_exercise_mark(&self, id: u32) -> Result<bool> {
        Ok(self
            .conn()
            .execute("DELETE FROM exercise_mark WHERE id = ?1", [id])?
            == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(on: &str, load_kg: Option<f64>, reps: u32) -> NewMark {
        NewMark {
            exercise_id: "barbell-bench-press".into(),
            performed_at: format!("{on}T12:00:00Z"),
            performed_on: on.into(),
            load_kg,
            reps: Some(reps),
            duration_s: None,
            rir: None,
        }
    }

    #[test]
    fn saves_corrects_and_deletes() {
        let db = Db::open_in_memory().unwrap();
        let now = "2026-12-10T12:00:00Z";
        let id = "barbell-bench-press";
        let b = db
            .save_exercise_mark(None, &mark("2026-12-08", Some(800.0), 5), now)
            .unwrap()
            .unwrap();
        db.save_exercise_mark(None, &mark("2026-12-01", Some(75.0), 5), now)
            .unwrap();
        let loads = |db: &Db, from, to| -> Vec<Option<f64>> {
            db.exercise_marks(id, from, to)
                .unwrap()
                .iter()
                .map(|m| m.load_kg)
                .collect()
        };
        assert_eq!(loads(&db, None, None), [Some(75.0), Some(800.0)]);
        assert_eq!(
            loads(&db, Some("2026-12-02T00:00:00Z"), None),
            [Some(800.0)]
        );
        assert_eq!(loads(&db, None, Some("2026-12-02T00:00:00Z")), [Some(75.0)]);

        let fixed = db
            .save_exercise_mark(Some(b.id), &mark("2026-12-08", Some(80.0), 5), now)
            .unwrap()
            .unwrap();
        assert_eq!((fixed.id, fixed.load_kg), (b.id, Some(80.0)));
        assert_eq!(db.marked_exercise_ids().unwrap(), [id]);
        assert!(db
            .save_exercise_mark(Some(99), &mark("2026-12-08", Some(80.0), 5), now)
            .unwrap()
            .is_none());
        assert!(db.delete_exercise_mark(b.id).unwrap());
        assert!(!db.delete_exercise_mark(b.id).unwrap());
        assert_eq!(loads(&db, None, None), [Some(75.0)]);
    }

    #[test]
    fn a_mark_never_moves_to_another_exercise() {
        let db = Db::open_in_memory().unwrap();
        let now = "2026-12-10T12:00:00Z";
        let bench = db
            .save_exercise_mark(None, &mark("2026-12-08", Some(80.0), 5), now)
            .unwrap()
            .unwrap();
        let squat = NewMark {
            exercise_id: "barbell-back-squat".into(),
            ..mark("2026-12-09", Some(120.0), 3)
        };
        assert!(db
            .save_exercise_mark(Some(bench.id), &squat, now)
            .unwrap()
            .is_none());
        assert_eq!(
            db.exercise_marks("barbell-bench-press", None, None)
                .unwrap(),
            [bench]
        );
    }

    #[test]
    fn schema_rejects_marks_without_a_value_or_with_both() {
        let db = Db::open_in_memory().unwrap();
        for values in ["NULL, NULL, NULL", "80, 5, 30", "0, 5, NULL", "80, 0, NULL"] {
            assert!(
                db.execute_raw(&format!(
                    "INSERT INTO exercise_mark (exercise_id, performed_at, performed_on, load_kg, reps, duration_s, created_at, updated_at)
                     VALUES ('x', '2026-12-08T12:00:00Z', '2026-12-08', {values}, 't', 't')"
                ))
                .is_err(),
                "{values}"
            );
        }
    }
}
