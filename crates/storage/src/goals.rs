//! Goals repository: goals, stages, numeric milestones, attempts, media records and the
//! append-only history. Every write that changes a goal also inserts its history
//! entries in the same transaction. Inputs arrive validated from the domain.

use body_os_domain::assessment::{Direction, DisplayUnit, Side};
use body_os_domain::dashboard::TargetKind;
use body_os_domain::goals::goal::{GoalAttemptInput, StageInput};
use body_os_domain::goals::{
    Criterion, CriterionKind, FreeTarget, GoalAttempt, GoalCategory, GoalEvent, GoalEventKind,
    GoalKind, GoalMedia, GoalMilestone, GoalPriority, GoalRecord, GoalStage, GoalStatus, MediaKind,
    TargetRef,
};
use rusqlite::{params, OptionalExtension, Row, Transaction};

use crate::{Db, Result, StorageError};

/// A history entry to insert with a write.
#[derive(Debug, Clone, PartialEq)]
pub struct NewEvent {
    pub kind: GoalEventKind,
    pub label: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

impl NewEvent {
    pub fn new(kind: GoalEventKind) -> Self {
        Self {
            kind,
            label: None,
            from: None,
            to: None,
        }
    }

    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = Some(l.into());
        self
    }

    pub fn change(mut self, from: Option<String>, to: Option<String>) -> Self {
        self.from = from;
        self.to = to;
        self
    }
}

/// New title, priority, due date and (free goals) target.
#[derive(Debug, Clone, PartialEq)]
pub struct DetailsUpdate<'a> {
    pub title: &'a str,
    pub priority: GoalPriority,
    pub due_date: Option<&'a str>,
    pub target_si: Option<f64>,
}

/// A goal to insert (already validated).
#[derive(Debug, Clone, PartialEq)]
pub struct NewGoal {
    pub kind: GoalKind,
    pub title: String,
    pub category: GoalCategory,
    pub skill_id: Option<String>,
    pub target_ref: Option<TargetRef>,
    pub free: Option<FreeTarget>,
    pub start_stages: Option<u32>,
    pub due_date: Option<String>,
    pub priority: GoalPriority,
}

/// Stored media file of one goal (for the protocol and deletion).
#[derive(Debug, Clone, PartialEq)]
pub struct MediaFile {
    pub media: GoalMedia,
    pub goal_id: u32,
    pub file_name: String,
}

fn corrupt(what: &str) -> StorageError {
    StorageError::Corrupt(what.into())
}

fn id_of(tx: &Transaction, what: &str) -> Result<u32> {
    u32::try_from(tx.last_insert_rowid()).map_err(|_| corrupt(what))
}

fn insert_event(tx: &Transaction, goal_id: u32, at: &str, e: &NewEvent) -> Result<()> {
    tx.execute(
        "INSERT INTO goal_event (goal_id, at, kind, label, from_v, to_v) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![goal_id, at, e.kind.as_id(), e.label, e.from, e.to],
    )?;
    Ok(())
}

const GOAL_COLS: &str = "id, kind, title, category, skill_id, target_kind, ref_id, side, unit, \
     direction, start_si, target_si, due_date, priority, status, completed_at, created_at";

