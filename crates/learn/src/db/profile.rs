//! Repository for the learning profile. Every save is atomic and writes an immutable snapshot.
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;

use crate::domain::profile::*;
use crate::domain::profile_rules;
use crate::error::{AppError, AppResult, Issue};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResult {
    pub profile: LearningProfile,
    pub warnings: Vec<Issue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotMeta {
    pub id: i64,
    pub created_at: String,
    pub schema_version: i64,
}

pub fn load_catalog(conn: &Connection) -> AppResult<Vec<LearningDomain>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, is_builtin FROM learning_domain WHERE archived_at IS NULL ORDER BY sort_order, created_at, id",
    )?;
    let mut domains = stmt
        .query_map([], |r| {
            Ok(LearningDomain {
                id: r.get(0)?,
                name: r.get(1)?,
                is_builtin: r.get(2)?,
                options: vec![],
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut opt = conn.prepare(
        "SELECT id, group_key, key, label, is_builtin FROM domain_option WHERE domain_id = ?1 ORDER BY group_key, sort_order, id",
    )?;
    for d in &mut domains {
        d.options = opt
            .query_map([&d.id], |r| {
                Ok(DomainOption {
                    id: r.get(0)?,
                    group_key: r.get(1)?,
                    key: r.get(2)?,
                    label: r.get(3)?,
                    is_builtin: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }
    Ok(domains)
}

fn json<T: serde::de::DeserializeOwned>(s: String) -> rusqlite::Result<T> {
    serde_json::from_str(&s).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

pub fn load(conn: &Connection) -> AppResult<LearningProfile> {
    let (nickname, ui_language, step, completed_at): (String, String, u8, Option<String>) = conn.query_row(
        "SELECT nickname, ui_language, onboarding_step, onboarding_completed_at FROM user_profile WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let preferred_time_slots: Vec<String> = conn
        .query_row(
            "SELECT value_json FROM learning_preference WHERE key = 'preferred_time_slots'",
            [],
            |r| json(r.get(0)?),
        )
        .optional()?
        .unwrap_or_default();

    let catalog = load_catalog(conn)?;
    let mut domain_configs = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT c.domain_id, c.is_selected, c.priority_rank, c.interest_level, c.perceived_level,
                    c.weekly_minutes, c.preferred_format, c.study_material,
                    ifnull((SELECT g.description FROM learning_goal g WHERE g.domain_id = c.domain_id AND g.skill_key IS NULL), '')
             FROM user_domain_config c JOIN learning_domain d ON d.id = c.domain_id
             WHERE d.archived_at IS NULL ORDER BY d.sort_order, d.created_at, d.id",
        )?;
        let mut opts = conn.prepare(
            "SELECT option_id, importance FROM user_domain_option WHERE domain_id = ?1 ORDER BY option_id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let format: String = r.get(6)?;
                Ok(DomainConfig {
                    domain_id: r.get(0)?,
                    is_selected: r.get(1)?,
                    priority_rank: r.get(2)?,
                    interest_level: r.get(3)?,
                    perceived_level: r.get(4)?,
                    weekly_minutes: r.get(5)?,
                    preferred_format: SessionType::parse(&format).unwrap_or(SessionType::Focus),
                    study_material: r.get(7)?,
                    desired_outcome: r.get(8)?,
                    selected_options: vec![],
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        for mut c in rows {
            c.selected_options = opts
                .query_map([&c.domain_id], |r| {
                    Ok(SelectedOption {
                        option_id: r.get(0)?,
                        importance: r.get(1)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            domain_configs.push(c);
        }
    }

    let goals = conn
        .prepare(
            "SELECT domain_id, skill_key, framework, current_level, target_level FROM learning_goal
             WHERE framework IS NOT NULL ORDER BY domain_id, skill_key IS NOT NULL, skill_key",
        )?
        .query_map([], |r| {
            Ok(LevelGoal {
                domain_id: r.get(0)?,
                skill_key: r.get(1)?,
                framework: r.get(2)?,
                current_level: r.get(3)?,
                target_level: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let availability = conn
        .prepare("SELECT day_of_week, is_study_day, available_minutes FROM weekly_availability ORDER BY day_of_week")?
        .query_map([], |r| {
            Ok(AvailabilityDay {
                day_of_week: r.get(0)?,
                is_study_day: r.get(1)?,
                available_minutes: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let sessions = conn
        .prepare(
            "SELECT session_type, enabled, default_minutes, preferred_days_json, default_activity, sources_json
             FROM session_preference ORDER BY CASE session_type WHEN 'focus' THEN 0 WHEN 'video' THEN 1 ELSE 2 END",
        )?
        .query_map([], |r| {
            let t: String = r.get(0)?;
            Ok(SessionPreference {
                session_type: SessionType::parse(&t).unwrap_or(SessionType::Focus),
                enabled: r.get(1)?,
                default_minutes: r.get(2)?,
                preferred_days: json(r.get(3)?)?,
                default_activity: r.get(4)?,
                sources: json(r.get(5)?)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let budget = conn.query_row(
        "SELECT daily_minutes, sessions_per_week, weekly_minutes, review_share_pct, max_new_concepts FROM learning_budget WHERE id = 1",
        [],
        |r| {
            Ok(LearningBudget {
                daily_minutes: r.get(0)?,
                sessions_per_week: r.get(1)?,
                weekly_minutes: r.get(2)?,
                review_share_pct: r.get(3)?,
                max_new_concepts: r.get(4)?,
            })
        },
    )?;

    Ok(LearningProfile {
        data: ProfileData {
            profile: PersonalProfile {
                nickname,
                ui_language,
                preferred_time_slots,
            },
            domain_configs,
            goals,
            availability,
            sessions,
            budget,
        },
        catalog,
        onboarding_step: step,
        onboarding_completed_at: completed_at,
    })
}

/// Validates and persists the whole profile in one transaction, plus a snapshot.
pub fn save(conn: &mut Connection, input: &SaveProfileInput) -> AppResult<SaveResult> {
    let catalog = load_catalog(conn)?;
    let validation =
        profile_rules::validate(&input.data, input.completed_step, input.complete, &catalog);
    if !validation.is_ok() {
        return Err(AppError::issues(validation.errors));
    }
    let tx = conn.transaction()?;
    write(&tx, input)?;
    let profile = load(&tx)?;
    let schema_version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    tx.execute(
        "INSERT INTO profile_snapshot (schema_version, payload_json) VALUES (?1, ?2)",
        params![
            schema_version,
            serde_json::to_string(&SnapshotPayload::from(&profile))?
        ],
    )?;
    tx.commit()?;
    Ok(SaveResult {
        profile,
        warnings: validation.warnings,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SnapshotPayload<'a> {
    data: &'a ProfileData,
    onboarding_step: u8,
    onboarding_completed_at: &'a Option<String>,
}

impl<'a> From<&'a LearningProfile> for SnapshotPayload<'a> {
    fn from(p: &'a LearningProfile) -> Self {
        Self {
            data: &p.data,
            onboarding_step: p.onboarding_step,
            onboarding_completed_at: &p.onboarding_completed_at,
        }
    }
}

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

fn write(tx: &Transaction, input: &SaveProfileInput) -> AppResult<()> {
    let d = &input.data;
    // The step only moves forward; completion is set once and kept.
    tx.execute(
        &format!(
            "UPDATE user_profile SET nickname = ?1, ui_language = ?2,
               onboarding_step = max(onboarding_step, ?3),
               onboarding_completed_at = CASE WHEN ?4 THEN ifnull(onboarding_completed_at, {NOW}) ELSE onboarding_completed_at END,
               updated_at = {NOW}
             WHERE id = 1"
        ),
        params![d.profile.nickname.trim(), d.profile.ui_language, input.completed_step, input.complete],
    )?;
    tx.execute(
        &format!(
            "INSERT INTO learning_preference (key, value_json) VALUES ('preferred_time_slots', ?1)
             ON CONFLICT (key) DO UPDATE SET value_json = excluded.value_json, updated_at = {NOW}"
        ),
        [serde_json::to_string(&d.profile.preferred_time_slots)?],
    )?;

    for c in &d.domain_configs {
        tx.execute(
            &format!(
                "INSERT INTO user_domain_config (domain_id, is_selected, priority_rank, interest_level, perceived_level,
                   weekly_minutes, preferred_format, study_material, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, {NOW})
                 ON CONFLICT (domain_id) DO UPDATE SET is_selected = excluded.is_selected,
                   priority_rank = excluded.priority_rank, interest_level = excluded.interest_level,
                   perceived_level = excluded.perceived_level, weekly_minutes = excluded.weekly_minutes,
                   preferred_format = excluded.preferred_format, study_material = excluded.study_material,
                   updated_at = excluded.updated_at"
            ),
            params![
                c.domain_id,
                c.is_selected,
                c.priority_rank,
                c.interest_level,
                c.perceived_level,
                c.weekly_minutes,
                c.preferred_format.as_str(),
                c.study_material.trim()
            ],
        )?;
        tx.execute(
            "DELETE FROM user_domain_option WHERE domain_id = ?1",
            [&c.domain_id],
        )?;
        for o in &c.selected_options {
            tx.execute(
                "INSERT INTO user_domain_option (domain_id, option_id, importance) VALUES (?1, ?2, ?3)",
                params![c.domain_id, o.option_id, o.importance],
            )?;
        }
    }

    // Current goals are replaced; their history lives in profile_snapshot.
    tx.execute("DELETE FROM learning_goal", [])?;
    for c in &d.domain_configs {
        let overall = d
            .goals
            .iter()
            .find(|g| g.domain_id == c.domain_id && g.skill_key.is_none());
        if c.desired_outcome.trim().is_empty() && overall.is_none() {
            continue;
        }
        tx.execute(
            "INSERT INTO learning_goal (domain_id, skill_key, framework, current_level, target_level, description)
             VALUES (?1, NULL, ?2, ?3, ?4, ?5)",
            params![
                c.domain_id,
                overall.and_then(|g| g.framework.clone()),
                overall.and_then(|g| g.current_level.clone()),
                overall.and_then(|g| g.target_level.clone()),
                c.desired_outcome.trim()
            ],
        )?;
    }
    for g in d.goals.iter().filter(|g| g.skill_key.is_some()) {
        tx.execute(
            "INSERT INTO learning_goal (domain_id, skill_key, framework, current_level, target_level) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![g.domain_id, g.skill_key, g.framework, g.current_level, g.target_level],
        )?;
    }
    // Overall goals for domains without a config entry in this payload.
    for g in d.goals.iter().filter(|g| {
        g.skill_key.is_none() && !d.domain_configs.iter().any(|c| c.domain_id == g.domain_id)
    }) {
        tx.execute(
            "INSERT INTO learning_goal (domain_id, skill_key, framework, current_level, target_level) VALUES (?1, NULL, ?2, ?3, ?4)",
            params![g.domain_id, g.framework, g.current_level, g.target_level],
        )?;
    }

    for a in &d.availability {
        tx.execute(
            "UPDATE weekly_availability SET is_study_day = ?2, available_minutes = ?3 WHERE day_of_week = ?1",
            params![a.day_of_week, a.is_study_day, a.available_minutes],
        )?;
    }
    for s in &d.sessions {
        tx.execute(
            "UPDATE session_preference SET enabled = ?2, default_minutes = ?3, preferred_days_json = ?4,
               default_activity = ?5, sources_json = ?6 WHERE session_type = ?1",
            params![
                s.session_type.as_str(),
                s.enabled,
                s.default_minutes,
                serde_json::to_string(&s.preferred_days)?,
                s.default_activity.trim(),
                serde_json::to_string(&s.sources)?
            ],
        )?;
    }
    let b = &d.budget;
    tx.execute(
        "UPDATE learning_budget SET daily_minutes = ?1, sessions_per_week = ?2, weekly_minutes = ?3,
           review_share_pct = ?4, max_new_concepts = ?5 WHERE id = 1",
        params![b.daily_minutes, b.sessions_per_week, b.weekly_minutes, b.review_share_pct, b.max_new_concepts],
    )?;
    Ok(())
}

/// Names are equal if they match ignoring case and accents ("Inglés" = "ingles").
fn same_name(a: &str, b: &str) -> bool {
    slugify(a) == slugify(b)
}

fn validate_name(name: &str, max: usize) -> AppResult<String> {
    let name = name.trim();
    let len = name.chars().count();
    if len == 0 || len > max {
        return Err(AppError::issues(vec![Issue::new(
            "name",
            format!("El nombre debe tener entre 1 y {max} caracteres"),
        )]));
    }
    if crate::domain::profile_rules::has_unsafe_chars(name) {
        return Err(AppError::issues(vec![Issue::new(
            "name",
            "Contiene caracteres no permitidos",
        )]));
    }
    Ok(name.to_string())
}

/// Creates a user-defined domain (data only, no schema change) with an unselected config row.
pub fn create_custom_domain(conn: &mut Connection, name: &str) -> AppResult<LearningDomain> {
    let name = validate_name(name, 40)?;
    let tx = conn.transaction()?;
    // Case-insensitive comparison done in Rust: SQLite's lower() only folds ASCII.
    // Compared against names and ids, so "english" collides with the built-in "Inglés" (id english).
    let existing = tx
        .prepare("SELECT id, name FROM learning_domain")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    if existing
        .iter()
        .any(|(id, n)| same_name(n, &name) || *id == slugify(&name))
    {
        return Err(AppError::issues(vec![Issue::new(
            "name",
            format!("Ya existe un dominio llamado «{name}»"),
        )]));
    }
    let base = slugify(&name);
    let mut id = base.clone();
    let mut n = 2;
    while tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM learning_domain WHERE id = ?1)",
        [&id],
        |r| r.get::<_, bool>(0),
    )? {
        id = format!("{base}-{n}");
        n += 1;
    }
    tx.execute(
        "INSERT INTO learning_domain (id, name, is_builtin, sort_order) VALUES (?1, ?2, 0, 1000)",
        params![id, name],
    )?;
    tx.execute(
        "INSERT INTO user_domain_config (domain_id) VALUES (?1)",
        [&id],
    )?;
    tx.commit()?;
    Ok(LearningDomain {
        id,
        name,
        is_builtin: false,
        options: vec![],
    })
}

/// Adds a custom option (topic, period, style…) to a domain.
pub fn add_domain_option(
    conn: &mut Connection,
    domain_id: &str,
    group_key: &str,
    label: &str,
) -> AppResult<DomainOption> {
    let label = validate_name(label, 80)?;
    let tx = conn.transaction()?;
    let domain_exists: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM learning_domain WHERE id = ?1 AND archived_at IS NULL)",
        [domain_id],
        |r| r.get(0),
    )?;
    if !domain_exists {
        return Err(AppError::NotFound("Dominio desconocido".into()));
    }
    let group_known: bool = group_key == GENERIC_GROUP
        || tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM domain_option WHERE domain_id = ?1 AND group_key = ?2)",
            params![domain_id, group_key],
            |r| r.get(0),
        )?;
    if !group_known {
        return Err(AppError::issues(vec![Issue::new(
            "groupKey",
            "Grupo de opciones no válido",
        )]));
    }
    let existing = tx
        .prepare("SELECT key, label FROM domain_option WHERE domain_id = ?1")?
        .query_map([domain_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    if existing
        .iter()
        .any(|(key, l)| same_name(l, &label) || *key == slugify(&label).replace('-', "_"))
    {
        return Err(AppError::issues(vec![Issue::new(
            "label",
            format!("«{label}» ya existe en este dominio"),
        )]));
    }
    let base = format!("custom-{}", slugify(&label));
    let mut key = base.clone();
    let mut n = 2;
    while tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM domain_option WHERE domain_id = ?1 AND group_key = ?2 AND key = ?3)",
        params![domain_id, group_key, key],
        |r| r.get::<_, bool>(0),
    )? {
        key = format!("{base}-{n}");
        n += 1;
    }
    tx.execute(
        "INSERT INTO domain_option (domain_id, group_key, key, label, is_builtin) VALUES (?1, ?2, ?3, ?4, 0)",
        params![domain_id, group_key, key, label],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(DomainOption {
        id,
        group_key: group_key.to_string(),
        key,
        label,
        is_builtin: false,
    })
}

pub fn list_snapshots(conn: &Connection, limit: u32) -> AppResult<Vec<SnapshotMeta>> {
    let limit = limit.clamp(1, 500);
    let rows = conn
        .prepare(
            "SELECT id, created_at, schema_version FROM profile_snapshot ORDER BY id DESC LIMIT ?1",
        )?
        .query_map([limit], |r| {
            Ok(SnapshotMeta {
                id: r.get(0)?,
                created_at: r.get(1)?,
                schema_version: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

#[cfg(test)]
#[path = "profile_tests.rs"]
mod tests;
