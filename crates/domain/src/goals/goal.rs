//! Stored goal records and the validation of every input. Values are SI; dates of a
//! goal are local `YYYY-MM-DD`, instants ISO 8601 UTC.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    CriterionKind, GoalCategory, GoalEventKind, GoalKind, GoalPriority, GoalStatus, MediaKind,
    MAX_CRITERION_REPS, MAX_CRITERION_SECONDS, MAX_DURATION_S, MAX_MILESTONES, MAX_NAME_CHARS,
    MAX_NOTES_CHARS, MAX_REPS, MAX_STAGES, MIN_STAGES,
};
use crate::assessment::result::is_utc_instant;
use crate::assessment::{Direction, DisplayUnit, Range, Side};
use crate::civil_date::CivilDate;
use crate::dashboard::targets::MAX_DUE_DAYS;
use crate::dashboard::TargetKind;
use crate::ValidationError;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Criterion {
    pub kind: CriterionKind,
    pub value: f64,
}

impl Criterion {
    pub fn validate(&self, field: &str) -> Result<(), ValidationError> {
        let max = match self.kind {
            CriterionKind::Seconds => MAX_CRITERION_SECONDS,
            CriterionKind::Reps => MAX_CRITERION_REPS,
        };
        let whole = self.kind != CriterionKind::Reps || self.value.fract() == 0.0;
        if !self.value.is_finite() || self.value <= 0.0 || self.value > max || !whole {
            return Err(ValidationError::new(
                field,
                "El criterio de la etapa está fuera de rango.",
            ));
        }
        Ok(())
    }

    /// The attempt's own value for this criterion: hold time or repetitions.
    pub fn achieved(&self, duration_s: Option<f64>, value: Option<f64>) -> Option<f64> {
        match self.kind {
            CriterionKind::Seconds => duration_s,
            CriterionKind::Reps => value,
        }
    }

    pub fn is_met(&self, duration_s: Option<f64>, value: Option<f64>) -> bool {
        self.achieved(duration_s, value)
            .is_some_and(|v| v >= self.value)
    }
}

/// Destination of a performance goal in `metric_target`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TargetRef {
    pub kind: TargetKind,
    pub ref_id: String,
    pub side: Side,
}

/// Unit, direction and values of a free goal (SI).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FreeTarget {
    pub unit: DisplayUnit,
    pub direction: Direction,
    pub start_si: f64,
    pub target_si: f64,
}

/// Plausible SI range of a free goal's value by unit (product limits).
pub fn free_unit_range(unit: DisplayUnit) -> Option<Range> {
    let (min, max) = match unit {
        DisplayUnit::Kg => (0.0, 1000.0),
        DisplayUnit::Cm => (0.0, 10.0),
        DisplayUnit::M => (0.0, 100_000.0),
        DisplayUnit::S => (0.0, 86_400.0),
        DisplayUnit::Reps => (0.0, 10_000.0),
        DisplayUnit::Bpm => (20.0, 250.0),
        DisplayUnit::MlKgMin => (5.0, 100.0),
        DisplayUnit::Deg => (0.0, 360.0),
        DisplayUnit::Level => return None,
    };
    Some(Range { min, max })
}

fn in_range(v: f64, r: Range) -> bool {
    v.is_finite() && v >= r.min && v <= r.max
}