fn goal_row(r: &Row) -> rusqlite::Result<Result<GoalRecord>> {
    let kind: String = r.get(1)?;
    let category: String = r.get(3)?;
    let target_kind: Option<String> = r.get(5)?;
    let ref_id: Option<String> = r.get(6)?;
    let side: String = r.get(7)?;
    let unit: Option<String> = r.get(8)?;
    let direction: Option<String> = r.get(9)?;
    let start_si: Option<f64> = r.get(10)?;
    let target_si: Option<f64> = r.get(11)?;
    let priority: String = r.get(13)?;
    let status: String = r.get(14)?;
    let id: u32 = r.get(0)?;
    let title: String = r.get(2)?;
    let skill_id: Option<String> = r.get(4)?;
    let due_date: Option<String> = r.get(12)?;
    let completed_at: Option<String> = r.get(15)?;
    let created_at: String = r.get(16)?;
    Ok((|| {
        let kind = GoalKind::from_id(&kind).ok_or_else(|| corrupt("goal.kind"))?;
        let side = Side::from_id(&side).ok_or_else(|| corrupt("goal.side"))?;
        let target_ref = match (target_kind, ref_id) {
            (Some(k), Some(ref_id)) => Some(TargetRef {
                kind: TargetKind::from_id(&k).ok_or_else(|| corrupt("goal.target_kind"))?,
                ref_id,
                side,
            }),
            _ => None,
        };
        let free = match (kind, unit, direction, start_si, target_si) {
            (GoalKind::Free, Some(u), Some(d), Some(s), Some(t)) => Some(FreeTarget {
                unit: DisplayUnit::from_id(&u).ok_or_else(|| corrupt("goal.unit"))?,
                direction: Direction::from_id(&d).ok_or_else(|| corrupt("goal.direction"))?,
                start_si: s,
                target_si: t,
            }),
            _ => None,
        };
        let start_stages = match kind {
            GoalKind::Skill => start_si.map(|v| v as u32),
            _ => None,
        };
        Ok(GoalRecord {
            id,
            kind,
            title,
            category: GoalCategory::from_id(&category).ok_or_else(|| corrupt("goal.category"))?,
            skill_id,
            target_ref,
            free,
            start_stages,
            due_date,
            priority: GoalPriority::from_id(&priority).ok_or_else(|| corrupt("goal.priority"))?,
            status: GoalStatus::from_id(&status).ok_or_else(|| corrupt("goal.status"))?,
            completed_at,
            created_at,
        })
    })())
}

fn stage_row(r: &Row) -> rusqlite::Result<Result<GoalStage>> {
    let kind: Option<String> = r.get(3)?;
    let value: Option<f64> = r.get(4)?;
    let id: u32 = r.get(0)?;
    let position: u32 = r.get(1)?;
    let name: String = r.get(2)?;
    let reached_at: Option<String> = r.get(5)?;
    Ok((|| {
        let criterion = match (kind, value) {
            (Some(k), Some(v)) => Some(Criterion {
                kind: CriterionKind::from_id(&k).ok_or_else(|| corrupt("stage.criterion"))?,
                value: v,
            }),
            _ => None,
        };
        Ok(GoalStage {
            id,
            position,
            name,
            criterion,
            reached_at,
        })
    })())
}

fn media_row(r: &Row) -> rusqlite::Result<Result<MediaFile>> {
    let kind: String = r.get(2)?;
    let size: i64 = r.get(5)?;
    let media = (
        r.get::<_, u32>(0)?,
        r.get::<_, u32>(1)?,
        r.get::<_, String>(3)?,
    );
    let file_name: String = r.get(4)?;
    let created_at: String = r.get(6)?;
    let goal_id: u32 = r.get(7)?;
    Ok((|| {
        Ok(MediaFile {
            media: GoalMedia {
                id: media.0,
                attempt_id: media.1,
                kind: MediaKind::from_id(&kind).ok_or_else(|| corrupt("media.kind"))?,
                mime: media.2,
                size_bytes: u64::try_from(size).map_err(|_| corrupt("media.size"))?,
                created_at,
                available: true,
            },
            goal_id,
            file_name,
        })
    })())
}

const MEDIA_SELECT: &str = "SELECT m.id, m.attempt_id, m.kind, m.mime, m.file_name, m.size_bytes, \
     m.created_at, a.goal_id FROM goal_media m JOIN goal_attempt a ON a.id = m.attempt_id";

fn collect<T>(rows: Vec<Result<T>>) -> Result<Vec<T>> {
    rows.into_iter().collect()
}

