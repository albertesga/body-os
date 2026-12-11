//! What to train in each phase of a goal: a main practice (the stage's own movement,
//! with dose and execution cues) and up to three support exercises of the library.
//!
//! Practice doses of the catalog are the app's product criteria, without a verified
//! reference, and the UI says so. Support doses come from the app's prescription
//! (`plan::prescribe::item_prescription`), which carries its own bases.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::MAX_NAME_CHARS;
use crate::exercise::ValueRange;
use crate::ValidationError;

/// Label of the catalog's practice doses.
pub const PRACTICE_BASIS_TEXT: &str = "Pauta orientativa, sin referencia verificada";
/// Label of a dose the user changed.
pub const USER_BASIS_TEXT: &str = "Pauta tuya";

pub const MAX_PRACTICE: usize = 1;
pub const MAX_SUPPORT: usize = 3;
pub const MAX_CUES: usize = 4;
pub const MIN_CATALOG_CUES: usize = 2;
pub const MAX_CUE_CHARS: usize = 200;

/// Plausible input ranges of a dose (product limits).
pub const SETS: ValueRange = ValueRange { min: 1, max: 10 };
pub const REPS: ValueRange = ValueRange { min: 1, max: 50 };
pub const SECONDS: ValueRange = ValueRange { min: 1, max: 600 };
pub const REST_S: ValueRange = ValueRange { min: 15, max: 300 };
pub const DAYS: ValueRange = ValueRange { min: 1, max: 7 };
pub const MAX_RIR: u32 = 10;

/// How much and how often: sets, repetitions or seconds (per side when it applies),
/// rest between sets and days per week.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Dose {
    pub sets: ValueRange,
    pub reps: Option<ValueRange>,
    pub seconds: Option<ValueRange>,
    pub per_side: bool,
    pub rest_s: u32,
    pub days_per_week: ValueRange,
}

fn within(r: ValueRange, limits: ValueRange) -> bool {
    r.min >= limits.min && r.max <= limits.max && r.min <= r.max
}

impl Dose {
    pub fn validate(&self) -> Result<(), ValidationError> {
        let bad = |field: &str, msg: &str| Err(ValidationError::new(field, msg));
        if !within(self.sets, SETS) {
            return bad("sets", "Las series deben estar entre 1 y 10.");
        }
        match (self.reps, self.seconds) {
            (Some(r), None) if !within(r, REPS) => {
                return bad("reps", "Las repeticiones deben estar entre 1 y 50.")
            }
            (None, Some(s)) if !within(s, SECONDS) => {
                return bad("seconds", "Los segundos deben estar entre 1 y 600.")
            }
            (Some(_), None) | (None, Some(_)) => {}
            _ => return bad("reps", "Indica repeticiones o segundos, no ambos."),
        }
        if self.rest_s < REST_S.min || self.rest_s > REST_S.max {
            return bad("rest_s", "El descanso debe estar entre 15 y 300 s.");
        }
        if !within(self.days_per_week, DAYS) {
            return bad(
                "days_per_week",
                "Los días por semana deben estar entre 1 y 7.",
            );
        }
        Ok(())
    }
}

/// Catalog: main practice of a stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PracticeDef {
    pub dose: Dose,
    pub cues: Vec<String>,
}

/// Catalog: support exercise of the library and how often to train it. Sets,
/// repetitions and rest come from the app's prescription when the plan is copied.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SupportDef {
    pub exercise_id: String,
    pub days_per_week: ValueRange,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StagePlanDef {
    pub practice: PracticeDef,
    pub support: Vec<SupportDef>,
}

fn cue_ok(c: &str) -> bool {
    !c.trim().is_empty() && c.chars().count() <= MAX_CUE_CHARS
}

impl StagePlanDef {
    /// Shape checks of the catalog; library ids are checked by the catalog loader.
    pub fn check(&self) -> Result<(), String> {
        self.practice.dose.validate().map_err(|e| e.message)?;
        let n = self.practice.cues.len();
        if !(MIN_CATALOG_CUES..=MAX_CUES).contains(&n)
            || !self.practice.cues.iter().all(|c| cue_ok(c))
        {
            return Err("claves de ejecución fuera de rango".into());
        }
        check_support_defs(&self.support)
    }
}

