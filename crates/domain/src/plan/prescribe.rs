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
use crate::exercise::{
    prescription, Exercise, LoadType, PrescriptionBasis, PrescriptionKind, ValueRange,
};
use crate::profile::GoalId;

const ACSM: &str = "ACSM 2026 (Currier et al., Med Sci Sports Exerc 2026;58(4):851–872)";
pub(super) const HEURISTIC: &str = "Heurística de práctica profesional, sin referencia verificada";

pub const REST_MAIN_S: u32 = 150;
pub const REST_ACCESSORY_S: u32 = 90;
pub const REST_ISOMETRIC_S: u32 = 60;
pub const REST_MOBILITY_S: u32 = 15;
pub const REST_PLYOMETRIC_S: u32 = 90;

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

/// The ACSM 2026 position stand covers adults (≥18). For minors, and until a
/// pre-participation screening exists, strength and power goals fall back to the
/// general table and the plan carries a referral note (CLAUDE.md, rule 4).
pub const ADULT_AGE: u8 = 18;

pub fn effective_goal(goal: GoalId, age_years: u8) -> (GoalId, Vec<String>) {
    let mut notes = Vec::new();
    let intense = matches!(goal, GoalId::Strength | GoalId::Power);
    if age_years < ADULT_AGE {
        notes.push("Eres menor de 18 años: la app no te propone cargas máximas y, en fuerza y potencia, usa valores generales de salud. Antes de entrenar con cargas altas, consulta a un profesional del deporte o sanitario.".to_string());
        return (
            if intense {
                GoalId::HealthLongevity
            } else {
                goal
            },
            notes,
        );
    }
    if intense {
        notes.push("Antes de usar cargas altas, si tienes síntomas, una enfermedad o una lesión, consulta a un profesional sanitario. Plan OS no diagnostica.".to_string());
    }
    (goal, notes)
}

