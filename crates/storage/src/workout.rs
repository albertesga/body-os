//! Workout logging repository. Values arrive validated from the domain; the
//! schema re-checks ranges and, with triggers, refuses any write on a closed
//! session (completed or cancelled) except inside `update_workout_record` and
//! `delete_workout_record`, which unlock that one session for their transaction.

use body_os_domain::exercise::ValueRange;
use body_os_domain::units::WeightUnit;
use body_os_domain::workout::progress::ExerciseSessionData;
use body_os_domain::workout::{
    pain_note, DecisionKind, HistoryFilter, HistoryPage, PlannedPrescription, ProgressionDecision,
    ProgressionTarget, SetValues, ValidRecordEdit, WorkoutExercise, WorkoutItemOrigin,
    WorkoutItemStatus, WorkoutSession, WorkoutSet, WorkoutStatus, WorkoutSummary,
};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

use crate::{Db, Result, StorageError};

/// One exercise of a session being created or added.
#[derive(Debug, Clone, PartialEq)]
pub struct NewWorkoutExercise {
    pub exercise_id: String,
    pub exercise_name: String,
    pub origin: WorkoutItemOrigin,
    pub replaced_exercise_id: Option<String>,
    pub planned: PlannedPrescription,
    /// Draft sets, already pre-filled.
    pub sets: Vec<SetValues>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewWorkout {
    pub calendar_entry_id: Option<u32>,
    pub routine_id: Option<u32>,
    pub routine_version_id: Option<u32>,
    pub title: String,
    pub planned_duration_s: Option<u32>,
    pub started_at: String,
    pub exercises: Vec<NewWorkoutExercise>,
}

/// What closing a session does to its calendar entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAs {
    Completed,
    Cancelled,
}

fn corrupt(what: &str, raw: &str) -> StorageError {
    StorageError::Corrupt(format!("{what}: {raw}"))
}

fn reps_to_text(reps: &[u32]) -> String {
    reps.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn reps_from_text(s: &str) -> Result<Vec<u32>> {
    if s.is_empty() {
        return Ok(Vec::new());
    }
    s.split(',')
        .map(|x| x.parse().map_err(|_| corrupt("reps_target", s)))
        .collect()
}

fn range(min: Option<u32>, max: Option<u32>) -> Option<ValueRange> {
    Some(ValueRange {
        min: min?,
        max: max?,
    })
}

/// Whole seconds between two ISO 8601 instants, computed by SQLite.
const ELAPSED_S: &str =
    "max(0, CAST(round((julianday(?2) - julianday(completed_at)) * 86400) AS INTEGER))";

fn insert_set(tx: &Transaction<'_>, exercise_id: u32, index: u32, v: &SetValues) -> Result<u32> {
    tx.execute(
        "INSERT INTO workout_set (workout_exercise_id, set_index, is_warmup, load_kg, reps, duration_s, rir, rpe,
           rest_s, rest_manual, pain, note)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            exercise_id,
            index,
            v.is_warmup,
            v.load_kg,
            v.reps,
            v.duration_s,
            v.rir,
            v.rpe,
            v.rest_s,
            v.rest_s.is_some(),
            v.pain,
            v.note
        ],
    )?;
    Ok(tx.last_insert_rowid() as u32)
}

fn insert_exercise(
    tx: &Transaction<'_>,
    session_id: u32,
    position: u32,
    e: &NewWorkoutExercise,
) -> Result<u32> {
    let p = &e.planned;
    tx.execute(
        "INSERT INTO workout_exercise (session_id, position, exercise_id, exercise_name, origin, replaced_exercise_id,
           status, sets_planned, reps_min, reps_max, duration_min_s, duration_max_s, rir_target, rest_s, load_intent)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            session_id,
            position,
            e.exercise_id,
            e.exercise_name,
            e.origin.as_id(),
            e.replaced_exercise_id,
            p.sets,
            p.reps.map(|r| r.min),
            p.reps.map(|r| r.max),
            p.duration_s.map(|r| r.min),
            p.duration_s.map(|r| r.max),
            p.rir_target,
            p.rest_s,
            p.load_intent,
        ],
    )?;
    let id = tx.last_insert_rowid() as u32;
    for (i, s) in e.sets.iter().enumerate() {
        insert_set(tx, id, i as u32, s)?;
    }
    Ok(id)
}

fn read_set(r: &Row<'_>) -> rusqlite::Result<WorkoutSet> {
    Ok(WorkoutSet {
        id: r.get(0)?,
        set_index: r.get(1)?,
        values: SetValues {
            is_warmup: r.get(2)?,
            load_kg: r.get(3)?,
            reps: r.get(4)?,
            duration_s: r.get(5)?,
            rir: r.get(6)?,
            rpe: r.get(7)?,
            rest_s: r.get(8)?,
            pain: r.get(10)?,
            note: r.get(11)?,
        },
        rest_manual: r.get(9)?,
        completed_at: r.get(12)?,
    })
}

const SET_COLS: &str = "id, set_index, is_warmup, load_kg, reps, duration_s, rir, rpe, rest_s, rest_manual, pain, note, completed_at";

fn sets_of(conn: &Connection, exercise_id: u32) -> Result<Vec<WorkoutSet>> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT {SET_COLS} FROM workout_set WHERE workout_exercise_id = ?1 ORDER BY set_index, id"
    ))?;
    let rows = stmt
        .query_map([exercise_id], read_set)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

fn decision_of(conn: &Connection, exercise_id: u32) -> Result<Option<ProgressionDecision>> {
    let row: Option<(String, Option<f64>, String, String)> = conn
        .query_row(
            "SELECT decision, load_kg, reps_target, decided_at FROM progression_decision WHERE workout_exercise_id = ?1",
            [exercise_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    row.map(|(d, load_kg, reps, decided_at)| {
        Ok(ProgressionDecision {
            decision: DecisionKind::from_id(&d).ok_or_else(|| corrupt("decision", &d))?,
            load_kg,
            reps_target: reps_from_text(&reps)?,
            decided_at,
        })
    })
    .transpose()
}

#[allow(clippy::type_complexity)]
fn read_exercise_row(r: &Row<'_>) -> rusqlite::Result<(WorkoutExercise, String, String)> {
    Ok((
        WorkoutExercise {
            id: r.get(0)?,
            position: r.get(1)?,
            exercise_id: r.get(2)?,
            exercise_name: r.get(3)?,
            origin: WorkoutItemOrigin::Planned,
            replaced_exercise_id: r.get(5)?,
            status: WorkoutItemStatus::Pending,
            planned: PlannedPrescription {
                sets: r.get(7)?,
                reps: range(r.get(8)?, r.get(9)?),
                duration_s: range(r.get(10)?, r.get(11)?),
                rir_target: r.get(12)?,
                rest_s: r.get(13)?,
                load_intent: r.get(14)?,
            },
            sets: Vec::new(),
            decision: None,
        },
        r.get(4)?,
        r.get(6)?,
    ))
}

fn exercises_of(conn: &Connection, session_id: u32) -> Result<Vec<WorkoutExercise>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, position, exercise_id, exercise_name, origin, replaced_exercise_id, status, sets_planned,
           reps_min, reps_max, duration_min_s, duration_max_s, rir_target, rest_s, load_intent
         FROM workout_exercise WHERE session_id = ?1 ORDER BY position, id",
    )?;
    let rows = stmt
        .query_map([session_id], read_exercise_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(mut e, origin, status)| {
            e.origin =
                WorkoutItemOrigin::from_id(&origin).ok_or_else(|| corrupt("origin", &origin))?;
            e.status =
                WorkoutItemStatus::from_id(&status).ok_or_else(|| corrupt("status", &status))?;
            e.sets = sets_of(conn, e.id)?;
            e.decision = decision_of(conn, e.id)?;
            Ok(e)
        })
        .collect()
}

const SESSION_COLS: &str = "s.id, s.calendar_entry_id, s.routine_id, s.routine_version_id, v.version, s.title,
    s.planned_duration_s, s.status, s.started_at, s.ended_at, s.duration_s, s.note, s.rest_timer_set_id, s.rest_adjust_s, s.edited_at";

