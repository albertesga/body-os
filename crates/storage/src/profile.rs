//! Repository for the user profile and onboarding choices.

use body_os_domain::profile::{
    EquipmentId, GoalId, Sex, TrainingExperience, UserProfile, UserProfileInput, Weekday,
};
use rusqlite::{params, Connection, OptionalExtension};

use crate::{Db, Result, StorageError};

fn corrupt(what: &str, value: impl std::fmt::Display) -> StorageError {
    StorageError::Corrupt(format!("{what}: {value}"))
}

fn ids<T>(conn: &Connection, sql: &str, parse: impl Fn(String) -> Result<T>) -> Result<Vec<T>> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    rows.map(|r| parse(r?)).collect()
}

impl Db {
    pub fn get_profile(&self) -> Result<Option<UserProfile>> {
        let conn = self.conn();
        read_profile(&conn)
    }

    /// Saves the whole onboarding atomically. `input` must already be validated
    /// (`UserProfileInput::validate`). `now` is an ISO 8601 UTC timestamp.
    ///
    /// `onboarding_completed_at` and `created_at` are set on the first save only;
    /// `age_recorded_at` changes only when the age changes.
    pub fn save_profile(&self, input: &UserProfileInput, now: &str) -> Result<UserProfile> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;

        let previous: Option<(u8, String)> = tx
            .query_row(
                "SELECT age_years, age_recorded_at FROM user_profile WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let age_recorded_at = match previous {
            Some((age, at)) if age == input.age_years => at,
            _ => now.to_string(),
        };

        tx.execute(
            "INSERT INTO user_profile (id, display_name, age_years, age_recorded_at, sex, height_m,
                body_mass_kg, waist_circumference_m, training_experience,
                preferred_session_duration_s, max_session_duration_s,
                onboarding_completed_at, created_at, updated_at)
             VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, ?11)
             ON CONFLICT (id) DO UPDATE SET
                display_name = excluded.display_name,
                age_years = excluded.age_years,
                age_recorded_at = excluded.age_recorded_at,
                sex = excluded.sex,
                height_m = excluded.height_m,
                body_mass_kg = excluded.body_mass_kg,
                waist_circumference_m = excluded.waist_circumference_m,
                training_experience = excluded.training_experience,
                preferred_session_duration_s = excluded.preferred_session_duration_s,
                max_session_duration_s = excluded.max_session_duration_s,
                updated_at = excluded.updated_at",
            params![
                input.display_name,
                input.age_years,
                age_recorded_at,
                input.sex.map(Sex::as_id),
                input.height_m,
                input.body_mass_kg,
                input.waist_circumference_m,
                input.training_experience.as_id(),
                input.preferred_session_duration_s,
                input.max_session_duration_s,
                now,
            ],
        )?;

        tx.execute("DELETE FROM user_equipment", [])?;
        for e in &input.equipment {
            tx.execute(
                "INSERT INTO user_equipment (equipment_id) VALUES (?1)",
                [e.as_id()],
            )?;
        }
        tx.execute("DELETE FROM user_goal", [])?;
        for g in &input.goals {
            tx.execute(
                "INSERT INTO user_goal (goal_id, is_primary) VALUES (?1, ?2)",
                params![g.as_id(), *g == input.primary_goal],
            )?;
        }
        tx.execute("DELETE FROM user_available_day", [])?;
        for d in &input.available_days {
            tx.execute(
                "INSERT INTO user_available_day (weekday) VALUES (?1)",
                [d.iso_number()],
            )?;
        }

        let saved =
            read_profile(&tx)?.ok_or_else(|| corrupt("perfil", "no encontrado tras guardar"))?;
        tx.commit()?;
        Ok(saved)
    }
}