pub(super) fn basis(field: &str, text: impl Into<String>, verified: bool) -> PrescriptionBasis {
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

/// Mobility and plyometrics: same dose for every goal, no RIR and no load target.
fn movement_prescription(goal: GoalId, exercise: &Exercise) -> ItemPrescription {
    let kind = exercise.prescription_kind;
    let base = prescription(Some(goal), kind);
    let timed = exercise.is_timed();
    let unused = if timed { "reps" } else { "duration_s" };
    let mut bases: Vec<PrescriptionBasis> = base
        .bases
        .into_iter()
        .filter(|b| b.field != unused)
        .collect();
    bases.push(basis("rest_s", HEURISTIC, false));
    ItemPrescription {
        sets: base.sets.max,
        reps: base.reps.filter(|_| !timed),
        duration_s: base.duration_s.filter(|_| timed),
        rir_target: None,
        rest_s: if kind == PrescriptionKind::Plyometric {
            REST_PLYOMETRIC_S
        } else {
            REST_MOBILITY_S
        },
        load_intent: None,
        bases,
        notes: base.notes,
    }
}

/// Role of an exercise that fills no slot of the plan: lifts that move several joints get the
/// dose and rest of a main lift.
pub fn role_without_slot(exercise: &Exercise) -> SlotRole {
    match exercise.prescription_kind {
        PrescriptionKind::CompoundFree | PrescriptionKind::Compound => SlotRole::Main,
        _ => SlotRole::Accessory,
    }
}

pub fn item_prescription(goal: GoalId, exercise: &Exercise, role: SlotRole) -> ItemPrescription {
    let kind = exercise.prescription_kind;
    if !kind.is_strength() {
        return movement_prescription(goal, exercise);
    }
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
        format!("Llegar al fallo es opcional: entrenar al fallo no mejora de forma consistente fuerza, hipertrofia ni potencia ({ACSM}; evidencia limitada para potencia)."),
    ];

    // Sets: the verified floor and the default value are separate bases.
    let sets = if power_main {
        bases.push(basis(
            "sets",
            format!("Volumen bajo-moderado: repeticiones × series ≤24 ({ACSM})"),
            true,
        ));
        bases.push(basis(
            "sets",
            format!("3 series por defecto: {HEURISTIC}"),
            false,
        ));
        3
    } else if kind == PrescriptionKind::Isometric
        || base.goal == crate::exercise::PrescriptionGoal::General
    {
        bases.push(basis(
            "sets",
            format!("Al menos 2 series por ejercicio ({ACSM})"),
            true,
        ));
        bases.push(basis(
            "sets",
            format!("{} por defecto: {HEURISTIC}", base.sets.min),
            false,
        ));
        base.sets.min.max(2)
    } else if goal == GoalId::Strength && compound {
        bases.push(basis(
            "sets",
            format!("2–3 series por ejercicio y sesión con ≥80 % 1RM ({ACSM})"),
            true,
        ));
        bases.push(basis(
            "sets",
            format!("3 por defecto, dentro del rango: {HEURISTIC}"),
            false,
        ));
        3
    } else {
        bases.push(basis(
            "sets",
            format!("Al menos 2 series por ejercicio ({ACSM})"),
            true,
        ));
        bases.push(basis("sets", format!("3 por defecto: {HEURISTIC}"), false));
        3
    };
    if goal == GoalId::Hypertrophy {
        notes.push(format!("10 o más series semanales por grupo se asocian a más hipertrofia (dosis-respuesta, {ACSM}); no es una obligación individual."));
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
        bases.push(basis("rir_target", format!("Lejos del fallo: los esfuerzos fatigantes no mejoran la potencia ({ACSM}; evidencia limitada). Valor 4: {HEURISTIC}"), false));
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
    } else if goal == GoalId::Strength && compound && exercise.load_type != LoadType::Bodyweight {
        // The 1RM of a body-weight exercise is not known: only the added load is recorded.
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
    fn added_load_is_not_prescribed_as_a_share_of_the_1rm() {
        for id in ["weighted-pull-up", "weighted-dip", "push-up"] {
            let p = item_prescription(GoalId::Strength, ex(id), SlotRole::Main);
            assert!(!p.load_intent.unwrap().contains("1RM"), "{id}");
        }
        assert!(!crate::workout::is_external(Some(ex("weighted-dip"))));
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
    fn mobility_and_plyometrics_have_no_effort_target() {
        let stretch = item_prescription(
            GoalId::Strength,
            ex("wall-calf-stretch"),
            SlotRole::Accessory,
        );
        assert_eq!((stretch.reps, stretch.rir_target), (None, None));
        assert!(stretch.sets * stretch.duration_s.unwrap().max <= 60);
        assert!(stretch.load_intent.is_none());
        let jump = item_prescription(GoalId::Power, ex("box-jump"), SlotRole::Main);
        assert_eq!(jump.duration_s, None);
        assert_eq!(jump.rest_s, REST_PLYOMETRIC_S);
        assert!(jump.sets * jump.reps.unwrap().max <= 24);
        assert!(jump.bases.iter().all(|b| b.field != "duration_s"));
    }

    #[test]
    fn hypertrophy_reference_is_not_a_requirement() {
        let p = item_prescription(
            GoalId::Hypertrophy,
            ex("lying-leg-curl"),
            SlotRole::Accessory,
        );
        assert!(p.notes.iter().any(|n| n.contains("no es una obligación")));
        assert!(p.sets >= 2);
    }

    #[test]
    fn failure_is_never_the_default_and_heuristics_are_labelled() {
        for goal in GoalId::ALL {
            for e in ExerciseCatalog::bundled()
                .exercises
                .iter()
                .filter(|e| e.is_strength())
            {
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
    fn minors_get_the_general_table_and_a_referral() {
        let (g, notes) = effective_goal(GoalId::Strength, 17);
        assert_eq!(g, GoalId::HealthLongevity);
        assert!(notes[0].contains("menor de 18"));
        let p = item_prescription(g, ex("barbell-back-squat"), SlotRole::Main);
        assert_ne!(p.load_intent.as_deref(), Some("≥80 % 1RM"));
        let (g, notes) = effective_goal(GoalId::Strength, 30);
        assert_eq!(g, GoalId::Strength);
        assert!(notes[0].contains("profesional sanitario"));
        assert!(effective_goal(GoalId::Hypertrophy, 30).1.is_empty());
    }

    #[test]
    fn sets_floor_is_verified_and_default_is_heuristic() {
        for goal in GoalId::ALL {
            let p = item_prescription(*goal, ex("barbell-bench-press"), SlotRole::Main);
            assert!(p.sets >= 2);
            assert!(p.bases.iter().any(|b| b.field == "sets" && b.verified));
            assert!(p.bases.iter().any(|b| b.field == "sets" && !b.verified));
        }
    }

    #[test]
    fn isometric_items_use_seconds() {
        let p = item_prescription(GoalId::Hypertrophy, ex("front-plank"), SlotRole::Accessory);
        assert!(p.reps.is_none() && p.duration_s.is_some());
        assert_eq!(p.rest_s, REST_ISOMETRIC_S);
    }
}
