//! Monthly Assessment commands. Independent from training: no workout or calendar data
//! is read or written. Rules live in `body_os_domain::assessment`; storage enforces
//! immutability. Every input is validated here again, whatever the UI did.

use std::collections::BTreeMap;

use body_os_domain::assessment::compare::{
    both_estimates, is_month, latest_in_month, references, threshold, timing_differs, verdict,
    ErrorVerdict, Point, Reference, Threshold,
};
use body_os_domain::assessment::custom::{CustomMetric, CustomMetricInput, MAX_CUSTOM_METRICS};
use body_os_domain::assessment::readiness::{
    check_allowed, check_direct_max, evaluate, normalize, ReadinessCheck, ReadinessItem,
    REFERRAL_TEXT, STOP_TEXT,
};
use body_os_domain::assessment::result::{Measurement, ResultInput};
use body_os_domain::assessment::{
    AssessmentCatalog, Direction, DisplayUnit, EvidenceClass, MeasurementSource, MetricSpec, Side,
    CUSTOM_METRIC_PREFIX,
};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::ValidationError;
use serde::Serialize;
use ts_rs::TS;

use crate::commands::AppState;
use crate::error::AppError;

const MAX_ID_BYTES: usize = 64;

/// Catalog, sources, the user's metrics and the fixed safety texts.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AssessmentLibrary {
    pub catalog: AssessmentCatalog,
    /// Including archived ones (flagged), so history can show their name.
    pub custom: Vec<CustomMetric>,
    pub stop_text: String,
    pub referral_text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SideComparison {
    pub side: Side,
    pub source: MeasurementSource,
    pub value: Option<f64>,
    pub references: Vec<Reference>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RecordOutcome {
    pub measurement: Measurement,
    pub comparison: Vec<SideComparison>,
    /// Shown when an attempt was stopped by symptoms.
    pub referral: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MetricHistory {
    pub metric: MetricSpec,
    /// Newest first, corrected ones included.
    pub measurements: Vec<Measurement>,
    /// Verified threshold for the measurement-error verdict, if any.
    pub threshold: Option<Threshold>,
    /// Comparison of the newest valid measurement.
    pub latest: Vec<SideComparison>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MonthRow {
    pub metric_id: String,
    pub metric_name: String,
    pub display_unit: DisplayUnit,
    pub evidence_class: EvidenceClass,
    pub direction: Direction,
    pub side: Side,
    pub source: MeasurementSource,
    pub a: Option<Point>,
    pub b: Option<Point>,
    /// b − a, SI.
    pub diff: Option<f64>,
    pub verdict: ErrorVerdict,
    pub timing_differs: bool,
    pub both_estimates: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MonthComparison {
    pub month_a: String,
    pub month_b: String,
    pub rows: Vec<MonthRow>,
}

/// Ids are kebab-case ASCII: lowercase letters, digits and hyphens.
fn check_id(id: &str, field: &str) -> Result<(), ValidationError> {
    if id.is_empty()
        || id.len() > MAX_ID_BYTES
        || !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(ValidationError::new(field, "Identificador no válido."));
    }
    Ok(())
}

impl AppState {
    fn assessment_catalog(&self) -> &'static AssessmentCatalog {
        AssessmentCatalog::bundled()
    }

    /// Spec of a catalog or custom metric. `for_new` refuses deprecated or archived ones.
    pub(crate) fn metric_spec(&self, id: &str, for_new: bool) -> Result<MetricSpec, AppError> {
        check_id(id, "metric_id")?;
        let unknown = || ValidationError::new("metric_id", "Métrica desconocida.");
        if id.starts_with(CUSTOM_METRIC_PREFIX) {
            let m = self.db()?.custom_metric(id)?.ok_or_else(unknown)?;
            if for_new && m.archived {
                return Err(
                    ValidationError::new("metric_id", "Esta métrica está archivada.").into(),
                );
            }
            Ok(m.spec())
        } else {
            let c = self.assessment_catalog();
            let m = c.metric(id).ok_or_else(unknown)?;
            if for_new && m.deprecated {
                return Err(
                    ValidationError::new("metric_id", "Esta métrica ya no se ofrece.").into(),
                );
            }
            Ok(m.spec(c.version))
        }
    }

    fn metric_threshold(&self, id: &str) -> Option<Threshold> {
        let c = self.assessment_catalog();
        c.metric(id).and_then(|m| threshold(m, c))
    }

    pub fn get_assessment_library(&self) -> Result<AssessmentLibrary, AppError> {
        Ok(AssessmentLibrary {
            catalog: self.assessment_catalog().clone(),
            custom: self.db()?.list_custom_metrics()?,
            stop_text: STOP_TEXT.into(),
            referral_text: REFERRAL_TEXT.into(),
        })
    }

    pub fn save_custom_metric(
        &self,
        id: Option<String>,
        input: CustomMetricInput,
        now: &str,
    ) -> Result<CustomMetric, AppError> {
        let input = input.validate()?;
        let db = self.db()?;
        match id {
            None => {
                if db.count_custom_metrics()? >= MAX_CUSTOM_METRICS {
                    return Err(ValidationError::new(
                        "name",
                        "Has llegado al máximo de métricas propias.",
                    )
                    .into());
                }
                Ok(db.create_custom_metric(&input, now)?)
            }
            Some(id) => {
                check_id(&id, "id")?;
                let current = db
                    .custom_metric(&id)?
                    .ok_or_else(|| ValidationError::new("id", "Métrica propia desconocida."))?;
                if current.display_unit != input.display_unit
                    || current.direction != input.direction
                    || current.per_side != input.per_side
                {
                    return Err(ValidationError::new(
                        "display_unit",
                        "Unidad, sentido de mejora y lados no se pueden cambiar: crea otra métrica.",
                    )
                    .into());
                }
                Ok(db.add_custom_metric_version(&id, &input, now)?)
            }
        }
    }

    pub fn set_custom_metric_archived(
        &self,
        id: String,
        archived: bool,
        now: &str,
    ) -> Result<CustomMetric, AppError> {
        check_id(&id, "id")?;
        Ok(self
            .db()?
            .set_custom_metric_archived(&id, archived, now)?
            .ok_or_else(|| ValidationError::new("id", "Métrica propia desconocida."))?)
    }

    pub fn submit_readiness_check(
        &self,
        today: String,
        flagged: Vec<ReadinessItem>,
        now: &str,
    ) -> Result<ReadinessCheck, AppError> {
        let day = CivilDate::parse_local_today(&today, now)?;
        let flagged = normalize(flagged);
        let check = ReadinessCheck {
            checked_on: day.to_string(),
            outcome: evaluate(&flagged),
            flagged,
        };
        self.db()?.insert_readiness_check(&check, now)?;
        Ok(check)
    }

    pub fn get_readiness_check(
        &self,
        today: String,
        now: &str,
    ) -> Result<Option<ReadinessCheck>, AppError> {
        let day = CivilDate::parse_local_today(&today, now)?;
        Ok(self.db()?.readiness_check(&day.to_string())?)
    }

    fn side_comparisons(
        &self,
        m: &Measurement,
        direction: Direction,
    ) -> Result<Vec<SideComparison>, AppError> {
        let history: Vec<Point> = self
            .db()?
            .comparison_points(Some(&m.metric_id))?
            .into_iter()
            .map(|(_, p)| p)
            .collect();
        let t = self.metric_threshold(&m.metric_id);
        Ok(m.sides
            .iter()
            .map(|s| {
                let refs = match s.value {
                    Some(value) if m.superseded_by.is_none() => {
                        let current = Point {
                            group_id: m.id.to_string(),
                            performed_at: m.performed_at.clone(),
                            performed_on: m.performed_on.clone(),
                            value,
                            source: s.measurement_source,
                            side: s.side,
                            value_kind: s.value_kind,
                            timing_method: m.timing_method,
                        };
                        references(&current, &history, direction, t.as_ref())
                    }
                    _ => vec![],
                };
                SideComparison {
                    side: s.side,
                    source: s.measurement_source,
                    value: s.value,
                    references: refs,
                }
            })
            .collect())
    }

    pub fn record_assessment_result(
        &self,
        input: ResultInput,
        today: String,
        supersedes: Option<u32>,
        now: &str,
    ) -> Result<RecordOutcome, AppError> {
        let today = CivilDate::parse_local_today(&today, now)?;
        let db = self.db()?;
        let already = || ValidationError::new("supersedes", "Ese resultado ya está corregido.");
        let prev = match supersedes {
            None => None,
            Some(old) => {
                let prev = db.measurement(old)?.ok_or_else(|| {
                    ValidationError::new("supersedes", "Resultado a corregir desconocido.")
                })?;
                if prev.metric_id != input.metric_id {
                    return Err(ValidationError::new(
                        "supersedes",
                        "La corrección debe ser de la misma métrica.",
                    )
                    .into());
                }
                if prev.superseded_by.is_some() {
                    return Err(already().into());
                }
                Some(prev)
            }
        };
        let spec = self.metric_spec(&input.metric_id, prev.is_none())?;
        let valid = input.validate(&spec, now)?;
        match &prev {
            None => {
                let check = db.readiness_check(&today.to_string())?;
                check_allowed(spec.intensity, check.as_ref())?;
                if valid.has_direct_max_attempt() {
                    let experience = db.get_profile()?.map(|p| p.training_experience);
                    check_direct_max(check.map(|c| c.outcome), experience)?;
                }
            }
            // A correction fixes a typing error of a test already done: same local day,
            // and it cannot turn a submaximal set into a direct 1RM without that day's
            // check and the required experience.
            Some(prev) => {
                if valid.performed_on != prev.performed_on {
                    return Err(ValidationError::new(
                        "performed_on",
                        "Una corrección debe tener la misma fecha que el resultado corregido.",
                    )
                    .into());
                }
                let prev_direct = prev
                    .sides
                    .iter()
                    .flat_map(|s| &s.attempts)
                    .any(|a| a.valid && a.reps == Some(1) && a.rir.unwrap_or(0) == 0);
                if valid.has_direct_max_attempt() && !prev_direct {
                    let check = db.readiness_check(&prev.performed_on)?.map(|c| c.outcome);
                    let experience = db.get_profile()?.map(|p| p.training_experience);
                    check_direct_max(check, experience)?;
                }
            }
        }
        let id = match db.insert_measurement(&valid, supersedes, now) {
            Ok(id) => id,
            Err(e) => {
                // Lost a race with another correction of the same result.
                if let Some(old) = supersedes {
                    if db
                        .measurement(old)?
                        .is_some_and(|m| m.superseded_by.is_some())
                    {
                        return Err(already().into());
                    }
                }
                return Err(e.into());
            }
        };
        let measurement = db.measurement(id)?.ok_or_else(AppError::internal)?;
        let comparison = self.side_comparisons(&measurement, spec.direction)?;
        Ok(RecordOutcome {
            referral: valid
                .stopped_for_symptoms
                .then(|| REFERRAL_TEXT.to_string()),
            measurement,
            comparison,
        })
    }

    pub fn get_metric_history(&self, metric_id: String) -> Result<MetricHistory, AppError> {
        let metric = self.metric_spec(&metric_id, false)?;
        let measurements = self.db()?.list_measurements(&metric_id)?;
        let latest = match measurements
            .iter()
            .find(|m| m.superseded_by.is_none() && m.sides.iter().any(|s| s.value.is_some()))
        {
            Some(m) => self.side_comparisons(m, metric.direction)?,
            None => vec![],
        };
        Ok(MetricHistory {
            threshold: self.metric_threshold(&metric_id),
            metric,
            measurements,
            latest,
        })
    }

    pub fn get_measurement_comparison(
        &self,
        measurement_id: u32,
    ) -> Result<Vec<SideComparison>, AppError> {
        let m = self
            .db()?
            .measurement(measurement_id)?
            .ok_or_else(|| ValidationError::new("measurement_id", "Resultado desconocido."))?;
        let spec = self.metric_spec(&m.metric_id, false)?;
        self.side_comparisons(&m, spec.direction)
    }

    pub fn compare_assessment_months(
        &self,
        month_a: String,
        month_b: String,
    ) -> Result<MonthComparison, AppError> {
        for (m, f) in [(&month_a, "month_a"), (&month_b, "month_b")] {
            if !is_month(m) {
                return Err(ValidationError::new(f, "Mes no válido: usa AAAA-MM.").into());
            }
        }
        let mut by_metric: BTreeMap<String, Vec<Point>> = BTreeMap::new();
        for (metric, p) in self.db()?.comparison_points(None)? {
            by_metric.entry(metric).or_default().push(p);
        }
        let mut rows = Vec::new();
        for (metric_id, points) in by_metric {
            let Ok(spec) = self.metric_spec(&metric_id, false) else {
                continue;
            };
            let t = self.metric_threshold(&metric_id);
            let mut keys: Vec<(Side, MeasurementSource)> = points
                .iter()
                .filter(|p| {
                    p.performed_on.starts_with(&month_a) || p.performed_on.starts_with(&month_b)
                })
                .map(|p| (p.side, p.source))
                .collect();
            keys.sort();
            keys.dedup();
            for (side, source) in keys {
                let a = latest_in_month(&points, &month_a, source, side).cloned();
                let b = latest_in_month(&points, &month_b, source, side).cloned();
                let diff = a.as_ref().zip(b.as_ref()).map(|(a, b)| b.value - a.value);
                rows.push(MonthRow {
                    metric_id: metric_id.clone(),
                    metric_name: spec.name.clone(),
                    display_unit: spec.display_unit,
                    evidence_class: spec.evidence_class,
                    direction: spec.direction,
                    side,
                    source,
                    verdict: match (&a, diff) {
                        (Some(a), Some(d)) => verdict(d, a.value, t.as_ref()),
                        _ => ErrorVerdict::Unknown,
                    },
                    timing_differs: a
                        .as_ref()
                        .zip(b.as_ref())
                        .is_some_and(|(a, b)| timing_differs(a, b)),
                    both_estimates: a
                        .as_ref()
                        .zip(b.as_ref())
                        .is_some_and(|(a, b)| both_estimates(a, b)),
                    a,
                    b,
                    diff,
                });
            }
        }
        Ok(MonthComparison {
            month_a,
            month_b,
            rows,
        })
    }
}

// --- tauri commands (begin) ---
pub mod commands {
    use body_os_domain::assessment::custom::{CustomMetric, CustomMetricInput};
    use body_os_domain::assessment::readiness::{ReadinessCheck, ReadinessItem};
    use body_os_domain::assessment::result::ResultInput;
    use tauri::State;

    use super::{AssessmentLibrary, MetricHistory, MonthComparison, RecordOutcome, SideComparison};
    use crate::commands::{now_utc, AppState};
    use crate::error::AppError;

    #[tauri::command]
    pub fn get_assessment_library(
        state: State<'_, AppState>,
    ) -> Result<AssessmentLibrary, AppError> {
        state.get_assessment_library()
    }

    #[tauri::command]
    pub fn save_custom_metric(
        state: State<'_, AppState>,
        id: Option<String>,
        input: CustomMetricInput,
    ) -> Result<CustomMetric, AppError> {
        state.save_custom_metric(id, input, &now_utc())
    }

    #[tauri::command]
    pub fn set_custom_metric_archived(
        state: State<'_, AppState>,
        id: String,
        archived: bool,
    ) -> Result<CustomMetric, AppError> {
        state.set_custom_metric_archived(id, archived, &now_utc())
    }

    #[tauri::command]
    pub fn submit_readiness_check(
        state: State<'_, AppState>,
        today: String,
        flagged: Vec<ReadinessItem>,
    ) -> Result<ReadinessCheck, AppError> {
        state.submit_readiness_check(today, flagged, &now_utc())
    }

    #[tauri::command]
    pub fn get_readiness_check(
        state: State<'_, AppState>,
        today: String,
    ) -> Result<Option<ReadinessCheck>, AppError> {
        state.get_readiness_check(today, &now_utc())
    }

    #[tauri::command]
    pub fn record_assessment_result(
        state: State<'_, AppState>,
        input: ResultInput,
        today: String,
        supersedes: Option<u32>,
    ) -> Result<RecordOutcome, AppError> {
        state.record_assessment_result(input, today, supersedes, &now_utc())
    }

    #[tauri::command]
    pub fn get_metric_history(
        state: State<'_, AppState>,
        metric_id: String,
    ) -> Result<MetricHistory, AppError> {
        state.get_metric_history(metric_id)
    }

    #[tauri::command]
    pub fn get_measurement_comparison(
        state: State<'_, AppState>,
        measurement_id: u32,
    ) -> Result<Vec<SideComparison>, AppError> {
        state.get_measurement_comparison(measurement_id)
    }

    #[tauri::command]
    pub fn compare_assessment_months(
        state: State<'_, AppState>,
        month_a: String,
        month_b: String,
    ) -> Result<MonthComparison, AppError> {
        state.compare_assessment_months(month_a, month_b)
    }
}
// --- tauri commands (end) ---

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppErrorKind;
    use body_os_domain::assessment::compare::ReferenceKind;
    use body_os_domain::assessment::readiness::ReadinessOutcome;
    use body_os_domain::assessment::result::{AttemptInput, Conditions, SideInput};
    use body_os_domain::assessment::{
        Intensity, MetricCategory, StopReason, TimingMethod, ValueKind,
    };
    use body_os_domain::profile::*;
    use body_os_storage::Db;

    const TODAY: &str = "2026-12-10";
    const NOW: &str = "2026-12-10T12:00:00Z";

    fn state() -> AppState {
        AppState::new(Db::open_in_memory())
    }

    fn input(
        metric: &str,
        on: &str,
        sides: Vec<SideInput>,
        source: MeasurementSource,
    ) -> ResultInput {
        ResultInput {
            metric_id: metric.into(),
            performed_at: format!("{on}T09:00:00Z"),
            performed_on: on.into(),
            measurement_source: source,
            sides,
            body_mass_kg: None,
            external_load_kg: None,
            grip_type: None,
            timing_method: None,
            conditions: Conditions::default(),
        }
    }

    fn one(v: f64) -> Vec<SideInput> {
        vec![SideInput {
            side: Side::None,
            attempts: vec![AttemptInput {
                value: Some(v),
                valid: true,
                ..Default::default()
            }],
        }]
    }

    fn profile(exp: TrainingExperience) -> UserProfileInput {
        UserProfileInput {
            display_name: "Alex".into(),
            age_years: 34,
            sex: None,
            height_m: 1.70,
            body_mass_kg: 70.0,
            waist_circumference_m: None,
            training_experience: exp,
            equipment: vec![EquipmentId::Bodyweight],
            goals: vec![GoalId::HealthLongevity],
            primary_goal: GoalId::HealthLongevity,
            available_days: vec![Weekday::Tuesday],
            preferred_session_duration_s: 1800,
            max_session_duration_s: 2700,
        }
    }

    #[test]
    fn library_has_catalog_and_safety_texts() {
        let lib = state().get_assessment_library().unwrap();
        assert!(lib.catalog.metric("countermovement-jump").is_some());
        assert_eq!(lib.referral_text, REFERRAL_TEXT);
        assert!(lib.custom.is_empty());
    }

    #[test]
    fn record_and_compare_body_mass() {
        let s = state();
        s.record_assessment_result(
            input(
                "body-mass",
                "2026-09-05",
                one(76.0),
                MeasurementSource::Field,
            ),
            TODAY.into(),
            None,
            NOW,
        )
        .unwrap();
        let out = s
            .record_assessment_result(
                input(
                    "body-mass",
                    "2026-12-10",
                    one(74.2),
                    MeasurementSource::Field,
                ),
                TODAY.into(),
                None,
                NOW,
            )
            .unwrap();
        assert_eq!(out.measurement.sides[0].value, Some(74.2));
        let refs = &out.comparison[0].references;
        assert_eq!(refs[0].kind, ReferenceKind::Last);
        assert!((refs[0].diff.unwrap() + 1.8).abs() < 1e-9);
        assert_eq!(refs[2].kind, ReferenceKind::ThreeMonths);
        assert!(refs[2].point.is_some());
        assert_eq!(refs[0].verdict, ErrorVerdict::Unknown);
    }

    #[test]
    fn max_test_needs_todays_check() {
        let s = state();
        let i = || {
            input(
                "countermovement-jump",
                TODAY,
                vec![SideInput {
                    side: Side::None,
                    attempts: [38.0, 40.5, 39.0]
                        .iter()
                        .map(|v| AttemptInput {
                            value: Some(*v),
                            valid: true,
                            ..Default::default()
                        })
                        .collect(),
                }],
                MeasurementSource::Field,
            )
        };
        let e = s
            .record_assessment_result(i(), TODAY.into(), None, NOW)
            .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("readiness"));
        let c = s
            .submit_readiness_check(TODAY.into(), vec![ReadinessItem::Dizziness], NOW)
            .unwrap();
        assert_eq!(c.outcome, ReadinessOutcome::NotCleared);
        let e = s
            .record_assessment_result(i(), TODAY.into(), None, NOW)
            .unwrap_err();
        assert_eq!(e.message, REFERRAL_TEXT);
        // Non-fatiguing tests stay available.
        s.record_assessment_result(
            input("body-mass", TODAY, one(74.0), MeasurementSource::Field),
            TODAY.into(),
            None,
            NOW,
        )
        .unwrap();
        s.submit_readiness_check(TODAY.into(), vec![], NOW).unwrap();
        assert!(s
            .record_assessment_result(i(), TODAY.into(), None, NOW)
            .is_ok());
        assert_eq!(
            s.get_readiness_check(TODAY.into(), NOW)
                .unwrap()
                .unwrap()
                .outcome,
            ReadinessOutcome::Clear
        );
    }

    #[test]
    fn beginner_direct_1rm_is_refused() {
        let s = state();
        s.save_user_profile(profile(TrainingExperience::Beginner), NOW)
            .unwrap();
        s.submit_readiness_check(TODAY.into(), vec![], NOW).unwrap();
        let lift = |reps, rir| {
            vec![SideInput {
                side: Side::None,
                attempts: vec![AttemptInput {
                    valid: true,
                    load_kg: Some(80.0),
                    reps: Some(reps),
                    rir: Some(rir),
                    ..Default::default()
                }],
            }]
        };
        let e = s
            .record_assessment_result(
                input(
                    "bench-press-e1rm",
                    TODAY,
                    lift(1, 0),
                    MeasurementSource::Field,
                ),
                TODAY.into(),
                None,
                NOW,
            )
            .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("attempts"));
        let ok = s
            .record_assessment_result(
                input(
                    "bench-press-e1rm",
                    TODAY,
                    lift(6, 2),
                    MeasurementSource::Field,
                ),
                TODAY.into(),
                None,
                NOW,
            )
            .unwrap();
        assert_eq!(ok.measurement.sides[0].value_kind, ValueKind::Estimated);
    }

    #[test]
    fn symptoms_return_referral() {
        let s = state();
        s.submit_readiness_check(TODAY.into(), vec![], NOW).unwrap();
        let mut i = input("cooper-12min", TODAY, one(1500.0), MeasurementSource::Field);
        i.sides[0].attempts[0].stop_reason = Some(StopReason::Symptoms);
        let out = s
            .record_assessment_result(i, TODAY.into(), None, NOW)
            .unwrap();
        assert_eq!(out.referral.as_deref(), Some(REFERRAL_TEXT));
        assert_eq!(out.measurement.sides[0].value, None);
    }

    #[test]
    fn correction_supersedes_once() {
        let s = state();
        let first = s
            .record_assessment_result(
                input("body-mass", TODAY, one(47.2), MeasurementSource::Field),
                TODAY.into(),
                None,
                NOW,
            )
            .unwrap()
            .measurement
            .id;
        s.record_assessment_result(
            input("body-mass", TODAY, one(74.2), MeasurementSource::Field),
            TODAY.into(),
            Some(first),
            NOW,
        )
        .unwrap();
        let again = s
            .record_assessment_result(
                input("body-mass", TODAY, one(74.0), MeasurementSource::Field),
                TODAY.into(),
                Some(first),
                NOW,
            )
            .unwrap_err();
        assert_eq!(again.field.as_deref(), Some("supersedes"));
        let h = s.get_metric_history("body-mass".into()).unwrap();
        assert_eq!(h.measurements.len(), 2);
        assert!(h.measurements.iter().any(|m| m.superseded_by.is_some()));
        assert_eq!(h.latest[0].value, Some(74.2));
    }

    #[test]
    fn correction_keeps_the_day_and_cannot_add_a_direct_max() {
        let s = state();
        s.save_user_profile(profile(TrainingExperience::Beginner), NOW)
            .unwrap();
        s.submit_readiness_check(TODAY.into(), vec![], NOW).unwrap();
        let lift = |reps, rir| {
            vec![SideInput {
                side: Side::None,
                attempts: vec![AttemptInput {
                    valid: true,
                    load_kg: Some(80.0),
                    reps: Some(reps),
                    rir: Some(rir),
                    ..Default::default()
                }],
            }]
        };
        let first = s
            .record_assessment_result(
                input(
                    "bench-press-e1rm",
                    TODAY,
                    lift(6, 2),
                    MeasurementSource::Field,
                ),
                TODAY.into(),
                None,
                NOW,
            )
            .unwrap()
            .measurement
            .id;
        let e = s
            .record_assessment_result(
                input(
                    "bench-press-e1rm",
                    TODAY,
                    lift(1, 0),
                    MeasurementSource::Field,
                ),
                TODAY.into(),
                Some(first),
                NOW,
            )
            .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("attempts"));
        let e = s
            .record_assessment_result(
                input(
                    "bench-press-e1rm",
                    "2026-12-09",
                    lift(6, 1),
                    MeasurementSource::Field,
                ),
                TODAY.into(),
                Some(first),
                NOW,
            )
            .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("performed_on"));
        s.record_assessment_result(
            input(
                "bench-press-e1rm",
                TODAY,
                lift(6, 1),
                MeasurementSource::Field,
            ),
            TODAY.into(),
            Some(first),
            NOW,
        )
        .unwrap();
    }

    #[test]
    fn symptom_blocks_submax_but_pain_does_not() {
        let s = state();
        let walk = || {
            input(
                "six-minute-walk",
                TODAY,
                one(600.0),
                MeasurementSource::Field,
            )
        };
        s.submit_readiness_check(TODAY.into(), vec![ReadinessItem::PainInArea], NOW)
            .unwrap();
        s.record_assessment_result(walk(), TODAY.into(), None, NOW)
            .unwrap();
        s.submit_readiness_check(TODAY.into(), vec![ReadinessItem::Palpitations], NOW)
            .unwrap();
        let e = s
            .record_assessment_result(walk(), TODAY.into(), None, NOW)
            .unwrap_err();
        assert_eq!(e.message, REFERRAL_TEXT);
    }

    #[test]
    fn sides_and_timing_are_reported() {
        let s = state();
        let k = s
            .record_assessment_result(
                input(
                    "knee-to-wall",
                    TODAY,
                    vec![
                        SideInput {
                            side: Side::Right,
                            attempts: vec![AttemptInput {
                                value: Some(11.0),
                                valid: true,
                                ..Default::default()
                            }],
                        },
                        SideInput {
                            side: Side::Left,
                            attempts: vec![AttemptInput {
                                value: Some(8.0),
                                valid: true,
                                ..Default::default()
                            }],
                        },
                    ],
                    MeasurementSource::Field,
                ),
                TODAY.into(),
                None,
                NOW,
            )
            .unwrap();
        assert!((k.measurement.side_difference.unwrap() - 0.03).abs() < 1e-9);

        s.submit_readiness_check(TODAY.into(), vec![], NOW).unwrap();
        let sprint = |on: &str, v: f64, t: TimingMethod| {
            let mut i = input(
                "sprint-20m",
                on,
                vec![SideInput {
                    side: Side::None,
                    attempts: [v, v + 0.05, v + 0.1]
                        .iter()
                        .map(|x| AttemptInput {
                            value: Some(*x),
                            valid: true,
                            ..Default::default()
                        })
                        .collect(),
                }],
                MeasurementSource::Field,
            );
            i.timing_method = Some(t);
            i
        };
        s.record_assessment_result(
            sprint("2026-11-10", 3.20, TimingMethod::Photocells),
            TODAY.into(),
            None,
            NOW,
        )
        .unwrap();
        let out = s
            .record_assessment_result(
                sprint(TODAY, 3.10, TimingMethod::Stopwatch),
                TODAY.into(),
                None,
                NOW,
            )
            .unwrap();
        assert!(out.comparison[0].references[0].timing_differs);
        let months = s
            .compare_assessment_months("2026-11".into(), "2026-12".into())
            .unwrap();
        let row = months
            .rows
            .iter()
            .find(|r| r.metric_id == "sprint-20m")
            .unwrap();
        assert!(row.timing_differs && !row.both_estimates);
    }

    #[test]
    fn result_keeps_custom_metric_version_after_edit() {
        let s = state();
        let i = CustomMetricInput {
            name: "Muscle-up estricto".into(),
            category: MetricCategory::SkillsCalisthenics,
            display_unit: DisplayUnit::Reps,
            direction: Direction::HigherBetter,
            per_side: false,
            intensity: Intensity::Submax,
            protocol: None,
            notes: None,
        };
        let m = s.save_custom_metric(None, i.clone(), NOW).unwrap();
        let r = s
            .record_assessment_result(
                input(&m.id, TODAY, one(3.0), MeasurementSource::Field),
                TODAY.into(),
                None,
                NOW,
            )
            .unwrap();
        assert_eq!(r.measurement.metric_version, 1);
        let mut renamed = i;
        renamed.name = "Muscle-up estricto (anillas)".into();
        let v2 = s
            .save_custom_metric(Some(m.id.clone()), renamed, NOW)
            .unwrap();
        assert_eq!(v2.version, 2);
        let h = s.get_metric_history(m.id).unwrap();
        assert_eq!(h.measurements[0].metric_version, 1);
        assert_eq!(h.measurements[0].metric_name, "Muscle-up estricto");
    }

    #[test]
    fn ids_outside_kebab_case_are_rejected() {
        let e = state().get_metric_history("Body Mass".into()).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("metric_id"));
    }

    #[test]
    fn wearable_and_lab_never_mix() {
        let s = state();
        s.record_assessment_result(
            input(
                "vo2max-wearable",
                TODAY,
                one(48.0),
                MeasurementSource::Wearable,
            ),
            TODAY.into(),
            None,
            NOW,
        )
        .unwrap();
        let lab = s.get_metric_history("vo2max-lab".into()).unwrap();
        assert!(lab.measurements.is_empty());
    }

    #[test]
    fn custom_metric_lifecycle() {
        let s = state();
        let i = CustomMetricInput {
            name: "Muscle-up estricto".into(),
            category: MetricCategory::SkillsCalisthenics,
            display_unit: DisplayUnit::Reps,
            direction: Direction::HigherBetter,
            per_side: false,
            intensity: Intensity::Submax,
            protocol: None,
            notes: None,
        };
        let m = s.save_custom_metric(None, i.clone(), NOW).unwrap();
        s.record_assessment_result(
            input(&m.id, TODAY, one(3.0), MeasurementSource::Field),
            TODAY.into(),
            None,
            NOW,
        )
        .unwrap();
        let bad = s
            .save_custom_metric(
                Some(m.id.clone()),
                CustomMetricInput {
                    display_unit: DisplayUnit::S,
                    ..i.clone()
                },
                NOW,
            )
            .unwrap_err();
        assert_eq!(bad.kind, AppErrorKind::Validation);
        s.set_custom_metric_archived(m.id.clone(), true, NOW)
            .unwrap();
        let e = s
            .record_assessment_result(
                input(&m.id, TODAY, one(4.0), MeasurementSource::Field),
                TODAY.into(),
                None,
                NOW,
            )
            .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("metric_id"));
        assert_eq!(s.get_metric_history(m.id).unwrap().measurements.len(), 1);
    }

    #[test]
    fn compare_months() {
        let s = state();
        for (on, v) in [
            ("2026-10-05", 75.0),
            ("2026-10-25", 74.8),
            ("2026-12-01", 74.0),
        ] {
            s.record_assessment_result(
                input("body-mass", on, one(v), MeasurementSource::Field),
                TODAY.into(),
                None,
                NOW,
            )
            .unwrap();
        }
        s.record_assessment_result(
            input(
                "waist-circumference",
                "2026-10-05",
                one(82.0),
                MeasurementSource::Field,
            ),
            TODAY.into(),
            None,
            NOW,
        )
        .unwrap();
        let c = s
            .compare_assessment_months("2026-10".into(), "2026-12".into())
            .unwrap();
        let mass = c.rows.iter().find(|r| r.metric_id == "body-mass").unwrap();
        assert_eq!(mass.a.as_ref().unwrap().value, 74.8);
        assert!((mass.diff.unwrap() + 0.8).abs() < 1e-9);
        let waist = c
            .rows
            .iter()
            .find(|r| r.metric_id == "waist-circumference")
            .unwrap();
        assert!(waist.b.is_none());
        assert!(s
            .compare_assessment_months("2026-13".into(), "2026-12".into())
            .is_err());
    }

    #[test]
    fn today_far_from_clock_is_rejected() {
        let e = state()
            .submit_readiness_check("2026-12-01".into(), vec![], NOW)
            .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("today"));
    }
}
