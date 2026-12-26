//! Exercises that help to gain flexibility: which area, whether by strength, stretching or
//! moving, how to do them for that purpose and how much. The marks live in the catalog; the
//! doses live here and are independent of the user's goal.
//!
//! Verified 2026-12-26 (details and limits in `fitness-science/references.md`):
//! - Alizadeh et al. 2023 (Sports Med 53(3):707–722): strength training improves range of
//!   motion, without a clear difference from stretching.
//! - Rosenfeldt et al. 2024 (BMC Sports Sci Med Rehabil 16:142): 8 repetitions of 3 s down
//!   and 1 s up, 4–8 sets, 3 days/week, matched stretching. Six people per group.
//! - Ingram et al. 2025 (Sports Med 55(3):597–617): static stretching shows no clear extra
//!   lasting gain beyond 10 min per week and muscle; the immediate effect of one session
//!   levels off at about 4 min. There is no need to stretch past discomfort.
//!
//! Sets and weekly days of strength, and the whole mobility dose, are professional practice.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::prescription::{basis, r, HEURISTIC};
use super::{Exercise, PrescriptionBasis, ValueRange, PRE_EFFORT_STRETCH_MAX_S};

vocabulary!(
    /// Area that gains flexibility.
    FlexibilityZone {
        Hamstrings => "hamstrings",
        Hips => "hips",
        LowerBack => "lower-back",
        TrunkRotation => "trunk-rotation",
    }
);

vocabulary!(
    /// How the exercise gets there: load through the whole range, a held stretch or slow
    /// movement without load.
    FlexibilityRole { Strength => "strength", Stretch => "stretch", Mobility => "mobility" }
);

/// Mark of a catalog exercise that helps to gain flexibility.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct FlexibilityMark {
    /// One or more, the main one first.
    pub zones: Vec<FlexibilityZone>,
    pub role: FlexibilityRole,
    /// What changes in the execution when the purpose is flexibility (Spanish).
    pub how: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FlexibilityDose {
    pub role: FlexibilityRole,
    pub sets: ValueRange,
    /// `None` for held stretches, which use `duration_s`.
    pub reps: Option<ValueRange>,
    pub duration_s: Option<ValueRange>,
    pub days_per_week: ValueRange,
    /// Rest between sets, for the routines.
    pub rest_s: u32,
    /// Repetitions left in reserve; only for strength.
    pub rir: Option<ValueRange>,
    pub notes: Vec<String>,
    pub bases: Vec<PrescriptionBasis>,
}

/// Static stretching per muscle and session beyond which no clear extra gain is seen.
pub const STRETCH_SESSION_MAX_S: u32 = 240;

const ALIZADEH: &str = "Alizadeh et al., Sports Med 2023;53(3):707–722";
const ROSENFELDT: &str = "Rosenfeldt et al., BMC Sports Sci Med Rehabil 2024;16:142";
const INGRAM: &str = "Ingram et al., Sports Med 2025;55(3):597–617";

pub fn flexibility_dose(role: FlexibilityRole) -> FlexibilityDose {
    match role {
        FlexibilityRole::Strength => FlexibilityDose {
            role,
            sets: r(3, 3),
            reps: Some(r(8, 8)),
            duration_s: None,
            days_per_week: r(2, 3),
            rest_s: 90,
            rir: Some(r(2, 3)),
            notes: vec![
                "Baja en unos 3 segundos y llega hasta donde controles, sin dolor.".into(),
                "Gana primero recorrido y después peso.".into(),
            ],
            bases: vec![
                basis("reps", format!("8 repeticiones, con 3 s de bajada y 1 s de subida, como en un ensayo con 6 personas por grupo ({ROSENFELDT}). La fuerza mejora el recorrido sin una diferencia clara con estirar ({ALIZADEH})"), true),
                basis("sets", format!("Ese ensayo hizo de 4 a 8 series por sesión en total. Series por ejercicio: {HEURISTIC}"), false),
                basis("days_per_week", format!("Ese ensayo entrenó 3 días por semana. Empezar con 2: {HEURISTIC}"), false),
                basis("rir", HEURISTIC, false),
            ],
        },
        FlexibilityRole::Stretch => FlexibilityDose {
            role,
            sets: r(3, 4),
            reps: None,
            duration_s: Some(r(45, 60)),
            days_per_week: r(3, 3),
            rest_s: 15,
            rir: None,
            notes: vec![
                "Tensión clara, nunca dolor: no hace falta apretar más para ganar.".into(),
                format!("Hazlo después de entrenar o en otro momento. Justo antes de entrenar fuerza o de un partido, no pases de {PRE_EFFORT_STRETCH_MAX_S} s por músculo."),
            ],
            bases: vec![
                basis("duration_s", format!("Con las semanas, no se ve una mejora clara mayor a partir de unos 10 minutos por músculo a la semana; el efecto inmediato de una sesión se frena hacia los {} ({INGRAM}). Repartirlos en series de 45 a 60 s: {HEURISTIC}", STRETCH_SESSION_MAX_S / 60), true),
                basis("sets", format!("Las que caben en ese tiempo: {HEURISTIC}"), false),
                basis("days_per_week", format!("Cuenta más el total de la semana que en cuántos días lo repartas ({INGRAM}). Tres días: {HEURISTIC}"), false),
            ],
        },
        FlexibilityRole::Mobility => FlexibilityDose {
            role,
            sets: r(2, 2),
            reps: Some(r(8, 8)),
            duration_s: None,
            days_per_week: r(2, 3),
            rest_s: 15,
            rir: None,
            notes: vec!["Lento y con una pausa de 2 segundos al final de cada repetición.".into()],
            bases: ["sets", "reps", "days_per_week"]
                .map(|f| basis(f, HEURISTIC, false))
                .into(),
        },
    }
}