impl Db {
    pub fn create_goal(
        &self,
        g: &NewGoal,
        stages: &[StageInput],
        initial_reached: u32,
        milestones: &[f64],
        now: &str,
    ) -> Result<u32> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let (target_kind, ref_id, side) = match &g.target_ref {
            Some(t) => (Some(t.kind.as_id()), Some(t.ref_id.as_str()), t.side),
            None => (None, None, Side::None),
        };
        let (unit, direction, start_si, target_si) = match (&g.free, g.start_stages) {
            (Some(f), _) => (
                Some(f.unit.as_id()),
                Some(f.direction.as_id()),
                Some(f.start_si),
                Some(f.target_si),
            ),
            (None, Some(n)) => (None, None, Some(f64::from(n)), None),
            _ => (None, None, None, None),
        };
        tx.execute(
            "INSERT INTO goal (kind, title, category, skill_id, target_kind, ref_id, side, unit, direction,
                               start_si, target_si, due_date, priority, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'active', ?14)",
            params![
                g.kind.as_id(),
                g.title,
                g.category.as_id(),
                g.skill_id,
                target_kind,
                ref_id,
                side.as_id(),
                unit,
                direction,
                start_si,
                target_si,
                g.due_date,
                g.priority.as_id(),
                now
            ],
        )?;
        let goal_id = id_of(&tx, "goal id")?;
        insert_event(
            &tx,
            goal_id,
            now,
            &NewEvent::new(GoalEventKind::Created).label(g.title.clone()),
        )?;
        for (i, s) in stages.iter().enumerate() {
            let reached = (i as u32) < initial_reached;
            tx.execute(
                "INSERT INTO goal_stage (goal_id, position, name, criterion_kind, criterion_value, reached_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    goal_id,
                    i as u32 + 1,
                    s.name,
                    s.criterion.map(|c| c.kind.as_id()),
                    s.criterion.map(|c| c.value),
                    reached.then_some(now)
                ],
            )?;
            if reached {
                insert_event(
                    &tx,
                    goal_id,
                    now,
                    &NewEvent::new(GoalEventKind::StageReached).label(s.name.clone()),
                )?;
            }
        }
        for v in milestones {
            tx.execute(
                "INSERT INTO goal_milestone (goal_id, value_si, created_at) VALUES (?1, ?2, ?3)",
                params![goal_id, v, now],
            )?;
        }
        tx.commit()?;
        Ok(goal_id)
    }

    pub fn goal(&self, id: u32) -> Result<Option<GoalRecord>> {
        let conn = self.conn();
        conn.query_row(
            &format!("SELECT {GOAL_COLS} FROM goal WHERE id = ?1"),
            [id],
            goal_row,
        )
        .optional()?
        .transpose()
    }

    pub fn list_goals(&self) -> Result<Vec<GoalRecord>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!("SELECT {GOAL_COLS} FROM goal ORDER BY id"))?;
        let rows = stmt
            .query_map([], goal_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        collect(rows)
    }

    /// Current progression (removed stages left out), by position.
    pub fn goal_stages(&self, goal_id: u32) -> Result<Vec<GoalStage>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, position, name, criterion_kind, criterion_value, reached_at FROM goal_stage
             WHERE goal_id = ?1 AND removed_at IS NULL ORDER BY position, id",
        )?;
        let rows = stmt
            .query_map([goal_id], stage_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        collect(rows)
    }

    pub fn goal_milestones(&self, goal_id: u32) -> Result<Vec<GoalMilestone>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, value_si FROM goal_milestone WHERE goal_id = ?1 AND removed_at IS NULL ORDER BY id",
        )?;
        let rows = stmt
            .query_map([goal_id], |r| {
                Ok(GoalMilestone {
                    id: r.get(0)?,
                    value_si: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Attempts of a goal, newest first, with their media (all marked available; the
    /// caller checks the files).
    pub fn goal_attempts(&self, goal_id: u32) -> Result<Vec<GoalAttempt>> {
        let media = self.goal_media_files(goal_id)?;
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, goal_id, stage_id, performed_at, performed_on, success, value_si, duration_s,
                    notes, practice, created_at
             FROM goal_attempt WHERE goal_id = ?1 ORDER BY performed_at DESC, id DESC",
        )?;
        let rows = stmt
            .query_map([goal_id], |r| {
                let id: u32 = r.get(0)?;
                Ok(GoalAttempt {
                    id,
                    goal_id: r.get(1)?,
                    stage_id: r.get(2)?,
                    performed_at: r.get(3)?,
                    performed_on: r.get(4)?,
                    success: r.get::<_, i64>(5)? == 1,
                    value_si: r.get(6)?,
                    duration_s: r.get(7)?,
                    notes: r.get(8)?,
                    practice: r.get::<_, i64>(9)? == 1,
                    created_at: r.get(10)?,
                    media: media
                        .iter()
                        .filter(|m| m.media.attempt_id == id)
                        .map(|m| m.media.clone())
                        .collect(),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn goal_media_files(&self, goal_id: u32) -> Result<Vec<MediaFile>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "{MEDIA_SELECT} WHERE a.goal_id = ?1 ORDER BY m.id"
        ))?;
        let rows = stmt
            .query_map([goal_id], media_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        collect(rows)
    }

    pub fn media_file(&self, media_id: u32) -> Result<Option<MediaFile>> {
        let conn = self.conn();
        conn.query_row(
            &format!("{MEDIA_SELECT} WHERE m.id = ?1"),
            [media_id],
            media_row,
        )
        .optional()?
        .transpose()
    }

    pub fn goal_events(&self, goal_id: u32) -> Result<Vec<GoalEvent>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, at, kind, label, from_v, to_v FROM goal_event WHERE goal_id = ?1 ORDER BY at, id",
        )?;
        let rows = stmt
            .query_map([goal_id], |r| {
                let kind: String = r.get(2)?;
                Ok((
                    r.get::<_, u32>(0)?,
                    r.get::<_, String>(1)?,
                    kind,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(id, at, kind, label, from, to)| {
                Ok(GoalEvent {
                    id,
                    at,
                    kind: GoalEventKind::from_id(&kind).ok_or_else(|| corrupt("event.kind"))?,
                    label,
                    from,
                    to,
                })
            })
            .collect()
    }

    /// Title, priority, due date and (free goals) target, with their history entries.
    pub fn update_goal_details(
        &self,
        goal_id: u32,
        d: &DetailsUpdate<'_>,
        events: &[NewEvent],
        now: &str,
    ) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE goal SET title = ?2, priority = ?3, due_date = ?4, target_si = COALESCE(?5, target_si)
             WHERE id = ?1",
            params![goal_id, d.title, d.priority.as_id(), d.due_date, d.target_si],
        )?;
        for e in events {
            insert_event(&tx, goal_id, now, e)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Adds history entries alone (e.g. a performance target changed elsewhere).
    pub fn add_goal_events(&self, goal_id: u32, events: &[NewEvent], now: &str) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for e in events {
            insert_event(&tx, goal_id, now, e)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Replaces the progression: listed existing stages are renamed and reordered,
    /// new ones inserted, missing ones marked removed (the caller has checked that no
    /// reached stage is removed and that every id belongs to the goal).
    pub fn replace_goal_stages(
        &self,
        goal_id: u32,
        stages: &[StageInput],
        now: &str,
    ) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let keep: Vec<u32> = stages.iter().filter_map(|s| s.id).collect();
        let current: Vec<u32> = {
            let mut stmt =
                tx.prepare("SELECT id FROM goal_stage WHERE goal_id = ?1 AND removed_at IS NULL")?;
            let ids = stmt
                .query_map([goal_id], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<u32>>>()?;
            ids
        };
        for id in current.iter().filter(|id| !keep.contains(id)) {
            let n = tx.execute(
                "UPDATE goal_stage SET removed_at = ?2 WHERE id = ?1 AND reached_at IS NULL",
                params![id, now],
            )?;
            if n != 1 {
                return Err(corrupt("etapa lograda no se puede quitar"));
            }
        }
        for (i, s) in stages.iter().enumerate() {
            let pos = i as u32 + 1;
            let kind = s.criterion.map(|c| c.kind.as_id());
            let value = s.criterion.map(|c| c.value);
            match s.id {
                Some(id) => {
                    let n = tx.execute(
                        "UPDATE goal_stage SET position = ?3, name = ?4, criterion_kind = ?5, criterion_value = ?6
                         WHERE id = ?1 AND goal_id = ?2 AND removed_at IS NULL",
                        params![id, goal_id, pos, s.name, kind, value],
                    )?;
                    if n != 1 {
                        return Err(corrupt("etapa de otro objetivo"));
                    }
                }
                None => {
                    tx.execute(
                        "INSERT INTO goal_stage (goal_id, position, name, criterion_kind, criterion_value)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![goal_id, pos, s.name, kind, value],
                    )?;
                }
            }
        }
        insert_event(
            &tx,
            goal_id,
            now,
            &NewEvent::new(GoalEventKind::StagesEdited).label(format!("{} etapas", stages.len())),
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn replace_goal_milestones(
        &self,
        goal_id: u32,
        values: &[f64],
        label: &str,
        now: &str,
    ) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE goal_milestone SET removed_at = ?2 WHERE goal_id = ?1 AND removed_at IS NULL",
            params![goal_id, now],
        )?;
        for v in values {
            tx.execute(
                "INSERT INTO goal_milestone (goal_id, value_si, created_at) VALUES (?1, ?2, ?3)",
                params![goal_id, v, now],
            )?;
        }
        insert_event(
            &tx,
            goal_id,
            now,
            &NewEvent::new(GoalEventKind::MilestonesEdited).label(label),
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_goal_status(
        &self,
        goal_id: u32,
        from: GoalStatus,
        to: GoalStatus,
        now: &str,
    ) -> Result<bool> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let completed_at = (to == GoalStatus::Completed).then_some(now);
        let n = tx.execute(
            "UPDATE goal SET status = ?3, completed_at = ?4 WHERE id = ?1 AND status = ?2",
            params![goal_id, from.as_id(), to.as_id(), completed_at],
        )?;
        if n == 1 {
            insert_event(
                &tx,
                goal_id,
                now,
                &NewEvent::new(GoalEventKind::StatusChanged)
                    .change(Some(from.as_id().into()), Some(to.as_id().into())),
            )?;
        }
        tx.commit()?;
        Ok(n == 1)
    }

    /// Marks (`reached_at` Some) or unmarks a stage of the goal.
    pub fn set_stage_reached(
        &self,
        goal_id: u32,
        stage_id: u32,
        reached_at: Option<&str>,
        now: &str,
    ) -> Result<bool> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let name: Option<String> = tx
            .query_row(
                "SELECT name FROM goal_stage WHERE id = ?1 AND goal_id = ?2 AND removed_at IS NULL",
                params![stage_id, goal_id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(name) = name else {
            return Ok(false);
        };
        tx.execute(
            "UPDATE goal_stage SET reached_at = ?2 WHERE id = ?1",
            params![stage_id, reached_at],
        )?;
        let kind = if reached_at.is_some() {
            GoalEventKind::StageReached
        } else {
            GoalEventKind::StageUnreached
        };
        insert_event(&tx, goal_id, now, &NewEvent::new(kind).label(name))?;
        tx.commit()?;
        Ok(true)
    }

    /// Inserts an attempt; when `reach_stage` the stage becomes reached at the
    /// attempt's instant (if it was not yet). Returns the attempt id.
    pub fn insert_goal_attempt(
        &self,
        a: &GoalAttemptInput,
        practice: bool,
        reach_stage: bool,
        label: &str,
        now: &str,
    ) -> Result<u32> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO goal_attempt (goal_id, stage_id, performed_at, performed_on, success, value_si,
                                       duration_s, notes, practice, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                a.goal_id,
                a.stage_id,
                a.performed_at,
                a.performed_on,
                a.success,
                a.value_si,
                a.duration_s,
                a.notes,
                practice,
                now
            ],
        )?;
        let id = id_of(&tx, "attempt id")?;
        insert_event(
            &tx,
            a.goal_id,
            &a.performed_at,
            &NewEvent::new(GoalEventKind::AttemptRecorded).label(label),
        )?;
        if let (true, Some(stage)) = (reach_stage, a.stage_id) {
            let name: Option<String> = tx
                .query_row(
                    "SELECT name FROM goal_stage WHERE id = ?1 AND goal_id = ?2 AND reached_at IS NULL AND removed_at IS NULL",
                    params![stage, a.goal_id],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(name) = name {
                tx.execute(
                    "UPDATE goal_stage SET reached_at = ?2 WHERE id = ?1",
                    params![stage, a.performed_at],
                )?;
                insert_event(
                    &tx,
                    a.goal_id,
                    &a.performed_at,
                    &NewEvent::new(GoalEventKind::StageReached).label(name),
                )?;
            }
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn goal_attempt_goal(&self, attempt_id: u32) -> Result<Option<u32>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT goal_id FROM goal_attempt WHERE id = ?1",
                [attempt_id],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn count_attempt_media(&self, attempt_id: u32) -> Result<usize> {
        let n: i64 = self.conn().query_row(
            "SELECT count(*) FROM goal_media WHERE attempt_id = ?1",
            [attempt_id],
            |r| r.get(0),
        )?;
        Ok(n as usize)
    }

    /// Deletes an attempt and its media records; returns the media file names so the
    /// caller removes the files. Stages stay as they are.
    pub fn delete_goal_attempt(
        &self,
        attempt_id: u32,
        label: &str,
        now: &str,
    ) -> Result<Option<Vec<String>>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let goal_id: Option<u32> = tx
            .query_row(
                "SELECT goal_id FROM goal_attempt WHERE id = ?1",
                [attempt_id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(goal_id) = goal_id else {
            return Ok(None);
        };
        let files: Vec<String> = {
            let mut stmt = tx.prepare("SELECT file_name FROM goal_media WHERE attempt_id = ?1")?;
            let f = stmt
                .query_map([attempt_id], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?;
            f
        };
        tx.execute("DELETE FROM goal_media WHERE attempt_id = ?1", [attempt_id])?;
        tx.execute("DELETE FROM goal_attempt WHERE id = ?1", [attempt_id])?;
        insert_event(
            &tx,
            goal_id,
            now,
            &NewEvent::new(GoalEventKind::AttemptDeleted).label(label),
        )?;
        tx.commit()?;
        Ok(Some(files))
    }

    pub fn insert_goal_media(
        &self,
        attempt_id: u32,
        mime: &str,
        file_name: &str,
        size_bytes: u64,
        max_per_attempt: usize,
        now: &str,
    ) -> Result<Option<u32>> {
        let kind = if mime.starts_with("video/") {
            MediaKind::Video
        } else {
            MediaKind::Photo
        };
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let goal_id: u32 = tx.query_row(
            "SELECT goal_id FROM goal_attempt WHERE id = ?1",
            [attempt_id],
            |r| r.get(0),
        )?;
        let count: i64 = tx.query_row(
            "SELECT count(*) FROM goal_media WHERE attempt_id = ?1",
            [attempt_id],
            |r| r.get(0),
        )?;
        if count as usize >= max_per_attempt {
            return Ok(None);
        }
        tx.execute(
            "INSERT INTO goal_media (attempt_id, kind, mime, file_name, size_bytes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                attempt_id,
                kind.as_id(),
                mime,
                file_name,
                i64::try_from(size_bytes).map_err(|_| corrupt("media size"))?,
                now
            ],
        )?;
        let id = id_of(&tx, "media id")?;
        let label = match kind {
            MediaKind::Photo => "Foto",
            MediaKind::Video => "Vídeo",
        };
        insert_event(
            &tx,
            goal_id,
            now,
            &NewEvent::new(GoalEventKind::MediaAdded).label(label),
        )?;
        tx.commit()?;
        Ok(Some(id))
    }

    /// File names of every registered media file (for orphan cleanup).
    pub fn media_file_names(&self) -> Result<std::collections::HashSet<String>> {
        let conn = self.conn();
        let mut st = conn.prepare("SELECT file_name FROM goal_media")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Removes a media record; returns its file name.
    pub fn delete_goal_media(&self, media_id: u32, now: &str) -> Result<Option<String>> {
        let Some(f) = self.media_file(media_id)? else {
            return Ok(None);
        };
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM goal_media WHERE id = ?1", [media_id])?;
        let label = match f.media.kind {
            MediaKind::Photo => "Foto",
            MediaKind::Video => "Vídeo",
        };
        insert_event(
            &tx,
            f.goal_id,
            now,
            &NewEvent::new(GoalEventKind::MediaRemoved).label(label),
        )?;
        tx.commit()?;
        Ok(Some(f.file_name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: &str = "2026-12-10T10:00:00Z";

    fn stage(name: &str) -> StageInput {
        StageInput {
            id: None,
            name: name.into(),
            criterion: None,
        }
    }

    fn skill_goal(db: &Db) -> u32 {
        db.create_goal(
            &NewGoal {
                kind: GoalKind::Skill,
                title: "L-sit".into(),
                category: GoalCategory::Calisthenics,
                skill_id: Some("l-sit".into()),
                target_ref: None,
                free: None,
                start_stages: Some(1),
                due_date: None,
                priority: GoalPriority::High,
            },
            &[
                stage("Support hold"),
                stage("Tuck L-sit"),
                stage("Full L-sit"),
            ],
            1,
            &[],
            NOW,
        )
        .unwrap()
    }

    fn attempt(goal_id: u32, stage_id: Option<u32>, at: &str) -> GoalAttemptInput {
        GoalAttemptInput {
            goal_id,
            stage_id,
            performed_at: at.into(),
            performed_on: at[..10].into(),
            success: true,
            value_si: None,
            duration_s: Some(12.0),
            notes: Some("codos bloqueados".into()),
        }
    }

    #[test]
    fn create_and_read_with_initial_stage() {
        let db = Db::open_in_memory().unwrap();
        let id = skill_goal(&db);
        let g = db.goal(id).unwrap().unwrap();
        assert_eq!(g.status, GoalStatus::Active);
        assert_eq!(g.start_stages, Some(1));
        let st = db.goal_stages(id).unwrap();
        assert_eq!(st.len(), 3);
        assert!(st[0].reached_at.is_some() && st[1].reached_at.is_none());
        let ev = db.goal_events(id).unwrap();
        assert_eq!(ev[0].kind, GoalEventKind::Created);
        assert_eq!(ev[1].kind, GoalEventKind::StageReached);
    }

    #[test]
    fn completed_goal_keeps_everything_and_reopens() {
        let db = Db::open_in_memory().unwrap();
        let id = skill_goal(&db);
        let s = db.goal_stages(id).unwrap();
        db.insert_goal_attempt(
            &attempt(id, Some(s[1].id), "2026-12-10T09:00:00Z"),
            false,
            true,
            "Tuck L-sit",
            NOW,
        )
        .unwrap();
        assert!(db
            .set_goal_status(id, GoalStatus::Active, GoalStatus::Completed, NOW)
            .unwrap());
        let g = db.goal(id).unwrap().unwrap();
        assert_eq!(g.completed_at.as_deref(), Some(NOW));
        assert_eq!(db.goal_attempts(id).unwrap().len(), 1);
        assert!(db
            .set_goal_status(id, GoalStatus::Completed, GoalStatus::Active, NOW)
            .unwrap());
        assert_eq!(db.goal(id).unwrap().unwrap().completed_at, None);
        let kinds: Vec<_> = db.goal_events(id).unwrap().iter().map(|e| e.kind).collect();
        assert_eq!(
            kinds
                .iter()
                .filter(|k| **k == GoalEventKind::StatusChanged)
                .count(),
            2
        );
        // Wrong "from" status does nothing.
        assert!(!db
            .set_goal_status(id, GoalStatus::Paused, GoalStatus::Active, NOW)
            .unwrap());
    }

    #[test]
    fn history_is_append_only_and_goals_are_never_deleted() {
        let db = Db::open_in_memory().unwrap();
        let id = skill_goal(&db);
        assert!(db.execute_raw("UPDATE goal_event SET label = 'x'").is_err());
        assert!(db.execute_raw("DELETE FROM goal_event").is_err());
        assert!(db
            .execute_raw(&format!("DELETE FROM goal WHERE id = {id}"))
            .is_err());
    }

    #[test]
    fn attempt_reaches_stage_once_and_delete_keeps_it() {
        let db = Db::open_in_memory().unwrap();
        let id = skill_goal(&db);
        let s = db.goal_stages(id).unwrap();
        let a = db
            .insert_goal_attempt(
                &attempt(id, Some(s[1].id), "2026-12-09T18:00:00Z"),
                false,
                true,
                "Tuck L-sit",
                NOW,
            )
            .unwrap();
        db.insert_goal_media(
            a,
            "video/mp4",
            &format!("{}.mp4", "a".repeat(32)),
            1000,
            1,
            NOW,
        )
        .unwrap()
        .expect("slot");
        assert_eq!(db.count_attempt_media(a).unwrap(), 1);
        // The per-attempt limit is enforced inside the transaction.
        let full = db
            .insert_goal_media(
                a,
                "image/jpeg",
                &format!("{}.jpg", "b".repeat(32)),
                10,
                1,
                NOW,
            )
            .unwrap();
        assert!(full.is_none());
        assert_eq!(db.media_file_names().unwrap().len(), 1);
        let st = db.goal_stages(id).unwrap();
        assert_eq!(st[1].reached_at.as_deref(), Some("2026-12-09T18:00:00Z"));
        let files = db
            .delete_goal_attempt(a, "Tuck L-sit", NOW)
            .unwrap()
            .unwrap();
        assert_eq!(files.len(), 1);
        assert!(db.goal_attempts(id).unwrap().is_empty());
        assert!(db.goal_stages(id).unwrap()[1].reached_at.is_some());
        let last = db.goal_events(id).unwrap().pop().unwrap();
        assert_eq!(last.kind, GoalEventKind::AttemptDeleted);
        assert_eq!(db.delete_goal_attempt(a, "x", NOW).unwrap(), None);
    }

    #[test]
    fn edit_progression_keeps_reached_and_marks_removed() {
        let db = Db::open_in_memory().unwrap();
        let id = skill_goal(&db);
        let s = db.goal_stages(id).unwrap();
        let edited = vec![
            StageInput {
                id: Some(s[0].id),
                name: "Support hold".into(),
                criterion: None,
            },
            StageInput {
                id: Some(s[1].id),
                name: "Tuck L-sit".into(),
                criterion: None,
            },
            stage("Tuck L-sit en paralelas"),
            StageInput {
                id: Some(s[2].id),
                name: "Full L-sit".into(),
                criterion: None,
            },
        ];
        db.replace_goal_stages(id, &edited, NOW).unwrap();
        let names: Vec<String> = db
            .goal_stages(id)
            .unwrap()
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(
            names,
            [
                "Support hold",
                "Tuck L-sit",
                "Tuck L-sit en paralelas",
                "Full L-sit"
            ]
        );
        // Removing the reached first stage fails and changes nothing.
        let without_first: Vec<StageInput> = db
            .goal_stages(id)
            .unwrap()
            .into_iter()
            .skip(1)
            .map(|s| StageInput {
                id: Some(s.id),
                name: s.name,
                criterion: None,
            })
            .collect();
        assert!(db.replace_goal_stages(id, &without_first, NOW).is_err());
        assert_eq!(db.goal_stages(id).unwrap().len(), 4);
    }

    #[test]
    fn free_goal_and_milestones() {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .create_goal(
                &NewGoal {
                    kind: GoalKind::Free,
                    title: "10 pull-ups".into(),
                    category: GoalCategory::Other,
                    skill_id: None,
                    target_ref: None,
                    free: Some(FreeTarget {
                        unit: DisplayUnit::Reps,
                        direction: Direction::HigherBetter,
                        start_si: 1.0,
                        target_si: 10.0,
                    }),
                    start_stages: None,
                    due_date: Some("2027-06-01".into()),
                    priority: GoalPriority::Medium,
                },
                &[],
                0,
                &[3.0, 5.0, 8.0],
                NOW,
            )
            .unwrap();
        let g = db.goal(id).unwrap().unwrap();
        assert_eq!(g.free.unwrap().target_si, 10.0);
        assert_eq!(db.goal_milestones(id).unwrap().len(), 3);
        db.replace_goal_milestones(id, &[5.0], "5", NOW).unwrap();
        assert_eq!(db.goal_milestones(id).unwrap().len(), 1);
        db.update_goal_details(
            id,
            &DetailsUpdate {
                title: "12 pull-ups",
                priority: GoalPriority::High,
                due_date: None,
                target_si: Some(12.0),
            },
            &[NewEvent::new(GoalEventKind::TargetChanged)],
            NOW,
        )
        .unwrap();
        let g = db.goal(id).unwrap().unwrap();
        assert_eq!(
            (g.title.as_str(), g.free.unwrap().target_si, g.due_date),
            ("12 pull-ups", 12.0, None)
        );
    }

    #[test]
    fn performance_goal_points_to_a_destination() {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .create_goal(
                &NewGoal {
                    kind: GoalKind::Performance,
                    title: "10 m en 1,80 s".into(),
                    category: GoalCategory::Performance,
                    skill_id: None,
                    target_ref: Some(TargetRef {
                        kind: TargetKind::Assessment,
                        ref_id: "grip-strength".into(),
                        side: Side::Left,
                    }),
                    free: None,
                    start_stages: None,
                    due_date: None,
                    priority: GoalPriority::Low,
                },
                &[],
                0,
                &[],
                NOW,
            )
            .unwrap();
        let t = db.goal(id).unwrap().unwrap().target_ref.unwrap();
        assert_eq!((t.ref_id.as_str(), t.side), ("grip-strength", Side::Left));
        // A performance goal without destination is rejected by the schema.
        assert!(db
            .execute_raw("INSERT INTO goal (kind, title, category, priority, status, created_at) VALUES ('performance', 'x', 'performance', 'low', 'active', 't')")
            .is_err());
    }
}
