//! Orientative sets, repetitions and RIR per goal and exercise type. Every value
//! carries its basis: a verified reference from the skills' references.md or the
//! label "heurística sin referencia verificada". Nothing here is mandatory.
//!
//! Verified (2026-12-10):
//! - ACSM Position Stand 2026 (Currier et al., Med Sci Sports Exerc 58(4):851–872):
//!   strength 2–3 sets per exercise and session with ≥80 % 1RM; hypertrophy
//!   ≥10 sets/week, loads 30–100 % 1RM similar when effort is high; training to
//!   failure does not consistently change outcomes; ≥2 days/week all major groups.
//!   It gives no repetition ranges.
//! - Refalo et al. 2023 (Sports Med 53(3):649–665): proximity to failure and
//!   hypertrophy; failure is optional.
//!
//! - Garber et al. 2011 (ACSM Position Stand, Med Sci Sports Exerc 43(7):1334–1359),
//!   verified 2026-12-24: flexibility exercises for each major muscle–tendon group, a
//!   total of 60 s per exercise, on ≥2 days/week.
//! - Chaabene et al. 2019 (Front Physiol 10:1468), verified 2026-12-24: static
//!   stretching up to 60 s per muscle group before effort costs a trivial 1–2 % of
//!   strength; longer stretching costs 4–7.5 %.
//!
//! Plyometrics: ACSM 2026 limits power work with loads to repetitions × sets ≤24.
//! Using that ceiling for jumps is our own prudent choice, so it is labelled heuristic.
//!
//! Repetition ranges, per-session sets for hypertrophy and RIR targets are
//! professional heuristics and are labelled as such.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::PrescriptionKind;
use crate::profile::GoalId;

