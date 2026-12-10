//! Default values of a generated routine item, each with its basis. Builds on the
//! orientative prescription of the exercise library and adds power, load intent and
//! rest. Verified (ACSM 2026, Currier et al., Med Sci Sports Exerc 58(4):851–872,
//! read 2026-12-10):
//! - strength: ≥80 % 1RM, 2–3 sets per exercise and session;
//! - hypertrophy: ≥2 sets per exercise; ≥10 sets/week per muscle group show a
//!   dose-response (a reference, not an individual requirement);
//! - power: 30–70 % 1RM with maximal intended concentric velocity; fatiguing efforts
//!   do not enhance power;
//! - training to momentary failure does not consistently improve outcomes.
//!
//! ACSM 2026 gives no repetition ranges, rest intervals or session length: those
//! values are heuristics and are labelled so.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{RoutineItem, SlotId, SlotRole};
use crate::exercise::{prescription, Exercise, PrescriptionBasis, PrescriptionKind, ValueRange};
use crate::profile::GoalId;

const ACSM: &str = "ACSM 2026 (Currier et al., Med Sci Sports Exerc 2026;58(4):851–872)";
const HEURISTIC: &str = "Heurística de práctica profesional, sin referencia verificada";

pub const REST_MAIN_S: u32 = 150;
pub const REST_ACCESSORY_S: u32 = 90;
pub const REST_ISOMETRIC_S: u32 = 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ItemPrescription {
    pub sets: u32,
    pub reps: Option<ValueRange>,
    pub duration_s: Option<ValueRange>,
    pub rir_target: Option<u32>,
    pub rest_s: u32,
    pub load_intent: Option<String>,
    /// One basis per field (`sets`, `reps`, `duration_s`, `rir_target`, `rest_s`,
    /// `load_intent`), verified or heuristic.
    pub bases: Vec<PrescriptionBasis>,
    pub notes: Vec<String>,
}

fn basis(field: &str, text: impl Into<String>, verified: bool) -> PrescriptionBasis {
    PrescriptionBasis {
        field: field.into(),
        text: text.into(),
        verified,
    }
}

/// Target RIR from a range: upper middle, never 0, so failure is never the default.
fn rir_from(r: ValueRange) -> u32 {
    (r.min + r.max).div_ceil(2).max(1)
}

pub fn item_prescription(goal: GoalId, exercise: &Exercise, role: SlotRole) -> ItemPrescription {
    let kind = exercise.prescription_kind;
    let compound = matches!(
        kind,
        PrescriptionKind::CompoundFree | PrescriptionKind::Compound
    );
    let power_main = goal == GoalId::Power && compound && role == SlotRole::Main;
    let table_goal = if goal == GoalId::Power {
        GoalId::HealthLongevity
    } else {
        goal
    };
    let base = prescription(Some(table_goal), kind);
    let mut bases = Vec::new();
    let mut notes = vec![
        "Valores orientativos y editables.".to_string(),
        format!("Llegar al fallo es opcional: entrenar al fallo no mejora de forma consistente fuerza, hipertrofia ni potencia ({ACSM})."),
    ];

    // Sets.
    let sets = if power_main {
        bases.push(basis("sets", format!("3 series: {HEURISTIC}"), false));
        3
    } else if kind == PrescriptionKind::Isometric
        || base.goal == crate::exercise::PrescriptionGoal::General
    {
        bases.push(basis("sets", format!("Fuerza ≥2 días/semana con todos los grandes grupos ({ACSM}). Series por ejercicio: {HEURISTIC}"), false));
        base.sets.min
    } else if goal == GoalId::Strength && compound {
        bases.push(basis(
            "sets",
            format!("2–3 series por ejercicio y sesión con ≥80 % 1RM ({ACSM})"),
            true,
        ));
        3
    } else {
        bases.push(basis(
            "sets",
            format!("Al menos 2 series por ejercicio ({ACSM}); 3 por defecto: {HEURISTIC}"),
            true,
        ));
        3
    };
    if goal == GoalId::Hypertrophy {
        notes.push(format!("Unas 10 series semanales por grupo muscular son una referencia dosis-respuesta ({ACSM}), no una obligación individual."));
    }

    // Repetitions or time.
    let (reps, duration_s) = if power_main {
        bases.push(basis(
            "reps",
            format!("Pocas repeticiones a máxima velocidad: {HEURISTIC}"),
            false,
        ));
        (Some(ValueRange { min: 3, max: 6 }), None)
    } else {
        if base.reps.is_some() {
            bases.push(basis(
                "reps",
                format!("La ACSM 2026 no da rangos de repeticiones. Este rango: {HEURISTIC}"),
                false,
            ));
        } else {
            bases.push(basis("duration_s", HEURISTIC, false));
        }
        (base.reps, base.duration_s)
    };

    // Effort.
    let rir_target = if power_main {
        bases.push(basis("rir_target", format!("Lejos del fallo: los esfuerzos fatigantes no mejoran la potencia ({ACSM}). Valor 4: {HEURISTIC}"), false));
        Some(4)
    } else {
        base.rir.map(|r| {
            bases.push(basis(
                "rir_target",
                format!("Fallo opcional ({ACSM}). Valor objetivo: {HEURISTIC}"),
                false,
            ));
            rir_from(r)
        })
    };

    // Rest.
    let rest_s = if kind == PrescriptionKind::Isometric {
        REST_ISOMETRIC_S
    } else if role == SlotRole::Main {
        REST_MAIN_S
    } else {
        REST_ACCESSORY_S
    };
    bases.push(basis("rest_s", format!("La ACSM 2026 no prescribe descansos (sin diferencias en fuerza entre menos y más de 1 min). Valor: {HEURISTIC}"), false));

    // Load intent.
    let load_intent = if power_main {
        bases.push(basis(
            "load_intent",
            format!("30–70 % 1RM con máxima velocidad intencional ({ACSM})"),
            true,
        ));
        Some("30–70 % 1RM, máxima velocidad en la fase concéntrica".to_string())
    } else if goal == GoalId::Strength && compound {
        bases.push(basis(
            "load_intent",
            format!("Cargas ≥80 % 1RM para fuerza máxima ({ACSM})"),
            true,
        ));
        Some("≥80 % 1RM".to_string())
    } else if kind == PrescriptionKind::Isometric {
        None
    } else {
        bases.push(basis("load_intent", format!("Hipertrofia similar con cargas del 30 % al 100 % 1RM si el esfuerzo es alto ({ACSM}). Indicación: {HEURISTIC}"), false));
        Some("Carga que te deje en el RIR objetivo dentro del rango".to_string())
    };

    ItemPrescription {
        sets,
        reps,
        duration_s,
        rir_target,
        rest_s,
        load_intent,
        bases,
        notes,
    }
}

