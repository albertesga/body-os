//! Dashboard reads over existing tables and the per-metric targets repository.

use body_os_domain::assessment::Side;
use body_os_domain::dashboard::{MetricTarget, TargetInput, TargetKind};
use rusqlite::{params, OptionalExtension, Row};

use crate::{Db, Result, StorageError};

/// Completed working sets of one exercise in one closed session.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionExerciseSets {
    pub started_at: String,
    pub exercise_id: String,
    pub sets: u32,
}

const TARGET_COLS: &str =
    "id, target_kind, ref_id, side, value_si, baseline_si, due_date, created_at, archived_at";

fn target_row(r: &Row) -> rusqlite::Result<TargetRow> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
        r.get(6)?,
        r.get(7)?,
        r.get(8)?,
    ))
}

type TargetRow = (
    u32,
    String,
    String,
    String,
    f64,
    Option<f64>,
    Option<String>,
    String,
    Option<String>,
);

fn into_target(t: TargetRow) -> Result<MetricTarget> {
    let (id, kind, ref_id, side, value_si, baseline_si, due_date, created_at, archived_at) = t;
    Ok(MetricTarget {
        id,
        kind: TargetKind::from_id(&kind)
            .ok_or_else(|| StorageError::Corrupt(format!("tipo de objetivo {kind}")))?,
        ref_id,
        side: Side::from_id(&side).ok_or_else(|| StorageError::Corrupt(format!("lado {side}")))?,
        value_si,
        baseline_si,
        due_date,
        created_at,
        archived_at,
    })
}

