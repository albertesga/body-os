//! Phase plans of goals: main practice and support exercises with their dose. A goal is
//! seeded once (catalog copy at creation, or for goals created before migration 0013);
//! `goal_plan_seed` records it so a plan the user emptied is never filled again.

use body_os_domain::exercise::ValueRange;
use body_os_domain::goals::plan::{Dose, NewPlanItem, PhaseRef, PlanBasis, PlanItem, PlanRole};
use rusqlite::{params, OptionalExtension, Row, Transaction};

use crate::{Db, Result, StorageError};

fn corrupt(what: &str) -> StorageError {
    StorageError::Corrupt(format!("goal_plan_item: {what}"))
}

const COLS: &str =
    "id, stage_id, milestone_id, phase_final, role, exercise_id, name, sets_min, sets_max,
    reps_min, reps_max, seconds_min, seconds_max, per_side, rest_s, days_min, days_max, rir_target,
    cues, basis, updated_at";

fn range(min: Option<u32>, max: Option<u32>) -> Option<ValueRange> {
    match (min, max) {
        (Some(min), Some(max)) => Some(ValueRange { min, max }),
        _ => None,
    }
}

fn item_row(r: &Row) -> rusqlite::Result<Result<(PhaseRef, PlanItem)>> {
    let stage: Option<u32> = r.get(1)?;
    let milestone: Option<u32> = r.get(2)?;
    let fin: bool = r.get(3)?;
    let role: String = r.get(4)?;
    let cues: String = r.get(18)?;
    let basis: String = r.get(19)?;
    let item = (|| -> rusqlite::Result<_> {
        Ok((
            r.get::<_, u32>(0)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, Option<String>>(6)?,
            Dose {
                sets: ValueRange {
                    min: r.get(7)?,
                    max: r.get(8)?,
                },
                reps: range(r.get(9)?, r.get(10)?),
                seconds: range(r.get(11)?, r.get(12)?),
                per_side: r.get(13)?,
                rest_s: r.get(14)?,
                days_per_week: ValueRange {
                    min: r.get(15)?,
                    max: r.get(16)?,
                },
            },
            r.get::<_, Option<u32>>(17)?,
            r.get::<_, String>(20)?,
        ))
    })()?;
    Ok((|| {
        let key = match (stage, milestone, fin) {
            (Some(stage_id), None, false) => PhaseRef::Stage { stage_id },
            (None, Some(milestone_id), false) => PhaseRef::Milestone { milestone_id },
            (None, None, true) => PhaseRef::Final,
            _ => return Err(corrupt("phase")),
        };
        let (id, exercise_id, name, dose, rir_target, updated_at) = item;
        Ok((
            key,
            PlanItem {
                id,
                role: PlanRole::from_id(&role).ok_or_else(|| corrupt("role"))?,
                exercise_id,
                name,
                dose,
                rir_target,
                cues: serde_json::from_str(&cues).map_err(|_| corrupt("cues"))?,
                basis: PlanBasis::from_id(&basis).ok_or_else(|| corrupt("basis"))?,
                updated_at,
            },
        ))
    })())
}

fn phase_cols(p: PhaseRef) -> (Option<u32>, Option<u32>, bool) {
    match p {
        PhaseRef::Stage { stage_id } => (Some(stage_id), None, false),
        PhaseRef::Milestone { milestone_id } => (None, Some(milestone_id), false),
        PhaseRef::Final => (None, None, true),
    }
}

/// The phase is live and belongs to the goal.
fn phase_belongs(tx: &Transaction, goal_id: u32, p: PhaseRef) -> Result<bool> {
    let found = match p {
        PhaseRef::Stage { stage_id } => tx
            .query_row(
                "SELECT 1 FROM goal_stage WHERE id = ?1 AND goal_id = ?2 AND removed_at IS NULL",
                params![stage_id, goal_id],
                |_| Ok(()),
            )
            .optional()?
            .is_some(),
        PhaseRef::Milestone { milestone_id } => tx
            .query_row(
                "SELECT 1 FROM goal_milestone WHERE id = ?1 AND goal_id = ?2 AND removed_at IS NULL",
                params![milestone_id, goal_id],
                |_| Ok(()),
            )
            .optional()?
            .is_some(),
        PhaseRef::Final => tx
            .query_row("SELECT 1 FROM goal WHERE id = ?1", [goal_id], |_| Ok(()))
            .optional()?
            .is_some(),
    };
    Ok(found)
}