fn read_session(conn: &Connection, id: u32) -> Result<Option<WorkoutSession>> {
    let row = conn
        .query_row(
            &format!(
                "SELECT {SESSION_COLS} FROM workout_session s LEFT JOIN routine_version v ON v.id = s.routine_version_id
                 WHERE s.id = ?1"
            ),
            [id],
            |r| {
                Ok((
                    WorkoutSession {
                        id: r.get(0)?,
                        calendar_entry_id: r.get(1)?,
                        routine_id: r.get(2)?,
                        routine_version_id: r.get(3)?,
                        routine_version: r.get(4)?,
                        title: r.get(5)?,
                        planned_duration_s: r.get(6)?,
                        status: WorkoutStatus::InProgress,
                        started_at: r.get(8)?,
                        ended_at: r.get(9)?,
                        duration_s: r.get(10)?,
                        note: r.get(11)?,
                        rest_timer_set_id: r.get(12)?,
                        rest_adjust_s: r.get(13)?,
                        edited_at: r.get(14)?,
                        exercises: Vec::new(),
                    },
                    r.get::<_, String>(7)?,
                ))
            },
        )
        .optional()?;
    let Some((mut s, status)) = row else {
        return Ok(None);
    };
    s.status = WorkoutStatus::from_id(&status).ok_or_else(|| corrupt("status", &status))?;
    s.exercises = exercises_of(conn, s.id)?;
    Ok(Some(s))
}