fn read_profile(conn: &Connection) -> Result<Option<UserProfile>> {
    struct Row {
        display_name: String,
        age_years: u8,
        age_recorded_at: String,
        sex: Option<String>,
        height_m: f64,
        body_mass_kg: f64,
        waist_circumference_m: Option<f64>,
        training_experience: String,
        preferred_session_duration_s: u32,
        max_session_duration_s: u32,
        onboarding_completed_at: String,
        created_at: String,
        updated_at: String,
    }
    let row = conn
        .query_row(
            "SELECT display_name, age_years, age_recorded_at, sex, height_m, body_mass_kg,
                    waist_circumference_m, training_experience, preferred_session_duration_s,
                    max_session_duration_s, onboarding_completed_at, created_at, updated_at
             FROM user_profile WHERE id = 1",
            [],
            |r| {
                Ok(Row {
                    display_name: r.get(0)?,
                    age_years: r.get(1)?,
                    age_recorded_at: r.get(2)?,
                    sex: r.get(3)?,
                    height_m: r.get(4)?,
                    body_mass_kg: r.get(5)?,
                    waist_circumference_m: r.get(6)?,
                    training_experience: r.get(7)?,
                    preferred_session_duration_s: r.get(8)?,
                    max_session_duration_s: r.get(9)?,
                    onboarding_completed_at: r.get(10)?,
                    created_at: r.get(11)?,
                    updated_at: r.get(12)?,
                })
            },
        )
        .optional()?;
    let Some(row) = row else { return Ok(None) };

    let sex = match row.sex {
        None => None,
        Some(s) => Some(Sex::from_id(&s).ok_or_else(|| corrupt("sexo", &s))?),
    };
    let training_experience = TrainingExperience::from_id(&row.training_experience)
        .ok_or_else(|| corrupt("experiencia", &row.training_experience))?;
    let equipment = ids(
        conn,
        "SELECT equipment_id FROM user_equipment ORDER BY equipment_id",
        |s| EquipmentId::from_id(&s).ok_or_else(|| corrupt("equipamiento", &s)),
    )?;
    let mut equipment = equipment;
    equipment.sort();

    let mut goals = Vec::new();
    let mut primary_goal = None;
    {
        let mut stmt = conn.prepare("SELECT goal_id, is_primary FROM user_goal")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))?;
        for row in rows {
            let (id, is_primary) = row?;
            let goal = GoalId::from_id(&id).ok_or_else(|| corrupt("objetivo", &id))?;
            if is_primary {
                primary_goal = Some(goal);
            }
            goals.push(goal);
        }
    }
    goals.sort();
    let primary_goal = primary_goal.ok_or_else(|| corrupt("objetivo principal", "ausente"))?;

    let mut available_days = Vec::new();
    {
        let mut stmt = conn.prepare("SELECT weekday FROM user_available_day ORDER BY weekday")?;
        let rows = stmt.query_map([], |r| r.get::<_, u8>(0))?;
        for n in rows {
            let n = n?;
            available_days.push(Weekday::from_iso_number(n).ok_or_else(|| corrupt("día", n))?);
        }
    }

    Ok(Some(UserProfile {
        display_name: row.display_name,
        age_years: row.age_years,
        age_recorded_at: row.age_recorded_at,
        sex,
        height_m: row.height_m,
        body_mass_kg: row.body_mass_kg,
        waist_circumference_m: row.waist_circumference_m,
        training_experience,
        equipment,
        goals,
        primary_goal,
        available_days,
        preferred_session_duration_s: row.preferred_session_duration_s,
        max_session_duration_s: row.max_session_duration_s,
        onboarding_completed_at: row.onboarding_completed_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: &str = "2026-12-10T08:00:00Z";
    const T1: &str = "2026-12-11T09:30:00Z";

    fn input() -> UserProfileInput {
        UserProfileInput {
            display_name: "Alex".into(),
            age_years: 34,
            sex: None,
            height_m: 1.78,
            body_mass_kg: 74.5,
            waist_circumference_m: Some(0.82),
            training_experience: TrainingExperience::Intermediate,
            equipment: vec![
                EquipmentId::Dumbbell,
                EquipmentId::Band,
                EquipmentId::PullUpBar,
            ],
            goals: vec![GoalId::Strength, GoalId::Hypertrophy, GoalId::Mobility],
            primary_goal: GoalId::Hypertrophy,
            available_days: vec![Weekday::Monday, Weekday::Wednesday, Weekday::Friday],
            preferred_session_duration_s: 3600,
            max_session_duration_s: 5400,
        }
        .validate()
        .unwrap()
    }

    #[test]
    fn no_profile_before_onboarding() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.get_profile().unwrap(), None);
    }

    #[test]
    fn save_and_read_back_in_si_units() {
        let db = Db::open_in_memory().unwrap();
        let saved = db.save_profile(&input(), T0).unwrap();
        assert_eq!(saved.height_m, 1.78);
        assert_eq!(saved.body_mass_kg, 74.5);
        assert_eq!(saved.waist_circumference_m, Some(0.82));
        assert_eq!(saved.sex, None);
        assert_eq!(saved.primary_goal, GoalId::Hypertrophy);
        assert_eq!(saved.goals.len(), 3);
        assert_eq!(
            saved.available_days,
            vec![Weekday::Monday, Weekday::Wednesday, Weekday::Friday]
        );
        assert_eq!(saved.preferred_session_duration_s, 3600);
        assert_eq!(saved.onboarding_completed_at, T0);
        assert_eq!(db.get_profile().unwrap(), Some(saved));
    }

    #[test]
    fn editing_keeps_completion_date_and_other_values() {
        let db = Db::open_in_memory().unwrap();
        db.save_profile(&input(), T0).unwrap();
        let mut edited = input();
        edited.body_mass_kg = 72.0;
        edited.goals = vec![GoalId::Strength];
        edited.primary_goal = GoalId::Strength;
        let saved = db.save_profile(&edited, T1).unwrap();
        assert_eq!(saved.body_mass_kg, 72.0);
        assert_eq!(saved.height_m, 1.78);
        assert_eq!(saved.goals, vec![GoalId::Strength]);
        assert_eq!(saved.onboarding_completed_at, T0);
        assert_eq!(saved.created_at, T0);
        assert_eq!(saved.updated_at, T1);
        assert_eq!(saved.age_recorded_at, T0, "age unchanged keeps its date");

        let mut older = edited;
        older.age_years = 35;
        assert_eq!(db.save_profile(&older, T1).unwrap().age_recorded_at, T1);
    }

    #[test]
    fn failed_save_leaves_no_partial_data() {
        let db = Db::open_in_memory().unwrap();
        // Simulate a failure halfway through the transaction.
        db.execute_raw("DROP TABLE user_available_day").unwrap();
        assert!(db.save_profile(&input(), T0).is_err());
        db.execute_raw("CREATE TABLE user_available_day (weekday INTEGER PRIMARY KEY)")
            .unwrap();
        assert_eq!(db.get_profile().unwrap(), None);
        let n: u32 = db
            .conn()
            .query_row("SELECT count(*) FROM user_equipment", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn failed_edit_keeps_previous_profile() {
        let db = Db::open_in_memory().unwrap();
        let first = db.save_profile(&input(), T0).unwrap();
        db.execute_raw("DROP TABLE user_available_day").unwrap();
        let mut edited = input();
        edited.body_mass_kg = 90.0;
        assert!(db.save_profile(&edited, T1).is_err());
        db.execute_raw(
            "CREATE TABLE user_available_day (weekday INTEGER PRIMARY KEY);
             INSERT INTO user_available_day VALUES (1), (3), (5);",
        )
        .unwrap();
        assert_eq!(db.get_profile().unwrap(), Some(first));
    }

    #[test]
    fn profile_survives_reopening_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p.sqlite3");
        let saved = Db::open(&path).unwrap().save_profile(&input(), T0).unwrap();
        assert_eq!(Db::open(&path).unwrap().get_profile().unwrap(), Some(saved));
    }
}