fn insert_items(
    tx: &Transaction,
    goal_id: u32,
    p: PhaseRef,
    items: &[NewPlanItem],
    now: &str,
) -> Result<()> {
    let (stage, milestone, fin) = phase_cols(p);
    for (i, it) in items.iter().enumerate() {
        let cues = serde_json::to_string(&it.cues).map_err(|_| corrupt("cues"))?;
        tx.execute(
            "INSERT INTO goal_plan_item (goal_id, stage_id, milestone_id, phase_final, position, role,
                 exercise_id, name, sets_min, sets_max, reps_min, reps_max, seconds_min, seconds_max,
                 per_side, rest_s, days_min, days_max, rir_target, cues, basis, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
            params![
                goal_id,
                stage,
                milestone,
                fin,
                i as u32 + 1,
                it.role.as_id(),
                it.exercise_id,
                it.name,
                it.dose.sets.min,
                it.dose.sets.max,
                it.dose.reps.map(|r| r.min),
                it.dose.reps.map(|r| r.max),
                it.dose.seconds.map(|r| r.min),
                it.dose.seconds.map(|r| r.max),
                it.dose.per_side,
                it.dose.rest_s,
                it.dose.days_per_week.min,
                it.dose.days_per_week.max,
                it.rir_target,
                cues,
                it.basis.as_id(),
                now
            ],
        )?;
    }
    Ok(())
}