impl ItemPrescription {
    pub fn into_item(self, exercise_id: &str, slot: Option<SlotId>, proposed: bool) -> RoutineItem {
        RoutineItem {
            exercise_id: exercise_id.to_string(),
            slot,
            proposed,
            sets: self.sets,
            reps: self.reps,
            duration_s: self.duration_s,
            rir_target: self.rir_target,
            rest_s: self.rest_s,
            load_intent: self.load_intent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::{ExerciseCatalog, ExerciseLookup};

    fn ex(id: &str) -> &'static Exercise {
        ExerciseCatalog::bundled().exercise(id).unwrap()
    }

    #[test]
    fn strength_main_lift() {
        let p = item_prescription(GoalId::Strength, ex("barbell-back-squat"), SlotRole::Main);
        assert_eq!(p.sets, 3);
        assert_eq!(p.load_intent.as_deref(), Some("≥80 % 1RM"));
        assert!(p
            .bases
            .iter()
            .any(|b| b.field == "load_intent" && b.verified && b.text.contains("ACSM 2026")));
        assert!(p.bases.iter().any(|b| b.field == "sets" && b.verified));
        assert_eq!(p.rest_s, REST_MAIN_S);
    }

    #[test]
    fn power_main_lift() {
        let p = item_prescription(GoalId::Power, ex("barbell-back-squat"), SlotRole::Main);
        assert!(p.load_intent.unwrap().contains("30–70 % 1RM"));
        assert_eq!(p.rir_target, Some(4));
        // Accessories under a power goal use the general table.
        let acc = item_prescription(GoalId::Power, ex("lying-leg-curl"), SlotRole::Accessory);
        assert!(!acc.load_intent.unwrap_or_default().contains("30–70"));
    }

    #[test]
    fn hypertrophy_reference_is_not_a_requirement() {
        let p = item_prescription(
            GoalId::Hypertrophy,
            ex("lying-leg-curl"),
            SlotRole::Accessory,
        );
        assert!(p.notes.iter().any(|n| n.contains("no una obligación")));
        assert!(p.sets >= 2);
    }

    #[test]
    fn failure_is_never_the_default_and_heuristics_are_labelled() {
        for goal in GoalId::ALL {
            for e in &ExerciseCatalog::bundled().exercises {
                for role in [SlotRole::Main, SlotRole::Accessory] {
                    let p = item_prescription(*goal, e, role);
                    assert_ne!(p.rir_target, Some(0));
                    assert!(p.notes.iter().any(|n| n.contains("fallo es opcional")));
                    for f in ["reps", "rest_s"] {
                        if let Some(b) = p.bases.iter().find(|b| b.field == f) {
                            assert!(!b.verified && b.text.contains("Heurística"));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn isometric_items_use_seconds() {
        let p = item_prescription(GoalId::Hypertrophy, ex("front-plank"), SlotRole::Accessory);
        assert!(p.reps.is_none() && p.duration_s.is_some());
        assert_eq!(p.rest_s, REST_ISOMETRIC_S);
    }
}
