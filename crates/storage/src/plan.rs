//! Repositories for routines and their immutable versions, and plan settings.
//! Inputs arrive validated from the domain.

use body_os_domain::exercise::ValueRange;
use body_os_domain::plan::{
    RoutineItem, RoutineKind, RoutineSummary, RoutineVersion, RoutineVersionInput, SlotId,
};
use body_os_domain::profile::GoalId;
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

use crate::{Db, Result, StorageError};

fn corrupt(what: &str, raw: &str) -> StorageError {
    StorageError::Corrupt(format!("{what}: {raw}"))
}

fn range(min: Option<u32>, max: Option<u32>) -> Option<ValueRange> {
    Some(ValueRange {
        min: min?,
        max: max?,
    })
}

fn read_item(r: &Row<'_>) -> rusqlite::Result<(RoutineItem, Option<String>)> {
    Ok((
        RoutineItem {
            exercise_id: r.get(0)?,
            slot: None,
            proposed: r.get(2)?,
            sets: r.get(3)?,
            reps: range(r.get(4)?, r.get(5)?),
            duration_s: range(r.get(6)?, r.get(7)?),
            rir_target: r.get(8)?,
            rest_s: r.get(9)?,
            load_intent: r.get(10)?,
        },
        r.get(1)?,
    ))
}

/// Where a list of items is stored: a routine version or one calendar entry.
#[derive(Clone, Copy)]
pub(crate) enum ItemsOf {
    Version,
    Entry,
}

impl ItemsOf {
    fn table(self) -> (&'static str, &'static str) {
        match self {
            Self::Version => ("routine_item", "version_id"),
            Self::Entry => ("calendar_entry_item", "entry_id"),
        }
    }
}

pub(crate) fn read_items(conn: &Connection, of: ItemsOf, id: u32) -> Result<Vec<RoutineItem>> {
    let (table, key) = of.table();
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT exercise_id, slot, proposed, sets, reps_min, reps_max, duration_min_s, duration_max_s, rir_target, rest_s, load_intent
         FROM {table} WHERE {key} = ?1 ORDER BY position"
    ))?;
    let rows = stmt
        .query_map([id], read_item)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(mut item, slot)| {
            item.slot = match slot {
                None => None,
                Some(s) => Some(SlotId::from_id(&s).ok_or_else(|| corrupt("slot", &s))?),
            };
            Ok(item)
        })
        .collect()
}

pub(crate) fn insert_items(
    tx: &Transaction<'_>,
    of: ItemsOf,
    id: u32,
    items: &[RoutineItem],
) -> Result<()> {
    let (table, key) = of.table();
    let mut stmt = tx.prepare_cached(&format!(
        "INSERT INTO {table} ({key}, position, exercise_id, slot, proposed, sets, reps_min, reps_max,
           duration_min_s, duration_max_s, rir_target, rest_s, load_intent)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"
    ))?;
    for (pos, i) in items.iter().enumerate() {
        stmt.execute(params![
            id,
            pos as u32,
            i.exercise_id,
            i.slot.map(|s| s.as_id()),
            i.proposed,
            i.sets,
            i.reps.map(|r| r.min),
            i.reps.map(|r| r.max),
            i.duration_s.map(|r| r.min),
            i.duration_s.map(|r| r.max),
            i.rir_target,
            i.rest_s,
            i.load_intent,
        ])?;
    }
    Ok(())
}

const VERSION_COLS: &str =
    "id, routine_id, version, name, goal, target_duration_s, note, created_at";

fn read_version(conn: &Connection, r: &Row<'_>) -> Result<RoutineVersion> {
    let id: u32 = r.get(0)?;
    let goal: String = r.get(4)?;
    Ok(RoutineVersion {
        id,
        routine_id: r.get(1)?,
        version: r.get(2)?,
        name: r.get(3)?,
        goal: GoalId::from_id(&goal).ok_or_else(|| corrupt("goal", &goal))?,
        target_duration_s: r.get(5)?,
        note: r.get(6)?,
        created_at: r.get(7)?,
        items: read_items(conn, ItemsOf::Version, id)?,
    })
}

