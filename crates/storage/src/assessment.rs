//! Monthly Assessment repository: custom metrics (versioned), immutable measurements
//! with corrections, and pre-test checks. Independent from workout tables.

use body_os_domain::assessment::compare::Point;
use body_os_domain::assessment::custom::{CustomMetric, CustomMetricInput};
use body_os_domain::assessment::readiness::{ReadinessCheck, ReadinessItem, ReadinessOutcome};
use body_os_domain::assessment::result::{
    side_difference, Conditions, Measurement, ScoredAttempt, ScoredSide, ValidResult,
};
use body_os_domain::assessment::{
    Direction, DisplayUnit, EvidenceClass, GripType, Intensity, MeasurementSource, MetricCategory,
    MetricOrigin, Side, StopReason, TimingMethod, ValueKind,
};
use body_os_domain::workout::e1rm::E1rmExclusion;
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::{Db, Result, StorageError};

fn corrupt(what: &str, raw: &str) -> StorageError {
    StorageError::Corrupt(format!("{what}: {raw}"))
}

fn parse<T>(raw: String, what: &str, f: fn(&str) -> Option<T>) -> Result<T> {
    f(&raw).ok_or_else(|| corrupt(what, &raw))
}

fn parse_opt<T>(raw: Option<String>, what: &str, f: fn(&str) -> Option<T>) -> Result<Option<T>> {
    raw.map(|r| parse(r, what, f)).transpose()
}

const CUSTOM_COLS: &str =
    "m.id, v.version, v.name, v.category, m.display_unit, m.direction, m.per_side,
    v.intensity, v.protocol, v.notes, m.archived_at IS NOT NULL";

const LATEST_VERSION: &str = "JOIN assessment_custom_metric_version v ON v.metric_id = m.id
    AND v.version = (SELECT max(version) FROM assessment_custom_metric_version WHERE metric_id = m.id)";

fn custom_from_row(r: &Row<'_>) -> rusqlite::Result<(CustomMetricRaw, bool)> {
    Ok((
        CustomMetricRaw {
            id: r.get(0)?,
            version: r.get(1)?,
            name: r.get(2)?,
            category: r.get(3)?,
            display_unit: r.get(4)?,
            direction: r.get(5)?,
            per_side: r.get(6)?,
            intensity: r.get(7)?,
            protocol: r.get(8)?,
            notes: r.get(9)?,
        },
        r.get(10)?,
    ))
}

struct CustomMetricRaw {
    id: String,
    version: u32,
    name: String,
    category: String,
    display_unit: String,
    direction: String,
    per_side: bool,
    intensity: String,
    protocol: Option<String>,
    notes: Option<String>,
}

impl CustomMetricRaw {
    fn into_domain(self, archived: bool) -> Result<CustomMetric> {
        Ok(CustomMetric {
            category: parse(self.category, "categoría", MetricCategory::from_id)?,
            display_unit: parse(self.display_unit, "unidad", DisplayUnit::from_id)?,
            direction: parse(self.direction, "sentido", Direction::from_id)?,
            intensity: parse(self.intensity, "intensidad", Intensity::from_id)?,
            id: self.id,
            version: self.version,
            name: self.name,
            per_side: self.per_side,
            protocol: self.protocol,
            notes: self.notes,
            archived,
        })
    }
}

fn custom_metric(conn: &Connection, id: &str) -> Result<Option<CustomMetric>> {
    let row = conn
        .query_row(
            &format!("SELECT {CUSTOM_COLS} FROM assessment_custom_metric m {LATEST_VERSION} WHERE m.id = ?1"),
            [id],
            custom_from_row,
        )
        .optional()?;
    row.map(|(raw, archived)| raw.into_domain(archived))
        .transpose()
}

fn insert_version(
    conn: &Connection,
    id: &str,
    version: u32,
    i: &CustomMetricInput,
    now: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO assessment_custom_metric_version
            (metric_id, version, name, category, intensity, protocol, notes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            version,
            i.name,
            i.category.as_id(),
            i.intensity.as_id(),
            i.protocol,
            i.notes,
            now
        ],
    )?;
    Ok(())
}