pub fn check_support_defs(support: &[SupportDef]) -> Result<(), String> {
    if support.len() > MAX_SUPPORT {
        return Err("más de 3 ejercicios de apoyo".into());
    }
    for (i, s) in support.iter().enumerate() {
        if !within(s.days_per_week, DAYS) {
            return Err(format!("{}: días por semana fuera de rango", s.exercise_id));
        }
        if support[..i].iter().any(|o| o.exercise_id == s.exercise_id) {
            return Err(format!("{}: apoyo repetido", s.exercise_id));
        }
    }
    Ok(())
}

vocabulary!(
    PlanRole {
        Practice => "practice",
        Support => "support",
    }
);

vocabulary!(
    /// Origin of a stored dose: catalog practice, app prescription, or the user.
    PlanBasis {
        Catalog => "catalog",
        Prescription => "prescription",
        User => "user",
    }
);

/// A phase of a goal: a stage (skill), the stretch that ends at a numeric milestone, or
/// the last stretch up to the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum PhaseRef {
    Stage { stage_id: u32 },
    Milestone { milestone_id: u32 },
    Final,
}

/// Stored plan item of a phase.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlanItem {
    pub id: u32,
    pub role: PlanRole,
    /// Support: library or own exercise.
    pub exercise_id: Option<String>,
    /// Practice with its own name; None = the phase's name.
    pub name: Option<String>,
    pub dose: Dose,
    pub rir_target: Option<u32>,
    pub cues: Vec<String>,
    pub basis: PlanBasis,
    pub updated_at: String,
}

/// Item of a phase plan as the user saves it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlanItemInput {
    pub role: PlanRole,
    pub exercise_id: Option<String>,
    pub name: Option<String>,
    pub dose: Dose,
    pub rir_target: Option<u32>,
    pub cues: Vec<String>,
}

/// Item ready to store, with its basis.
#[derive(Debug, Clone, PartialEq)]
pub struct NewPlanItem {
    pub role: PlanRole,
    pub exercise_id: Option<String>,
    pub name: Option<String>,
    pub dose: Dose,
    pub rir_target: Option<u32>,
    pub cues: Vec<String>,
    pub basis: PlanBasis,
}

impl From<PlanItemInput> for NewPlanItem {
    fn from(i: PlanItemInput) -> Self {
        Self {
            role: i.role,
            exercise_id: i.exercise_id,
            name: i.name,
            dose: i.dose,
            rir_target: i.rir_target,
            cues: i.cues,
            basis: PlanBasis::User,
        }
    }
}