fn insert_version(
    tx: &Transaction<'_>,
    routine_id: u32,
    input: &RoutineVersionInput,
    goal: GoalId,
    now: &str,
) -> Result<u32> {
    let next: u32 = tx.query_row(
        "SELECT coalesce(max(version), 0) + 1 FROM routine_version WHERE routine_id = ?1",
        [routine_id],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT INTO routine_version (routine_id, version, name, goal, target_duration_s, note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![routine_id, next, input.name, goal.as_id(), input.target_duration_s, input.note, now],
    )?;
    let version_id = tx.last_insert_rowid() as u32;
    insert_items(tx, ItemsOf::Version, version_id, &input.items)?;
    Ok(version_id)
}

impl Db {
    /// Creates a routine with its first version. Returns the routine id.
    pub fn create_routine(
        &self,
        kind: RoutineKind,
        variant_of: Option<u32>,
        first: &RoutineVersionInput,
        goal: GoalId,
        now: &str,
    ) -> Result<u32> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO routine (kind, variant_of, created_at) VALUES (?1, ?2, ?3)",
            params![kind.as_id(), variant_of, now],
        )?;
        let id = tx.last_insert_rowid() as u32;
        insert_version(&tx, id, first, goal, now)?;
        tx.commit()?;
        Ok(id)
    }

    /// Saves a new version (never edits an old one). Returns its id.
    pub fn save_routine_version(
        &self,
        input: &RoutineVersionInput,
        goal: GoalId,
        now: &str,
    ) -> Result<u32> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let id = insert_version(&tx, input.routine_id, input, goal, now)?;
        tx.commit()?;
        Ok(id)
    }

    pub fn routine_versions(&self, routine_id: u32) -> Result<Vec<RoutineVersion>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {VERSION_COLS} FROM routine_version WHERE routine_id = ?1 ORDER BY version DESC"
        ))?;
        let mut rows = stmt.query([routine_id])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(read_version(&conn, r)?);
        }
        Ok(out)
    }

    pub fn routine_version(&self, version_id: u32) -> Result<Option<RoutineVersion>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {VERSION_COLS} FROM routine_version WHERE id = ?1"
        ))?;
        let mut rows = stmt.query([version_id])?;
        match rows.next()? {
            Some(r) => Ok(Some(read_version(&conn, r)?)),
            None => Ok(None),
        }
    }

    pub fn list_routines(&self, include_archived: bool) -> Result<Vec<RoutineSummary>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT r.id, r.kind, r.variant_of, r.archived_at IS NOT NULL, r.created_at,
                    (SELECT count(*) FROM routine_version WHERE routine_id = r.id),
                    v.{}
             FROM routine r JOIN routine_version v ON v.routine_id = r.id
               AND v.version = (SELECT max(version) FROM routine_version WHERE routine_id = r.id)
             WHERE ?1 OR r.archived_at IS NULL
             ORDER BY CASE r.kind WHEN 'a' THEN 0 WHEN 'b' THEN 1 ELSE 2 END, r.id",
            VERSION_COLS.replace(", ", ", v.")
        ))?;
        let mut rows = stmt.query([include_archived])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let kind: String = r.get(1)?;
            let current = {
                let id: u32 = r.get(6)?;
                let goal: String = r.get(10)?;
                RoutineVersion {
                    id,
                    routine_id: r.get(7)?,
                    version: r.get(8)?,
                    name: r.get(9)?,
                    goal: GoalId::from_id(&goal).ok_or_else(|| corrupt("goal", &goal))?,
                    target_duration_s: r.get(11)?,
                    note: r.get(12)?,
                    created_at: r.get(13)?,
                    items: read_items(&conn, ItemsOf::Version, id)?,
                }
            };
            out.push(RoutineSummary {
                id: r.get(0)?,
                kind: RoutineKind::from_id(&kind).ok_or_else(|| corrupt("kind", &kind))?,
                variant_of: r.get(2)?,
                archived: r.get(3)?,
                created_at: r.get(4)?,
                version_count: r.get(5)?,
                current,
            });
        }
        Ok(out)
    }

    pub fn routine(&self, id: u32) -> Result<Option<RoutineSummary>> {
        Ok(self.list_routines(true)?.into_iter().find(|r| r.id == id))
    }

    /// The routine of kind A or B: the active one or, without one, the last archived.
    pub fn routine_by_kind(&self, kind: RoutineKind) -> Result<Option<u32>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT id FROM routine WHERE kind = ?1 ORDER BY archived_at IS NOT NULL, archived_at DESC, id LIMIT 1",
                [kind.as_id()],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn set_routine_archived(&self, id: u32, archived: bool, now: &str) -> Result<bool> {
        let n = self.conn().execute(
            "UPDATE routine SET archived_at = CASE WHEN ?2 THEN coalesce(archived_at, ?3) ELSE NULL END WHERE id = ?1",
            params![id, archived, now],
        )?;
        Ok(n == 1)
    }

    pub fn indirect_factor(&self) -> Result<f64> {
        Ok(self.conn().query_row(
            "SELECT indirect_factor FROM plan_settings WHERE id = 1",
            [],
            |r| r.get(0),
        )?)
    }

    pub fn set_indirect_factor(&self, factor: f64) -> Result<()> {
        self.conn().execute(
            "UPDATE plan_settings SET indirect_factor = ?1 WHERE id = 1",
            [factor],
        )?;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn input(routine_id: u32, sets: u32) -> RoutineVersionInput {
        RoutineVersionInput {
            routine_id,
            name: "Workout A".into(),
            target_duration_s: 3600,
            items: vec![
                RoutineItem {
                    exercise_id: "barbell-bench-press".into(),
                    slot: Some(SlotId::HorizontalPush),
                    proposed: false,
                    sets,
                    reps: Some(ValueRange { min: 3, max: 6 }),
                    duration_s: None,
                    rir_target: Some(2),
                    rest_s: 150,
                    load_intent: Some("≥80 % 1RM".into()),
                },
                RoutineItem {
                    exercise_id: "front-plank".into(),
                    slot: None,
                    proposed: true,
                    sets: 2,
                    reps: None,
                    duration_s: Some(ValueRange { min: 20, max: 60 }),
                    rir_target: None,
                    rest_s: 60,
                    load_intent: None,
                },
            ],
            note: None,
        }
    }

    #[test]
    fn versions_are_kept_and_round_trip() {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .create_routine(RoutineKind::A, None, &input(0, 3), GoalId::Strength, "t0")
            .unwrap();
        db.save_routine_version(&input(id, 4), GoalId::Strength, "t1")
            .unwrap();
        db.save_routine_version(&input(id, 5), GoalId::Strength, "t2")
            .unwrap();
        let versions = db.routine_versions(id).unwrap();
        assert_eq!(
            versions.iter().map(|v| v.version).collect::<Vec<_>>(),
            vec![3, 2, 1]
        );
        assert_eq!(versions[2].items[0].sets, 3);
        assert_eq!(versions[0].items[0].sets, 5);
        assert_eq!(versions[0].items, input(id, 5).items);
        let list = db.list_routines(false).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].version_count, list[0].current.version), (3, 3));
        assert_eq!(
            db.routine_version(versions[2].id)
                .unwrap()
                .unwrap()
                .created_at,
            "t0"
        );
    }

    #[test]
    fn variants_archive_and_kind_lookup() {
        let db = Db::open_in_memory().unwrap();
        let a = db
            .create_routine(RoutineKind::A, None, &input(0, 3), GoalId::Strength, "t")
            .unwrap();
        let a2 = db
            .create_routine(
                RoutineKind::Extra,
                Some(a),
                &input(0, 3),
                GoalId::Strength,
                "t",
            )
            .unwrap();
        assert_eq!(db.routine(a2).unwrap().unwrap().variant_of, Some(a));
        assert_eq!(db.routine_by_kind(RoutineKind::A).unwrap(), Some(a));
        assert!(db.set_routine_archived(a, true, "t1").unwrap());
        // Archived, it is still the A to restore; an active one goes first.
        assert_eq!(db.routine_by_kind(RoutineKind::A).unwrap(), Some(a));
        assert_eq!(db.routine_by_kind(RoutineKind::B).unwrap(), None);
        assert_eq!(db.list_routines(false).unwrap().len(), 1);
        assert_eq!(db.list_routines(true).unwrap().len(), 2);
        assert!(!db.set_routine_archived(99, true, "t").unwrap());
    }

    #[test]
    fn schema_rejects_out_of_range_items() {
        let db = Db::open_in_memory().unwrap();
        let mut bad = input(0, 3);
        bad.items[0].sets = 0;
        assert!(db
            .create_routine(RoutineKind::A, None, &bad, GoalId::Strength, "t")
            .is_err());
        assert!(db.list_routines(true).unwrap().is_empty());
    }

    #[test]
    fn indirect_factor_setting() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.indirect_factor().unwrap(), 0.5);
        db.set_indirect_factor(0.25).unwrap();
        assert_eq!(db.indirect_factor().unwrap(), 0.25);
        assert!(db
            .execute_raw("UPDATE plan_settings SET indirect_factor = 2")
            .is_err());
    }
}