impl FreeTarget {
    pub fn validate(self) -> Result<Self, ValidationError> {
        let Some(range) = free_unit_range(self.unit) else {
            return Err(ValidationError::new("unit", "Unidad no admitida."));
        };
        if self.direction == Direction::Neutral {
            return Err(ValidationError::new(
                "direction",
                "Elige si más es mejor o menos es mejor.",
            ));
        }
        if !in_range(self.start_si, range) {
            return Err(ValidationError::new(
                "start",
                "El valor inicial está fuera de rango.",
            ));
        }
        if !in_range(self.target_si, range) {
            return Err(ValidationError::new(
                "target",
                "El objetivo está fuera de rango.",
            ));
        }
        let towards = match self.direction {
            Direction::HigherBetter => self.target_si > self.start_si,
            _ => self.target_si < self.start_si,
        };
        if !towards {
            return Err(ValidationError::new(
                "target",
                "El objetivo debe ser mejor que el valor inicial en el sentido elegido.",
            ));
        }
        if self.unit.is_integer() && (self.start_si.fract() != 0.0 || self.target_si.fract() != 0.0)
        {
            return Err(ValidationError::new(
                "target",
                "Las repeticiones son números enteros.",
            ));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StageInput {
    /// Existing stage when editing a progression; None for a new one.
    pub id: Option<u32>,
    pub name: String,
    pub criterion: Option<Criterion>,
}

/// New goal. Skill: `skill_id` (catalog) and/or `stages` (own or edited progression;
/// empty = copy the catalog). Performance: `target_ref` and, to set or replace the
/// active target, `target_value_si`. Free: `free`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalInput {
    pub kind: GoalKind,
    pub title: String,
    pub category: GoalCategory,
    pub priority: GoalPriority,
    pub due_date: Option<String>,
    pub skill_id: Option<String>,
    pub stages: Vec<StageInput>,
    /// The first N stages are already mastered when the goal is created.
    pub initial_reached: u32,
    pub target_ref: Option<TargetRef>,
    pub target_value_si: Option<f64>,
    pub free: Option<FreeTarget>,
    /// Numeric milestones (SI) for free and performance goals.
    pub milestones: Vec<f64>,
}

/// Editable details of an open goal. `target_si`: new target of a free goal, or of the
/// performance goal's metric target (same operation as in the dashboard).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalDetailsInput {
    pub title: String,
    pub priority: GoalPriority,
    pub due_date: Option<String>,
    pub target_si: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalAttemptInput {
    pub goal_id: u32,
    pub stage_id: Option<u32>,
    /// `YYYY-MM-DDTHH:MM:SSZ`.
    pub performed_at: String,
    /// Local calendar day of `performed_at`.
    pub performed_on: String,
    pub success: bool,
    /// Repetitions, or a value in the goal's unit (SI).
    pub value_si: Option<f64>,
    pub duration_s: Option<f64>,
    pub notes: Option<String>,
}

pub fn check_title(title: &str) -> Result<String, ValidationError> {
    let t = title.trim();
    if t.is_empty() {
        return Err(ValidationError::new("title", "Escribe un título."));
    }
    if t.chars().count() > MAX_NAME_CHARS {
        return Err(ValidationError::new(
            "title",
            "Título demasiado largo (máximo 120 caracteres).",
        ));
    }
    Ok(t.to_string())
}

/// Same rule as `performance-targets`: not in the past and at most 5 years ahead.
pub fn check_due_date(
    due: Option<String>,
    today: CivilDate,
) -> Result<Option<String>, ValidationError> {
    let Some(d) = due.filter(|d| !d.is_empty()) else {
        return Ok(None);
    };
    let date = CivilDate::parse_field(&d, "due_date")?;
    if date < today {
        return Err(ValidationError::new(
            "due_date",
            "La fecha del objetivo no puede ser pasada.",
        ));
    }
    if date > today.add_days(MAX_DUE_DAYS) {
        return Err(ValidationError::new(
            "due_date",
            "La fecha del objetivo es demasiado lejana (máximo 5 años).",
        ));
    }
    Ok(Some(d))
}

/// Validates a progression: 2–20 stages, names of 1–120 characters, criteria in range.
pub fn check_stages(stages: Vec<StageInput>) -> Result<Vec<StageInput>, ValidationError> {
    if !(MIN_STAGES..=MAX_STAGES).contains(&stages.len()) {
        return Err(ValidationError::new(
            "stages",
            "Una progresión tiene entre 2 y 20 etapas.",
        ));
    }
    stages
        .into_iter()
        .map(|s| {
            let name = s.name.trim().to_string();
            if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
                return Err(ValidationError::new(
                    "stages",
                    "Cada etapa necesita un nombre de 1 a 120 caracteres.",
                ));
            }
            if let Some(c) = &s.criterion {
                c.validate("stages")?;
            }
            Ok(StageInput { name, ..s })
        })
        .collect()
}

/// Numeric milestones strictly between start and target, in the goal's direction;
/// at most 10, sorted from the start towards the target, no repeats.
pub fn check_milestones(
    mut values: Vec<f64>,
    start: f64,
    target: f64,
) -> Result<Vec<f64>, ValidationError> {
    if values.len() > MAX_MILESTONES {
        return Err(ValidationError::new("milestones", "Como máximo 10 hitos."));
    }
    let (lo, hi) = if start < target {
        (start, target)
    } else {
        (target, start)
    };
    if values
        .iter()
        .any(|v| !v.is_finite() || *v <= lo || *v >= hi)
    {
        return Err(ValidationError::new(
            "milestones",
            "Cada hito debe estar entre el valor inicial y el objetivo.",
        ));
    }
    values.sort_by(|a, b| a.total_cmp(b));
    values.dedup();
    if target < start {
        values.reverse();
    }
    Ok(values)
}

pub fn check_notes(notes: Option<String>) -> Result<Option<String>, ValidationError> {
    match notes
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
    {
        Some(n) if n.chars().count() > MAX_NOTES_CHARS => Err(ValidationError::new(
            "notes",
            "Notas demasiado largas (máximo 2000 caracteres).",
        )),
        other => Ok(other),
    }
}

impl GoalAttemptInput {
    /// Checks that do not depend on the goal: instant, local day, notes and ranges of
    /// duration. The goal-dependent checks live in `progress::check_attempt_value`.
    pub fn validate(mut self, now_utc: &str) -> Result<Self, ValidationError> {
        if !is_utc_instant(&self.performed_at) {
            return Err(ValidationError::new(
                "performed_at",
                "Fecha y hora no válidas.",
            ));
        }
        if is_utc_instant(now_utc) && self.performed_at.as_str() > now_utc {
            return Err(ValidationError::new(
                "performed_at",
                "No se pueden registrar intentos en el futuro.",
            ));
        }
        let on = CivilDate::parse_field(&self.performed_on, "performed_on")?;
        let at = CivilDate::parse(&self.performed_at[..10]).expect("checked above");
        if on.days_until(at).abs() > 1 {
            return Err(ValidationError::new(
                "performed_on",
                "La fecha local no coincide con la hora indicada.",
            ));
        }
        if let Some(d) = self.duration_s {
            if !d.is_finite() || !(0.0..=MAX_DURATION_S).contains(&d) {
                return Err(ValidationError::new(
                    "duration_s",
                    "La duración debe estar entre 0 y 3600 s.",
                ));
            }
            // One decimal, as the stopwatch shows.
            self.duration_s = Some((d * 10.0).round() / 10.0);
        }
        if self.value_si.is_some_and(|v| !v.is_finite()) {
            return Err(ValidationError::new("value", "Valor no válido."));
        }
        self.notes = check_notes(self.notes)?;
        Ok(self)
    }
}

/// Validates repetitions of a reps stage (whole number, 0–1000).
pub fn check_reps(v: f64) -> Result<(), ValidationError> {
    if !(0.0..=MAX_REPS).contains(&v) || v.fract() != 0.0 {
        return Err(ValidationError::new(
            "value",
            "Las repeticiones son un número entero entre 0 y 1000.",
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalRecord {
    pub id: u32,
    pub kind: GoalKind,
    pub title: String,
    pub category: GoalCategory,
    pub skill_id: Option<String>,
    pub target_ref: Option<TargetRef>,
    /// Free goals only (performance goals take the metric's).
    pub free: Option<FreeTarget>,
    /// Skill goals: stages already mastered when created.
    pub start_stages: Option<u32>,
    /// Free and skill goals; performance goals use the metric target's date.
    pub due_date: Option<String>,
    pub priority: GoalPriority,
    pub status: GoalStatus,
    pub completed_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalStage {
    pub id: u32,
    /// 1-based order inside the current progression.
    pub position: u32,
    pub name: String,
    pub criterion: Option<Criterion>,
    pub reached_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalMilestone {
    pub id: u32,
    pub value_si: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalMedia {
    pub id: u32,
    pub attempt_id: u32,
    pub kind: MediaKind,
    pub mime: String,
    /// Serialized as a JSON number (≤500 MB, well within 2^53).
    #[ts(type = "number")]
    pub size_bytes: u64,
    pub created_at: String,
    /// False when the file is missing on disk ("Archivo no disponible").
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalAttempt {
    pub id: u32,
    pub goal_id: u32,
    pub stage_id: Option<u32>,
    pub performed_at: String,
    pub performed_on: String,
    pub success: bool,
    pub value_si: Option<f64>,
    pub duration_s: Option<f64>,
    pub notes: Option<String>,
    /// Performance goals: practice that does not count for the target.
    pub practice: bool,
    pub created_at: String,
    pub media: Vec<GoalMedia>,
}

/// One history entry. `label`, `from` and `to` are short texts (stage name, values,
/// statuses) captured when the event happened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalEvent {
    pub id: u32,
    pub at: String,
    pub kind: GoalEventKind,
    pub label: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> CivilDate {
        CivilDate::parse("2026-12-10").unwrap()
    }

    #[test]
    fn title_and_due_date() {
        assert_eq!(check_title("  ").unwrap_err().field, "title");
        assert_eq!(check_title(" Plancha 3 min ").unwrap(), "Plancha 3 min");
        assert!(check_title(&"x".repeat(121)).is_err());
        assert_eq!(check_due_date(Some("".into()), today()).unwrap(), None);
        assert!(check_due_date(Some("2026-12-09".into()), today()).is_err());
        assert!(check_due_date(Some("2032-12-10".into()), today()).is_err());
        assert!(check_due_date(Some("2027-06-01".into()), today()).is_ok());
    }

    fn free(dir: Direction, start: f64, target: f64) -> FreeTarget {
        FreeTarget {
            unit: DisplayUnit::S,
            direction: dir,
            start_si: start,
            target_si: target,
        }
    }

    #[test]
    fn free_target_rules() {
        assert!(free(Direction::HigherBetter, 60.0, 180.0)
            .validate()
            .is_ok());
        assert!(free(Direction::LowerBetter, 1800.0, 1500.0)
            .validate()
            .is_ok());
        assert_eq!(
            free(Direction::HigherBetter, 180.0, 60.0)
                .validate()
                .unwrap_err()
                .field,
            "target"
        );
        assert_eq!(
            free(Direction::Neutral, 60.0, 180.0)
                .validate()
                .unwrap_err()
                .field,
            "direction"
        );
        assert!(free(Direction::HigherBetter, 60.0, 100_000.0)
            .validate()
            .is_err());
        let mut level = free(Direction::HigherBetter, 1.0, 2.0);
        level.unit = DisplayUnit::Level;
        assert_eq!(level.validate().unwrap_err().field, "unit");
        let mut reps = free(Direction::HigherBetter, 1.0, 2.5);
        reps.unit = DisplayUnit::Reps;
        assert!(reps.validate().is_err());
    }

    fn stage(name: &str) -> StageInput {
        StageInput {
            id: None,
            name: name.into(),
            criterion: None,
        }
    }

    #[test]
    fn progression_limits() {
        assert!(check_stages(vec![stage("a")]).is_err());
        assert!(check_stages(vec![stage("a"); 21]).is_err());
        assert!(check_stages(vec![stage("a"), stage(" ")]).is_err());
        assert!(check_stages(vec![stage("a"), stage(&"b".repeat(121))]).is_err());
        let mut bad = stage("b");
        bad.criterion = Some(Criterion {
            kind: CriterionKind::Reps,
            value: 2.5,
        });
        assert!(check_stages(vec![stage("a"), bad]).is_err());
        let ok = check_stages(vec![stage(" a "), stage("b")]).unwrap();
        assert_eq!(ok[0].name, "a");
    }

    #[test]
    fn milestones_between_start_and_target() {
        assert_eq!(
            check_milestones(vec![8.0, 3.0, 5.0, 5.0], 1.0, 10.0).unwrap(),
            [3.0, 5.0, 8.0]
        );
        assert_eq!(
            check_milestones(vec![1700.0, 1600.0], 1800.0, 1500.0).unwrap(),
            [1700.0, 1600.0]
        );
        assert!(check_milestones(vec![10.0], 1.0, 10.0).is_err());
        assert!(check_milestones(vec![2.0; 11], 1.0, 10.0).is_err());
    }

    fn attempt() -> GoalAttemptInput {
        GoalAttemptInput {
            goal_id: 1,
            stage_id: None,
            performed_at: "2026-12-10T10:00:00Z".into(),
            performed_on: "2026-12-10".into(),
            success: true,
            value_si: None,
            duration_s: Some(14.34),
            notes: Some("  codos bloqueados ".into()),
        }
    }

    #[test]
    fn attempt_validation() {
        let now = "2026-12-10T12:00:00Z";
        let a = attempt().validate(now).unwrap();
        assert_eq!(a.duration_s, Some(14.3));
        assert_eq!(a.notes.as_deref(), Some("codos bloqueados"));
        let mut future = attempt();
        future.performed_at = "2026-12-10T13:00:00Z".into();
        assert_eq!(future.validate(now).unwrap_err().field, "performed_at");
        let mut long = attempt();
        long.duration_s = Some(3601.0);
        assert_eq!(long.validate(now).unwrap_err().field, "duration_s");
        let mut notes = attempt();
        notes.notes = Some("x".repeat(2001));
        assert_eq!(notes.validate(now).unwrap_err().field, "notes");
        let mut day = attempt();
        day.performed_on = "2026-12-01".into();
        assert_eq!(day.validate(now).unwrap_err().field, "performed_on");
        assert!(check_reps(12.0).is_ok());
        assert!(check_reps(1.5).is_err());
        assert!(check_reps(1001.0).is_err());
    }

    #[test]
    fn criterion_met() {
        let c = Criterion {
            kind: CriterionKind::Seconds,
            value: 10.0,
        };
        assert!(c.is_met(Some(11.0), None));
        assert!(!c.is_met(Some(7.0), None));
        assert!(!c.is_met(None, Some(20.0)));
    }
}