const MEASUREMENT_COLS: &str =
    "m.id, m.metric_id, m.metric_origin, m.metric_version, m.metric_name,
    m.display_unit, m.evidence_class, m.performed_at, m.performed_on, m.body_mass_kg,
    m.external_load_kg, m.grip_type, m.timing_method, m.local_time, m.warmup_done,
    m.surface_or_equipment, m.sleep_quality, m.hard_training_24h, m.discomfort,
    m.discomfort_area, m.notes, m.stopped_for_symptoms, m.created_at,
    (SELECT superseded_id FROM assessment_correction WHERE by_id = m.id),
    (SELECT by_id FROM assessment_correction WHERE superseded_id = m.id)";

fn measurement_from_row(r: &Row<'_>) -> rusqlite::Result<MeasurementRaw> {
    Ok(MeasurementRaw {
        id: r.get(0)?,
        metric_id: r.get(1)?,
        metric_origin: r.get(2)?,
        metric_version: r.get(3)?,
        metric_name: r.get(4)?,
        display_unit: r.get(5)?,
        evidence_class: r.get(6)?,
        performed_at: r.get(7)?,
        performed_on: r.get(8)?,
        body_mass_kg: r.get(9)?,
        external_load_kg: r.get(10)?,
        grip_type: r.get(11)?,
        timing_method: r.get(12)?,
        conditions: (
            r.get(13)?,
            r.get(14)?,
            r.get(15)?,
            r.get(16)?,
            r.get(17)?,
            r.get(18)?,
            r.get(19)?,
            r.get(20)?,
        ),
        stopped_for_symptoms: r.get(21)?,
        created_at: r.get(22)?,
        supersedes: r.get(23)?,
        superseded_by: r.get(24)?,
    })
}

type ConditionsRaw = (
    Option<String>,
    Option<bool>,
    Option<String>,
    Option<u32>,
    Option<bool>,
    Option<u32>,
    Option<String>,
    Option<String>,
);

struct MeasurementRaw {
    id: u32,
    metric_id: String,
    metric_origin: String,
    metric_version: u32,
    metric_name: String,
    display_unit: String,
    evidence_class: String,
    performed_at: String,
    performed_on: String,
    body_mass_kg: Option<f64>,
    external_load_kg: Option<f64>,
    grip_type: Option<String>,
    timing_method: Option<String>,
    conditions: ConditionsRaw,
    stopped_for_symptoms: bool,
    created_at: String,
    supersedes: Option<u32>,
    superseded_by: Option<u32>,
}