vocabulary!(
    /// Goal table used: the user's primary goal when it has one, else `general`.
    PrescriptionGoal { Strength => "strength", Hypertrophy => "hypertrophy", General => "general" }
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ValueRange {
    pub min: u32,
    pub max: u32,
}

pub(super) const fn r(min: u32, max: u32) -> ValueRange {
    ValueRange { min, max }
}

/// Basis of one value: field (`sets`, `reps`, `duration_s`, `rir`, `notes`), text
/// and whether it rests on a verified reference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PrescriptionBasis {
    pub field: String,
    pub text: String,
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Prescription {
    pub kind: PrescriptionKind,
    pub goal: PrescriptionGoal,
    pub sets: ValueRange,
    /// `None` for isometric exercises, which use `duration_s`. Mobility and plyometrics
    /// carry both: each exercise uses the one it is recorded with (`Exercise::is_timed`).
    pub reps: Option<ValueRange>,
    pub duration_s: Option<ValueRange>,
    pub rir: Option<ValueRange>,
    /// Spanish notes shown under the values (e.g. failure is optional).
    pub notes: Vec<String>,
    pub bases: Vec<PrescriptionBasis>,
}

const ACSM: &str = "ACSM 2026 (Currier et al., Med Sci Sports Exerc 2026;58(4):851–872)";
const REFALO: &str = "Refalo et al., Sports Med 2023;53(3):649–665";
pub(super) const HEURISTIC: &str = "Heurística de práctica profesional, sin referencia verificada";

const GARBER: &str = "ACSM 2011 (Garber et al., Med Sci Sports Exerc 2011;43(7):1334–1359)";
const CHAABENE: &str = "Chaabene et al., Front Physiol 2019;10:1468";

/// Total static stretching per muscle that barely affects strength when done before effort;
/// also the total per exercise of the ACSM 2011 position stand.
pub const PRE_EFFORT_STRETCH_MAX_S: u32 = 60;
/// Ceiling of repetitions × sets for one plyometric exercise.
pub const PLYOMETRIC_MAX_CONTACTS: u32 = 24;

pub(super) fn basis(field: &str, text: impl Into<String>, verified: bool) -> PrescriptionBasis {
    PrescriptionBasis {
        field: field.into(),
        text: text.into(),
        verified,
    }
}

/// Maps the profile's primary goal to a table. Goals without their own table use
/// `general` and say so in a note.
pub fn goal_table(goal: Option<GoalId>) -> (PrescriptionGoal, bool) {
    match goal {
        Some(GoalId::Strength) => (PrescriptionGoal::Strength, false),
        Some(GoalId::Hypertrophy) => (PrescriptionGoal::Hypertrophy, false),
        Some(GoalId::HealthLongevity) => (PrescriptionGoal::General, false),
        _ => (PrescriptionGoal::General, true),
    }
}

pub fn prescription(goal: Option<GoalId>, kind: PrescriptionKind) -> Prescription {
    let (table, fallback) = goal_table(goal);
    let mut notes = vec!["Valores orientativos: puedes ajustarlos a tu criterio.".to_string()];
    if fallback {
        notes.push("Tu objetivo principal no tiene tabla propia: se muestra la prescripción general de salud.".into());
    }
    let mut bases = Vec::new();

    if kind == PrescriptionKind::Isometric {
        bases.push(basis("sets", HEURISTIC, false));
        bases.push(basis("duration_s", HEURISTIC, false));
        return Prescription {
            kind,
            goal: table,
            sets: r(2, 3),
            reps: None,
            duration_s: Some(r(20, 60)),
            rir: None,
            notes,
            bases,
        };
    }

    if kind == PrescriptionKind::Mobility {
        return mobility(table);
    }
    if kind == PrescriptionKind::Plyometric {
        return plyometric(table);
    }

    let compound = matches!(
        kind,
        PrescriptionKind::CompoundFree | PrescriptionKind::Compound
    );
    let (sets, reps, rir) = match table {
        PrescriptionGoal::Strength if compound => {
            bases.push(basis(
                "sets",
                format!("2–3 series por sesión con ≥80 % 1RM: {ACSM}. Aplicado por ejercicio: {HEURISTIC}"),
                true,
            ));
            bases.push(basis(
                "reps",
                format!("Rango compatible con ≥80 % 1RM. {HEURISTIC}"),
                false,
            ));
            bases.push(basis("rir", HEURISTIC, false));
            (r(2, 3), r(3, 6), r(1, 3))
        }
        PrescriptionGoal::Strength | PrescriptionGoal::Hypertrophy => {
            if table == PrescriptionGoal::Strength {
                notes.push("En ejercicios de aislamiento se usa la tabla de hipertrofia.".into());
            }
            bases.push(basis("sets", format!("Contexto: ≥10 series semanales por grupo muscular ({ACSM}). Series por ejercicio y sesión: {HEURISTIC}"), false));
            bases.push(basis("reps", format!("Contexto: la ACSM no da rangos de repeticiones y no halló diferencias de hipertrofia entre cargas del 30 % al 100 % 1RM ({ACSM}). Este rango: {HEURISTIC}"), false));
            let rir = if kind == PrescriptionKind::CompoundFree {
                bases.push(basis("rir", format!("Contexto: el fallo muscular es opcional ({REFALO}). Estos márgenes de RIR, y el extra en básicos con peso libre por seguridad técnica: {HEURISTIC}"), false));
                r(1, 3)
            } else {
                bases.push(basis(
                    "rir",
                    format!("Fallo opcional: {REFALO}; {ACSM}"),
                    true,
                ));
                r(0, 3)
            };
            notes.push("Llegar al fallo muscular es opcional.".into());
            (r(2, 4), r(6, 15), rir)
        }
        PrescriptionGoal::General => {
            bases.push(basis("sets", format!("Contexto: fuerza ≥2 días/semana con todos los grandes grupos ({ACSM}). Series y repeticiones: {HEURISTIC}"), false));
            bases.push(basis("reps", HEURISTIC, false));
            bases.push(basis("rir", HEURISTIC, false));
            (r(2, 3), r(8, 15), r(2, 4))
        }
    };
    Prescription {
        kind,
        goal: table,
        sets,
        reps: Some(reps),
        duration_s: None,
        rir: Some(rir),
        notes,
        bases,
    }
}

/// Same for every goal: mobility has no goal table.
fn mobility(goal: PrescriptionGoal) -> Prescription {
    Prescription {
        kind: PrescriptionKind::Mobility,
        goal,
        sets: r(1, 2),
        reps: Some(r(6, 10)),
        duration_s: Some(r(30, 30)),
        rir: None,
        notes: vec![
            "Valores orientativos: busca tensión suave, nunca dolor. Si el dolor no se va, consulta a un profesional sanitario.".into(),
            format!("Si mantienes el estiramiento quieto justo antes de entrenar fuerza o de un partido, no pases de {PRE_EFFORT_STRETCH_MAX_S} s en total por músculo: más rato puede restar algo de fuerza ({CHAABENE})."),
        ],
        bases: vec![
            basis("sets", format!("Contexto: flexibilidad dos o más días por semana ({GARBER}). Series: {HEURISTIC}"), false),
            basis("duration_s", format!("Contexto: 60 s en total por ejercicio ({GARBER}). Repartirlos en dos series de 30 s: {HEURISTIC}"), false),
            basis("reps", HEURISTIC, false),
        ],
    }
}

/// Same for every goal: few jumps at full intent, far from fatigue.
fn plyometric(goal: PrescriptionGoal) -> Prescription {
    Prescription {
        kind: PrescriptionKind::Plyometric,
        goal,
        sets: r(2, 3),
        reps: Some(r(4, 8)),
        duration_s: Some(r(15, 30)),
        rir: None,
        notes: vec![
            "Valores orientativos: haz cada repetición con toda la intención.".into(),
            "Para la serie en cuanto saltes menos, lances con menos fuerza, hagas ruido al caer o pierdas la técnica.".into(),
            "Con dolor en una articulación, un tendón o la espalda, no hagas el ejercicio y consulta a un profesional sanitario.".into(),
        ],
        bases: vec![
            basis("sets", HEURISTIC, false),
            basis("reps", format!("Contexto: en potencia con cargas, repeticiones × series ≤{PLYOMETRIC_MAX_CONTACTS} ({ACSM}). Aplicar ese techo a los saltos: {HEURISTIC}"), false),
            basis("duration_s", HEURISTIC, false),
        ],
    }
}

/// One prescription per exercise type, for the given goal.
pub fn prescriptions_for(goal: Option<GoalId>) -> Vec<Prescription> {
    PrescriptionKind::ALL
        .iter()
        .map(|k| prescription(goal, *k))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use PrescriptionKind::*;

    #[test]
    fn hypertrophy_isolation() {
        let p = prescription(Some(GoalId::Hypertrophy), Isolation);
        assert_eq!(p.goal, PrescriptionGoal::Hypertrophy);
        assert_eq!(p.rir, Some(r(0, 3)));
        assert!(p
            .notes
            .iter()
            .any(|n| n.contains("fallo muscular es opcional")));
        assert!(p
            .bases
            .iter()
            .any(|b| b.field == "rir" && b.verified && b.text.contains("Refalo")));
    }

    #[test]
    fn strength_compound_uses_acsm_sets() {
        let p = prescription(Some(GoalId::Strength), CompoundFree);
        assert_eq!(p.sets, r(2, 3));
        assert!(p.bases.iter().any(|b| b.field == "sets" && b.verified));
        assert!(p.bases.iter().any(|b| b.field == "reps" && !b.verified));
    }

    #[test]
    fn goal_without_table_falls_back_to_general() {
        let p = prescription(Some(GoalId::Agility), Compound);
        assert_eq!(p.goal, PrescriptionGoal::General);
        assert!(p.notes.iter().any(|n| n.contains("no tiene tabla propia")));
        assert!(!prescription(None, Compound).notes.is_empty());
    }

    #[test]
    fn isometric_is_in_seconds() {
        let p = prescription(Some(GoalId::Hypertrophy), Isometric);
        assert_eq!(p.reps, None);
        assert_eq!(p.duration_s, Some(r(20, 60)));
    }

    #[test]
    fn mobility_and_plyometrics_have_their_own_table() {
        let m = prescription(Some(GoalId::Strength), Mobility);
        assert!(m.sets.max * m.duration_s.unwrap().max <= PRE_EFFORT_STRETCH_MAX_S);
        assert!(m.notes.iter().any(|n| n.contains("Chaabene")));
        let p = prescription(Some(GoalId::Hypertrophy), Plyometric);
        assert!(p.sets.max * p.reps.unwrap().max <= PLYOMETRIC_MAX_CONTACTS);
        assert!(p.notes.iter().any(|n| n.contains("saltes menos")));
        for x in [m, p] {
            assert_eq!(x.rir, None);
            for f in ["sets", "reps", "duration_s"] {
                assert!(x.bases.iter().any(|b| b.field == f), "{f}");
            }
        }
    }

    #[test]
    fn every_value_has_a_basis_and_ranges_are_ordered() {
        for g in [
            None,
            Some(GoalId::Strength),
            Some(GoalId::Hypertrophy),
            Some(GoalId::Mobility),
        ] {
            for p in prescriptions_for(g) {
                assert!(p.sets.min <= p.sets.max);
                assert!(p.bases.iter().any(|b| b.field == "sets"));
                if p.reps.is_some() {
                    assert!(p.bases.iter().any(|b| b.field == "reps"));
                    assert_eq!(p.rir.is_some(), p.bases.iter().any(|b| b.field == "rir"));
                }
            }
        }
    }
}