pub fn flexibility_doses() -> Vec<FlexibilityDose> {
    FlexibilityRole::ALL
        .iter()
        .map(|role| flexibility_dose(*role))
        .collect()
}

/// Areas without repeating, a real instruction and the way of recording that its dose needs.
pub(super) fn check_flexibility(e: &Exercise) -> Result<(), String> {
    let Some(mark) = &e.flexibility else {
        return Ok(());
    };
    let id = &e.id;
    if mark.zones.is_empty() {
        return Err(format!("{id}: flexibilidad sin zona"));
    }
    if mark
        .zones
        .iter()
        .enumerate()
        .any(|(i, z)| mark.zones[..i].contains(z))
    {
        return Err(format!("{id}: zona de flexibilidad repetida"));
    }
    if mark.how.trim().is_empty() {
        return Err(format!("{id}: falta cómo hacerlo para ganar flexibilidad"));
    }
    if e.is_timed() != (mark.role == FlexibilityRole::Stretch) {
        return Err(format!(
            "{id}: los estiramientos van por tiempo y el resto por repeticiones"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::{ExerciseCatalog, ExerciseLookup};
    use FlexibilityRole::*;
    use FlexibilityZone::*;

    fn marked(zone: FlexibilityZone, role: Option<FlexibilityRole>) -> Vec<&'static str> {
        ExerciseCatalog::bundled()
            .exercises
            .iter()
            .filter(|e| {
                e.flexibility
                    .as_ref()
                    .is_some_and(|m| m.zones.contains(&zone) && role.is_none_or(|r| r == m.role))
            })
            .map(|e| e.id.as_str())
            .collect()
    }

    #[test]
    fn every_zone_has_strength_and_something_gentler() {
        let total = ExerciseCatalog::bundled()
            .exercises
            .iter()
            .filter(|e| e.flexibility.is_some())
            .count();
        assert_eq!(total, 44);
        for zone in FlexibilityZone::ALL {
            let strength = marked(*zone, Some(Strength)).len();
            assert!(strength >= 1, "{zone:?} sin fuerza");
            assert!(marked(*zone, None).len() > strength, "{zone:?}");
        }
        assert!(marked(Hamstrings, Some(Strength)).contains(&"dumbbell-romanian-deadlift"));
        assert!(marked(Hamstrings, Some(Stretch)).contains(&"seated-forward-fold"));
        assert_eq!(marked(LowerBack, Some(Strength)), ["jefferson-curl"]);
        assert!(marked(TrunkRotation, None).contains(&"seated-trunk-rotation"));
    }

    /// Little or no range at the long end, or only a warm-up: they would mislead.
    #[test]
    fn exercises_that_do_not_lengthen_are_not_marked() {
        for id in [
            "lying-leg-curl",
            "copenhagen-plank",
            "leg-swing",
            "barbell-bench-press",
        ] {
            let e = ExerciseCatalog::bundled().exercise(id).unwrap();
            assert!(e.flexibility.is_none(), "{id}");
        }
    }

    #[test]
    fn instructions_promise_nothing() {
        for e in &ExerciseCatalog::bundled().exercises {
            let Some(m) = &e.flexibility else { continue };
            let how = m.how.to_lowercase();
            assert!((30..=200).contains(&how.chars().count()), "{}", e.id);
            for word in [
                "para siempre",
                "previene",
                "evita lesiones",
                "%",
                "garantiza",
            ] {
                assert!(!how.contains(word), "{}: {word}", e.id);
            }
        }
    }

    #[test]
    fn the_jefferson_curl_starts_light_and_warns_in_sight() {
        let e = ExerciseCatalog::bundled()
            .exercise("jefferson-curl")
            .unwrap();
        assert!(e.is_only_on_request());
        // Mobility, so that no goal ever asks for heavy loads with it.
        assert!(!e.is_strength());
        let tips = e.tips.join(" ");
        assert!(tips.contains("5 kg o menos"), "{tips}");
        for word in [
            "dolor de espalda",
            "hernia",
            "ciática",
            "osteoporosis",
            "profesional sanitario",
        ] {
            assert!(tips.contains(word), "{word}");
        }
    }

    #[test]
    fn doses_stay_within_what_the_studies_show() {
        let stretch = flexibility_dose(Stretch);
        assert!(stretch.sets.max * stretch.duration_s.unwrap().max <= STRETCH_SESSION_MAX_S);
        assert!(stretch.reps.is_none() && stretch.rir.is_none());
        let strength = flexibility_dose(Strength);
        assert_eq!(strength.reps, Some(r(8, 8)));
        assert!(strength.notes[0].contains("3 segundos"));
        assert!(strength
            .bases
            .iter()
            .any(|b| b.verified && b.text.contains("6 personas por grupo")));
        assert!(flexibility_dose(Mobility).bases.iter().all(|b| !b.verified));
        for d in flexibility_doses() {
            assert_ne!(d.reps.is_some(), d.duration_s.is_some());
            let mut fields = vec!["sets", "days_per_week"];
            fields.push(if d.reps.is_some() {
                "reps"
            } else {
                "duration_s"
            });
            for f in fields {
                assert!(d.bases.iter().any(|b| b.field == f), "{:?}: {f}", d.role);
            }
        }
    }
}
