//! Minimal migration runner on `PRAGMA user_version`. Each migration runs once, in
//! order, inside its own transaction. A database newer than this binary is left
//! untouched.

use rusqlite::{Connection, OptionalExtension};

use crate::{Result, StorageError};

/// Append-only. Never edit a published migration: add a new one.
pub const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_initial.sql"),
    include_str!("../migrations/0002_exercises.sql"),
    include_str!("../migrations/0003_training_plan.sql"),
    include_str!("../migrations/0004_workout_log.sql"),
    include_str!("../migrations/0005_assessment.sql"),
    include_str!("../migrations/0006_metric_targets.sql"),
    include_str!("../migrations/0007_goals.sql"),
    include_str!("../migrations/0008_reports.sql"),
    include_str!("../migrations/0009_recommendations.sql"),
    include_str!("../migrations/0010_imports.sql"),
    include_str!("../migrations/0011_imported_sleep.sql"),
    include_str!("../migrations/0012_editable_workouts.sql"),
    include_str!("../migrations/0013_goal_plans.sql"),
    include_str!("../migrations/0014_app_preferences.sql"),
    include_str!("../migrations/0015_typical_week.sql"),
    include_str!("../migrations/0016_exercise_marks.sql"),
    include_str!("../migrations/0017_week_planner.sql"),
    include_str!("../migrations/0018_calendar_sync.sql"),
    include_str!("../migrations/0019_padel_matches.sql"),
];

pub const CURRENT_SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

pub(crate) fn user_version(conn: &Connection) -> Result<u32> {
    Ok(conn.pragma_query_value(None, "user_version", |r| r.get(0))?)
}

pub(crate) fn migrate(conn: &mut Connection) -> Result<()> {
    let found = user_version(conn)?;
    if found > CURRENT_SCHEMA_VERSION {
        return Err(StorageError::FutureSchema {
            found,
            supported: CURRENT_SCHEMA_VERSION,
        });
    }
    migrate_to(conn, CURRENT_SCHEMA_VERSION)
}