impl Db {
    /// Every stored plan item of a goal with its phase, by phase and position. Items of
    /// removed stages or milestones are included; callers keep the live phases.
    pub fn goal_plan_items(&self, goal_id: u32) -> Result<Vec<(PhaseRef, PlanItem)>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLS} FROM goal_plan_item WHERE goal_id = ?1 ORDER BY stage_id, milestone_id, phase_final, position, id"
        ))?;
        let rows = stmt
            .query_map([goal_id], item_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().collect()
    }

    /// Replaces the plan of one phase in one transaction. Returns false (and changes
    /// nothing) when the phase is not a live phase of the goal.
    pub fn replace_phase_plan(
        &self,
        goal_id: u32,
        phase: PhaseRef,
        items: &[NewPlanItem],
        now: &str,
    ) -> Result<bool> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        if !phase_belongs(&tx, goal_id, phase)? {
            return Ok(false);
        }
        let (stage, milestone, fin) = phase_cols(phase);
        tx.execute(
            "DELETE FROM goal_plan_item WHERE goal_id = ?1 AND stage_id IS ?2 AND milestone_id IS ?3 AND phase_final = ?4",
            params![goal_id, stage, milestone, fin],
        )?;
        insert_items(&tx, goal_id, phase, items, now)?;
        tx.commit()?;
        Ok(true)
    }

    /// The phase is a live phase of the goal (stage or milestone not removed).
    pub fn phase_is_live(&self, goal_id: u32, phase: PhaseRef) -> Result<bool> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        phase_belongs(&tx, goal_id, phase)
    }

    /// Goals that never received their plan.
    pub fn unseeded_goals(&self) -> Result<Vec<u32>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id FROM goal WHERE id NOT IN (SELECT goal_id FROM goal_plan_seed) ORDER BY id",
        )?;
        let ids = stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<u32>>>()?;
        Ok(ids)
    }

    /// Stores the initial plan of a goal once. Returns false if it was already seeded
    /// (nothing changes). Phases that are not live phases of the goal are skipped.
    pub fn seed_goal_plan(
        &self,
        goal_id: u32,
        plans: &[(PhaseRef, Vec<NewPlanItem>)],
        now: &str,
    ) -> Result<bool> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let n = tx.execute(
            "INSERT OR IGNORE INTO goal_plan_seed (goal_id, seeded_at) VALUES (?1, ?2)",
            params![goal_id, now],
        )?;
        if n == 0 {
            return Ok(false);
        }
        for (phase, items) in plans {
            if phase_belongs(&tx, goal_id, *phase)? {
                insert_items(&tx, goal_id, *phase, items, now)?;
            }
        }
        tx.commit()?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use body_os_domain::goals::goal::StageInput;
    use body_os_domain::goals::{GoalCategory, GoalKind, GoalPriority};

    use crate::NewGoal;

    fn r(min: u32, max: u32) -> ValueRange {
        ValueRange { min, max }
    }

    fn practice(s: u32) -> NewPlanItem {
        NewPlanItem {
            role: PlanRole::Practice,
            exercise_id: None,
            name: None,
            dose: Dose {
                sets: r(3, 5),
                reps: None,
                seconds: Some(r(s, s + 5)),
                per_side: false,
                rest_s: 90,
                days_per_week: r(3, 4),
            },
            rir_target: None,
            cues: vec!["Codos bloqueados".into(), "Hombros abajo".into()],
            basis: PlanBasis::Catalog,
        }
    }

    fn support(id: &str) -> NewPlanItem {
        NewPlanItem {
            role: PlanRole::Support,
            exercise_id: Some(id.into()),
            name: None,
            dose: Dose {
                sets: r(3, 3),
                reps: Some(r(8, 12)),
                seconds: None,
                per_side: false,
                rest_s: 90,
                days_per_week: r(2, 3),
            },
            rir_target: Some(2),
            cues: vec![],
            basis: PlanBasis::Prescription,
        }
    }

    fn skill_goal(db: &Db) -> u32 {
        let stages: Vec<StageInput> = ["Tuck", "Full"]
            .iter()
            .map(|n| StageInput {
                id: None,
                name: n.to_string(),
                criterion: None,
            })
            .collect();
        db.create_goal(
            &NewGoal {
                kind: GoalKind::Skill,
                title: "L-sit".into(),
                category: GoalCategory::Calisthenics,
                skill_id: Some("l-sit".into()),
                target_ref: None,
                free: None,
                start_stages: Some(0),
                due_date: None,
                priority: GoalPriority::Medium,
            },
            &stages,
            0,
            &[],
            "2026-12-11T10:00:00Z",
        )
        .unwrap()
    }

    #[test]
    fn seed_once_replace_and_reject_foreign_phases() {
        let db = Db::open_in_memory().unwrap();
        let g = skill_goal(&db);
        let stages = db.goal_stages(g).unwrap();
        let s1 = PhaseRef::Stage {
            stage_id: stages[0].id,
        };
        assert_eq!(db.unseeded_goals().unwrap(), vec![g]);
        let plans = vec![(s1, vec![practice(10), support("hanging-knee-raise")])];
        assert!(db.seed_goal_plan(g, &plans, "t").unwrap());
        assert!(!db.seed_goal_plan(g, &plans, "t").unwrap());
        assert!(db.unseeded_goals().unwrap().is_empty());
        let items = db.goal_plan_items(g).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].0, s1);
        assert_eq!(items[0].1.dose.seconds, Some(r(10, 15)));
        assert_eq!(
            items[1].1.exercise_id.as_deref(),
            Some("hanging-knee-raise")
        );
        assert_eq!(items[1].1.rir_target, Some(2));

        // Replace the phase: only that phase changes.
        let mut mine = practice(15);
        mine.basis = PlanBasis::User;
        assert!(db.replace_phase_plan(g, s1, &[mine], "t2").unwrap());
        let items = db.goal_plan_items(g).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].1.basis, PlanBasis::User);
        // A stage of another goal or a removed milestone is refused.
        let other = skill_goal(&db);
        assert!(!db
            .replace_phase_plan(other, s1, &[practice(10)], "t")
            .unwrap());
        assert!(!db
            .replace_phase_plan(g, PhaseRef::Milestone { milestone_id: 99 }, &[], "t")
            .unwrap());
    }

    #[test]
    fn schema_rejects_inconsistent_rows() {
        let db = Db::open_in_memory().unwrap();
        let g = skill_goal(&db);
        let base = "INSERT INTO goal_plan_item (goal_id, stage_id, milestone_id, phase_final, position, role, exercise_id, sets_min, sets_max, reps_min, reps_max, seconds_min, seconds_max, per_side, rest_s, days_min, days_max, basis, updated_at) VALUES";
        // Two phases at once.
        assert!(db
            .execute_raw(&format!("{base} ({g}, 1, NULL, 1, 1, 'practice', NULL, 3, 3, 5, 5, NULL, NULL, 0, 90, 2, 3, 'user', 't')"))
            .is_err());
        // Reps and seconds together.
        assert!(db
            .execute_raw(&format!("{base} ({g}, 1, NULL, 0, 1, 'practice', NULL, 3, 3, 5, 5, 5, 5, 0, 90, 2, 3, 'user', 't')"))
            .is_err());
        // Support without exercise.
        assert!(db
            .execute_raw(&format!("{base} ({g}, 1, NULL, 0, 1, 'support', NULL, 3, 3, 5, 5, NULL, NULL, 0, 90, 2, 3, 'user', 't')"))
            .is_err());
        // Zero sets.
        assert!(db
            .execute_raw(&format!("{base} ({g}, 1, NULL, 0, 1, 'practice', NULL, 0, 3, 5, 5, NULL, NULL, 0, 90, 2, 3, 'user', 't')"))
            .is_err());
        assert!(db
            .execute_raw(&format!("{base} ({g}, 1, NULL, 0, 1, 'practice', NULL, 3, 3, 5, 5, NULL, NULL, 0, 90, 2, 3, 'user', 't')"))
            .is_ok());
    }
}
