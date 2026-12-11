//! Imported data: batches with provenance, sparse samples, daily aggregates and
//! activities. Nothing here reads or writes manual data (assessments, workouts). Imported
//! rows are inserted once and never updated; they are deleted only together with their
//! batch, which stays as a record.

use std::collections::{BTreeMap, HashMap};

use rusqlite::{params, params_from_iter, Connection, OptionalExtension};

use crate::{Db, Result};

#[derive(Debug, Clone)]
pub struct NewBatch {
    pub adapter_id: String,
    pub file_name: String,
    pub file_sha256: String,
    pub file_bytes: u64,
    pub source_name: String,
    pub consent_json: String,
    pub mapping_json: Option<String>,
    pub imported_at: String,
    pub first_at: Option<String>,
    pub last_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NewSample {
    pub kind: String,
    pub start_at: String,
    pub end_at: Option<String>,
    pub local_day: String,
    pub value_si: f64,
    pub raw_value: String,
    pub raw_unit: String,
    pub source_name: String,
    pub hrv_method: Option<String>,
    pub natural_key: String,
}

#[derive(Debug, Clone)]
pub struct NewDaily {
    pub kind: String,
    pub local_day: String,
    pub source_name: String,
    pub value_si: f64,
    pub min_si: Option<f64>,
    pub max_si: Option<f64>,
    pub sample_count: u64,
    pub raw_unit: String,
    pub natural_key: String,
}

#[derive(Debug, Clone)]
pub struct NewActivity {
    pub sport: String,
    pub start_at: String,
    pub local_day: String,
    pub duration_s: f64,
    pub distance_m: Option<f64>,
    pub energy_kj: Option<f64>,
    pub avg_hr: Option<f64>,
    pub max_hr: Option<f64>,
    pub ascent_m: Option<f64>,
    pub source_name: String,
    pub origin_note: Option<String>,
    pub natural_key: String,
}

#[derive(Debug, Clone)]
pub struct NewSleep {
    pub local_day: String,
    pub source_name: String,
    pub in_bed_s: i64,
    pub asleep_s: i64,
    pub core_s: i64,
    pub deep_s: i64,
    pub rem_s: i64,
    pub unspecified_s: i64,
    pub awake_s: i64,
    pub sessions: u32,
    pub natural_key: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SleepRow {
    pub batch_id: u32,
    pub local_day: String,
    pub source_name: String,
    pub in_bed_s: i64,
    pub asleep_s: i64,
    pub core_s: i64,
    pub deep_s: i64,
    pub rem_s: i64,
    pub unspecified_s: i64,
    pub awake_s: i64,
    pub sessions: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct KindTally {
    pub inserted: u64,
    pub exact: u64,
    pub conflicts: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    pub kind: String,
    pub when: String,
    pub existing: f64,
    pub incoming: f64,
}

pub const MAX_CONFLICT_EXAMPLES: usize = 50;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CommitOutcome {
    /// `None` when nothing was new: no batch is recorded.
    pub batch_id: Option<u32>,
    pub per_kind: BTreeMap<String, KindTally>,
    pub conflicts: Vec<Conflict>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchRow {
    pub id: u32,
    pub adapter_id: String,
    pub file_name: String,
    pub file_sha256: String,
    pub file_bytes: u64,
    pub source_name: String,
    pub consent_json: String,
    pub counts_json: String,
    pub imported_at: String,
    pub first_at: Option<String>,
    pub last_at: Option<String>,
    pub deleted_at: Option<String>,
    /// Rows still stored for this batch.
    pub live_rows: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SampleRow {
    pub batch_id: u32,
    pub kind: String,
    pub start_at: String,
    pub local_day: String,
    pub value_si: f64,
    pub raw_value: String,
    pub raw_unit: String,
    pub source_name: String,
    pub hrv_method: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DailyRow {
    pub batch_id: u32,
    pub kind: String,
    pub local_day: String,
    pub source_name: String,
    pub value_si: f64,
    pub min_si: Option<f64>,
    pub max_si: Option<f64>,
    pub sample_count: u64,
    pub raw_unit: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActivityRow {
    pub id: u32,
    pub batch_id: u32,
    pub sport: String,
    pub start_at: String,
    pub local_day: String,
    pub duration_s: f64,
    pub distance_m: Option<f64>,
    pub energy_kj: Option<f64>,
    pub avg_hr: Option<f64>,
    pub max_hr: Option<f64>,
    pub ascent_m: Option<f64>,
    pub source_name: String,
    pub origin_note: Option<String>,
}

const CHUNK: usize = 500;

fn lookup_in(
    conn: &Connection,
    table: &str,
    value_col: &str,
    keys: &[String],
    out: &mut HashMap<String, f64>,
) -> Result<()> {
    for chunk in keys.chunks(CHUNK) {
        let marks = vec!["?"; chunk.len()].join(",");
        let sql =
            format!("SELECT natural_key, {value_col} FROM {table} WHERE natural_key IN ({marks})");
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(chunk.iter()), |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?))
        })?;
        for r in rows {
            let (k, v) = r?;
            out.insert(k, v);
        }
    }
    Ok(())
}

fn activity_row(r: &rusqlite::Row) -> rusqlite::Result<ActivityRow> {
    Ok(ActivityRow {
        id: r.get(0)?,
        batch_id: r.get(1)?,
        sport: r.get(2)?,
        start_at: r.get(3)?,
        local_day: r.get(4)?,
        duration_s: r.get(5)?,
        distance_m: r.get(6)?,
        energy_kj: r.get(7)?,
        avg_hr: r.get(8)?,
        max_hr: r.get(9)?,
        ascent_m: r.get(10)?,
        source_name: r.get(11)?,
        origin_note: r.get(12)?,
    })
}

const ACTIVITY_COLS: &str = "id, batch_id, sport, start_at, local_day, duration_s, distance_m, energy_kj, avg_hr, max_hr, ascent_m, source_name, origin_note";

impl Db {
    /// Stored value for each natural key that already exists (any table): the sample or
    /// daily value, or the activity duration. Used to tell exact duplicates from conflicts.
    pub fn existing_import_values(&self, keys: &[String]) -> Result<HashMap<String, f64>> {
        let conn = self.conn();
        let mut out = HashMap::new();
        lookup_in(&conn, "imported_sample", "value_si", keys, &mut out)?;
        lookup_in(&conn, "imported_daily", "value_si", keys, &mut out)?;
        lookup_in(&conn, "imported_activity", "duration_s", keys, &mut out)?;
        // Sleep is compared by time asleep, or in bed when the source has no asleep time.
        lookup_in(
            &conn,
            "imported_sleep",
            "CASE WHEN asleep_s > 0 THEN asleep_s ELSE in_bed_s END",
            keys,
            &mut out,
        )?;
        Ok(out)
    }

    /// Activities that start inside `[from, to]` (UTC text, lexicographic order).
    pub fn imported_activities_between(&self, from: &str, to: &str) -> Result<Vec<ActivityRow>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {ACTIVITY_COLS} FROM imported_activity WHERE start_at BETWEEN ?1 AND ?2 ORDER BY start_at"
        ))?;
        let rows = stmt
            .query_map(params![from, to], activity_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Inserts a batch and its rows in one transaction. A row whose natural key exists is
    /// never written: same value = exact duplicate, other value = conflict (the stored
    /// value stays). With nothing new, nothing is recorded. `counts` builds the batch's
    /// stored counts from the outcome.
    pub fn commit_import(
        &self,
        batch: &NewBatch,
        samples: &[NewSample],
        daily: &[NewDaily],
        activities: &[NewActivity],
        counts: &dyn Fn(&CommitOutcome) -> String,
    ) -> Result<CommitOutcome> {
        self.commit_import_with_sleep(batch, samples, daily, activities, &[], counts)
    }

    /// Same as [`Db::commit_import`], with nights of sleep.
    pub fn commit_import_with_sleep(
        &self,
        batch: &NewBatch,
        samples: &[NewSample],
        daily: &[NewDaily],
        activities: &[NewActivity],
        sleep: &[NewSleep],
        counts: &dyn Fn(&CommitOutcome) -> String,
    ) -> Result<CommitOutcome> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO import_batch (adapter_id, file_name, file_sha256, file_bytes, source_name, consent, mapping, counts, imported_at, first_at, last_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, '{}', ?8, ?9, ?10)",
            params![
                batch.adapter_id,
                batch.file_name,
                batch.file_sha256,
                batch.file_bytes as i64,
                batch.source_name,
                batch.consent_json,
                batch.mapping_json,
                batch.imported_at,
                batch.first_at,
                batch.last_at
            ],
        )?;
        let batch_id = tx.last_insert_rowid();
        let mut out = CommitOutcome::default();
        let note = |out: &mut CommitOutcome,
                    kind: &str,
                    changed: usize,
                    existing: Option<f64>,
                    incoming: f64,
                    when: &str| {
            let t = out.per_kind.entry(kind.to_string()).or_default();
            if changed == 1 {
                t.inserted += 1;
            } else if existing.is_some_and(|e| (e - incoming).abs() <= 1e-6 * e.abs().max(1.0)) {
                t.exact += 1;
            } else {
                t.conflicts += 1;
                if out.conflicts.len() < MAX_CONFLICT_EXAMPLES {
                    out.conflicts.push(Conflict {
                        kind: kind.to_string(),
                        when: when.to_string(),
                        existing: existing.unwrap_or(f64::NAN),
                        incoming,
                    });
                }
            }
        };
        {
            let mut ins = tx.prepare(
                "INSERT INTO imported_sample (batch_id, kind, start_at, end_at, local_day, value_si, raw_value, raw_unit, source_name, hrv_method, natural_key)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) ON CONFLICT (natural_key) DO NOTHING",
            )?;
            let mut get =
                tx.prepare("SELECT value_si FROM imported_sample WHERE natural_key = ?1")?;
            for s in samples {
                let n = ins.execute(params![
                    batch_id,
                    s.kind,
                    s.start_at,
                    s.end_at,
                    s.local_day,
                    s.value_si,
                    s.raw_value,
                    s.raw_unit,
                    s.source_name,
                    s.hrv_method,
                    s.natural_key
                ])?;
                let ex = if n == 0 {
                    get.query_row([&s.natural_key], |r| r.get::<_, f64>(0))
                        .optional()?
                } else {
                    None
                };
                note(&mut out, &s.kind, n, ex, s.value_si, &s.start_at);
            }
        }
        {
            let mut ins = tx.prepare(
                "INSERT INTO imported_daily (batch_id, kind, local_day, source_name, value_si, min_si, max_si, sample_count, raw_unit, natural_key)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) ON CONFLICT (natural_key) DO NOTHING",
            )?;
            let mut get =
                tx.prepare("SELECT value_si FROM imported_daily WHERE natural_key = ?1")?;
            for d in daily {
                let n = ins.execute(params![
                    batch_id,
                    d.kind,
                    d.local_day,
                    d.source_name,
                    d.value_si,
                    d.min_si,
                    d.max_si,
                    d.sample_count as i64,
                    d.raw_unit,
                    d.natural_key
                ])?;
                let ex = if n == 0 {
                    get.query_row([&d.natural_key], |r| r.get::<_, f64>(0))
                        .optional()?
                } else {
                    None
                };
                note(&mut out, &d.kind, n, ex, d.value_si, &d.local_day);
            }
        }
        {
            let mut ins = tx.prepare(
                "INSERT INTO imported_activity (batch_id, sport, start_at, local_day, duration_s, distance_m, energy_kj, avg_hr, max_hr, ascent_m, source_name, origin_note, natural_key)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13) ON CONFLICT (natural_key) DO NOTHING",
            )?;
            let mut get =
                tx.prepare("SELECT duration_s FROM imported_activity WHERE natural_key = ?1")?;
            for a in activities {
                let n = ins.execute(params![
                    batch_id,
                    a.sport,
                    a.start_at,
                    a.local_day,
                    a.duration_s,
                    a.distance_m,
                    a.energy_kj,
                    a.avg_hr,
                    a.max_hr,
                    a.ascent_m,
                    a.source_name,
                    a.origin_note,
                    a.natural_key
                ])?;
                let ex = if n == 0 {
                    get.query_row([&a.natural_key], |r| r.get::<_, f64>(0))
                        .optional()?
                } else {
                    None
                };
                note(&mut out, "activity", n, ex, a.duration_s, &a.start_at);
            }
        }
        {
            let mut ins = tx.prepare(
                "INSERT INTO imported_sleep (batch_id, local_day, source_name, in_bed_s, asleep_s, core_s, deep_s, rem_s, unspecified_s, awake_s, sessions, natural_key)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12) ON CONFLICT (natural_key) DO NOTHING",
            )?;
            let mut get = tx.prepare(
                "SELECT CASE WHEN asleep_s > 0 THEN asleep_s ELSE in_bed_s END FROM imported_sleep WHERE natural_key = ?1",
            )?;
            for n in sleep {
                let c = ins.execute(params![
                    batch_id,
                    n.local_day,
                    n.source_name,
                    n.in_bed_s,
                    n.asleep_s,
                    n.core_s,
                    n.deep_s,
                    n.rem_s,
                    n.unspecified_s,
                    n.awake_s,
                    n.sessions,
                    n.natural_key
                ])?;
                let ex = if c == 0 {
                    get.query_row([&n.natural_key], |r| r.get::<_, f64>(0))
                        .optional()?
                } else {
                    None
                };
                let v = if n.asleep_s > 0 {
                    n.asleep_s
                } else {
                    n.in_bed_s
                } as f64;
                note(&mut out, "sleep", c, ex, v, &n.local_day);
            }
        }
        let inserted: u64 = out.per_kind.values().map(|t| t.inserted).sum();
        if inserted == 0 {
            // Nothing new: roll back so no empty batch is recorded.
            drop(tx);
            return Ok(out);
        }
        out.batch_id = Some(batch_id as u32);
        let c = counts(&out);
        tx.execute(
            "UPDATE import_batch SET counts = ?1 WHERE id = ?2",
            params![c, batch_id],
        )?;
        tx.commit()?;
        Ok(out)
    }