fn session_of_set(conn: &Connection, set_id: u32) -> Result<Option<(u32, u32)>> {
    Ok(conn
        .query_row(
            "SELECT e.session_id, e.id FROM workout_set s JOIN workout_exercise e ON e.id = s.workout_exercise_id WHERE s.id = ?1",
            [set_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

/// Fills the measured rest of a completed set if the user did not type one.
fn fill_rest(tx: &Transaction<'_>, set_id: u32, now: &str) -> Result<()> {
    tx.execute(
        &format!(
            "UPDATE workout_set SET rest_s = min(3600, {ELAPSED_S})
             WHERE id = ?1 AND completed_at IS NOT NULL AND rest_manual = 0 AND rest_s IS NULL"
        ),
        params![set_id, now],
    )?;
    Ok(())
}

impl Db {
    pub fn active_workout(&self) -> Result<Option<WorkoutSession>> {
        let conn = self.conn();
        let id: Option<u32> = conn
            .query_row(
                "SELECT id FROM workout_session WHERE status = 'in-progress'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        match id {
            Some(id) => read_session(&conn, id),
            None => Ok(None),
        }
    }

    pub fn workout(&self, id: u32) -> Result<Option<WorkoutSession>> {
        read_session(&self.conn(), id)
    }

    pub fn workout_id_of_set(&self, set_id: u32) -> Result<Option<u32>> {
        Ok(session_of_set(&self.conn(), set_id)?.map(|(s, _)| s))
    }

    pub fn workout_id_of_exercise(&self, workout_exercise_id: u32) -> Result<Option<u32>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT session_id FROM workout_exercise WHERE id = ?1",
                [workout_exercise_id],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Creates the session with its exercises and pre-filled draft sets.
    pub fn start_workout(&self, w: &NewWorkout) -> Result<u32> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO workout_session (calendar_entry_id, routine_id, routine_version_id, title, planned_duration_s,
               status, started_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'in-progress', ?6)",
            params![
                w.calendar_entry_id,
                w.routine_id,
                w.routine_version_id,
                w.title,
                w.planned_duration_s,
                w.started_at
            ],
        )?;
        let id = tx.last_insert_rowid() as u32;
        for (pos, e) in w.exercises.iter().enumerate() {
            insert_exercise(&tx, id, pos as u32, e)?;
        }
        tx.commit()?;
        Ok(id)
    }

    /// Autosave of one set's values (draft or correction of a completed set).
    pub fn save_workout_set(&self, set_id: u32, v: &SetValues) -> Result<()> {
        self.conn().execute(
            "UPDATE workout_set SET is_warmup = ?2, load_kg = ?3, reps = ?4, duration_s = ?5, rir = ?6, rpe = ?7,
               rest_s = ?8,
               -- Resending the measured rest unchanged keeps it measured.
               rest_manual = CASE WHEN ?8 IS rest_s THEN rest_manual ELSE ?9 END,
               pain = ?10, note = ?11
             WHERE id = ?1",
            params![
                set_id,
                v.is_warmup,
                v.load_kg,
                v.reps,
                v.duration_s,
                v.rir,
                v.rpe,
                v.rest_s,
                v.rest_s.is_some(),
                v.pain,
                v.note
            ],
        )?;
        Ok(())
    }

    /// Marks a set completed (with its final values), fills the measured rest of
    /// the previous completed set of the exercise and starts the rest timer.
    pub fn complete_workout_set(&self, set_id: u32, v: &SetValues, now: &str) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let (session_id, exercise_id) = session_of_set(&tx, set_id)?
            .ok_or_else(|| StorageError::Corrupt(format!("set {set_id}")))?;
        let previous: Option<u32> = tx
            .query_row(
                "SELECT id FROM workout_set WHERE workout_exercise_id = ?1 AND completed_at IS NOT NULL AND id <> ?2
                 ORDER BY completed_at DESC, id DESC LIMIT 1",
                params![exercise_id, set_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(prev) = previous {
            fill_rest(&tx, prev, now)?;
        }
        tx.execute(
            "UPDATE workout_set SET is_warmup = ?2, load_kg = ?3, reps = ?4, duration_s = ?5, rir = ?6, rpe = ?7,
               rest_s = ?8, rest_manual = ?9, pain = ?10, note = ?11, completed_at = coalesce(completed_at, ?12)
             WHERE id = ?1",
            params![
                set_id,
                v.is_warmup,
                v.load_kg,
                v.reps,
                v.duration_s,
                v.rir,
                v.rpe,
                v.rest_s,
                v.rest_s.is_some(),
                v.pain,
                v.note,
                now
            ],
        )?;
        tx.execute(
            "UPDATE workout_exercise SET status = CASE
               WHEN EXISTS (SELECT 1 FROM workout_set WHERE workout_exercise_id = ?1 AND completed_at IS NULL)
               THEN 'pending' ELSE 'done' END
             WHERE id = ?1 AND status <> 'skipped'",
            [exercise_id],
        )?;
        tx.execute(
            "UPDATE workout_session SET rest_timer_set_id = ?2, rest_adjust_s = 0 WHERE id = ?1",
            params![session_id, set_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn add_workout_set(&self, workout_exercise_id: u32, v: &SetValues) -> Result<u32> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let next: u32 = tx.query_row(
            "SELECT coalesce(max(set_index), -1) + 1 FROM workout_set WHERE workout_exercise_id = ?1",
            [workout_exercise_id],
            |r| r.get(0),
        )?;
        let id = insert_set(&tx, workout_exercise_id, next, v)?;
        tx.execute(
            "UPDATE workout_exercise SET status = 'pending' WHERE id = ?1 AND status = 'done'",
            [workout_exercise_id],
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// Deletes a draft set. Returns false if it was completed (kept).
    pub fn delete_workout_set(&self, set_id: u32) -> Result<bool> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let ex = session_of_set(&tx, set_id)?.map(|(_, e)| e);
        let n = tx.execute(
            "DELETE FROM workout_set WHERE id = ?1 AND completed_at IS NULL",
            [set_id],
        )?;
        if let (Some(ex), 1) = (ex, n) {
            tx.execute(
                "UPDATE workout_exercise SET status = 'done' WHERE id = ?1 AND status = 'pending'
                   AND EXISTS (SELECT 1 FROM workout_set WHERE workout_exercise_id = ?1)
                   AND NOT EXISTS (SELECT 1 FROM workout_set WHERE workout_exercise_id = ?1 AND completed_at IS NULL)",
                [ex],
            )?;
        }
        tx.commit()?;
        Ok(n == 1)
    }

    /// Replaces an exercise that has no completed sets; drafts are re-created from
    /// `sets` (pre-filled for the new exercise). The prescription is kept.
    pub fn substitute_workout_exercise(
        &self,
        workout_exercise_id: u32,
        exercise_id: &str,
        exercise_name: &str,
        sets: &[SetValues],
    ) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        // Old values on the right-hand side. Improvised stays improvised; going back
        // to the original exercise undoes the substitution.
        tx.execute(
            "UPDATE workout_exercise SET
               origin = CASE WHEN origin = 'improvised' THEN 'improvised'
                 WHEN coalesce(replaced_exercise_id, exercise_id) = ?2 THEN 'planned'
                 ELSE 'substituted' END,
               replaced_exercise_id = CASE WHEN origin = 'improvised' THEN NULL
                 WHEN coalesce(replaced_exercise_id, exercise_id) = ?2 THEN NULL
                 ELSE coalesce(replaced_exercise_id, exercise_id) END,
               exercise_id = ?2, exercise_name = ?3, status = 'pending'
             WHERE id = ?1",
            params![workout_exercise_id, exercise_id, exercise_name],
        )?;
        tx.execute(
            "DELETE FROM workout_set WHERE workout_exercise_id = ?1 AND completed_at IS NULL",
            [workout_exercise_id],
        )?;
        for (i, s) in sets.iter().enumerate() {
            insert_set(&tx, workout_exercise_id, i as u32, s)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Skips (or un-skips) an exercise.
    pub fn set_workout_exercise_skipped(
        &self,
        workout_exercise_id: u32,
        skipped: bool,
    ) -> Result<()> {
        self.conn().execute(
            "UPDATE workout_exercise SET status = CASE WHEN ?2 THEN 'skipped'
               WHEN EXISTS (SELECT 1 FROM workout_set WHERE workout_exercise_id = ?1)
                 AND NOT EXISTS (SELECT 1 FROM workout_set WHERE workout_exercise_id = ?1 AND completed_at IS NULL)
               THEN 'done' ELSE 'pending' END
             WHERE id = ?1",
            params![workout_exercise_id, skipped],
        )?;
        Ok(())
    }

    pub fn add_workout_exercise(&self, session_id: u32, e: &NewWorkoutExercise) -> Result<u32> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let next: u32 = tx.query_row(
            "SELECT coalesce(max(position), -1) + 1 FROM workout_exercise WHERE session_id = ?1",
            [session_id],
            |r| r.get(0),
        )?;
        let id = insert_exercise(&tx, session_id, next, e)?;
        tx.commit()?;
        Ok(id)
    }

    /// `order` is a validated permutation of the session's exercise ids.
    pub fn reorder_workout_exercises(&self, session_id: u32, order: &[u32]) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for (pos, id) in order.iter().enumerate() {
            tx.execute(
                "UPDATE workout_exercise SET position = ?3 WHERE id = ?1 AND session_id = ?2",
                params![id, session_id, pos as u32],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn adjust_rest_timer(&self, session_id: u32, delta_s: i32, limit_s: i32) -> Result<()> {
        self.conn().execute(
            "UPDATE workout_session SET rest_adjust_s = max(-?3, min(?3, rest_adjust_s + ?2)) WHERE id = ?1",
            params![session_id, delta_s, limit_s],
        )?;
        Ok(())
    }

    /// Stops the rest timer; the elapsed time becomes the set's rest if not typed.
    pub fn skip_rest_timer(&self, session_id: u32, now: &str) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let set: Option<u32> = tx.query_row(
            "SELECT rest_timer_set_id FROM workout_session WHERE id = ?1",
            [session_id],
            |r| r.get(0),
        )?;
        if let Some(set) = set {
            fill_rest(&tx, set, now)?;
        }
        tx.execute(
            "UPDATE workout_session SET rest_timer_set_id = NULL, rest_adjust_s = 0 WHERE id = ?1",
            [session_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_workout_note(&self, session_id: u32, note: Option<&str>) -> Result<()> {
        self.conn().execute(
            "UPDATE workout_session SET note = ?2 WHERE id = ?1",
            params![session_id, note],
        )?;
        Ok(())
    }

    /// Closes a session: draft sets are discarded (their pain moves to the last
    /// completed set of the exercise or, without any, to the note of the session, so it is
    /// never lost), exercises without completed sets become skipped, and the session turns into an immutable record. Completing
    /// marks its calendar entry completed with the routine version used; cancelling
    /// leaves the entry pending.
    pub fn close_workout(&self, session_id: u32, how: CloseAs, now: &str) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        // Same rule as `WorkoutExercise::completed_values`.
        tx.execute(
            "WITH undone AS (
               SELECT d.workout_exercise_id AS ex, max(d.pain) AS pain,
                 (SELECT c.id FROM workout_set c WHERE c.workout_exercise_id = d.workout_exercise_id
                    AND c.completed_at IS NOT NULL ORDER BY c.set_index DESC LIMIT 1) AS last_id
               FROM workout_set d JOIN workout_exercise e ON e.id = d.workout_exercise_id
               WHERE e.session_id = ?1 AND d.completed_at IS NULL AND d.pain IS NOT NULL
               GROUP BY d.workout_exercise_id)
             UPDATE workout_set
             SET pain = max(coalesce(pain, 0), (SELECT u.pain FROM undone u WHERE u.last_id = workout_set.id))
             WHERE id IN (SELECT last_id FROM undone)",
            [session_id],
        )?;
        let unfinished: Vec<(String, u8)> = tx
            .prepare(
                "SELECT e.exercise_name, max(d.pain)
                 FROM workout_exercise e JOIN workout_set d ON d.workout_exercise_id = e.id
                 WHERE e.session_id = ?1 AND d.pain > 0
                   AND NOT EXISTS (SELECT 1 FROM workout_set c
                     WHERE c.workout_exercise_id = e.id AND c.completed_at IS NOT NULL)
                 GROUP BY e.id ORDER BY e.position",
            )?
            .query_map([session_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        if !unfinished.is_empty() {
            tx.execute(
                "UPDATE workout_session
                 SET note = substr(CASE WHEN note IS NULL THEN ?2 ELSE note || ' ' || ?2 END, 1, 2000)
                 WHERE id = ?1",
                params![session_id, pain_note(&unfinished)],
            )?;
        }
        tx.execute(
            "DELETE FROM workout_set WHERE completed_at IS NULL
               AND workout_exercise_id IN (SELECT id FROM workout_exercise WHERE session_id = ?1)",
            [session_id],
        )?;
        tx.execute(
            "UPDATE workout_exercise SET status = CASE
               WHEN EXISTS (SELECT 1 FROM workout_set WHERE workout_exercise_id = workout_exercise.id) THEN 'done'
               ELSE 'skipped' END
             WHERE session_id = ?1",
            [session_id],
        )?;
        let status = match how {
            CloseAs::Completed => WorkoutStatus::Completed,
            CloseAs::Cancelled => WorkoutStatus::Cancelled,
        };
        let entry: Option<(Option<u32>, Option<u32>)> = tx
            .query_row(
                "SELECT calendar_entry_id, routine_version_id FROM workout_session WHERE id = ?1",
                [session_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        tx.execute(
            "UPDATE workout_session SET status = ?2, ended_at = ?3, rest_timer_set_id = NULL, rest_adjust_s = 0,
               duration_s = max(0, CAST(round((julianday(?3) - julianday(started_at)) * 86400) AS INTEGER))
             WHERE id = ?1 AND status = 'in-progress'",
            params![session_id, status.as_id(), now],
        )?;
        if let (CloseAs::Completed, Some((Some(entry_id), version))) = (how, entry) {
            tx.execute(
                "UPDATE calendar_entry SET status = 'completed', completed_at = ?2, updated_at = ?2,
                   routine_version_id = coalesce(?3, routine_version_id)
                 WHERE id = ?1",
                params![entry_id, now, version],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Applies a validated edit of a closed record in one transaction (spec "Editar
    /// un entrenamiento registrado"): sets listed with an id are updated, new ones
    /// inserted, the rest deleted; exercises left out are removed. Moving the start
    /// shifts the completion instants of its sets by the same amount. Returns false
    /// if the session is not closed (nothing changes).
    pub fn update_workout_record(&self, id: u32, e: &ValidRecordEdit, now: &str) -> Result<bool> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let closed: bool = tx
            .query_row(
                "SELECT status <> 'in-progress' FROM workout_session WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(false);
        if !closed {
            return Ok(false);
        }
        tx.execute(
            "INSERT INTO workout_record_unlock (session_id) VALUES (?1)",
            [id],
        )?;
        let kept: Vec<u32> = e.exercises.iter().map(|(x, _)| *x).collect();
        let current: Vec<u32> = {
            let mut stmt = tx.prepare("SELECT id FROM workout_exercise WHERE session_id = ?1")?;
            let rows = stmt
                .query_map([id], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<u32>>>()?;
            rows
        };
        for ex in current.iter().filter(|x| !kept.contains(x)) {
            tx.execute(
                "DELETE FROM progression_decision WHERE workout_exercise_id = ?1",
                [ex],
            )?;
            tx.execute(
                "DELETE FROM workout_set WHERE workout_exercise_id = ?1",
                [ex],
            )?;
            tx.execute("DELETE FROM workout_exercise WHERE id = ?1", [ex])?;
        }
        // Shift completion instants with the start, then set the new times.
        tx.execute(
            "UPDATE workout_set SET completed_at = strftime('%Y-%m-%dT%H:%M:%SZ',
               julianday(completed_at) + julianday(?2) - (SELECT julianday(started_at) FROM workout_session WHERE id = ?1))
             WHERE completed_at IS NOT NULL
               AND workout_exercise_id IN (SELECT id FROM workout_exercise WHERE session_id = ?1)
               AND (SELECT started_at FROM workout_session WHERE id = ?1) <> ?2",
            params![id, e.started_at],
        )?;
        tx.execute(
            "UPDATE workout_session SET started_at = ?2, duration_s = ?3, note = ?4, edited_at = ?5,
               ended_at = strftime('%Y-%m-%dT%H:%M:%SZ', julianday(?2) + ?3 / 86400.0)
             WHERE id = ?1",
            params![id, e.started_at, e.duration_s, e.note, now],
        )?;
        let ended_at: String = tx.query_row(
            "SELECT ended_at FROM workout_session WHERE id = ?1",
            [id],
            |r| r.get(0),
        )?;
        for (ex, sets) in &e.exercises {
            let keep: Vec<u32> = sets.iter().filter_map(|(sid, _)| *sid).collect();
            let existing: Vec<u32> = {
                let mut stmt =
                    tx.prepare("SELECT id FROM workout_set WHERE workout_exercise_id = ?1")?;
                let rows = stmt
                    .query_map([ex], |r| r.get(0))?
                    .collect::<rusqlite::Result<Vec<u32>>>()?;
                rows
            };
            for sid in existing.iter().filter(|x| !keep.contains(x)) {
                tx.execute("DELETE FROM workout_set WHERE id = ?1", [sid])?;
            }
            for (index, (sid, v)) in sets.iter().enumerate() {
                let set_id = match sid {
                    Some(sid) => {
                        tx.execute(
                            "UPDATE workout_set SET set_index = ?2, is_warmup = ?3, load_kg = ?4, reps = ?5,
                               duration_s = ?6, rir = ?7, rpe = ?8, rest_s = ?9,
                               rest_manual = CASE WHEN ?9 IS rest_s THEN rest_manual ELSE ?10 END,
                               pain = ?11, note = ?12
                             WHERE id = ?1 AND workout_exercise_id = ?13",
                            params![
                                sid,
                                index as u32,
                                v.is_warmup,
                                v.load_kg,
                                v.reps,
                                v.duration_s,
                                v.rir,
                                v.rpe,
                                v.rest_s,
                                v.rest_s.is_some(),
                                v.pain,
                                v.note,
                                ex
                            ],
                        )?;
                        *sid
                    }
                    None => insert_set(&tx, *ex, index as u32, v)?,
                };
                tx.execute(
                    "UPDATE workout_set SET completed_at = coalesce(completed_at, ?2)
                     WHERE id = ?1 AND workout_exercise_id = ?3",
                    params![set_id, ended_at, ex],
                )?;
            }
            tx.execute(
                "UPDATE workout_exercise SET status = CASE
                   WHEN EXISTS (SELECT 1 FROM workout_set WHERE workout_exercise_id = ?1) THEN 'done'
                   ELSE 'skipped' END
                 WHERE id = ?1",
                [ex],
            )?;
        }
        tx.execute(
            "DELETE FROM workout_record_unlock WHERE session_id = ?1",
            [id],
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// Deletes a closed record for good (spec "Eliminar un entrenamiento
    /// registrado"): its sets, exercises, progression decisions and the load target
    /// accepted in it. A calendar entry it completed goes back to pending unless
    /// another completed record of that entry remains. Returns false if the session
    /// does not exist or is still open (nothing changes).
    pub fn delete_workout_record(&self, id: u32, now: &str) -> Result<bool> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let row: Option<(String, Option<u32>)> = tx
            .query_row(
                "SELECT status, calendar_entry_id FROM workout_session WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((status, entry)) = row else {
            return Ok(false);
        };
        if status == WorkoutStatus::InProgress.as_id() {
            return Ok(false);
        }
        tx.execute(
            "INSERT INTO workout_record_unlock (session_id) VALUES (?1)",
            [id],
        )?;
        tx.execute(
            "DELETE FROM exercise_target WHERE source_session_id = ?1",
            [id],
        )?;
        tx.execute(
            "DELETE FROM progression_decision WHERE workout_exercise_id IN
               (SELECT id FROM workout_exercise WHERE session_id = ?1)",
            [id],
        )?;
        tx.execute(
            "DELETE FROM workout_set WHERE workout_exercise_id IN
               (SELECT id FROM workout_exercise WHERE session_id = ?1)",
            [id],
        )?;
        tx.execute("DELETE FROM workout_exercise WHERE session_id = ?1", [id])?;
        tx.execute("DELETE FROM workout_session WHERE id = ?1", [id])?;
        if let (Some(entry), true) = (entry, status == WorkoutStatus::Completed.as_id()) {
            tx.execute(
                "UPDATE calendar_entry SET status = 'pending', completed_at = NULL, updated_at = ?2
                 WHERE id = ?1 AND status = 'completed'
                   AND NOT EXISTS (SELECT 1 FROM workout_session WHERE calendar_entry_id = ?1 AND status = 'completed')",
                params![entry, now],
            )?;
        }
        tx.execute(
            "DELETE FROM workout_record_unlock WHERE session_id = ?1",
            [id],
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// Records the decision on a recommendation. Accepting stores it as the target
    /// of the exercise's next session; rejecting drops any previous target.
    #[allow(clippy::too_many_arguments)]
    pub fn decide_progression(
        &self,
        workout_exercise_id: u32,
        exercise_id: &str,
        session_id: u32,
        decision: DecisionKind,
        load_kg: Option<f64>,
        reps_target: &[u32],
        now: &str,
    ) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM progression_decision WHERE workout_exercise_id = ?1",
            [workout_exercise_id],
        )?;
        tx.execute(
            "INSERT INTO progression_decision (workout_exercise_id, decision, load_kg, reps_target, decided_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                workout_exercise_id,
                decision.as_id(),
                load_kg,
                reps_to_text(reps_target),
                now
            ],
        )?;
        match decision {
            DecisionKind::Accepted => tx.execute(
                "INSERT INTO exercise_target (exercise_id, load_kg, reps_target, source_session_id, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (exercise_id) DO UPDATE SET load_kg = excluded.load_kg, reps_target = excluded.reps_target,
                   source_session_id = excluded.source_session_id, updated_at = excluded.updated_at",
                params![exercise_id, load_kg, reps_to_text(reps_target), session_id, now],
            )?,
            DecisionKind::Rejected => tx.execute(
                "DELETE FROM exercise_target WHERE exercise_id = ?1",
                [exercise_id],
            )?,
        };
        tx.commit()?;
        Ok(())
    }

    pub fn exercise_target(&self, exercise_id: &str) -> Result<Option<ProgressionTarget>> {
        let row: Option<(Option<f64>, String, String)> = self
            .conn()
            .query_row(
                "SELECT load_kg, reps_target, updated_at FROM exercise_target WHERE exercise_id = ?1",
                [exercise_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        row.map(|(load_kg, reps, updated_at)| {
            Ok(ProgressionTarget {
                exercise_id: exercise_id.to_string(),
                load_kg,
                reps_target: reps_from_text(&reps)?,
                updated_at,
            })
        })
        .transpose()
    }

    /// Completed sets of one exercise per closed session (oldest first), optionally
    /// within `[from, to)` UTC instants.
    pub fn exercise_sessions(
        &self,
        exercise_id: &str,
        from: Option<&str>,
        to: Option<&str>,
    ) -> Result<Vec<ExerciseSessionData>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT w.id, w.started_at, {}
             FROM workout_set st
             JOIN workout_exercise e ON e.id = st.workout_exercise_id
             JOIN workout_session w ON w.id = e.session_id
             WHERE e.exercise_id = ?1 AND w.status <> 'in-progress' AND st.completed_at IS NOT NULL
               AND (?2 IS NULL OR w.started_at >= ?2) AND (?3 IS NULL OR w.started_at < ?3)
             ORDER BY w.started_at, w.id, e.position, st.set_index",
            SET_COLS
                .split(", ")
                .map(|c| format!("st.{c}"))
                .collect::<Vec<_>>()
                .join(", ")
        ))?;
        let mut rows = stmt.query(params![exercise_id, from, to])?;
        let mut out: Vec<ExerciseSessionData> = Vec::new();
        while let Some(r) = rows.next()? {
            let session_id: u32 = r.get(0)?;
            let started_at: String = r.get(1)?;
            let set = WorkoutSet {
                id: r.get(2)?,
                set_index: r.get(3)?,
                values: SetValues {
                    is_warmup: r.get(4)?,
                    load_kg: r.get(5)?,
                    reps: r.get(6)?,
                    duration_s: r.get(7)?,
                    rir: r.get(8)?,
                    rpe: r.get(9)?,
                    rest_s: r.get(10)?,
                    pain: r.get(12)?,
                    note: r.get(13)?,
                },
                rest_manual: r.get(11)?,
                completed_at: r.get(14)?,
            };
            match out.last_mut() {
                Some(last) if last.session_id == session_id => last.sets.push(set.values),
                _ => out.push(ExerciseSessionData {
                    session_id,
                    started_at,
                    sets: vec![set.values],
                }),
            }
        }
        Ok(out)
    }

    /// Completed sets of the latest closed session with this exercise.
    pub fn last_exercise_sets(&self, exercise_id: &str) -> Result<Vec<SetValues>> {
        Ok(self
            .exercise_sessions(exercise_id, None, None)?
            .pop()
            .map(|d| d.sets)
            .unwrap_or_default())
    }

    pub fn workout_history(&self, f: &HistoryFilter) -> Result<HistoryPage> {
        let conn = self.conn();
        let filter = "w.status <> 'in-progress'
               AND (?1 IS NULL OR w.started_at >= ?1) AND (?2 IS NULL OR w.started_at < ?2)
               AND (?3 IS NULL OR EXISTS (SELECT 1 FROM workout_exercise e JOIN workout_set st ON st.workout_exercise_id = e.id
                     WHERE e.session_id = w.id AND e.exercise_id = ?3 AND st.completed_at IS NOT NULL))";
        let total: u32 = conn.query_row(
            &format!("SELECT count(*) FROM workout_session w WHERE {filter}"),
            params![f.from, f.to, f.exercise_id],
            |r| r.get(0),
        )?;
        let mut stmt = conn.prepare(&format!(
            "SELECT w.id, w.title, v.version, w.status, w.started_at, w.ended_at, w.duration_s,
               (SELECT count(*) FROM workout_set st JOIN workout_exercise e ON e.id = st.workout_exercise_id
                  WHERE e.session_id = w.id AND st.completed_at IS NOT NULL),
               (SELECT group_concat(name, char(31)) FROM (SELECT e.exercise_name AS name FROM workout_exercise e
                  WHERE e.session_id = w.id AND EXISTS (SELECT 1 FROM workout_set st WHERE st.workout_exercise_id = e.id)
                  ORDER BY e.position)),
               w.edited_at
             FROM workout_session w LEFT JOIN routine_version v ON v.id = w.routine_version_id
             WHERE {filter}
             ORDER BY w.started_at DESC, w.id DESC LIMIT ?4 OFFSET ?5"
        ))?;
        let rows = stmt
            .query_map(
                params![f.from, f.to, f.exercise_id, f.limit, f.offset],
                |r| {
                    Ok((
                        WorkoutSummary {
                            id: r.get(0)?,
                            title: r.get(1)?,
                            routine_version: r.get(2)?,
                            status: WorkoutStatus::Completed,
                            started_at: r.get(4)?,
                            ended_at: r.get(5)?,
                            duration_s: r.get(6)?,
                            completed_sets: r.get(7)?,
                            exercises: r
                                .get::<_, Option<String>>(8)?
                                .map(|s| s.split('\u{1f}').map(str::to_string).collect())
                                .unwrap_or_default(),
                            edited_at: r.get(9)?,
                        },
                        r.get::<_, String>(3)?,
                    ))
                },
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let items = rows
            .into_iter()
            .map(|(mut s, status)| {
                s.status =
                    WorkoutStatus::from_id(&status).ok_or_else(|| corrupt("status", &status))?;
                Ok(s)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(HistoryPage { items, total })
    }

    /// (has any session, has an open or completed session) for a calendar entry.
    pub fn calendar_entry_workouts(&self, entry_id: u32) -> Result<(bool, bool)> {
        Ok(self.conn().query_row(
            "SELECT EXISTS (SELECT 1 FROM workout_session WHERE calendar_entry_id = ?1),
                    EXISTS (SELECT 1 FROM workout_session WHERE calendar_entry_id = ?1 AND status <> 'cancelled')",
            [entry_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }

    /// Entry ids in `[from, to)` with a cancelled session (partial record).
    pub fn entries_with_partial_record(&self, ids: &[u32]) -> Result<Vec<u32>> {
        let conn = self.conn();
        let mut stmt = conn.prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM workout_session WHERE calendar_entry_id = ?1 AND status = 'cancelled')",
        )?;
        let mut out = Vec::new();
        for id in ids {
            if stmt.query_row([id], |r| r.get::<_, bool>(0))? {
                out.push(*id);
            }
        }
        Ok(out)
    }

    /// Completed session of an entry, if any (link from the calendar).
    pub fn entry_completed_workout(&self, entry_id: u32) -> Result<Option<u32>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT id FROM workout_session WHERE calendar_entry_id = ?1 AND status = 'completed'
                 ORDER BY id DESC LIMIT 1",
                [entry_id],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn weight_unit(&self) -> Result<WeightUnit> {
        let u: String = self.conn().query_row(
            "SELECT weight_unit FROM training_settings WHERE id = 1",
            [],
            |r| r.get(0),
        )?;
        WeightUnit::from_id(&u).ok_or_else(|| corrupt("weight_unit", &u))
    }

    pub fn equipment_increments(&self) -> Result<Vec<(String, f64)>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT equipment_id, increment_kg FROM equipment_increment ORDER BY equipment_id",
        )?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn exercise_increments(&self) -> Result<Vec<(String, f64)>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT exercise_id, increment_kg FROM exercise_increment ORDER BY exercise_id",
        )?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Replaces unit and increments in one transaction.
    pub fn save_training_settings(
        &self,
        unit: WeightUnit,
        equipment: &[(String, f64)],
        exercises: &[(String, f64)],
    ) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE training_settings SET weight_unit = ?1 WHERE id = 1",
            [unit.as_id()],
        )?;
        tx.execute("DELETE FROM equipment_increment", [])?;
        for (id, v) in equipment {
            tx.execute(
                "INSERT INTO equipment_increment (equipment_id, increment_kg) VALUES (?1, ?2)",
                params![id, v],
            )?;
        }
        tx.execute("DELETE FROM exercise_increment", [])?;
        for (id, v) in exercises {
            tx.execute(
                "INSERT INTO exercise_increment (exercise_id, increment_kg) VALUES (?1, ?2)",
                params![id, v],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use body_os_domain::calendar::{EntryKind, EntryStatus};
    use body_os_domain::civil_date::CivilDate;
    use body_os_domain::plan::{RoutineKind, RoutineVersionInput};
    use body_os_domain::profile::GoalId;

    fn planned(sets: u32) -> PlannedPrescription {
        PlannedPrescription {
            sets,
            reps: Some(ValueRange { min: 8, max: 12 }),
            duration_s: None,
            rir_target: Some(2),
            rest_s: 90,
            load_intent: None,
        }
    }

    fn ex(id: &str, sets: u32) -> NewWorkoutExercise {
        NewWorkoutExercise {
            exercise_id: id.into(),
            exercise_name: id.into(),
            origin: WorkoutItemOrigin::Planned,
            replaced_exercise_id: None,
            planned: planned(sets),
            sets: (0..sets)
                .map(|_| SetValues {
                    load_kg: Some(60.0),
                    reps: Some(10),
                    ..SetValues::default()
                })
                .collect(),
        }
    }

    /// Routine A v1 + a pending calendar entry, and a session started from it.
    fn setup() -> (Db, u32, u32, u32) {
        let db = Db::open_in_memory().unwrap();
        let input = crate::plan::tests::input(0, 3);
        let routine = db
            .create_routine(
                RoutineKind::A,
                None,
                &input,
                GoalId::Strength,
                "2026-12-07T08:00:00Z",
            )
            .unwrap();
        let version = db.routine_versions(routine).unwrap()[0].id;
        let entry = db
            .insert_calendar_entry(
                CivilDate::parse("2026-12-07").unwrap(),
                EntryKind::Strength,
                Some(routine),
                "Workout A",
                None,
                None,
                "t",
            )
            .unwrap();
        let id = db
            .start_workout(&NewWorkout {
                calendar_entry_id: Some(entry),
                routine_id: Some(routine),
                routine_version_id: Some(version),
                title: "Workout A".into(),
                planned_duration_s: Some(3600),
                started_at: "2026-12-07T10:00:00Z".into(),
                exercises: vec![ex("barbell-back-squat", 3), ex("barbell-bench-press", 2)],
            })
            .unwrap();
        (db, id, entry, routine)
    }

    fn values(load: f64, reps: u32) -> SetValues {
        SetValues {
            load_kg: Some(load),
            reps: Some(reps),
            rir: Some(2),
            ..SetValues::default()
        }
    }

    #[test]
    fn start_creates_snapshot_and_single_open_session() {
        let (db, id, entry, _) = setup();
        let s = db.active_workout().unwrap().unwrap();
        assert_eq!(s.id, id);
        assert_eq!(s.routine_version, Some(1));
        assert_eq!(s.exercises.len(), 2);
        assert_eq!(s.exercises[0].sets.len(), 3);
        assert_eq!(s.exercises[0].sets[0].values.load_kg, Some(60.0));
        assert_eq!(db.calendar_entry_workouts(entry).unwrap(), (true, true));
        // A second open session is refused by the schema.
        assert!(db
            .start_workout(&NewWorkout {
                calendar_entry_id: None,
                routine_id: None,
                routine_version_id: None,
                title: "Libre".into(),
                planned_duration_s: None,
                started_at: "t".into(),
                exercises: vec![],
            })
            .is_err());
    }

    #[test]
    fn autosave_complete_and_recover() {
        // Scenario "Cerrar y recuperar".
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("w.sqlite3");
        let set6;
        {
            let db = Db::open(&path).unwrap();
            db.start_workout(&NewWorkout {
                calendar_entry_id: None,
                routine_id: None,
                routine_version_id: None,
                title: "Libre".into(),
                planned_duration_s: None,
                started_at: "2026-12-07T10:00:00Z".into(),
                exercises: vec![ex("barbell-back-squat", 6)],
            })
            .unwrap();
            let s = db.active_workout().unwrap().unwrap();
            for (i, set) in s.exercises[0].sets.iter().take(5).enumerate() {
                db.complete_workout_set(
                    set.id,
                    &values(60.0, 10),
                    &format!("2026-12-07T10:0{i}:00Z"),
                )
                .unwrap();
            }
            set6 = s.exercises[0].sets[5].id;
            db.save_workout_set(set6, &values(62.5, 10)).unwrap();
        }
        let db = Db::open(&path).unwrap();
        let s = db.active_workout().unwrap().unwrap();
        let sets = &s.exercises[0].sets;
        assert_eq!(sets.iter().filter(|x| x.is_completed()).count(), 5);
        let sixth = sets.iter().find(|x| x.id == set6).unwrap();
        assert!(!sixth.is_completed());
        assert_eq!(sixth.values.load_kg, Some(62.5));
        // Measured rest of set 1: one minute until set 2 was completed.
        assert_eq!(sets[0].values.rest_s, Some(60));
        assert!(!sets[0].rest_manual);
        assert_eq!(s.rest_timer_set_id, Some(sets[4].id));
    }

    #[test]
    fn typed_rest_is_not_overwritten_and_skip_measures_it() {
        let (db, id, _, _) = setup();
        let s = db.workout(id).unwrap().unwrap();
        let (a, b) = (s.exercises[0].sets[0].id, s.exercises[0].sets[1].id);
        let mut v = values(60.0, 10);
        v.rest_s = Some(200);
        db.complete_workout_set(a, &v, "2026-12-07T10:00:00Z")
            .unwrap();
        db.complete_workout_set(b, &values(60.0, 10), "2026-12-07T10:02:00Z")
            .unwrap();
        db.skip_rest_timer(id, "2026-12-07T10:02:45Z").unwrap();
        let s = db.workout(id).unwrap().unwrap();
        assert_eq!(s.exercises[0].sets[0].values.rest_s, Some(200));
        assert_eq!(s.exercises[0].sets[1].values.rest_s, Some(45));
        assert_eq!(s.rest_timer_set_id, None);
        assert!(s.exercises[0].sets[0].rest_manual);
        assert!(!s.exercises[0].sets[1].rest_manual);
        // Correcting the set resends the measured rest unchanged: still measured.
        let mut again = values(62.5, 10);
        again.rest_s = Some(45);
        db.save_workout_set(b, &again).unwrap();
        assert!(!db.workout(id).unwrap().unwrap().exercises[0].sets[1].rest_manual);
        again.rest_s = Some(90);
        db.save_workout_set(b, &again).unwrap();
        assert!(db.workout(id).unwrap().unwrap().exercises[0].sets[1].rest_manual);
        db.adjust_rest_timer(id, 15, 600).unwrap();
        db.adjust_rest_timer(id, 1000, 600).unwrap();
        assert_eq!(db.workout(id).unwrap().unwrap().rest_adjust_s, 600);
    }

    #[test]
    fn edit_session() {
        let (db, id, _, _) = setup();
        let s = db.workout(id).unwrap().unwrap();
        let squat = &s.exercises[0];
        db.complete_workout_set(squat.sets[0].id, &values(60.0, 10), "2026-12-07T10:01:00Z")
            .unwrap();
        // Completed sets are not deleted; drafts are.
        assert!(!db.delete_workout_set(squat.sets[0].id).unwrap());
        assert!(db.delete_workout_set(squat.sets[2].id).unwrap());
        let added = db.add_workout_set(squat.id, &SetValues::default()).unwrap();
        // Substitute the bench press (no completed sets) by the dumbbell press.
        let bench = &s.exercises[1];
        db.substitute_workout_exercise(
            bench.id,
            "dumbbell-bench-press",
            "Press con mancuernas",
            &[values(24.0, 10)],
        )
        .unwrap();
        let improvised = db
            .add_workout_exercise(
                id,
                &NewWorkoutExercise {
                    origin: WorkoutItemOrigin::Improvised,
                    ..ex("dumbbell-curl", 2)
                },
            )
            .unwrap();
        db.reorder_workout_exercises(id, &[squat.id, improvised, bench.id])
            .unwrap();
        db.set_workout_exercise_skipped(bench.id, true).unwrap();
        let s = db.workout(id).unwrap().unwrap();
        assert_eq!(s.exercises[0].sets.len(), 3);
        assert!(s.exercises[0].sets.iter().any(|x| x.id == added));
        assert_eq!(s.exercises[1].id, improvised);
        assert_eq!(s.exercises[1].origin, WorkoutItemOrigin::Improvised);
        let b = &s.exercises[2];
        assert_eq!(b.exercise_id, "dumbbell-bench-press");
        assert_eq!(b.origin, WorkoutItemOrigin::Substituted);
        assert_eq!(
            b.replaced_exercise_id.as_deref(),
            Some("barbell-bench-press")
        );
        assert_eq!(b.planned.sets, 2);
        assert_eq!(b.sets.len(), 1);
        assert_eq!(b.status, WorkoutItemStatus::Skipped);
        // Going back to the original undoes the substitution.
        db.substitute_workout_exercise(bench.id, "barbell-bench-press", "Press de banca", &[])
            .unwrap();
        let b = db.workout(id).unwrap().unwrap().exercises[2].clone();
        assert_eq!(b.origin, WorkoutItemOrigin::Planned);
        assert_eq!(b.replaced_exercise_id, None);
    }

    #[test]
    fn cancel_keeps_completed_sets_and_entry_pending() {
        let (db, id, entry, _) = setup();
        let s = db.workout(id).unwrap().unwrap();
        for (i, set) in s.exercises[0].sets.iter().enumerate() {
            db.complete_workout_set(
                set.id,
                &values(60.0, 10),
                &format!("2026-12-07T10:1{i}:00Z"),
            )
            .unwrap();
        }
        db.complete_workout_set(
            s.exercises[1].sets[0].id,
            &values(40.0, 8),
            "2026-12-07T10:20:00Z",
        )
        .unwrap();
        db.close_workout(id, CloseAs::Cancelled, "2026-12-07T10:30:00Z")
            .unwrap();
        let s = db.workout(id).unwrap().unwrap();
        assert_eq!(s.status, WorkoutStatus::Cancelled);
        assert_eq!(s.duration_s, Some(1800));
        assert_eq!(s.exercises.iter().map(|e| e.sets.len()).sum::<usize>(), 4);
        let e = db.calendar_entry(entry).unwrap().unwrap();
        assert_eq!(e.status, EntryStatus::Pending);
        assert_eq!(db.calendar_entry_workouts(entry).unwrap(), (true, false));
        assert_eq!(
            db.entries_with_partial_record(&[entry]).unwrap(),
            vec![entry]
        );
        // History keeps it; the entry cannot be deleted (it has a record).
        assert_eq!(
            db.workout_history(&HistoryFilter {
                limit: 10,
                ..Default::default()
            })
            .unwrap()
            .total,
            1
        );
        assert!(!db.delete_calendar_entry(entry).unwrap());
        assert!(db.active_workout().unwrap().is_none());
    }

    #[test]
    fn finish_completes_entry_with_version_and_record_is_immutable() {
        let (db, id, entry, routine) = setup();
        let s = db.workout(id).unwrap().unwrap();
        let first = s.exercises[0].sets[0].id;
        db.complete_workout_set(first, &values(60.0, 10), "2026-12-07T10:05:00Z")
            .unwrap();
        db.close_workout(id, CloseAs::Completed, "2026-12-07T11:00:00Z")
            .unwrap();
        let e = db.calendar_entry(entry).unwrap().unwrap();
        assert_eq!(e.status, EntryStatus::Completed);
        assert_eq!(e.routine_version_id, s.routine_version_id);
        assert_eq!(db.entry_completed_workout(entry).unwrap(), Some(id));
        let s = db.workout(id).unwrap().unwrap();
        assert_eq!(s.exercises[0].sets.len(), 1);
        assert_eq!(s.exercises[1].status, WorkoutItemStatus::Skipped);

        // Scenario "Escritura rechazada": SQL writes on a closed record fail.
        assert!(db.save_workout_set(first, &values(100.0, 10)).is_err());
        assert!(db
            .execute_raw(&format!(
                "UPDATE workout_set SET load_kg = 1 WHERE id = {first}"
            ))
            .is_err());
        assert!(db
            .execute_raw(&format!("DELETE FROM workout_set WHERE id = {first}"))
            .is_err());
        assert!(db
            .execute_raw(&format!(
                "UPDATE workout_session SET title = 'x' WHERE id = {id}"
            ))
            .is_err());
        assert!(db
            .execute_raw(&format!("DELETE FROM workout_session WHERE id = {id}"))
            .is_err());
        assert!(db
            .execute_raw("UPDATE workout_exercise SET exercise_name = 'x'")
            .is_err());
        assert!(db
            .add_workout_set(s.exercises[0].id, &SetValues::default())
            .is_err());
        assert_eq!(
            db.workout(id).unwrap().unwrap().exercises[0].sets[0]
                .values
                .load_kg,
            Some(60.0)
        );

        // Scenario "Rutina editada después": a new version does not touch the record.
        let mut v2: RoutineVersionInput = crate::plan::tests::input(routine, 4);
        v2.items.truncate(1);
        v2.items[0].exercise_id = "leg-press".into();
        db.save_routine_version(&v2, GoalId::Strength, "2026-12-08T08:00:00Z")
            .unwrap();
        let after = db.workout(id).unwrap().unwrap();
        assert_eq!(after.routine_version, Some(1));
        assert_eq!(after.exercises[0].exercise_id, "barbell-back-squat");
        assert_eq!(after.exercises[0].planned.sets, 3);

        // Moving a row of an open session into the closed one is refused too.
        let open = db
            .start_workout(&NewWorkout {
                calendar_entry_id: None,
                routine_id: None,
                routine_version_id: None,
                title: "Libre".into(),
                planned_duration_s: None,
                started_at: "2026-12-08T10:00:00Z".into(),
                exercises: vec![ex("barbell-bench-press", 1)],
            })
            .unwrap();
        let o = db.workout(open).unwrap().unwrap();
        assert!(db
            .execute_raw(&format!(
                "UPDATE workout_set SET workout_exercise_id = {} WHERE id = {}",
                after.exercises[0].id, o.exercises[0].sets[0].id
            ))
            .is_err());
        assert!(db
            .execute_raw(&format!(
                "UPDATE workout_exercise SET session_id = {id} WHERE id = {}",
                o.exercises[0].id
            ))
            .is_err());
    }

    #[test]
    fn decisions_targets_and_history_queries() {
        let (db, id, _, _) = setup();
        let s = db.workout(id).unwrap().unwrap();
        let squat = &s.exercises[0];
        for set in &squat.sets {
            db.complete_workout_set(set.id, &values(60.0, 12), "2026-12-07T10:10:00Z")
                .unwrap();
        }
        db.decide_progression(
            squat.id,
            "barbell-back-squat",
            id,
            DecisionKind::Accepted,
            Some(62.5),
            &[8, 8, 8],
            "2026-12-07T10:11:00Z",
        )
        .unwrap();
        let t = db.exercise_target("barbell-back-squat").unwrap().unwrap();
        assert_eq!(
            (t.load_kg, t.reps_target.clone()),
            (Some(62.5), vec![8, 8, 8])
        );
        db.close_workout(id, CloseAs::Completed, "2026-12-07T11:00:00Z")
            .unwrap();
        let s = db.workout(id).unwrap().unwrap();
        assert_eq!(
            s.exercises[0].decision.as_ref().unwrap().decision,
            DecisionKind::Accepted
        );
        // Decisions of closed sessions are immutable too.
        assert!(db
            .decide_progression(
                squat.id,
                "barbell-back-squat",
                id,
                DecisionKind::Rejected,
                None,
                &[],
                "t"
            )
            .is_err());

        assert_eq!(
            db.last_exercise_sets("barbell-back-squat").unwrap().len(),
            3
        );
        let data = db
            .exercise_sessions("barbell-back-squat", None, None)
            .unwrap();
        assert_eq!(data.len(), 1);
        assert!(db
            .exercise_sessions("barbell-back-squat", Some("2026-12-08T00:00:00Z"), None)
            .unwrap()
            .is_empty());
        let page = db
            .workout_history(&HistoryFilter {
                exercise_id: Some("barbell-back-squat".into()),
                limit: 10,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.items[0].completed_sets, 3);
        assert_eq!(
            page.items[0].exercises,
            vec!["barbell-back-squat".to_string()]
        );
        let none = db
            .workout_history(&HistoryFilter {
                exercise_id: Some("barbell-bench-press".into()),
                limit: 10,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(none.total, 0);
    }

    #[test]
    fn rejecting_drops_the_target() {
        let (db, id, _, _) = setup();
        let s = db.workout(id).unwrap().unwrap();
        let e = &s.exercises[0];
        db.decide_progression(
            e.id,
            &e.exercise_id,
            id,
            DecisionKind::Accepted,
            Some(62.5),
            &[8],
            "t",
        )
        .unwrap();
        db.decide_progression(
            e.id,
            &e.exercise_id,
            id,
            DecisionKind::Rejected,
            None,
            &[],
            "t",
        )
        .unwrap();
        assert!(db.exercise_target(&e.exercise_id).unwrap().is_none());
    }

    #[test]
    fn settings_and_increments() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.weight_unit().unwrap(), WeightUnit::Kg);
        assert!(db
            .equipment_increments()
            .unwrap()
            .contains(&("dumbbell".to_string(), 2.0)));
        db.save_training_settings(
            WeightUnit::Lb,
            &[("dumbbell".into(), 1.0)],
            &[("barbell-bench-press".into(), 1.25)],
        )
        .unwrap();
        assert_eq!(db.weight_unit().unwrap(), WeightUnit::Lb);
        assert_eq!(
            db.equipment_increments().unwrap(),
            vec![("dumbbell".to_string(), 1.0)]
        );
        assert_eq!(db.exercise_increments().unwrap().len(), 1);
        assert!(db
            .execute_raw("INSERT INTO exercise_increment VALUES ('x', 50)")
            .is_err());
    }

    #[test]
    fn archiving_keeps_partial_records() {
        let (db, id, entry, routine) = setup();
        db.execute_raw(&format!(
            "UPDATE calendar_entry SET from_pattern = 1, date = '2030-01-01' WHERE id = {entry}"
        ))
        .unwrap();
        db.close_workout(id, CloseAs::Cancelled, "2026-12-07T10:30:00Z")
            .unwrap();
        db.remove_routine_from_pattern(routine, CivilDate::parse("2026-12-01").unwrap())
            .unwrap();
        assert!(db.calendar_entry(entry).unwrap().is_some());
        assert!(db.workout(id).unwrap().is_some());
    }

    /// Finished record: squat 3×(60 kg × 10) and bench 1×(40 kg × 8), with an
    /// accepted squat target.
    fn finished() -> (Db, u32, u32) {
        let (db, id, entry, _) = setup();
        let s = db.workout(id).unwrap().unwrap();
        for (i, set) in s.exercises[0].sets.iter().enumerate() {
            db.complete_workout_set(
                set.id,
                &values(60.0, 10),
                &format!("2026-12-07T10:1{i}:00Z"),
            )
            .unwrap();
        }
        db.complete_workout_set(
            s.exercises[1].sets[0].id,
            &values(40.0, 8),
            "2026-12-07T10:20:00Z",
        )
        .unwrap();
        db.decide_progression(
            s.exercises[0].id,
            "barbell-back-squat",
            id,
            DecisionKind::Accepted,
            Some(62.5),
            &[10, 10, 10],
            "2026-12-07T10:21:00Z",
        )
        .unwrap();
        db.close_workout(id, CloseAs::Completed, "2026-12-07T11:00:00Z")
            .unwrap();
        (db, id, entry)
    }

    #[test]
    fn edit_record_updates_inserts_deletes_and_keeps_record_locked() {
        let (db, id, _) = finished();
        let s = db.workout(id).unwrap().unwrap();
        let squat = &s.exercises[0];
        let edit = ValidRecordEdit {
            started_at: "2026-12-06T17:00:00Z".into(),
            duration_s: 3600,
            note: Some("corregido".into()),
            exercises: vec![(
                squat.id,
                vec![
                    (Some(squat.sets[0].id), values(6.0, 10)),
                    (Some(squat.sets[2].id), values(60.0, 9)),
                    (None, values(50.0, 12)),
                ],
            )],
        };
        assert!(db
            .update_workout_record(id, &edit, "2026-12-11T09:00:00Z")
            .unwrap());
        let after = db.workout(id).unwrap().unwrap();
        assert_eq!(after.status, WorkoutStatus::Completed);
        assert_eq!(after.edited_at.as_deref(), Some("2026-12-11T09:00:00Z"));
        assert_eq!(after.started_at, "2026-12-06T17:00:00Z");
        assert_eq!(after.ended_at.as_deref(), Some("2026-12-06T18:00:00Z"));
        assert_eq!(after.duration_s, Some(3600));
        assert_eq!(after.note.as_deref(), Some("corregido"));
        // Scenario "Quitar un ejercicio": bench is gone.
        assert_eq!(after.exercises.len(), 1);
        let sets = &after.exercises[0].sets;
        assert_eq!(sets.len(), 3);
        assert_eq!(
            sets.iter()
                .map(|x| (x.set_index, x.values.load_kg, x.values.reps))
                .collect::<Vec<_>>(),
            vec![
                (0, Some(6.0), Some(10)),
                (1, Some(60.0), Some(9)),
                (2, Some(50.0), Some(12))
            ]
        );
        // Completion instants moved with the start (17 h earlier);
        // the new set is completed at the new end.
        assert_eq!(
            sets[0].completed_at.as_deref(),
            Some("2026-12-06T17:10:00Z")
        );
        assert_eq!(
            sets[2].completed_at.as_deref(),
            Some("2026-12-06T18:00:00Z")
        );
        // The calendar entry keeps its date and stays completed.
        let entry = db
            .calendar_entry(after.calendar_entry_id.unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(entry.date.to_string(), "2026-12-07");
        assert_eq!(entry.status, EntryStatus::Completed);
        // The prescription and version are kept.
        assert_eq!(after.routine_version, s.routine_version);
        assert_eq!(after.exercises[0].planned, squat.planned);
        // Outside an edit the record is still locked.
        assert!(db
            .execute_raw(&format!(
                "UPDATE workout_set SET load_kg = 1 WHERE id = {}",
                sets[0].id
            ))
            .is_err());
        let n: u32 = db
            .conn()
            .query_row("SELECT count(*) FROM workout_record_unlock", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn edit_record_without_sets_skips_exercise_and_refuses_open_session() {
        let (db, id, _) = finished();
        let s = db.workout(id).unwrap().unwrap();
        let edit = ValidRecordEdit {
            started_at: s.started_at.clone(),
            duration_s: 3600,
            note: None,
            exercises: vec![
                (s.exercises[0].id, vec![]),
                (
                    s.exercises[1].id,
                    vec![(Some(s.exercises[1].sets[0].id), values(40.0, 8))],
                ),
            ],
        };
        db.update_workout_record(id, &edit, "2026-12-11T09:00:00Z")
            .unwrap();
        let after = db.workout(id).unwrap().unwrap();
        assert_eq!(after.exercises[0].status, WorkoutItemStatus::Skipped);
        assert!(after.exercises[0].sets.is_empty());
        assert_eq!(after.exercises[1].status, WorkoutItemStatus::Done);
        // Unchanged start keeps the completion instant.
        assert_eq!(
            after.exercises[1].sets[0].completed_at.as_deref(),
            Some("2026-12-07T10:20:00Z")
        );

        let open = db
            .start_workout(&NewWorkout {
                calendar_entry_id: None,
                routine_id: None,
                routine_version_id: None,
                title: "Libre".into(),
                planned_duration_s: None,
                started_at: "2026-12-08T10:00:00Z".into(),
                exercises: vec![ex("barbell-bench-press", 1)],
            })
            .unwrap();
        let o = db.workout(open).unwrap().unwrap();
        let edit = ValidRecordEdit {
            started_at: o.started_at.clone(),
            duration_s: 60,
            note: None,
            exercises: vec![],
        };
        assert!(!db.update_workout_record(open, &edit, "t").unwrap());
        assert!(!db.delete_workout_record(open, "t").unwrap());
        assert_eq!(db.workout(open).unwrap().unwrap().exercises.len(), 1);
    }

    #[test]
    fn pain_without_completed_sets_goes_to_the_note() {
        let (db, id, _, _) = setup();
        let s = db.workout(id).unwrap().unwrap();
        let hurts = |pain| SetValues {
            pain: Some(pain),
            ..values(60.0, 10)
        };
        db.set_workout_note(id, Some("Gimnasio nuevo.")).unwrap();
        // First exercise: nothing completed. Second: one set done, pain in the next.
        db.save_workout_set(s.exercises[0].sets[0].id, &hurts(4))
            .unwrap();
        db.save_workout_set(s.exercises[0].sets[1].id, &hurts(6))
            .unwrap();
        let second = &s.exercises[1].sets;
        db.complete_workout_set(second[0].id, &values(40.0, 8), "2026-12-07T10:20:00Z")
            .unwrap();
        db.save_workout_set(second[1].id, &hurts(7)).unwrap();
        db.close_workout(id, CloseAs::Completed, "2026-12-07T11:00:00Z")
            .unwrap();
        let after = db.workout(id).unwrap().unwrap();
        assert_eq!(
            after.note,
            Some(format!(
                "Gimnasio nuevo. Dolor 6/10 en {}.",
                s.exercises[0].exercise_name
            ))
        );
        assert_eq!(after.exercises[1].sets[0].values.pain, Some(7));
    }

    #[test]
    fn closed_session_never_reopens() {
        let (db, id, _) = finished();
        assert!(db
            .execute_raw(&format!("UPDATE workout_session SET status = 'in-progress', ended_at = NULL WHERE id = {id}"))
            .is_err());
        assert!(db
            .execute_raw(&format!(
                "UPDATE workout_session SET status = 'cancelled' WHERE id = {id}"
            ))
            .is_err());
        // Not even while unlocked.
        let res = db.execute_raw(&format!(
            "INSERT INTO workout_record_unlock VALUES ({id});
             UPDATE workout_session SET status = 'cancelled' WHERE id = {id};"
        ));
        assert!(res.is_err());
        assert_eq!(
            db.workout(id).unwrap().unwrap().status,
            WorkoutStatus::Completed
        );
    }

    #[test]
    fn delete_record_cascades_and_reopens_calendar_entry() {
        let (db, id, entry) = finished();
        assert!(db.exercise_target("barbell-back-squat").unwrap().is_some());
        assert_eq!(
            db.calendar_entry(entry).unwrap().unwrap().status,
            EntryStatus::Completed
        );
        assert!(db
            .delete_workout_record(id, "2026-12-11T09:00:00Z")
            .unwrap());
        assert!(db.workout(id).unwrap().is_none());
        for table in [
            "workout_exercise",
            "workout_set",
            "progression_decision",
            "workout_session",
        ] {
            let n: u32 = db
                .conn()
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 0, "{table}");
        }
        // Scenario "Objetivo de carga propuesto".
        assert!(db.exercise_target("barbell-back-squat").unwrap().is_none());
        assert!(db
            .last_exercise_sets("barbell-back-squat")
            .unwrap()
            .is_empty());
        // Scenario "Entrada del calendario": pending again, and now deletable.
        let e = db.calendar_entry(entry).unwrap().unwrap();
        assert_eq!(e.status, EntryStatus::Pending);
        assert_eq!(e.completed_at, None);
        assert_eq!(db.calendar_entry_workouts(entry).unwrap(), (false, false));
        assert!(db.delete_calendar_entry(entry).unwrap());
        assert!(!db.delete_workout_record(id, "t").unwrap());
    }

    #[test]
    fn delete_cancelled_record_clears_partial_mark() {
        let (db, id, entry, _) = setup();
        let s = db.workout(id).unwrap().unwrap();
        db.complete_workout_set(
            s.exercises[0].sets[0].id,
            &values(60.0, 10),
            "2026-12-07T10:10:00Z",
        )
        .unwrap();
        db.close_workout(id, CloseAs::Cancelled, "2026-12-07T10:30:00Z")
            .unwrap();
        assert_eq!(
            db.entries_with_partial_record(&[entry]).unwrap(),
            vec![entry]
        );
        assert!(db
            .delete_workout_record(id, "2026-12-11T09:00:00Z")
            .unwrap());
        assert!(db.entries_with_partial_record(&[entry]).unwrap().is_empty());
        assert_eq!(
            db.calendar_entry(entry).unwrap().unwrap().status,
            EntryStatus::Pending
        );
    }
}