fn load_sides(conn: &Connection, measurement_id: u32) -> Result<Vec<ScoredSide>> {
    let mut stmt = conn.prepare_cached(
        "SELECT side, measurement_source, value_kind, value, best, mean, exclusion, incomplete
         FROM assessment_side_result WHERE measurement_id = ?1
         ORDER BY CASE side WHEN 'none' THEN 0 WHEN 'right' THEN 1 ELSE 2 END",
    )?;
    let rows = stmt
        .query_map([measurement_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<f64>>(3)?,
                r.get::<_, Option<f64>>(4)?,
                r.get::<_, Option<f64>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, bool>(7)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut att = conn.prepare_cached(
        "SELECT attempt_index, value, valid, stop_reason, load_kg, reps, rir
         FROM assessment_attempt WHERE measurement_id = ?1 AND side = ?2 ORDER BY attempt_index",
    )?;
    let mut sides = Vec::with_capacity(rows.len());
    for (side, source, kind, value, best, mean, exclusion, incomplete) in rows {
        let attempts = att
            .query_map(params![measurement_id, side], |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    r.get::<_, Option<f64>>(1)?,
                    r.get::<_, bool>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<f64>>(4)?,
                    r.get::<_, Option<u32>>(5)?,
                    r.get::<_, Option<u32>>(6)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .map(|(index, value, valid, stop, load_kg, reps, rir)| {
                Ok(ScoredAttempt {
                    index,
                    value,
                    valid,
                    stop_reason: parse_opt(stop, "motivo", StopReason::from_id)?,
                    load_kg,
                    reps,
                    rir,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        sides.push(ScoredSide {
            side: parse(side, "lado", Side::from_id)?,
            attempts,
            value,
            best,
            mean,
            measurement_source: parse(source, "origen", MeasurementSource::from_id)?,
            value_kind: parse(kind, "tipo de valor", ValueKind::from_id)?,
            exclusion: parse_opt(exclusion, "exclusión", E1rmExclusion::from_id)?,
            incomplete,
        });
    }
    Ok(sides)
}

fn into_measurement(conn: &Connection, m: MeasurementRaw) -> Result<Measurement> {
    let (
        local_time,
        warmup_done,
        surface_or_equipment,
        sleep_quality,
        hard_training_24h,
        discomfort,
        discomfort_area,
        notes,
    ) = m.conditions;
    let sides = load_sides(conn, m.id)?;
    Ok(Measurement {
        side_difference: side_difference(&sides),
        sides,
        id: m.id,
        metric_id: m.metric_id,
        metric_origin: parse(m.metric_origin, "origen de métrica", MetricOrigin::from_id)?,
        metric_version: m.metric_version,
        metric_name: m.metric_name,
        display_unit: parse(m.display_unit, "unidad", DisplayUnit::from_id)?,
        evidence_class: parse(m.evidence_class, "clase", EvidenceClass::from_id)?,
        performed_at: m.performed_at,
        performed_on: m.performed_on,
        body_mass_kg: m.body_mass_kg,
        external_load_kg: m.external_load_kg,
        grip_type: parse_opt(m.grip_type, "agarre", GripType::from_id)?,
        timing_method: parse_opt(m.timing_method, "cronometraje", TimingMethod::from_id)?,
        conditions: Conditions {
            local_time,
            warmup_done,
            surface_or_equipment,
            sleep_quality,
            hard_training_24h,
            discomfort,
            discomfort_area,
            notes,
        },
        stopped_for_symptoms: m.stopped_for_symptoms,
        supersedes: m.supersedes,
        superseded_by: m.superseded_by,
        created_at: m.created_at,
    })
}

impl Db {
    pub fn list_custom_metrics(&self) -> Result<Vec<CustomMetric>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {CUSTOM_COLS} FROM assessment_custom_metric m {LATEST_VERSION} ORDER BY m.created_at, m.id"
        ))?;
        let rows = stmt
            .query_map([], custom_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(raw, a)| raw.into_domain(a))
            .collect()
    }

    pub fn custom_metric(&self, id: &str) -> Result<Option<CustomMetric>> {
        custom_metric(&self.conn(), id)
    }

    pub fn count_custom_metrics(&self) -> Result<u32> {
        Ok(self
            .conn()
            .query_row("SELECT count(*) FROM assessment_custom_metric", [], |r| {
                r.get(0)
            })?)
    }

    /// Input must be validated. The id is `custom-<n>`, never reused.
    pub fn create_custom_metric(&self, i: &CustomMetricInput, now: &str) -> Result<CustomMetric> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let next: u32 = tx.query_row(
            "SELECT coalesce(max(CAST(substr(id, 8) AS INTEGER)), 0) + 1 FROM assessment_custom_metric",
            [],
            |r| r.get(0),
        )?;
        let id = format!("custom-{next}");
        tx.execute(
            "INSERT INTO assessment_custom_metric (id, display_unit, direction, per_side, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, i.display_unit.as_id(), i.direction.as_id(), i.per_side, now],
        )?;
        insert_version(&tx, &id, 1, i, now)?;
        let m = custom_metric(&tx, &id)?.ok_or_else(|| corrupt("métrica", &id))?;
        tx.commit()?;
        Ok(m)
    }

    /// Saves a new version (name, category, intensity, protocol, notes). Unit, direction
    /// and sides are fixed at creation; the caller checks they did not change.
    pub fn add_custom_metric_version(
        &self,
        id: &str,
        i: &CustomMetricInput,
        now: &str,
    ) -> Result<CustomMetric> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let current = custom_metric(&tx, id)?.ok_or_else(|| corrupt("métrica", id))?;
        insert_version(&tx, id, current.version + 1, i, now)?;
        let m = custom_metric(&tx, id)?.ok_or_else(|| corrupt("métrica", id))?;
        tx.commit()?;
        Ok(m)
    }

    pub fn set_custom_metric_archived(
        &self,
        id: &str,
        archived: bool,
        now: &str,
    ) -> Result<Option<CustomMetric>> {
        let conn = self.conn();
        conn.execute(
            "UPDATE assessment_custom_metric SET archived_at = CASE WHEN ?2 THEN coalesce(archived_at, ?3) END WHERE id = ?1",
            params![id, archived, now],
        )?;
        custom_metric(&conn, id)
    }

    /// Stores a validated measurement and, when `supersedes` is given, the correction
    /// link. Everything in one transaction. Returns the new id.
    pub fn insert_measurement(
        &self,
        v: &ValidResult,
        supersedes: Option<u32>,
        now: &str,
    ) -> Result<u32> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let c = &v.conditions;
        tx.execute(
            "INSERT INTO assessment_measurement (metric_id, metric_origin, metric_version, metric_name,
                display_unit, evidence_class, performed_at, performed_on, body_mass_kg, external_load_kg,
                grip_type, timing_method, local_time, warmup_done, surface_or_equipment, sleep_quality,
                hard_training_24h, discomfort, discomfort_area, notes, stopped_for_symptoms, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
            params![
                v.metric.id,
                v.metric.origin.as_id(),
                v.metric.version,
                v.metric.name,
                v.metric.display_unit.as_id(),
                v.metric.evidence_class.as_id(),
                v.performed_at,
                v.performed_on,
                v.body_mass_kg,
                v.external_load_kg,
                v.grip_type.map(|g| g.as_id()),
                v.timing_method.map(|t| t.as_id()),
                c.local_time,
                c.warmup_done,
                c.surface_or_equipment,
                c.sleep_quality,
                c.hard_training_24h,
                c.discomfort,
                c.discomfort_area,
                c.notes,
                v.stopped_for_symptoms,
                now
            ],
        )?;
        let id = tx.last_insert_rowid() as u32;
        for s in &v.sides {
            tx.execute(
                "INSERT INTO assessment_side_result (measurement_id, side, measurement_source, value_kind,
                    value, best, mean, exclusion, incomplete) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    id,
                    s.side.as_id(),
                    s.measurement_source.as_id(),
                    s.value_kind.as_id(),
                    s.value,
                    s.best,
                    s.mean,
                    s.exclusion.map(|e| e.as_id()),
                    s.incomplete
                ],
            )?;
            for a in &s.attempts {
                tx.execute(
                    "INSERT INTO assessment_attempt (measurement_id, side, attempt_index, value, valid,
                        stop_reason, load_kg, reps, rir) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        id,
                        s.side.as_id(),
                        a.index,
                        a.value,
                        a.valid,
                        a.stop_reason.map(|r| r.as_id()),
                        a.load_kg,
                        a.reps,
                        a.rir
                    ],
                )?;
            }
        }
        if let Some(old) = supersedes {
            tx.execute(
                "INSERT INTO assessment_correction (superseded_id, by_id, created_at) VALUES (?1, ?2, ?3)",
                params![old, id, now],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn measurement(&self, id: u32) -> Result<Option<Measurement>> {
        let conn = self.conn();
        let raw = conn
            .query_row(
                &format!("SELECT {MEASUREMENT_COLS} FROM assessment_measurement m WHERE m.id = ?1"),
                [id],
                measurement_from_row,
            )
            .optional()?;
        raw.map(|r| into_measurement(&conn, r)).transpose()
    }

    /// Every measurement of a metric, newest first, corrected ones included.
    pub fn list_measurements(&self, metric_id: &str) -> Result<Vec<Measurement>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {MEASUREMENT_COLS} FROM assessment_measurement m WHERE m.metric_id = ?1
             ORDER BY m.performed_at DESC, m.id DESC"
        ))?;
        let raws = stmt
            .query_map([metric_id], measurement_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        raws.into_iter()
            .map(|r| into_measurement(&conn, r))
            .collect()
    }

    /// Scored values not superseded by a correction, for comparisons. `metric_id = None`
    /// returns every metric (month comparison).
    pub fn comparison_points(&self, metric_id: Option<&str>) -> Result<Vec<(String, Point)>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT m.metric_id, m.id, m.performed_at, m.performed_on, s.value, s.measurement_source, s.side,
                    s.value_kind, m.timing_method
             FROM assessment_measurement m JOIN assessment_side_result s ON s.measurement_id = m.id
             WHERE s.value IS NOT NULL
               AND (?1 IS NULL OR m.metric_id = ?1)
               AND NOT EXISTS (SELECT 1 FROM assessment_correction c WHERE c.superseded_id = m.id)
             ORDER BY m.performed_at, m.id",
        )?;
        let rows = stmt
            .query_map([metric_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, u32>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, f64>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, Option<String>>(8)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(metric, id, at, on, value, source, side, kind, timing)| {
                Ok((
                    metric,
                    Point {
                        group_id: id.to_string(),
                        performed_at: at,
                        performed_on: on,
                        value,
                        source: parse(source, "origen", MeasurementSource::from_id)?,
                        side: parse(side, "lado", Side::from_id)?,
                        value_kind: parse(kind, "tipo de valor", ValueKind::from_id)?,
                        timing_method: parse_opt(timing, "cronometraje", TimingMethod::from_id)?,
                    },
                ))
            })
            .collect()
    }

    pub fn insert_readiness_check(&self, c: &ReadinessCheck, now: &str) -> Result<()> {
        let flagged = format!(
            "[{}]",
            c.flagged
                .iter()
                .map(|i| format!("\"{}\"", i.as_id()))
                .collect::<Vec<_>>()
                .join(",")
        );
        self.conn().execute(
            "INSERT INTO assessment_readiness_check (checked_on, outcome, flagged, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![c.checked_on, c.outcome.as_id(), flagged, now],
        )?;
        Ok(())
    }

    /// Latest check answered on `day` (local date), if any.
    pub fn readiness_check(&self, day: &str) -> Result<Option<ReadinessCheck>> {
        let conn = self.conn();
        let row = conn
            .query_row(
                "SELECT outcome, (SELECT group_concat(value, ',') FROM json_each(flagged))
                 FROM assessment_readiness_check WHERE checked_on = ?1 ORDER BY id DESC LIMIT 1",
                [day],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .optional()?;
        row.map(|(outcome, flagged)| {
            Ok(ReadinessCheck {
                checked_on: day.to_string(),
                outcome: parse(outcome, "resultado", ReadinessOutcome::from_id)?,
                flagged: flagged
                    .unwrap_or_default()
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(|s| parse(s.to_string(), "ítem", ReadinessItem::from_id))
                    .collect::<Result<Vec<_>>>()?,
            })
        })
        .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use body_os_domain::assessment::result::{AttemptInput, ResultInput, SideInput};
    use body_os_domain::assessment::AssessmentCatalog;

    const NOW: &str = "2026-12-10T12:00:00Z";

    fn valid(metric: &str, on: &str, vals: &[f64]) -> ValidResult {
        let c = AssessmentCatalog::bundled();
        let spec = c.metric(metric).unwrap().spec(c.version);
        ResultInput {
            metric_id: metric.into(),
            performed_at: format!("{on}T08:00:00Z"),
            performed_on: on.into(),
            measurement_source: spec.measurement_sources[0],
            sides: vec![SideInput {
                side: Side::None,
                attempts: vals
                    .iter()
                    .map(|v| AttemptInput {
                        value: Some(*v),
                        valid: true,
                        ..Default::default()
                    })
                    .collect(),
            }],
            body_mass_kg: None,
            external_load_kg: None,
            grip_type: None,
            timing_method: None,
            conditions: Conditions {
                notes: Some("mañana".into()),
                sleep_quality: Some(4),
                ..Default::default()
            },
        }
        .validate(&spec, NOW)
        .unwrap()
    }

    #[test]
    fn measurement_round_trip() {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .insert_measurement(
                &valid("countermovement-jump", "2026-12-01", &[38.0, 40.5, 39.0]),
                None,
                NOW,
            )
            .unwrap();
        let m = db.measurement(id).unwrap().unwrap();
        assert_eq!(m.metric_name, "Salto con contramovimiento (CMJ)");
        assert_eq!(m.sides[0].attempts.len(), 3);
        assert_eq!(m.conditions.sleep_quality, Some(4));
        assert!((m.sides[0].best.unwrap() - 0.405).abs() < 1e-9);
    }

    #[test]
    fn sql_update_and_delete_are_rejected() {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .insert_measurement(&valid("body-mass", "2026-12-01", &[74.2]), None, NOW)
            .unwrap();
        assert!(db
            .execute_raw("UPDATE assessment_side_result SET value = 1")
            .is_err());
        assert!(db
            .execute_raw("UPDATE assessment_measurement SET notes = 'x'")
            .is_err());
        assert!(db.execute_raw("DELETE FROM assessment_attempt").is_err());
        assert!(db
            .execute_raw("DELETE FROM assessment_measurement")
            .is_err());
        let m = db.measurement(id).unwrap().unwrap();
        assert_eq!(m.sides[0].value, Some(74.2));
    }

    #[test]
    fn correction_keeps_both_and_only_new_counts() {
        let db = Db::open_in_memory().unwrap();
        let mut typo = valid("body-mass", "2026-12-01", &[74.2]);
        typo.sides[0].value = Some(742.0); // as if typed wrong within an older range
        let old = db.insert_measurement(&typo, None, NOW).unwrap();
        let new = db
            .insert_measurement(&valid("body-mass", "2026-12-01", &[74.2]), Some(old), NOW)
            .unwrap();
        let list = db.list_measurements("body-mass").unwrap();
        assert_eq!(list.len(), 2);
        let o = list.iter().find(|m| m.id == old).unwrap();
        assert_eq!(o.superseded_by, Some(new));
        let pts = db.comparison_points(Some("body-mass")).unwrap();
        assert_eq!(pts.len(), 1);
        assert_eq!(pts[0].1.value, 74.2);
        // A second correction of the same measurement is refused.
        assert!(db
            .insert_measurement(&valid("body-mass", "2026-12-01", &[74.0]), Some(old), NOW)
            .is_err());
    }

    #[test]
    fn custom_metric_versions_and_archive() {
        let db = Db::open_in_memory().unwrap();
        let input = CustomMetricInput {
            name: "Muscle-up estricto".into(),
            category: MetricCategory::SkillsCalisthenics,
            display_unit: DisplayUnit::Reps,
            direction: Direction::HigherBetter,
            per_side: false,
            intensity: Intensity::Max,
            protocol: Some("Sin kipping".into()),
            notes: None,
        };
        let m = db.create_custom_metric(&input, NOW).unwrap();
        assert_eq!((m.id.as_str(), m.version), ("custom-1", 1));
        let v2 = db
            .add_custom_metric_version(
                &m.id,
                &CustomMetricInput {
                    protocol: Some("Barra alta".into()),
                    ..input.clone()
                },
                NOW,
            )
            .unwrap();
        assert_eq!(v2.version, 2);
        assert_eq!(v2.protocol.as_deref(), Some("Barra alta"));
        let a = db
            .set_custom_metric_archived(&m.id, true, NOW)
            .unwrap()
            .unwrap();
        assert!(a.archived);
        assert!(db
            .execute_raw("DELETE FROM assessment_custom_metric")
            .is_err());
        assert!(db
            .execute_raw("UPDATE assessment_custom_metric SET display_unit = 'kg'")
            .is_err());
        assert_eq!(db.create_custom_metric(&input, NOW).unwrap().id, "custom-2");
    }

    #[test]
    fn readiness_round_trip_stores_only_ids() {
        let db = Db::open_in_memory().unwrap();
        assert!(db.readiness_check("2026-12-10").unwrap().is_none());
        db.insert_readiness_check(
            &ReadinessCheck {
                checked_on: "2026-12-10".into(),
                outcome: ReadinessOutcome::NotCleared,
                flagged: vec![ReadinessItem::Dizziness],
            },
            NOW,
        )
        .unwrap();
        let c = db.readiness_check("2026-12-10").unwrap().unwrap();
        assert_eq!(c.outcome, ReadinessOutcome::NotCleared);
        assert_eq!(c.flagged, vec![ReadinessItem::Dizziness]);
        let raw: String = db
            .conn()
            .query_row("SELECT flagged FROM assessment_readiness_check", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(raw, "[\"dizziness\"]");
        // A check is valid only for its own local day.
        assert!(db.readiness_check("2026-12-11").unwrap().is_none());
    }

    #[test]
    fn upgrade_from_version_4_keeps_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.sqlite3");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for sql in &crate::MIGRATIONS[..4] {
                tx.execute_batch(sql).unwrap();
            }
            tx.pragma_update(None, "user_version", 4).unwrap();
            tx.execute("INSERT INTO user_equipment VALUES ('dumbbell')", [])
                .unwrap();
            tx.commit().unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), crate::CURRENT_SCHEMA_VERSION);
        let n: u32 = db
            .conn()
            .query_row("SELECT count(*) FROM user_equipment", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        db.insert_measurement(&valid("body-mass", "2026-12-01", &[74.2]), None, NOW)
            .unwrap();
    }
}