    pub fn list_import_batches(&self) -> Result<Vec<BatchRow>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT b.id, b.adapter_id, b.file_name, b.file_sha256, b.file_bytes, b.source_name, b.consent, b.counts,
                    b.imported_at, b.first_at, b.last_at, b.deleted_at,
                    (SELECT COUNT(*) FROM imported_sample s WHERE s.batch_id = b.id)
                  + (SELECT COUNT(*) FROM imported_daily d WHERE d.batch_id = b.id)
                  + (SELECT COUNT(*) FROM imported_activity a WHERE a.batch_id = b.id)
                  + (SELECT COUNT(*) FROM imported_sleep l WHERE l.batch_id = b.id)
             FROM import_batch b ORDER BY b.id DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(BatchRow {
                    id: r.get(0)?,
                    adapter_id: r.get(1)?,
                    file_name: r.get(2)?,
                    file_sha256: r.get(3)?,
                    file_bytes: r.get::<_, i64>(4)? as u64,
                    source_name: r.get(5)?,
                    consent_json: r.get(6)?,
                    counts_json: r.get(7)?,
                    imported_at: r.get(8)?,
                    first_at: r.get(9)?,
                    last_at: r.get(10)?,
                    deleted_at: r.get(11)?,
                    live_rows: r.get::<_, i64>(12)? as u64,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Deletes every row of a batch and marks the batch as deleted. Returns false when the
    /// batch does not exist or was already deleted.
    pub fn delete_import_batch(&self, id: u32, now: &str) -> Result<bool> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let live: Option<Option<String>> = tx
            .query_row(
                "SELECT deleted_at FROM import_batch WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        if !matches!(live, Some(None)) {
            return Ok(false);
        }
        tx.execute("UPDATE import_batch SET deleting = 1 WHERE id = ?1", [id])?;
        for t in [
            "imported_sample",
            "imported_daily",
            "imported_activity",
            "imported_sleep",
        ] {
            tx.execute(&format!("DELETE FROM {t} WHERE batch_id = ?1"), [id])?;
        }
        tx.execute(
            "UPDATE import_batch SET deleted_at = ?2, deleting = 0 WHERE id = ?1",
            params![id, now],
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// Latest sparse samples of a kind (newest first), at most `limit`.
    pub fn imported_samples(&self, kind: &str, limit: u32) -> Result<Vec<SampleRow>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT batch_id, kind, start_at, local_day, value_si, raw_value, raw_unit, source_name, hrv_method
             FROM imported_sample WHERE kind = ?1 ORDER BY start_at DESC, id DESC LIMIT ?2",
        )?;
        let rows = stmt
            .query_map(params![kind, limit], |r| {
                Ok(SampleRow {
                    batch_id: r.get(0)?,
                    kind: r.get(1)?,
                    start_at: r.get(2)?,
                    local_day: r.get(3)?,
                    value_si: r.get(4)?,
                    raw_value: r.get(5)?,
                    raw_unit: r.get(6)?,
                    source_name: r.get(7)?,
                    hrv_method: r.get(8)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn imported_daily(&self, kind: &str, limit: u32) -> Result<Vec<DailyRow>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT batch_id, kind, local_day, source_name, value_si, min_si, max_si, sample_count, raw_unit
             FROM imported_daily WHERE kind = ?1 ORDER BY local_day DESC, id DESC LIMIT ?2",
        )?;
        let rows = stmt
            .query_map(params![kind, limit], |r| {
                Ok(DailyRow {
                    batch_id: r.get(0)?,
                    kind: r.get(1)?,
                    local_day: r.get(2)?,
                    source_name: r.get(3)?,
                    value_si: r.get(4)?,
                    min_si: r.get(5)?,
                    max_si: r.get(6)?,
                    sample_count: r.get::<_, i64>(7)? as u64,
                    raw_unit: r.get(8)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Latest nights (newest first), at most `limit`.
    pub fn imported_sleep(&self, limit: u32) -> Result<Vec<SleepRow>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT batch_id, local_day, source_name, in_bed_s, asleep_s, core_s, deep_s, rem_s, unspecified_s, awake_s, sessions
             FROM imported_sleep ORDER BY local_day DESC, id DESC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map([limit], |r| {
                Ok(SleepRow {
                    batch_id: r.get(0)?,
                    local_day: r.get(1)?,
                    source_name: r.get(2)?,
                    in_bed_s: r.get(3)?,
                    asleep_s: r.get(4)?,
                    core_s: r.get(5)?,
                    deep_s: r.get(6)?,
                    rem_s: r.get(7)?,
                    unspecified_s: r.get(8)?,
                    awake_s: r.get(9)?,
                    sessions: r.get(10)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn imported_activities(&self, limit: u32) -> Result<Vec<ActivityRow>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {ACTIVITY_COLS} FROM imported_activity ORDER BY start_at DESC, id DESC LIMIT ?1"
        ))?;
        let rows = stmt
            .query_map([limit], activity_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn count_imported_rows(&self) -> Result<u64> {
        let conn = self.conn();
        let n: i64 = conn.query_row(
            "SELECT (SELECT COUNT(*) FROM imported_sample) + (SELECT COUNT(*) FROM imported_daily) + (SELECT COUNT(*) FROM imported_activity) + (SELECT COUNT(*) FROM imported_sleep)",
            [],
            |r| r.get(0),
        )?;
        Ok(n as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn batch() -> NewBatch {
        NewBatch {
            adapter_id: "csv".into(),
            file_name: "peso.csv".into(),
            file_sha256: "a".repeat(64),
            file_bytes: 10,
            source_name: "Báscula".into(),
            consent_json: "[\"body_mass\"]".into(),
            mapping_json: None,
            imported_at: "2026-12-10T10:00:00Z".into(),
            first_at: None,
            last_at: None,
        }
    }

    fn key(n: u32) -> String {
        format!("{n:064}")
    }

    fn sample(n: u32, v: f64) -> NewSample {
        NewSample {
            kind: "body_mass".into(),
            start_at: format!("2026-03-{n:02}T07:00:00Z"),
            end_at: None,
            local_day: format!("2026-03-{n:02}"),
            value_si: v,
            raw_value: v.to_string(),
            raw_unit: "kg".into(),
            source_name: "Báscula".into(),
            hrv_method: None,
            natural_key: key(n),
        }
    }

    fn daily(n: u32) -> NewDaily {
        NewDaily {
            kind: "steps".into(),
            local_day: "2026-03-01".into(),
            source_name: "iPhone".into(),
            value_si: 1000.0,
            min_si: None,
            max_si: None,
            sample_count: 10,
            raw_unit: "count".into(),
            natural_key: key(100 + n),
        }
    }

    fn counts(_: &CommitOutcome) -> String {
        "{}".into()
    }

    #[test]
    fn commit_stores_rows_with_provenance() {
        let db = Db::open_in_memory().unwrap();
        let out = db
            .commit_import(
                &batch(),
                &[sample(1, 80.0), sample(2, 81.0)],
                &[daily(1)],
                &[],
                &counts,
            )
            .unwrap();
        assert_eq!(out.batch_id, Some(1));
        assert_eq!(out.per_kind["body_mass"].inserted, 2);
        let b = &db.list_import_batches().unwrap()[0];
        assert_eq!(
            (b.file_name.as_str(), b.live_rows, b.deleted_at.clone()),
            ("peso.csv", 3, None)
        );
        let s = db.imported_samples("body_mass", 10).unwrap();
        assert_eq!((s[0].value_si, s[0].raw_unit.as_str()), (81.0, "kg"));
    }

    #[test]
    fn same_file_twice_is_all_duplicates_and_records_no_batch() {
        let db = Db::open_in_memory().unwrap();
        db.commit_import(&batch(), &[sample(1, 80.0)], &[], &[], &counts)
            .unwrap();
        let out = db
            .commit_import(&batch(), &[sample(1, 80.0)], &[], &[], &counts)
            .unwrap();
        assert_eq!(out.batch_id, None);
        assert_eq!(
            out.per_kind["body_mass"],
            KindTally {
                inserted: 0,
                exact: 1,
                conflicts: 0
            }
        );
        assert_eq!(db.list_import_batches().unwrap().len(), 1);
        assert_eq!(db.count_imported_rows().unwrap(), 1);
    }

    #[test]
    fn different_value_for_same_key_is_a_conflict_and_keeps_the_original() {
        let db = Db::open_in_memory().unwrap();
        db.commit_import(&batch(), &[sample(1, 80.0)], &[], &[], &counts)
            .unwrap();
        let out = db
            .commit_import(
                &batch(),
                &[sample(1, 85.0), sample(2, 82.0)],
                &[],
                &[],
                &counts,
            )
            .unwrap();
        assert_eq!(
            out.per_kind["body_mass"],
            KindTally {
                inserted: 1,
                exact: 0,
                conflicts: 1
            }
        );
        assert_eq!(
            (out.conflicts[0].existing, out.conflicts[0].incoming),
            (80.0, 85.0)
        );
        let kept: Vec<f64> = db
            .imported_samples("body_mass", 10)
            .unwrap()
            .iter()
            .map(|s| s.value_si)
            .collect();
        assert_eq!(kept, vec![82.0, 80.0]);
    }

    #[test]
    fn rows_cannot_be_updated_or_deleted_directly() {
        let db = Db::open_in_memory().unwrap();
        db.commit_import(&batch(), &[sample(1, 80.0)], &[daily(1)], &[], &counts)
            .unwrap();
        assert!(db
            .execute_raw("UPDATE imported_sample SET value_si = 1")
            .is_err());
        assert!(db.execute_raw("DELETE FROM imported_sample").is_err());
        assert!(db
            .execute_raw("UPDATE imported_daily SET value_si = 1")
            .is_err());
        assert!(db.execute_raw("DELETE FROM imported_daily").is_err());
        assert!(db.execute_raw("DELETE FROM import_batch").is_err());
        assert!(db
            .execute_raw("UPDATE import_batch SET file_sha256 = 'x'")
            .is_err());
        assert!(
            db.execute_raw("UPDATE import_batch SET deleting = 1")
                .is_ok(),
            "flag is the batch's own"
        );
        // Even with the flag set from outside the delete transaction, only a deleting
        // batch's rows can go: here it is set, so this shows why the flag is reset in the
        // same transaction that sets it.
        db.execute_raw("UPDATE import_batch SET deleting = 0")
            .unwrap();
        assert_eq!(db.count_imported_rows().unwrap(), 2);
    }

    #[test]
    fn deleting_a_batch_removes_rows_keeps_the_record_and_allows_reimport() {
        let db = Db::open_in_memory().unwrap();
        db.commit_import(&batch(), &[sample(1, 80.0)], &[daily(1)], &[], &counts)
            .unwrap();
        db.commit_import(&batch(), &[sample(2, 81.0)], &[], &[], &counts)
            .unwrap();
        assert!(db.delete_import_batch(1, "2026-12-11T00:00:00Z").unwrap());
        assert!(!db.delete_import_batch(1, "x").unwrap(), "already deleted");
        assert!(!db.delete_import_batch(99, "x").unwrap());
        let batches = db.list_import_batches().unwrap();
        let b1 = batches.iter().find(|b| b.id == 1).unwrap();
        assert_eq!(
            (b1.live_rows, b1.deleted_at.as_deref()),
            (0, Some("2026-12-11T00:00:00Z"))
        );
        assert_eq!(batches.iter().find(|b| b.id == 2).unwrap().live_rows, 1);
        let out = db
            .commit_import(&batch(), &[sample(1, 80.0)], &[], &[], &counts)
            .unwrap();
        assert_eq!(out.per_kind["body_mass"].inserted, 1);
    }

    #[test]
    fn a_failing_insert_leaves_nothing_behind() {
        let db = Db::open_in_memory().unwrap();
        let mut bad = sample(2, 81.0);
        bad.kind = "not_a_kind".into();
        let r = db.commit_import(&batch(), &[sample(1, 80.0), bad], &[], &[], &counts);
        assert!(r.is_err());
        assert_eq!(db.count_imported_rows().unwrap(), 0);
        assert!(db.list_import_batches().unwrap().is_empty());
    }

    #[test]
    fn hrv_needs_its_method() {
        let db = Db::open_in_memory().unwrap();
        let mut s = sample(1, 45.0);
        s.kind = "hrv".into();
        assert!(db
            .commit_import(&batch(), &[s.clone()], &[], &[], &counts)
            .is_err());
        s.hrv_method = Some("rmssd".into());
        assert!(db.commit_import(&batch(), &[s], &[], &[], &counts).is_ok());
    }

    #[test]
    fn lookup_and_activities_between() {
        let db = Db::open_in_memory().unwrap();
        let act = NewActivity {
            sport: "running".into(),
            start_at: "2026-03-01T06:00:00Z".into(),
            local_day: "2026-03-01".into(),
            duration_s: 1800.0,
            distance_m: Some(5000.0),
            energy_kj: None,
            avg_hr: Some(150.0),
            max_hr: None,
            ascent_m: None,
            source_name: "Garmin".into(),
            origin_note: None,
            natural_key: key(500),
        };
        db.commit_import(&batch(), &[sample(1, 80.0)], &[], &[act], &counts)
            .unwrap();
        let found = db
            .existing_import_values(&[key(1), key(500), key(7)])
            .unwrap();
        assert_eq!(
            (
                found[&key(1)],
                found[&key(500)],
                found.contains_key(&key(7))
            ),
            (80.0, 1800.0, false)
        );
        let near = db
            .imported_activities_between("2026-03-01T05:58:00Z", "2026-03-01T06:02:00Z")
            .unwrap();
        assert_eq!(near.len(), 1);
        assert!(db
            .imported_activities_between("2026-03-02T00:00:00Z", "2026-03-03T00:00:00Z")
            .unwrap()
            .is_empty());
    }

    fn night(day: &str, asleep: i64) -> NewSleep {
        NewSleep {
            local_day: day.into(),
            source_name: "Watch".into(),
            in_bed_s: asleep + 1800,
            asleep_s: asleep,
            core_s: asleep / 2,
            deep_s: asleep / 4,
            rem_s: asleep / 4,
            unspecified_s: 0,
            awake_s: 600,
            sessions: 1,
            natural_key: format!("{:0>64}", day.replace('-', "")),
        }
    }

    #[test]
    fn sleep_is_stored_deduplicated_and_deleted_with_its_batch() {
        let db = Db::open_in_memory().unwrap();
        let nights = [night("2026-03-01", 25_200), night("2026-03-02", 27_000)];
        let out = db
            .commit_import_with_sleep(&batch(), &[], &[], &[], &nights, &counts)
            .unwrap();
        assert_eq!(out.per_kind["sleep"].inserted, 2);
        assert_eq!(db.imported_sleep(10).unwrap().len(), 2);
        assert_eq!(db.count_imported_rows().unwrap(), 2);
        assert_eq!(db.list_import_batches().unwrap()[0].live_rows, 2);

        // Same nights again: exact duplicates, no new batch.
        let again = db
            .commit_import_with_sleep(&batch(), &[], &[], &[], &nights, &counts)
            .unwrap();
        assert_eq!(again.batch_id, None);
        assert_eq!(again.per_kind["sleep"].exact, 2);

        // Same night with another value: conflict, original kept.
        let mut other = night("2026-03-01", 20_000);
        other.natural_key = nights[0].natural_key.clone();
        let c = db
            .commit_import_with_sleep(&batch(), &[], &[], &[], &[other], &counts)
            .unwrap();
        assert_eq!(c.per_kind["sleep"].conflicts, 1);
        let keys: Vec<String> = nights.iter().map(|n| n.natural_key.clone()).collect();
        assert_eq!(
            db.existing_import_values(&keys).unwrap()[&keys[0]],
            25_200.0
        );

        // Rows are immutable and only go with their batch.
        assert!(db
            .execute_raw("UPDATE imported_sleep SET asleep_s = 1")
            .is_err());
        assert!(db.execute_raw("DELETE FROM imported_sleep").is_err());
        let id = db.list_import_batches().unwrap()[0].id;
        assert!(db.delete_import_batch(id, "t").unwrap());
        assert_eq!(db.imported_sleep(10).unwrap().len(), 0);
        assert_eq!(db.list_import_batches().unwrap()[0].live_rows, 0);
    }
}
