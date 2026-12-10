//! Report snapshots (insert, list, read, delete; never update) and the session reads
//! the report needs.

use body_os_domain::report::{ReportKind, ReportMeta};
use body_os_domain::workout::WorkoutStatus;
use rusqlite::{params, OptionalExtension};

use crate::{Db, Result, StorageError};

/// A closed session with its completed working sets.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportSession {
    pub id: u32,
    pub title: String,
    pub status: WorkoutStatus,
    pub started_at: String,
    pub duration_s: Option<u32>,
    pub working_sets: u32,
    /// Exercises with completed working sets, in session order.
    pub exercises: Vec<String>,
}

fn meta_row(r: &rusqlite::Row) -> rusqlite::Result<(u32, String, String, String, u32, u32)> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
    ))
}

fn into_meta(t: (u32, String, String, String, u32, u32)) -> Result<ReportMeta> {
    let (id, kind, period, generated_at, format_version, metric_version) = t;
    Ok(ReportMeta {
        id,
        kind: ReportKind::from_id(&kind)
            .ok_or_else(|| StorageError::Corrupt(format!("tipo de informe {kind}")))?,
        period,
        generated_at,
        format_version,
        metric_version,
    })
}

impl Db {
    pub fn insert_report(
        &self,
        kind: ReportKind,
        period: &str,
        generated_at: &str,
        format_version: u32,
        metric_version: u32,
        snapshot_json: &str,
    ) -> Result<ReportMeta> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO report (kind, period, generated_at, format_version, metric_version, snapshot_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![kind.as_id(), period, generated_at, format_version, metric_version, snapshot_json],
        )?;
        let id = u32::try_from(conn.last_insert_rowid())
            .map_err(|_| StorageError::Corrupt("id de informe".into()))?;
        Ok(ReportMeta {
            id,
            kind,
            period: period.to_string(),
            generated_at: generated_at.to_string(),
            format_version,
            metric_version,
        })
    }

    pub fn count_reports(&self) -> Result<u32> {
        let n: i64 = self
            .conn()
            .query_row("SELECT COUNT(*) FROM report", [], |r| r.get(0))?;
        Ok(n as u32)
    }

    /// Newest first.
    pub fn list_reports(&self) -> Result<Vec<ReportMeta>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, kind, period, generated_at, format_version, metric_version
             FROM report ORDER BY generated_at DESC, id DESC",
        )?;
        let rows = stmt
            .query_map([], meta_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().map(into_meta).collect()
    }

    pub fn report_meta(&self, id: u32) -> Result<Option<ReportMeta>> {
        let conn = self.conn();
        let row = conn
            .query_row(
                "SELECT id, kind, period, generated_at, format_version, metric_version
                 FROM report WHERE id = ?1",
                [id],
                meta_row,
            )
            .optional()?;
        row.map(into_meta).transpose()
    }

    /// The stored JSON, byte for byte.
    pub fn report_snapshot(&self, id: u32) -> Result<Option<String>> {
        let conn = self.conn();
        Ok(conn
            .query_row(
                "SELECT snapshot_json FROM report WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn delete_report(&self, id: u32) -> Result<bool> {
        Ok(self
            .conn()
            .execute("DELETE FROM report WHERE id = ?1", [id])?
            > 0)
    }

    /// Closed sessions started in `[from, to)` (UTC instants), oldest first.
    pub fn report_sessions(&self, from: &str, to: &str) -> Result<Vec<ReportSession>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT w.id, w.title, w.status, w.started_at, w.duration_s,
               (SELECT count(*) FROM workout_set st JOIN workout_exercise e ON e.id = st.workout_exercise_id
                  WHERE e.session_id = w.id AND st.completed_at IS NOT NULL AND st.is_warmup = 0),
               (SELECT group_concat(name, char(31)) FROM (SELECT e.exercise_name AS name FROM workout_exercise e
                  WHERE e.session_id = w.id AND EXISTS (SELECT 1 FROM workout_set st
                    WHERE st.workout_exercise_id = e.id AND st.completed_at IS NOT NULL AND st.is_warmup = 0)
                  ORDER BY e.position))
             FROM workout_session w
             WHERE w.status <> 'in-progress' AND w.started_at >= ?1 AND w.started_at < ?2
             ORDER BY w.started_at, w.id",
        )?;
        let rows = stmt
            .query_map([from, to], |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<u32>>(4)?,
                    r.get::<_, u32>(5)?,
                    r.get::<_, Option<String>>(6)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(
                |(id, title, status, started_at, duration_s, working_sets, ex)| {
                    Ok(ReportSession {
                        id,
                        title,
                        status: WorkoutStatus::from_id(&status)
                            .ok_or_else(|| StorageError::Corrupt(format!("estado {status}")))?,
                        started_at,
                        duration_s,
                        working_sets,
                        exercises: ex
                            .map(|s| s.split('\u{1f}').map(str::to_string).collect())
                            .unwrap_or_default(),
                    })
                },
            )
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_are_immutable_and_deletable() {
        let db = Db::open_in_memory().unwrap();
        let m = db
            .insert_report(
                ReportKind::Monthly,
                "2026-11",
                "2026-12-01T10:00:00Z",
                1,
                1,
                r#"{"a":1}"#,
            )
            .unwrap();
        assert_eq!(db.list_reports().unwrap(), vec![m.clone()]);
        assert_eq!(
            db.report_snapshot(m.id).unwrap().as_deref(),
            Some(r#"{"a":1}"#)
        );
        assert!(db
            .execute_raw("UPDATE report SET snapshot_json = '{}'")
            .is_err());
        assert!(db
            .insert_report(ReportKind::Annual, "2026-11", "t", 1, 1, "{}")
            .is_err());
        assert!(db
            .insert_report(ReportKind::Monthly, "2026-11", "t", 1, 1, "not json")
            .is_err());
        assert!(db.delete_report(m.id).unwrap());
        assert!(!db.delete_report(m.id).unwrap());
        assert!(db.report_meta(m.id).unwrap().is_none());
    }
}
