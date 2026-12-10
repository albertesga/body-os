//! Repositories for the user's own exercises, favorites and exercise selection.
//! Inputs arrive validated from the domain; ids of the catalog are not checked here.

use body_os_domain::exercise::{
    ActiveSelection, CustomExerciseInput, CustomExerciseMuscleInput, CustomExerciseRecord,
    EquipmentKind, ExerciseLevel, MovementPattern, Participation, PrescriptionKind, SelectionEntry,
    SelectionPeriod, SelectionRole, ValidCustomExercise,
};
use rusqlite::{params, OptionalExtension, Transaction};

use crate::{Db, Result, StorageError};

fn parse<T>(v: Option<T>, what: &str, raw: &str) -> Result<T> {
    v.ok_or_else(|| StorageError::Corrupt(format!("{what}: {raw}")))
}

fn write_children(tx: &Transaction<'_>, id: &str, input: &CustomExerciseInput) -> Result<()> {
    tx.execute(
        "DELETE FROM custom_exercise_muscle WHERE exercise_id = ?1",
        [id],
    )?;
    tx.execute(
        "DELETE FROM custom_exercise_equipment WHERE exercise_id = ?1",
        [id],
    )?;
    for m in &input.muscles {
        tx.execute(
            "INSERT INTO custom_exercise_muscle (exercise_id, muscle_id, participation) VALUES (?1, ?2, ?3)",
            params![id, m.muscle_id, m.participation.as_id()],
        )?;
    }
    for e in &input.equipment {
        tx.execute(
            "INSERT INTO custom_exercise_equipment (exercise_id, equipment) VALUES (?1, ?2)",
            params![id, e.as_id()],
        )?;
    }
    Ok(())
}

impl Db {
    /// Creates a custom exercise. Returns `Ok(false)` if the id already exists.
    pub fn insert_custom_exercise(
        &self,
        id: &str,
        input: &ValidCustomExercise,
        now: &str,
    ) -> Result<bool> {
        let i = input.get();
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let n = tx.execute(
            "INSERT OR IGNORE INTO custom_exercise (id, name, pattern, level, prescription_kind, notes, based_on, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            params![id, i.name, i.pattern.as_id(), i.level.as_id(), i.prescription_kind.as_id(), i.notes, i.based_on, now],
        )?;
        if n == 0 {
            return Ok(false);
        }
        write_children(&tx, id, i)?;
        tx.commit()?;
        Ok(true)
    }

    /// Replaces a custom exercise's data. Returns `Ok(false)` if it does not exist.
    pub fn update_custom_exercise(
        &self,
        id: &str,
        input: &ValidCustomExercise,
        now: &str,
    ) -> Result<bool> {
        let i = input.get();
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let n = tx.execute(
            "UPDATE custom_exercise SET name = ?2, pattern = ?3, level = ?4, prescription_kind = ?5, notes = ?6, based_on = ?7, updated_at = ?8 WHERE id = ?1",
            params![id, i.name, i.pattern.as_id(), i.level.as_id(), i.prescription_kind.as_id(), i.notes, i.based_on, now],
        )?;
        if n == 0 {
            return Ok(false);
        }
        write_children(&tx, id, i)?;
        tx.commit()?;
        Ok(true)
    }

    /// Archives or restores. Never deletes, so history keeps resolving the name.
    pub fn set_custom_exercise_archived(
        &self,
        id: &str,
        archived: bool,
        now: &str,
    ) -> Result<bool> {
        let n = self.conn().execute(
            "UPDATE custom_exercise SET archived_at = CASE WHEN ?2 THEN coalesce(archived_at, ?3) ELSE NULL END, updated_at = ?3 WHERE id = ?1",
            params![id, archived, now],
        )?;
        Ok(n == 1)
    }

