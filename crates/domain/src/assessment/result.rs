//! Validation and scoring of one measurement. Values arrive in the display unit and are
//! stored in SI. Attempts stopped by symptoms or pain never count. Strength metrics are
//! scored with the e1RM rule of `workout::e1rm` (Epley, 1–10 effective reps, RIR ≤ 2).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    Direction, ExtraField, GripType, MeasurementSource, MetricKind, MetricSpec, Scoring, Side,
    StopReason, TimingMethod, ValueKind,
};
use crate::civil_date::CivilDate;
use crate::workout::e1rm::{self, E1rmExclusion};
use crate::workout::SetValues;
use crate::ValidationError;

pub const MAX_TEXT: usize = 500;
pub const MAX_LOAD_KG: f64 = 600.0;
pub const MAX_REPS: u32 = 100;
pub const MAX_RIR: u32 = 10;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AttemptInput {
    /// In the metric's display unit. Not used by load-reps metrics.
    pub value: Option<f64>,
    pub valid: bool,
    pub stop_reason: Option<StopReason>,
    pub load_kg: Option<f64>,
    pub reps: Option<u32>,
    pub rir: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SideInput {
    pub side: Side,
    pub attempts: Vec<AttemptInput>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Conditions {
    /// Local time `HH:MM`.
    pub local_time: Option<String>,
    pub warmup_done: Option<bool>,
    pub surface_or_equipment: Option<String>,
    /// 1–5.
    pub sleep_quality: Option<u32>,
    pub hard_training_24h: Option<bool>,
    /// 0–10.
    pub discomfort: Option<u32>,
    pub discomfort_area: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResultInput {
    pub metric_id: String,
    /// UTC instant, `YYYY-MM-DDTHH:MM:SSZ`.
    pub performed_at: String,
    /// Local calendar day of the measurement.
    pub performed_on: String,
    pub measurement_source: MeasurementSource,
    pub sides: Vec<SideInput>,
    pub body_mass_kg: Option<f64>,
    pub external_load_kg: Option<f64>,
    pub grip_type: Option<GripType>,
    pub timing_method: Option<TimingMethod>,
    pub conditions: Conditions,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ScoredAttempt {
    pub index: u32,
    /// SI value (for load-reps: the e1RM or 1RM of the set, if valid).
    pub value: Option<f64>,
    pub valid: bool,
    pub stop_reason: Option<StopReason>,
    pub load_kg: Option<f64>,
    pub reps: Option<u32>,
    pub rir: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ScoredSide {
    pub side: Side,
    pub attempts: Vec<ScoredAttempt>,
    /// Value used for comparisons (SI), by the metric's scoring.
    pub value: Option<f64>,
    pub best: Option<f64>,
    pub mean: Option<f64>,
    pub measurement_source: MeasurementSource,
    pub value_kind: ValueKind,
    /// Why a strength result has no e1RM.
    pub exclusion: Option<E1rmExclusion>,
    /// Fewer valid attempts than the protocol asks for.
    pub incomplete: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ValidResult {
    pub metric: MetricSpec,
    pub performed_at: String,
    pub performed_on: String,
    pub sides: Vec<ScoredSide>,
    pub body_mass_kg: Option<f64>,
    pub external_load_kg: Option<f64>,
    pub grip_type: Option<GripType>,
    pub timing_method: Option<TimingMethod>,
    pub conditions: Conditions,
    pub stopped_for_symptoms: bool,
}

impl ValidResult {
    /// A direct 1RM attempt: one rep at RIR 0 (needs a clear pre-test check and
    /// intermediate or advanced experience).
    pub fn has_direct_max_attempt(&self) -> bool {
        self.metric.kind == MetricKind::LoadReps
            && self
                .sides
                .iter()
                .flat_map(|s| &s.attempts)
                .any(|a| a.valid && a.reps == Some(1) && a.rir.unwrap_or(0) == 0)
    }
}

/// A stored measurement. Immutable: a correction is a new measurement that points
/// to this one through `superseded_by`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Measurement {
    pub id: u32,
    pub metric_id: String,
    pub metric_origin: super::MetricOrigin,
    pub metric_version: u32,
    /// Name when it was measured.
    pub metric_name: String,
    pub display_unit: super::DisplayUnit,
    pub evidence_class: super::EvidenceClass,
    pub performed_at: String,
    pub performed_on: String,
    pub sides: Vec<ScoredSide>,
    /// Right − left in SI when both sides have a value. Shown as a plain difference,
    /// never judged as a pathological asymmetry.
    pub side_difference: Option<f64>,
    pub body_mass_kg: Option<f64>,
    pub external_load_kg: Option<f64>,
    pub grip_type: Option<GripType>,
    pub timing_method: Option<TimingMethod>,
    pub conditions: Conditions,
    pub stopped_for_symptoms: bool,
    pub supersedes: Option<u32>,
    pub superseded_by: Option<u32>,
    pub created_at: String,
}

/// Right − left, SI, when both sides have a value.
pub fn side_difference(sides: &[ScoredSide]) -> Option<f64> {
    let value = |side| sides.iter().find(|s| s.side == side).and_then(|s| s.value);
    Some(value(Side::Right)? - value(Side::Left)?)
}

fn err(field: &str, msg: &str) -> ValidationError {
    ValidationError::new(field, msg)
}

fn clean_text(v: Option<String>, field: &str) -> Result<Option<String>, ValidationError> {
    match v.map(|s| s.trim().to_string()) {
        Some(s) if s.is_empty() => Ok(None),
        Some(s) if s.chars().count() > MAX_TEXT => {
            Err(err(field, "Texto demasiado largo (máximo 500 caracteres)."))
        }
        other => Ok(other),
    }
}

/// `YYYY-MM-DDTHH:MM:SSZ` only, so instants compare as strings.
pub fn is_utc_instant(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 20
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[19] == b'Z'
        && CivilDate::parse(&s[..10]).is_some()
        && [11..13, 14..16, 17..19]
            .iter()
            .all(|r| s[r.clone()].bytes().all(|c| c.is_ascii_digit()))
        && s[11..13].parse::<u32>().is_ok_and(|h| h < 24)
        && s[14..16].parse::<u32>().is_ok_and(|m| m < 60)
        && s[17..19].parse::<u32>().is_ok_and(|x| x < 60)
}

impl Conditions {
    pub fn validate(self) -> Result<Self, ValidationError> {
        if let Some(t) = &self.local_time {
            let ok = t.len() == 5
                && t.as_bytes()[2] == b':'
                && t[..2].parse::<u32>().is_ok_and(|h| h < 24)
                && t[3..].parse::<u32>().is_ok_and(|m| m < 60);
            if !ok {
                return Err(err("local_time", "Hora no válida: usa HH:MM."));
            }
        }
        if self.sleep_quality.is_some_and(|s| !(1..=5).contains(&s)) {
            return Err(err("sleep_quality", "El sueño va de 1 a 5."));
        }
        if self.discomfort.is_some_and(|d| d > 10) {
            return Err(err("discomfort", "Las molestias van de 0 a 10."));
        }
        Ok(Self {
            surface_or_equipment: clean_text(self.surface_or_equipment, "surface_or_equipment")?,
            discomfort_area: clean_text(self.discomfort_area, "discomfort_area")?,
            notes: clean_text(self.notes, "notes")?,
            ..self
        })
    }
}

fn best_of(values: &[f64], direction: Direction) -> Option<f64> {
    let it = values.iter().copied();
    match direction {
        Direction::LowerBetter => it.reduce(f64::min),
        _ => it.reduce(f64::max),
    }
}

fn mean_of(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

impl ResultInput {
    /// Validates against `metric` and scores every side. `now_utc` bounds the instant.
    pub fn validate(
        self,
        metric: &MetricSpec,
        now_utc: &str,
    ) -> Result<ValidResult, ValidationError> {
        if self.metric_id != metric.id {
            return Err(err("metric_id", "La métrica no coincide."));
        }
        if !is_utc_instant(&self.performed_at) {
            return Err(err("performed_at", "Fecha y hora no válidas."));
        }
        if is_utc_instant(now_utc) && self.performed_at.as_str() > now_utc {
            return Err(err(
                "performed_at",
                "No se pueden registrar resultados en el futuro.",
            ));
        }
        let on = CivilDate::parse_field(&self.performed_on, "performed_on")?;
        let at = CivilDate::parse(&self.performed_at[..10]).expect("checked above");
        if on.days_until(at).abs() > 1 {
            return Err(err(
                "performed_on",
                "La fecha local no coincide con la hora indicada.",
            ));
        }
        let is_load_reps = metric.kind == MetricKind::LoadReps;
        if !is_load_reps
            && !metric
                .measurement_sources
                .contains(&self.measurement_source)
        {
            return Err(err(
                "measurement_source",
                "Origen no admitido para esta métrica.",
            ));
        }
        // Sides: one "none" side, or left and/or right once each for per-side metrics.
        let sides_ok = if metric.per_side {
            !self.sides.is_empty()
                && self.sides.len() <= 2
                && self.sides.iter().all(|s| s.side != Side::None)
                && !(self.sides.len() == 2 && self.sides[0].side == self.sides[1].side)
        } else {
            self.sides.len() == 1 && self.sides[0].side == Side::None
        };
        if !sides_ok {
            return Err(err("sides", "Lados no válidos para esta métrica."));
        }
        let wants = |f: ExtraField| metric.extras.contains(&f);
        check_kg(
            self.body_mass_kg,
            "body_mass_kg",
            20.0,
            400.0,
            wants(ExtraField::BodyMass),
        )?;
        check_kg(
            self.external_load_kg,
            "external_load_kg",
            0.0,
            300.0,
            wants(ExtraField::ExternalLoad),
        )?;
        if self.grip_type.is_some() && !wants(ExtraField::GripType) {
            return Err(err("grip_type", "Esta métrica no usa tipo de agarre."));
        }
        if self.timing_method.is_some() && !wants(ExtraField::TimingMethod) {
            return Err(err(
                "timing_method",
                "Esta métrica no usa método de medida.",
            ));
        }
        let mut stopped_for_symptoms = false;
        let mut sides = Vec::with_capacity(self.sides.len());
        for side in self.sides {
            let s = score_side(side, metric, self.measurement_source)?;
            stopped_for_symptoms |= s
                .attempts
                .iter()
                .any(|a| a.stop_reason == Some(StopReason::Symptoms));
            sides.push(s);
        }
        Ok(ValidResult {
            metric: metric.clone(),
            performed_at: self.performed_at,
            performed_on: on.to_string(),
            sides,
            body_mass_kg: self.body_mass_kg,
            external_load_kg: self.external_load_kg,
            grip_type: self.grip_type,
            timing_method: self.timing_method,
            conditions: self.conditions.validate()?,
            stopped_for_symptoms,
        })
    }
}

fn check_kg(
    v: Option<f64>,
    field: &str,
    min: f64,
    max: f64,
    allowed: bool,
) -> Result<(), ValidationError> {
    match v {
        None => Ok(()),
        Some(_) if !allowed => Err(err(field, "Esta métrica no usa este dato.")),
        Some(x) if x.is_finite() && (min..=max).contains(&x) => Ok(()),
        Some(_) => Err(err(
            field,
            &format!("Valor fuera de rango ({min}–{max} kg)."),
        )),
    }
}

fn score_side(
    input: SideInput,
    metric: &MetricSpec,
    source: MeasurementSource,
) -> Result<ScoredSide, ValidationError> {
    let n = input.attempts.len() as u32;
    let (min, max) = metric.attempts.map_or((1, 1), |a| (a.min, a.max));
    if n == 0 || n > max {
        return Err(err(
            "attempts",
            &format!("Indica entre 1 y {max} intentos."),
        ));
    }
    let mut attempts = Vec::with_capacity(input.attempts.len());
    let mut exclusion = None;
    let mut direct = false;
    for (i, a) in input.attempts.into_iter().enumerate() {
        // Symptoms or pain always invalidate the attempt.
        let valid = a.valid
            && !matches!(
                a.stop_reason,
                Some(StopReason::Symptoms) | Some(StopReason::Pain)
            );
        let value = if metric.kind == MetricKind::LoadReps {
            let load = a.load_kg.ok_or_else(|| err("load_kg", "Falta la carga."))?;
            if !(load.is_finite() && load > 0.0 && load <= MAX_LOAD_KG) {
                return Err(err("load_kg", "Carga fuera de rango."));
            }
            let reps = a
                .reps
                .ok_or_else(|| err("reps", "Faltan las repeticiones."))?;
            if reps == 0 || reps > MAX_REPS {
                return Err(err("reps", "Repeticiones fuera de rango."));
            }
            if a.rir.is_some_and(|r| r > MAX_RIR) {
                return Err(err("rir", "El RIR va de 0 a 10."));
            }
            let set = SetValues {
                load_kg: Some(load),
                reps: Some(reps),
                rir: a.rir,
                ..SetValues::default()
            };
            match e1rm::estimate(&set, true) {
                Ok(e) if valid => {
                    direct |= e.effective_reps == 1;
                    Some(e.value_kg)
                }
                Ok(_) => None,
                Err(x) => {
                    if valid && exclusion.is_none() {
                        exclusion = Some(x);
                    }
                    None
                }
            }
        } else {
            if a.load_kg.is_some() || a.rir.is_some() {
                return Err(err(
                    "attempts",
                    "Carga y RIR solo en métricas de fuerza con carga.",
                ));
            }
            match a.value {
                None if valid => return Err(err("value", "Falta el valor del intento.")),
                None => None,
                Some(v) => {
                    if !v.is_finite() || (metric.display_unit.is_integer() && v.fract() != 0.0) {
                        return Err(err("value", "Valor no válido."));
                    }
                    let si = metric.display_unit.to_si(v);
                    if si < metric.range_si.min || si > metric.range_si.max {
                        return Err(err(
                            "value",
                            "Valor fuera del rango plausible para esta prueba.",
                        ));
                    }
                    Some(si)
                }
            }
        };
        attempts.push(ScoredAttempt {
            index: i as u32,
            value,
            valid,
            stop_reason: a.stop_reason,
            load_kg: a.load_kg,
            reps: a.reps,
            rir: a.rir,
        });
    }
    let valid: Vec<f64> = attempts
        .iter()
        .filter(|a| a.valid)
        .filter_map(|a| a.value)
        .collect();
    let best = best_of(&valid, metric.direction);
    let mean = mean_of(&valid);
    let value = match metric.scoring {
        Scoring::Mean => mean,
        _ => best,
    };
    let (source, value_kind) = if metric.kind == MetricKind::LoadReps {
        // A strength result is an estimate unless the best set was a single rep.
        let best_is_direct = direct
            && attempts.iter().any(|a| {
                a.valid && a.reps == Some(1) && a.rir.unwrap_or(0) == 0 && a.value == best
            });
        if best_is_direct {
            (MeasurementSource::Field, ValueKind::Measured)
        } else {
            (MeasurementSource::Formula, ValueKind::Estimated)
        }
    } else {
        (source, source.value_kind())
    };
    Ok(ScoredSide {
        side: input.side,
        incomplete: (valid.len() as u32) < min,
        exclusion: if value.is_none() { exclusion } else { None },
        attempts,
        value,
        best,
        mean,
        measurement_source: source,
        value_kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assessment::AssessmentCatalog;

    const NOW: &str = "2026-12-10T12:00:00Z";

    fn spec(id: &str) -> MetricSpec {
        let c = AssessmentCatalog::bundled();
        c.metric(id).unwrap().spec(c.version)
    }

    fn input(id: &str, sides: Vec<SideInput>) -> ResultInput {
        ResultInput {
            metric_id: id.into(),
            performed_at: "2026-12-10T09:00:00Z".into(),
            performed_on: "2026-12-10".into(),
            measurement_source: MeasurementSource::Field,
            sides,
            body_mass_kg: None,
            external_load_kg: None,
            grip_type: None,
            timing_method: None,
            conditions: Conditions::default(),
        }
    }

    fn values(side: Side, vals: &[(f64, bool)]) -> SideInput {
        SideInput {
            side,
            attempts: vals
                .iter()
                .map(|&(v, ok)| AttemptInput {
                    value: Some(v),
                    valid: ok,
                    ..Default::default()
                })
                .collect(),
        }
    }

    fn lift(load: f64, reps: u32, rir: Option<u32>) -> AttemptInput {
        AttemptInput {
            valid: true,
            load_kg: Some(load),
            reps: Some(reps),
            rir,
            ..Default::default()
        }
    }

    #[test]
    fn body_mass_is_stored_measured() {
        let r = input("body-mass", vec![values(Side::None, &[(74.2, true)])])
            .validate(&spec("body-mass"), NOW)
            .unwrap();
        assert_eq!(r.sides[0].value, Some(74.2));
        assert_eq!(r.sides[0].value_kind, ValueKind::Measured);
    }

    #[test]
    fn cmj_out_of_range_is_rejected() {
        let e = input(
            "countermovement-jump",
            vec![values(Side::None, &[(250.0, true)])],
        )
        .validate(&spec("countermovement-jump"), NOW)
        .unwrap_err();
        assert_eq!(e.field, "value");
    }

    #[test]
    fn three_jumps_best_and_mean() {
        let r = input(
            "countermovement-jump",
            vec![values(
                Side::None,
                &[(38.0, true), (40.5, true), (39.0, true)],
            )],
        )
        .validate(&spec("countermovement-jump"), NOW)
        .unwrap();
        let s = &r.sides[0];
        assert!((s.best.unwrap() - 0.405).abs() < 1e-9);
        assert!((s.mean.unwrap() - 0.391_666).abs() < 1e-5);
        assert!(!s.incomplete);
    }

    #[test]
    fn invalid_sprint_attempt_does_not_count() {
        let r = input(
            "sprint-10m",
            vec![values(
                Side::None,
                &[(1.92, true), (1.70, false), (1.88, true)],
            )],
        )
        .validate(&spec("sprint-10m"), NOW)
        .unwrap();
        assert_eq!(r.sides[0].value, Some(1.88));
        assert_eq!(r.sides[0].attempts.len(), 3);
    }

    #[test]
    fn knee_to_wall_keeps_both_sides() {
        let r = input(
            "knee-to-wall",
            vec![
                values(Side::Right, &[(11.0, true)]),
                values(Side::Left, &[(8.0, true)]),
            ],
        )
        .validate(&spec("knee-to-wall"), NOW)
        .unwrap();
        assert!((r.sides[0].value.unwrap() - 0.11).abs() < 1e-9);
        assert!((r.sides[1].value.unwrap() - 0.08).abs() < 1e-9);
        // "diferencia 3 cm": right − left.
        assert!((side_difference(&r.sides).unwrap() - 0.03).abs() < 1e-9);
        assert_eq!(side_difference(&r.sides[..1]), None);
    }

    #[test]
    fn per_side_metric_needs_sides() {
        let e = input("knee-to-wall", vec![values(Side::None, &[(11.0, true)])])
            .validate(&spec("knee-to-wall"), NOW)
            .unwrap_err();
        assert_eq!(e.field, "sides");
    }

    #[test]
    fn bench_press_standardized_set_gives_estimate() {
        let r = input(
            "bench-press-e1rm",
            vec![SideInput {
                side: Side::None,
                attempts: vec![lift(80.0, 6, Some(2))],
            }],
        )
        .validate(&spec("bench-press-e1rm"), NOW)
        .unwrap();
        let s = &r.sides[0];
        assert!((s.value.unwrap() - 80.0 * (1.0 + 8.0 / 30.0)).abs() < 1e-9);
        assert_eq!(s.value_kind, ValueKind::Estimated);
        assert_eq!(s.measurement_source, MeasurementSource::Formula);
        assert!(!r.has_direct_max_attempt());
    }

    #[test]
    fn too_many_reps_gives_no_e1rm() {
        let r = input(
            "bench-press-e1rm",
            vec![SideInput {
                side: Side::None,
                attempts: vec![lift(60.0, 14, Some(1))],
            }],
        )
        .validate(&spec("bench-press-e1rm"), NOW)
        .unwrap();
        assert_eq!(r.sides[0].value, None);
        assert_eq!(r.sides[0].exclusion, Some(E1rmExclusion::TooManyReps));
        assert_eq!(r.sides[0].attempts[0].reps, Some(14));
    }

    #[test]
    fn single_rep_is_a_measured_max() {
        let r = input(
            "bench-press-e1rm",
            vec![SideInput {
                side: Side::None,
                attempts: vec![lift(100.0, 1, Some(0))],
            }],
        )
        .validate(&spec("bench-press-e1rm"), NOW)
        .unwrap();
        assert_eq!(r.sides[0].value_kind, ValueKind::Measured);
        assert!(r.has_direct_max_attempt());
    }

    #[test]
    fn pull_ups_keep_body_mass_and_load() {
        let mut i = input(
            "pull-up-max-reps",
            vec![values(Side::None, &[(12.0, true)])],
        );
        i.body_mass_kg = Some(75.0);
        i.external_load_kg = Some(0.0);
        let r = i.validate(&spec("pull-up-max-reps"), NOW).unwrap();
        assert_eq!(r.sides[0].value, Some(12.0));
        assert_eq!(
            (r.body_mass_kg, r.external_load_kg),
            (Some(75.0), Some(0.0))
        );
    }

    #[test]
    fn fractional_reps_are_rejected() {
        let e = input(
            "pull-up-max-reps",
            vec![values(Side::None, &[(12.5, true)])],
        )
        .validate(&spec("pull-up-max-reps"), NOW)
        .unwrap_err();
        assert_eq!(e.field, "value");
    }

    #[test]
    fn dead_hang_with_grip_and_discomfort() {
        let mut i = input("dead-hang", vec![values(Side::None, &[(75.0, true)])]);
        i.grip_type = Some(GripType::Pronated);
        i.body_mass_kg = Some(75.0);
        i.conditions.discomfort = Some(4);
        i.conditions.discomfort_area = Some("hombro derecho".into());
        let r = i.validate(&spec("dead-hang"), NOW).unwrap();
        assert_eq!(r.conditions.discomfort, Some(4));
        assert_eq!(r.grip_type, Some(GripType::Pronated));
    }

    #[test]
    fn symptoms_invalidate_the_attempt() {
        let mut side = values(Side::None, &[(1500.0, true)]);
        side.attempts[0].stop_reason = Some(StopReason::Symptoms);
        let r = input("cooper-12min", vec![side])
            .validate(&spec("cooper-12min"), NOW)
            .unwrap();
        assert!(!r.sides[0].attempts[0].valid);
        assert_eq!(r.sides[0].value, None);
        assert!(r.stopped_for_symptoms);
    }

    #[test]
    fn wearable_value_is_estimated_and_lab_source_refused() {
        let mut i = input("vo2max-wearable", vec![values(Side::None, &[(48.0, true)])]);
        i.measurement_source = MeasurementSource::Wearable;
        let r = i.clone().validate(&spec("vo2max-wearable"), NOW).unwrap();
        assert_eq!(r.sides[0].value_kind, ValueKind::Estimated);
        i.measurement_source = MeasurementSource::Lab;
        assert!(i.validate(&spec("vo2max-wearable"), NOW).is_err());
    }

    #[test]
    fn future_instant_and_mismatched_day_are_rejected() {
        let mut i = input("body-mass", vec![values(Side::None, &[(74.0, true)])]);
        i.performed_at = "2026-12-11T09:00:00Z".into();
        assert!(i.clone().validate(&spec("body-mass"), NOW).is_err());
        i.performed_at = "2026-12-01T09:00:00Z".into();
        assert_eq!(
            i.validate(&spec("body-mass"), NOW).unwrap_err().field,
            "performed_on"
        );
    }

    #[test]
    fn timing_method_only_where_asked() {
        let mut i = input("body-mass", vec![values(Side::None, &[(74.0, true)])]);
        i.timing_method = Some(TimingMethod::Stopwatch);
        assert!(i.validate(&spec("body-mass"), NOW).is_err());
    }
}