impl Db {
    pub fn active_targets(&self) -> Result<Vec<MetricTarget>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {TARGET_COLS} FROM metric_target WHERE archived_at IS NULL ORDER BY id"
        ))?;
        let rows = stmt
            .query_map([], target_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().map(into_target).collect()
    }

    pub fn target(&self, id: u32) -> Result<Option<MetricTarget>> {
        let conn = self.conn();
        let row = conn
            .query_row(
                &format!("SELECT {TARGET_COLS} FROM metric_target WHERE id = ?1"),
                [id],
                target_row,
            )
            .optional()?;
        row.map(into_target).transpose()
    }

    /// Every target (active and archived) of one destination, oldest first.
    pub fn targets_for(
        &self,
        kind: TargetKind,
        ref_id: &str,
        side: Side,
    ) -> Result<Vec<MetricTarget>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {TARGET_COLS} FROM metric_target
             WHERE target_kind = ?1 AND ref_id = ?2 AND side = ?3 ORDER BY created_at, id"
        ))?;
        let rows = stmt
            .query_map(params![kind.as_id(), ref_id, side.as_id()], target_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().map(into_target).collect()
    }

    /// Archives the active target of the same destination and inserts the new one,
    /// in one transaction. `input` must already be validated.
    pub fn save_target(
        &self,
        input: &TargetInput,
        baseline_si: Option<f64>,
        now: &str,
    ) -> Result<MetricTarget> {
        let id = {
            let mut conn = self.conn();
            let tx = conn.transaction()?;
            tx.execute(
                "UPDATE metric_target SET archived_at = ?4
                 WHERE target_kind = ?1 AND ref_id = ?2 AND side = ?3 AND archived_at IS NULL",
                params![input.kind.as_id(), input.ref_id, input.side.as_id(), now],
            )?;
            tx.execute(
                "INSERT INTO metric_target (target_kind, ref_id, side, value_si, baseline_si, due_date, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    input.kind.as_id(),
                    input.ref_id,
                    input.side.as_id(),
                    input.value_si,
                    baseline_si,
                    input.due_date,
                    now
                ],
            )?;
            let id = u32::try_from(tx.last_insert_rowid())
                .map_err(|_| StorageError::Corrupt("metric_target id".into()))?;
            tx.commit()?;
            id
        };
        self.target(id)?
            .ok_or_else(|| StorageError::Corrupt("objetivo recién guardado".into()))
    }

    /// Returns false when there is no active target with that id.
    pub fn archive_target(&self, id: u32, now: &str) -> Result<bool> {
        let n = self.conn().execute(
            "UPDATE metric_target SET archived_at = ?2 WHERE id = ?1 AND archived_at IS NULL",
            params![id, now],
        )?;
        Ok(n == 1)
    }

    /// Completed working (non warm-up) sets per closed session and exercise, oldest
    /// first, optionally from a UTC instant on.
    pub fn completed_working_sets(&self, from: Option<&str>) -> Result<Vec<SessionExerciseSets>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT w.started_at, e.exercise_id, count(*)
             FROM workout_set st
             JOIN workout_exercise e ON e.id = st.workout_exercise_id
             JOIN workout_session w ON w.id = e.session_id
             WHERE w.status <> 'in-progress' AND st.completed_at IS NOT NULL AND st.is_warmup = 0
               AND (?1 IS NULL OR w.started_at >= ?1)
             GROUP BY w.id, e.exercise_id
             ORDER BY w.started_at, w.id, e.exercise_id",
        )?;
        let rows = stmt
            .query_map([from], |r| {
                Ok(SessionExerciseSets {
                    started_at: r.get(0)?,
                    exercise_id: r.get(1)?,
                    sets: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Exercises with at least one completed working set in a closed session.
    pub fn trained_exercise_ids(&self) -> Result<Vec<String>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT DISTINCT e.exercise_id
             FROM workout_set st
             JOIN workout_exercise e ON e.id = st.workout_exercise_id
             JOIN workout_session w ON w.id = e.session_id
             WHERE w.status <> 'in-progress' AND st.completed_at IS NOT NULL AND st.is_warmup = 0
             ORDER BY e.exercise_id",
        )?;
        let rows = stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(value: f64) -> TargetInput {
        TargetInput {
            kind: TargetKind::Assessment,
            ref_id: "body-mass".into(),
            side: Side::None,
            value_si: value,
            due_date: Some("2027-03-30".into()),
        }
    }

    #[test]
    fn changing_a_target_archives_the_previous_one() {
        let db = Db::open_in_memory().unwrap();
        let a = db
            .save_target(&input(72.0), Some(78.0), "2026-12-01T10:00:00Z")
            .unwrap();
        assert_eq!(a.baseline_si, Some(78.0));
        assert_eq!(a.due_date.as_deref(), Some("2027-03-30"));
        let b = db
            .save_target(&input(73.0), Some(76.0), "2026-12-10T10:00:00Z")
            .unwrap();
        let active = db.active_targets().unwrap();
        assert_eq!(active, vec![b.clone()]);
        let old = db.target(a.id).unwrap().unwrap();
        assert_eq!(old.value_si, 72.0);
        assert_eq!(old.archived_at.as_deref(), Some("2026-12-10T10:00:00Z"));
    }

    #[test]
    fn archive_target() {
        let db = Db::open_in_memory().unwrap();
        let a = db.save_target(&input(72.0), None, "t").unwrap();
        assert!(db.archive_target(a.id, "t2").unwrap());
        assert!(!db.archive_target(a.id, "t3").unwrap());
        assert!(db.active_targets().unwrap().is_empty());
    }

    #[test]
    fn per_side_targets_are_independent() {
        let db = Db::open_in_memory().unwrap();
        let mut l = input(0.12);
        l.ref_id = "knee-to-wall".into();
        l.side = Side::Left;
        let mut r = l.clone();
        r.side = Side::Right;
        db.save_target(&l, None, "t").unwrap();
        db.save_target(&r, None, "t").unwrap();
        assert_eq!(db.active_targets().unwrap().len(), 2);
    }

    #[test]
    fn working_sets_of_closed_sessions_only() {
        let db = Db::open_in_memory().unwrap();
        db.execute_raw(
            "INSERT INTO workout_session (id, title, status, started_at, ended_at) VALUES (1, 'A', 'in-progress', '2026-12-07T10:00:00Z', NULL);
             INSERT INTO workout_exercise (id, session_id, position, exercise_id, exercise_name, origin, status, sets_planned, rest_s) VALUES (1, 1, 0, 'barbell-bench-press', 'x', 'planned', 'done', 3, 90);
             INSERT INTO workout_set (workout_exercise_id, set_index, is_warmup, completed_at) VALUES (1, 0, 1, 't');
             INSERT INTO workout_set (workout_exercise_id, set_index, is_warmup, completed_at) VALUES (1, 1, 0, 't');
             INSERT INTO workout_set (workout_exercise_id, set_index, is_warmup, completed_at) VALUES (1, 2, 0, 't');
             INSERT INTO workout_set (workout_exercise_id, set_index, is_warmup, completed_at) VALUES (1, 3, 0, NULL);
             UPDATE workout_session SET status = 'completed', ended_at = '2026-12-07T11:00:00Z' WHERE id = 1;
             INSERT INTO workout_session (id, title, status, started_at) VALUES (2, 'B', 'in-progress', '2026-12-09T10:00:00Z');
             INSERT INTO workout_exercise (id, session_id, position, exercise_id, exercise_name, origin, status, sets_planned, rest_s) VALUES (2, 2, 0, 'pull-up', 'x', 'planned', 'pending', 3, 90);
             INSERT INTO workout_set (workout_exercise_id, set_index, is_warmup, completed_at) VALUES (2, 0, 0, 't');",
        )
        .unwrap();
        let sets = db.completed_working_sets(None).unwrap();
        assert_eq!(
            sets,
            vec![SessionExerciseSets {
                started_at: "2026-12-07T10:00:00Z".into(),
                exercise_id: "barbell-bench-press".into(),
                sets: 2,
            }]
        );
        assert!(db
            .completed_working_sets(Some("2026-12-08T00:00:00Z"))
            .unwrap()
            .is_empty());
        assert_eq!(db.trained_exercise_ids().unwrap(), ["barbell-bench-press"]);
    }
}