/// Validates the plan of one phase as the user edits it: at most one practice and three
/// support exercises, no repeated exercise, doses and texts in range. Library ids are
/// checked by the caller. Practice goes first, then support in the given order.
pub fn check_plan(items: Vec<PlanItemInput>) -> Result<Vec<PlanItemInput>, ValidationError> {
    let practice = items
        .iter()
        .filter(|i| i.role == PlanRole::Practice)
        .count();
    let support = items.len() - practice;
    if practice > MAX_PRACTICE {
        return Err(ValidationError::new(
            "items",
            "Una fase tiene como mucho una práctica principal.",
        ));
    }
    if support > MAX_SUPPORT {
        return Err(ValidationError::new(
            "items",
            "Una fase tiene como mucho 3 ejercicios de apoyo.",
        ));
    }
    let mut out: Vec<PlanItemInput> = Vec::with_capacity(items.len());
    for mut i in items {
        i.dose.validate()?;
        if i.rir_target.is_some_and(|r| r > MAX_RIR) {
            return Err(ValidationError::new(
                "rir_target",
                "RIR fuera de rango (0–10).",
            ));
        }
        i.name = i
            .name
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty());
        if i.name
            .as_ref()
            .is_some_and(|n| n.chars().count() > MAX_NAME_CHARS || n.chars().any(char::is_control))
        {
            return Err(ValidationError::new(
                "name",
                "El nombre tiene como mucho 120 caracteres, sin caracteres de control.",
            ));
        }
        i.cues = i
            .cues
            .into_iter()
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .collect();
        if i.cues.len() > MAX_CUES
            || i.cues
                .iter()
                .any(|c| c.chars().count() > MAX_CUE_CHARS || c.chars().any(char::is_control))
        {
            return Err(ValidationError::new(
                "cues",
                "Hasta 4 claves de como mucho 200 caracteres, sin caracteres de control.",
            ));
        }
        match i.role {
            PlanRole::Practice => {
                if i.exercise_id.is_some() {
                    return Err(ValidationError::new(
                        "exercise_id",
                        "La práctica principal no es un ejercicio de la biblioteca.",
                    ));
                }
            }
            PlanRole::Support => {
                let Some(id) = i.exercise_id.as_deref() else {
                    return Err(ValidationError::new(
                        "exercise_id",
                        "Elige un ejercicio de la biblioteca.",
                    ));
                };
                if id.is_empty() || id.len() > 64 {
                    return Err(ValidationError::new("exercise_id", "Ejercicio no válido."));
                }
                if out.iter().any(|o| o.exercise_id.as_deref() == Some(id)) {
                    return Err(ValidationError::new(
                        "exercise_id",
                        "Ese ejercicio ya está en la fase.",
                    ));
                }
                i.name = None;
            }
        }
        out.push(i);
    }
    out.sort_by_key(|i| i.role != PlanRole::Practice);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(min: u32, max: u32) -> ValueRange {
        ValueRange { min, max }
    }

    pub(crate) fn hold(sets: u32, s: u32) -> Dose {
        Dose {
            sets: r(sets, sets),
            reps: None,
            seconds: Some(r(s, s)),
            per_side: false,
            rest_s: 90,
            days_per_week: r(3, 4),
        }
    }

    fn practice(dose: Dose) -> PlanItemInput {
        PlanItemInput {
            role: PlanRole::Practice,
            exercise_id: None,
            name: None,
            dose,
            rir_target: None,
            cues: vec!["Codos bloqueados".into()],
        }
    }

    fn support(id: &str) -> PlanItemInput {
        PlanItemInput {
            role: PlanRole::Support,
            exercise_id: Some(id.into()),
            name: None,
            dose: Dose {
                reps: Some(r(8, 12)),
                seconds: None,
                ..hold(3, 1)
            },
            rir_target: Some(2),
            cues: vec![],
        }
    }

    #[test]
    fn dose_ranges() {
        assert!(hold(4, 15).validate().is_ok());
        assert_eq!(hold(0, 15).validate().unwrap_err().field, "sets");
        assert_eq!(hold(3, 0).validate().unwrap_err().field, "seconds");
        let both = Dose {
            reps: Some(r(5, 5)),
            ..hold(3, 10)
        };
        assert!(both.validate().is_err());
        let rest = Dose {
            rest_s: 5,
            ..hold(3, 10)
        };
        assert_eq!(rest.validate().unwrap_err().field, "rest_s");
        let days = Dose {
            days_per_week: r(2, 8),
            ..hold(3, 10)
        };
        assert!(days.validate().is_err());
        let inverted = Dose {
            sets: r(4, 2),
            ..hold(3, 10)
        };
        assert!(inverted.validate().is_err());
    }

    #[test]
    fn plan_limits_and_order() {
        let ok = check_plan(vec![support("inverted-row"), practice(hold(4, 15))]).unwrap();
        assert_eq!(ok[0].role, PlanRole::Practice);
        assert!(check_plan(vec![practice(hold(4, 15)), practice(hold(3, 10))]).is_err());
        let four = vec![
            support("a-a"),
            support("b-b"),
            support("c-c"),
            support("d-d"),
        ];
        assert!(check_plan(four).is_err());
        assert!(check_plan(vec![support("a-a"), support("a-a")]).is_err());
        let mut no_id = support("a-a");
        no_id.exercise_id = None;
        assert!(check_plan(vec![no_id]).is_err());
        let mut lib_practice = practice(hold(3, 10));
        lib_practice.exercise_id = Some("push-up".into());
        assert!(check_plan(vec![lib_practice]).is_err());
        let mut control = practice(hold(3, 10));
        control.cues = vec!["a\u{0007}b".into()];
        assert_eq!(check_plan(vec![control]).unwrap_err().field, "cues");
        let mut many_cues = practice(hold(3, 10));
        many_cues.cues = vec!["a".into(); 5];
        assert!(check_plan(vec![many_cues]).is_err());
        let mut zero = practice(hold(3, 10));
        zero.dose.sets = r(0, 0);
        assert_eq!(check_plan(vec![zero]).unwrap_err().field, "sets");
        assert!(check_plan(vec![]).unwrap().is_empty());
    }
}