    pub fn list_custom_exercises(&self) -> Result<Vec<CustomExerciseRecord>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, name, pattern, level, prescription_kind, notes, based_on, archived_at IS NOT NULL FROM custom_exercise ORDER BY created_at, id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, bool>(7)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut muscles = conn.prepare(
            "SELECT muscle_id, participation FROM custom_exercise_muscle WHERE exercise_id = ?1 ORDER BY rowid",
        )?;
        let mut equipment =
            conn.prepare("SELECT equipment FROM custom_exercise_equipment WHERE exercise_id = ?1 ORDER BY equipment")?;
        let mut out = Vec::with_capacity(rows.len());
        for (id, name, pattern, level, kind, notes, based_on, archived) in rows {
            let ms = muscles
                .query_map([&id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?
                .into_iter()
                .map(|(m, p)| {
                    Ok(CustomExerciseMuscleInput {
                        participation: parse(Participation::from_id(&p), "participation", &p)?,
                        muscle_id: m,
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            let eq = equipment
                .query_map([&id], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?
                .into_iter()
                .map(|e| parse(EquipmentKind::from_id(&e), "equipment", &e))
                .collect::<Result<Vec<_>>>()?;
            out.push(CustomExerciseRecord {
                input: CustomExerciseInput {
                    name,
                    pattern: parse(MovementPattern::from_id(&pattern), "pattern", &pattern)?,
                    equipment: eq,
                    level: parse(ExerciseLevel::from_id(&level), "level", &level)?,
                    prescription_kind: parse(
                        PrescriptionKind::from_id(&kind),
                        "prescription_kind",
                        &kind,
                    )?,
                    muscles: ms,
                    notes,
                    based_on,
                },
                id,
                archived,
            });
        }
        Ok(out)
    }

    pub fn custom_exercise_exists(&self, id: &str) -> Result<bool> {
        Ok(self
            .conn()
            .query_row("SELECT 1 FROM custom_exercise WHERE id = ?1", [id], |_| {
                Ok(())
            })
            .optional()?
            .is_some())
    }

    pub fn list_favorites(&self) -> Result<Vec<String>> {
        let conn = self.conn();
        let mut stmt =
            conn.prepare("SELECT exercise_id FROM exercise_favorite ORDER BY exercise_id")?;
        let ids = stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(ids)
    }

    pub fn set_favorite(
        &self,
        exercise_id: &str,
        favorite: bool,
        now: &str,
    ) -> Result<Vec<String>> {
        if favorite {
            self.conn().execute(
                "INSERT OR IGNORE INTO exercise_favorite (exercise_id, created_at) VALUES (?1, ?2)",
                params![exercise_id, now],
            )?;
        } else {
            self.conn().execute(
                "DELETE FROM exercise_favorite WHERE exercise_id = ?1",
                [exercise_id],
            )?;
        }
        self.list_favorites()
    }

    pub fn get_active_exercise_selection(&self) -> Result<Vec<ActiveSelection>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT muscle_id, exercise_id, role, alternative_for, started_at FROM user_exercise_selection
             WHERE ended_at IS NULL ORDER BY muscle_id, CASE role WHEN 'reference' THEN 0 WHEN 'secondary' THEN 1 ELSE 2 END, started_at, id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get(3)?,
                    r.get(4)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<(String, String, String, Option<String>, String)>>>()?;
        rows.into_iter()
            .map(
                |(muscle_id, exercise_id, role, alternative_for, started_at)| {
                    Ok(ActiveSelection {
                        role: parse(SelectionRole::from_id(&role), "role", &role)?,
                        muscle_id,
                        exercise_id,
                        alternative_for,
                        started_at,
                    })
                },
            )
            .collect()
    }

    /// Replaces the active selection of one muscle. Unchanged entries keep their
    /// period; changed or removed ones are closed with `now`; new ones are opened.
    /// Nothing is deleted. Returns the whole active selection.
    pub fn set_muscle_exercises(
        &self,
        muscle_id: &str,
        entries: &[SelectionEntry],
        now: &str,
    ) -> Result<Vec<ActiveSelection>> {
        {
            let mut conn = self.conn();
            let tx = conn.transaction()?;
            let current = {
                let mut stmt = tx.prepare(
                    "SELECT id, exercise_id, role, alternative_for FROM user_exercise_selection WHERE muscle_id = ?1 AND ended_at IS NULL",
                )?;
                let rows = stmt
                    .query_map([muscle_id], |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                            r.get::<_, Option<String>>(3)?,
                        ))
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows
            };
            let mut kept = Vec::new();
            for (row_id, ex, role, alt) in &current {
                let same = entries.iter().any(|e| {
                    &e.exercise_id == ex && e.role.as_id() == role && &e.alternative_for == alt
                });
                if same {
                    kept.push(ex.clone());
                } else {
                    tx.execute(
                        "UPDATE user_exercise_selection SET ended_at = ?2 WHERE id = ?1",
                        params![row_id, now],
                    )?;
                }
            }
            for e in entries.iter().filter(|e| !kept.contains(&e.exercise_id)) {
                tx.execute(
                    "INSERT INTO user_exercise_selection (muscle_id, exercise_id, role, alternative_for, started_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![muscle_id, e.exercise_id, e.role.as_id(), e.alternative_for, now],
                )?;
            }
            tx.commit()?;
        }
        self.get_active_exercise_selection()
    }

    /// All periods of one muscle, newest first.
    pub fn get_selection_history(&self, muscle_id: &str) -> Result<Vec<SelectionPeriod>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT exercise_id, role, alternative_for, started_at, ended_at FROM user_exercise_selection
             WHERE muscle_id = ?1 ORDER BY started_at DESC, id DESC",
        )?;
        let rows = stmt
            .query_map([muscle_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect::<rusqlite::Result<Vec<(String, String, Option<String>, String, Option<String>)>>>()?;
        rows.into_iter()
            .map(
                |(exercise_id, role, alternative_for, started_at, ended_at)| {
                    Ok(SelectionPeriod {
                        role: parse(SelectionRole::from_id(&role), "role", &role)?,
                        exercise_id,
                        alternative_for,
                        started_at,
                        ended_at,
                    })
                },
            )
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use body_os_domain::anatomy::AnatomyCatalog;
    use body_os_domain::exercise::{ExerciseCatalog, SelectionRole::*};

    use super::*;

    fn valid() -> ValidCustomExercise {
        CustomExerciseInput {
            name: "Press en máquina del gimnasio X".into(),
            pattern: MovementPattern::HorizontalPush,
            equipment: vec![EquipmentKind::Machine],
            level: ExerciseLevel::Beginner,
            prescription_kind: PrescriptionKind::Compound,
            muscles: vec![
                CustomExerciseMuscleInput {
                    muscle_id: "pectoralis-major".into(),
                    participation: Participation::Primary,
                },
                CustomExerciseMuscleInput {
                    muscle_id: "triceps-brachii".into(),
                    participation: Participation::Secondary,
                },
            ],
            notes: Some("Asiento en 4".into()),
            based_on: Some("machine-chest-press".into()),
        }
        .validate(ExerciseCatalog::bundled(), AnatomyCatalog::bundled())
        .unwrap()
    }

    fn e(id: &str, role: SelectionRole, alt: Option<&str>) -> SelectionEntry {
        SelectionEntry {
            exercise_id: id.into(),
            role,
            alternative_for: alt.map(Into::into),
        }
    }

    #[test]
    fn custom_exercise_round_trip_and_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.sqlite3");
        {
            let db = Db::open(&path).unwrap();
            assert!(db
                .insert_custom_exercise("custom-1", &valid(), "t0")
                .unwrap());
            assert!(!db
                .insert_custom_exercise("custom-1", &valid(), "t0")
                .unwrap());
        }
        let db = Db::open(&path).unwrap();
        let list = db.list_custom_exercises().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].input, *valid().get());
        assert!(!list[0].archived);
    }

    #[test]
    fn edit_archive_restore() {
        let db = Db::open_in_memory().unwrap();
        db.insert_custom_exercise("custom-1", &valid(), "t0")
            .unwrap();
        let mut changed = valid().get().clone();
        changed.name = "Otro".into();
        changed.muscles.truncate(1);
        let changed = changed
            .validate(ExerciseCatalog::bundled(), AnatomyCatalog::bundled())
            .unwrap();
        assert!(db
            .update_custom_exercise("custom-1", &changed, "t1")
            .unwrap());
        assert!(!db
            .update_custom_exercise("custom-2", &changed, "t1")
            .unwrap());
        let r = &db.list_custom_exercises().unwrap()[0];
        assert_eq!(r.input.name, "Otro");
        assert_eq!(r.input.muscles.len(), 1);
        assert!(db
            .set_custom_exercise_archived("custom-1", true, "t2")
            .unwrap());
        assert!(db.list_custom_exercises().unwrap()[0].archived);
        assert!(db
            .set_custom_exercise_archived("custom-1", false, "t3")
            .unwrap());
        assert!(!db.list_custom_exercises().unwrap()[0].archived);
        assert!(db.custom_exercise_exists("custom-1").unwrap());
    }

    #[test]
    fn favorites_persist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f.sqlite3");
        {
            let db = Db::open(&path).unwrap();
            db.set_favorite("pull-up", true, "t0").unwrap();
            db.set_favorite("pull-up", true, "t0").unwrap();
            db.set_favorite("leg-press", true, "t0").unwrap();
            assert_eq!(
                db.set_favorite("leg-press", false, "t1").unwrap(),
                vec!["pull-up".to_string()]
            );
        }
        assert_eq!(
            Db::open(&path).unwrap().list_favorites().unwrap(),
            vec!["pull-up".to_string()]
        );
    }

    #[test]
    fn change_reference_keeps_history() {
        let db = Db::open_in_memory().unwrap();
        db.set_muscle_exercises(
            "pectoralis-major",
            &[
                e("barbell-bench-press", Reference, None),
                e("dumbbell-fly", Secondary, None),
            ],
            "t0",
        )
        .unwrap();
        let active = db
            .set_muscle_exercises(
                "pectoralis-major",
                &[
                    e("dumbbell-bench-press", Reference, None),
                    e("dumbbell-fly", Secondary, None),
                ],
                "t1",
            )
            .unwrap();
        assert_eq!(active.len(), 2);
        assert_eq!(active[0].exercise_id, "dumbbell-bench-press");
        assert_eq!(
            active[1].started_at, "t0",
            "unchanged entry keeps its period"
        );
        let h = db.get_selection_history("pectoralis-major").unwrap();
        let bench = h
            .iter()
            .find(|p| p.exercise_id == "barbell-bench-press")
            .unwrap();
        assert_eq!(
            (bench.role, bench.ended_at.as_deref()),
            (Reference, Some("t1"))
        );
        assert!(h
            .iter()
            .any(|p| p.exercise_id == "dumbbell-bench-press" && p.ended_at.is_none()));
    }

    #[test]
    fn swap_reference_between_two_selected_exercises() {
        let db = Db::open_in_memory().unwrap();
        db.set_muscle_exercises("quadriceps", &[e("leg-press", Reference, None)], "t0")
            .unwrap();
        let a = db
            .set_muscle_exercises(
                "quadriceps",
                &[
                    e("barbell-back-squat", Reference, None),
                    e("leg-press", Secondary, None),
                ],
                "t1",
            )
            .unwrap();
        assert_eq!(a[0].exercise_id, "barbell-back-squat");
        assert_eq!(a[1].role, Secondary);
    }

    #[test]
    fn remove_and_add_again_shows_two_periods_and_muscles_are_independent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.sqlite3");
        {
            let db = Db::open(&path).unwrap();
            db.set_muscle_exercises("latissimus-dorsi", &[e("pull-up", Reference, None)], "t0")
                .unwrap();
            db.set_muscle_exercises("biceps-brachii", &[e("pull-up", Secondary, None)], "t0")
                .unwrap();
            db.set_muscle_exercises("latissimus-dorsi", &[], "t1")
                .unwrap();
            db.set_muscle_exercises("latissimus-dorsi", &[e("pull-up", Reference, None)], "t2")
                .unwrap();
        }
        let db = Db::open(&path).unwrap();
        let h = db.get_selection_history("latissimus-dorsi").unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].ended_at, None);
        assert_eq!(h[1].ended_at.as_deref(), Some("t1"));
        assert_eq!(db.get_active_exercise_selection().unwrap().len(), 2);
    }
}