/// Applies the ones missing up to `last`, included.
pub(crate) fn migrate_to(conn: &mut Connection, last: u32) -> Result<()> {
    let found = user_version(conn)?;
    if found >= last {
        return Ok(());
    }
    // Table rebuilds (SQLite cannot alter a CHECK) need foreign keys off, and the
    // pragma only works outside a transaction. They are checked before restoring.
    let fk_was_on: bool = conn.pragma_query_value(None, "foreign_keys", |r| r.get(0))?;
    conn.pragma_update(None, "foreign_keys", false)?;
    let result = (|| -> Result<()> {
        for (index, sql) in MIGRATIONS
            .iter()
            .enumerate()
            .take(last as usize)
            .skip(found as usize)
        {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            let broken: Option<String> = tx
                .query_row("PRAGMA foreign_key_check", [], |r| r.get(0))
                .optional()?;
            if let Some(table) = broken {
                return Err(StorageError::Corrupt(format!(
                    "migration {} left a broken foreign key in {table}",
                    index + 1
                )));
            }
            tx.pragma_update(None, "user_version", index as u32 + 1)?;
            tx.commit()?;
        }
        Ok(())
    })();
    let restored = conn.pragma_update(None, "foreign_keys", fk_was_on);
    result?;
    Ok(restored?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Db;

    fn table_count(conn: &Connection) -> u32 {
        conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name LIKE 'user_%'",
            [],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn first_start_creates_schema() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(table_count(&db.conn()), 6);
    }

    #[test]
    fn reopening_does_not_reapply_and_keeps_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.sqlite3");
        {
            let db = Db::open(&path).unwrap();
            db.execute_raw("INSERT INTO user_equipment VALUES ('dumbbell')")
                .unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        let n: u32 = db
            .conn()
            .query_row("SELECT count(*) FROM user_equipment", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn future_schema_is_refused_and_left_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("future.sqlite3");
        {
            let conn = Connection::open(&path).unwrap();
            conn.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION + 1)
                .unwrap();
        }
        match Db::open(&path) {
            Err(StorageError::FutureSchema { found, supported }) => {
                assert_eq!(found, CURRENT_SCHEMA_VERSION + 1);
                assert_eq!(supported, CURRENT_SCHEMA_VERSION);
            }
            other => panic!("expected FutureSchema, got {:?}", other.map(|_| ())),
        }
        let conn = Connection::open(&path).unwrap();
        assert_eq!(table_count(&conn), 0);
        assert_eq!(user_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION + 1);
    }

    #[test]
    fn schema_enforces_single_primary_goal() {
        let db = Db::open_in_memory().unwrap();
        db.execute_raw("INSERT INTO user_goal VALUES ('strength', 1)")
            .unwrap();
        assert!(db
            .execute_raw("INSERT INTO user_goal VALUES ('mobility', 1)")
            .is_err());
    }

    #[test]
    fn upgrade_from_version_1_keeps_existing_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v1.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            tx.execute_batch(MIGRATIONS[0]).unwrap();
            tx.pragma_update(None, "user_version", 1).unwrap();
            tx.execute(
                "INSERT INTO user_muscle_selection VALUES ('quadriceps', 't0')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(
            db.get_muscle_selection().unwrap(),
            vec!["quadriceps".to_string()]
        );
        db.execute_raw("INSERT INTO exercise_favorite VALUES ('pull-up', 't1')")
            .unwrap();
    }

    #[test]
    fn schema_enforces_one_active_reference_per_muscle() {
        let db = Db::open_in_memory().unwrap();
        db.execute_raw(
            "INSERT INTO user_exercise_selection (muscle_id, exercise_id, role, started_at) VALUES ('quadriceps', 'leg-press', 'reference', 't')",
        )
        .unwrap();
        assert!(db
            .execute_raw(
                "INSERT INTO user_exercise_selection (muscle_id, exercise_id, role, started_at) VALUES ('quadriceps', 'goblet-squat', 'reference', 't')",
            )
            .is_err());
        assert!(db
            .execute_raw("INSERT INTO custom_exercise VALUES ('x', 'n', 'squat', 'beginner', 'compound', NULL, NULL, 't', 't', NULL)")
            .is_err());
    }

    #[test]
    fn upgrade_from_version_2_keeps_selection_and_adds_plan_tables() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v2.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            tx.execute_batch(MIGRATIONS[0]).unwrap();
            tx.execute_batch(MIGRATIONS[1]).unwrap();
            tx.pragma_update(None, "user_version", 2).unwrap();
            tx.execute(
                "INSERT INTO user_exercise_selection (muscle_id, exercise_id, role, started_at) VALUES ('quadriceps', 'leg-press', 'reference', 't')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(db.get_active_exercise_selection().unwrap().len(), 1);
        assert_eq!(db.indirect_factor().unwrap(), 0.5);
        assert!(db.weekly_pattern().unwrap().is_empty());
        // Strength entries need a routine; other kinds must not have one.
        assert!(db
            .execute_raw("INSERT INTO calendar_entry (date, kind, title, status, from_pattern, moved_manually, created_at, updated_at) VALUES ('2026-12-07', 'strength', 'x', 'pending', 0, 0, 't', 't')")
            .is_err());
        assert!(db
            .execute_raw("INSERT INTO calendar_entry (date, kind, title, status, from_pattern, moved_manually, created_at, updated_at) VALUES ('07/12/2026', 'sport', 'x', 'pending', 0, 0, 't', 't')")
            .is_err());
    }

    #[test]
    fn upgrade_from_version_3_keeps_plan_and_adds_workout_log() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v3.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &MIGRATIONS[..3] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 3).unwrap();
            tx.execute(
                "INSERT INTO calendar_entry (date, kind, title, status, from_pattern, moved_manually, created_at, updated_at)
                 VALUES ('2026-12-08', 'sport', 'Pádel', 'pending', 0, 0, 't', 't')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(
            db.weight_unit().unwrap(),
            body_os_domain::units::WeightUnit::Kg
        );
        assert!(db.active_workout().unwrap().is_none());
        let n: u32 = db
            .conn()
            .query_row("SELECT count(*) FROM calendar_entry", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        // Schema checks: rpe in 0.5 steps, a single open session.
        db.execute_raw("INSERT INTO workout_session (title, status, started_at) VALUES ('x', 'in-progress', 't')")
            .unwrap();
        assert!(db
            .execute_raw("INSERT INTO workout_session (title, status, started_at) VALUES ('y', 'in-progress', 't')")
            .is_err());
        db.execute_raw("INSERT INTO workout_exercise (session_id, position, exercise_id, exercise_name, origin, status, sets_planned, rest_s) VALUES (1, 0, 'a', 'a', 'planned', 'pending', 3, 90)")
            .unwrap();
        assert!(db
            .execute_raw("INSERT INTO workout_set (workout_exercise_id, set_index, is_warmup, rpe) VALUES (1, 0, 0, 8.3)")
            .is_err());
        db.execute_raw("INSERT INTO workout_set (workout_exercise_id, set_index, is_warmup, rpe) VALUES (1, 0, 0, 8.5)")
            .unwrap();
    }

    #[test]
    fn upgrade_from_version_5_keeps_results_and_adds_targets() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v5.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &MIGRATIONS[..5] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 5).unwrap();
            tx.execute(
                "INSERT INTO calendar_entry (date, kind, title, status, from_pattern, moved_manually, created_at, updated_at)
                 VALUES ('2026-12-08', 'sport', 'Pádel', 'pending', 0, 0, 't', 't')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        let n: u32 = db
            .conn()
            .query_row("SELECT count(*) FROM calendar_entry", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        assert!(db.active_targets().unwrap().is_empty());
        db.execute_raw("INSERT INTO metric_target (target_kind, ref_id, value_si, created_at) VALUES ('assessment', 'body-mass', 72, 't')")
            .unwrap();
        // One active target per destination; archived ones do not count.
        assert!(db
            .execute_raw("INSERT INTO metric_target (target_kind, ref_id, value_si, created_at) VALUES ('assessment', 'body-mass', 73, 't')")
            .is_err());
        db.execute_raw("UPDATE metric_target SET archived_at = 't2'")
            .unwrap();
        db.execute_raw("INSERT INTO metric_target (target_kind, ref_id, value_si, created_at) VALUES ('assessment', 'body-mass', 73, 't')")
            .unwrap();
        assert!(db
            .execute_raw("INSERT INTO metric_target (target_kind, ref_id, value_si, created_at) VALUES ('other', 'x', 1, 't')")
            .is_err());
    }

    #[test]
    fn upgrade_from_version_9_keeps_data_and_adds_imports() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v9.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &MIGRATIONS[..9] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 9).unwrap();
            tx.execute("INSERT INTO report (kind, period, generated_at, format_version, metric_version, snapshot_json) VALUES ('monthly', '2026-11', 't', 1, 1, '{}')", []).unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(db.list_reports().unwrap().len(), 1);
        assert_eq!(db.count_imported_rows().unwrap(), 0);
        assert!(db.list_import_batches().unwrap().is_empty());
    }

    #[test]
    fn upgrade_from_version_8_keeps_reports_and_adds_recommendations() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v8.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &MIGRATIONS[..8] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 8).unwrap();
            tx.execute("INSERT INTO report (kind, period, generated_at, format_version, metric_version, snapshot_json) VALUES ('monthly', '2026-11', 't', 1, 1, '{}')", []).unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(db.list_reports().unwrap().len(), 1);
        assert_eq!(
            db.recommendation_settings().unwrap(),
            body_os_domain::recommend::RecommendationSettings::default()
        );
        assert!(db.volume_targets().unwrap().is_empty());
        assert_eq!(db.count_recommendation_decisions().unwrap(), 0);
    }

    #[test]
    fn upgrade_from_version_7_keeps_goals_and_adds_reports() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v7.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &MIGRATIONS[..7] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 7).unwrap();
            tx.execute(
                "INSERT INTO goal (kind, title, category, priority, status, created_at) VALUES ('skill', 'x', 'calisthenics', 'low', 'active', 't')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(db.list_goals().unwrap().len(), 1);
        assert!(db.list_reports().unwrap().is_empty());
        db.execute_raw("INSERT INTO report (kind, period, generated_at, format_version, metric_version, snapshot_json) VALUES ('monthly', '2026-11', 't', 1, 1, '{}')")
            .unwrap();
        assert!(db
            .execute_raw("UPDATE report SET period = '2026-10'")
            .is_err());
    }

    #[test]
    fn upgrade_from_version_6_keeps_targets_and_adds_goals() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v6.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &MIGRATIONS[..6] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 6).unwrap();
            tx.execute(
                "INSERT INTO metric_target (target_kind, ref_id, value_si, created_at) VALUES ('assessment', 'sprint-10m', 1.8, 't')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(db.active_targets().unwrap().len(), 1);
        assert!(db.list_goals().unwrap().is_empty());
        // Schema checks: completed needs its date, media names have a fixed length.
        assert!(db
            .execute_raw("INSERT INTO goal (kind, title, category, priority, status, created_at) VALUES ('skill', 'x', 'calisthenics', 'low', 'completed', 't')")
            .is_err());
        db.execute_raw("INSERT INTO goal (kind, title, category, priority, status, created_at) VALUES ('skill', 'x', 'calisthenics', 'low', 'active', 't')")
            .unwrap();
        db.execute_raw("INSERT INTO goal_attempt (goal_id, performed_at, performed_on, success, practice, created_at) VALUES (1, '2026-12-10T10:00:00Z', '2026-12-10', 1, 0, 't')")
            .unwrap();
        assert!(db
            .execute_raw("INSERT INTO goal_media (attempt_id, kind, mime, file_name, size_bytes, created_at) VALUES (1, 'photo', 'image/jpeg', '../../etc/passwd', 1, 't')")
            .is_err());
        assert!(db
            .execute_raw("INSERT INTO goal_media (attempt_id, kind, mime, file_name, size_bytes, created_at) VALUES (1, 'photo', 'application/x-sh', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.jpg', 1, 't')")
            .is_err());
    }

    #[test]
    fn upgrade_from_version_12_keeps_goals_and_adds_plans() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v12.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &MIGRATIONS[..12] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 12).unwrap();
            tx.execute(
                "INSERT INTO goal (kind, title, category, skill_id, start_si, priority, status, created_at) VALUES ('skill', 'x', 'calisthenics', 'l-sit', 0, 'low', 'active', 't')",
                [],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO goal_stage (goal_id, position, name) VALUES (1, 1, 'Tuck L-sit')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(db.goal_stages(1).unwrap().len(), 1);
        assert!(db.goal_plan_items(1).unwrap().is_empty());
        assert_eq!(db.unseeded_goals().unwrap(), vec![1]);
    }

    #[test]
    fn upgrade_from_version_10_keeps_batches_and_adds_sleep() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v10.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            conn.pragma_update(None, "foreign_keys", true).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &MIGRATIONS[..10] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 10).unwrap();
            tx.execute("INSERT INTO import_batch (adapter_id, file_name, file_sha256, file_bytes, source_name, consent, counts, imported_at) VALUES ('csv', 'a.csv', ?1, 10, 'Scale', '[\"body_mass\"]', '{}', 't')", ["a".repeat(64)]).unwrap();
            tx.execute("INSERT INTO imported_sample (batch_id, kind, start_at, local_day, value_si, raw_value, raw_unit, source_name, natural_key) VALUES (1, 'body_mass', 't', '2026-01-01', 80, '80', 'kg', 'Scale', ?1)", ["b".repeat(64)]).unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        let batches = db.list_import_batches().unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].live_rows, 1);
        assert_eq!(db.count_imported_rows().unwrap(), 1);
        // The batch is still protected and the new adapter id is accepted.
        assert!(db
            .execute_raw("DELETE FROM import_batch WHERE id = 1")
            .is_err());
        assert!(db
            .execute_raw("DELETE FROM imported_sample WHERE batch_id = 1")
            .is_err());
        let ok = format!("INSERT INTO import_batch (adapter_id, file_name, file_sha256, file_bytes, source_name, consent, counts, imported_at) VALUES ('apple_health_export', 'e.zip', '{}', 1, 'Health', '[]', '{{}}', 't')", "c".repeat(64));
        db.execute_raw(&ok).unwrap();
        assert!(db
            .execute_raw("INSERT INTO import_batch (adapter_id, file_name, file_sha256, file_bytes, source_name, consent, counts, imported_at) VALUES ('other', 'e.zip', 'x', 1, 'Health', '[]', '{}', 't')")
            .is_err());
    }

    #[test]
    fn upgrade_from_version_11_keeps_records_editable_only_when_unlocked() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v11.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &MIGRATIONS[..11] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 11).unwrap();
            tx.execute_batch(
                "INSERT INTO workout_session (id, title, status, started_at) VALUES (1, 'A', 'in-progress', '2026-12-07T10:00:00Z');
                 INSERT INTO workout_exercise (id, session_id, position, exercise_id, exercise_name, origin, status, sets_planned, rest_s) VALUES (1, 1, 0, 'pull-up', 'x', 'planned', 'done', 1, 90);
                 INSERT INTO workout_set (id, workout_exercise_id, set_index, is_warmup, reps, completed_at) VALUES (1, 1, 0, 0, 8, '2026-12-07T10:10:00Z');
                 UPDATE workout_session SET status = 'completed', ended_at = '2026-12-07T11:00:00Z' WHERE id = 1;",
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        let s = db.workout(1).unwrap().unwrap();
        assert_eq!(s.edited_at, None);
        assert_eq!(s.exercises[0].sets[0].values.reps, Some(8));
        assert!(db
            .execute_raw("UPDATE workout_set SET reps = 9 WHERE id = 1")
            .is_err());
        assert!(db
            .execute_raw("DELETE FROM workout_session WHERE id = 1")
            .is_err());
        db.execute_raw(
            "BEGIN; INSERT INTO workout_record_unlock VALUES (1);
             UPDATE workout_set SET reps = 9 WHERE id = 1;
             DELETE FROM workout_record_unlock; COMMIT;",
        )
        .unwrap();
        assert_eq!(
            db.workout(1).unwrap().unwrap().exercises[0].sets[0]
                .values
                .reps,
            Some(9)
        );
    }

    #[test]
    fn upgrade_from_version_14_keeps_the_calendar() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v14.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &MIGRATIONS[..14] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 14).unwrap();
            tx.execute_batch(
                "INSERT INTO weekly_pattern (weekday, position, kind, title, duration_s) VALUES (2, 0, 'sport', 'Pádel', 5400);
                 INSERT INTO calendar_entry (id, date, kind, title, status, from_pattern, moved_manually, pattern_date, created_at, updated_at)
                   VALUES (7, '2026-12-08', 'sport', 'Pádel', 'pending', 1, 0, '2026-12-08', 't', 't');",
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(db.weekly_pattern().unwrap().len(), 1);
        assert_eq!(db.calendar_entry(7).unwrap().unwrap().title, "Pádel");
        assert!(db.entry_routines().unwrap().is_empty());
        assert!(db
            .execute_raw("INSERT INTO calendar_entry_item (entry_id, position, exercise_id, proposed, sets, reps_min, reps_max, rest_s) VALUES (99, 0, 'x', 0, 3, 8, 12, 90)")
            .is_err());
        assert!(db.delete_calendar_entry(7).unwrap());
    }

    #[test]
    fn upgrade_from_version_15_keeps_workouts_and_adds_marks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v15.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &MIGRATIONS[..15] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 15).unwrap();
            tx.execute_batch(
                "INSERT INTO metric_target (target_kind, ref_id, value_si, created_at)
                   VALUES ('exercise-e1rm', 'barbell-bench-press', 100, 't');",
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(db.active_targets().unwrap().len(), 1);
        assert!(db.marked_exercise_ids().unwrap().is_empty());
    }

    #[test]
    fn upgrade_from_version_16_keeps_the_calendar_and_adds_the_week_planner() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v16.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &MIGRATIONS[..16] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 16).unwrap();
            tx.execute(
                "INSERT INTO calendar_entry (date, kind, title, status, from_pattern, moved_manually, created_at, updated_at)
                 VALUES ('2026-12-08', 'sport', 'Pádel', 'pending', 0, 0, 't', 't')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert!(db.calendar_entry(1).unwrap().is_some());
        assert_eq!(db.plan_themes().unwrap().len(), 4);
        let n: u32 = db
            .conn()
            .query_row("SELECT count(*) FROM plan_island", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn upgrade_from_version_17_keeps_the_week_and_adds_the_calendar_sync() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v17.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for m in &MIGRATIONS[..17] {
                tx.execute_batch(m).unwrap();
            }
            tx.pragma_update(None, "user_version", 17).unwrap();
            tx.execute(
                "INSERT INTO plan_island (date, start_min, duration_min, theme_id, title, created_at, updated_at)
                 VALUES ('2026-12-29', 600, 60, 1, 'Leer', 't', 't')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(db.plan_island(1).unwrap().unwrap().title, "Leer");
        assert!(!db.calendar_sync().unwrap().connected);
        assert!(db.calendar_links().unwrap().is_empty());
    }
}
