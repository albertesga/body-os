//! Pre-test check before fatiguing tests, inspired by the ACSM preparticipation screening
//! (Riebe et al. 2015, verified): signs or symptoms, known cardiovascular, metabolic or
//! renal disease, plus pain in the area and experience with the test. It is not the full
//! ACSM algorithm (it does not weigh current activity) and lists only some symptoms,
//! plus "other symptoms that worry you". Valid for the local day it was answered. Not a
//! diagnosis.
//!
//! Scope: any symptom blocks maximal and submaximal tests that day (with referral);
//! known disease or pain in the area blocks maximal tests; non-fatiguing tests are
//! always allowed.
//!
//! The list of stop signs below has no verified source with a page locator yet: the UI
//! labels it "sin referencia verificada".

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Intensity;
use crate::profile::TrainingExperience;
use crate::ValidationError;

vocabulary!(
    ReadinessItem {
        ChestPain => "chest-pain",
        Dizziness => "dizziness",
        UnusualBreathlessness => "unusual-breathlessness",
        Palpitations => "palpitations",
        OtherSymptoms => "other-symptoms",
        KnownDisease => "known-disease",
        PainInArea => "pain-in-area",
        NoExperience => "no-experience",
    }
);

vocabulary!(
    ReadinessOutcome {
        Clear => "clear",
        Caution => "caution",
        NotCleared => "not-cleared",
    }
);

impl ReadinessItem {
    /// Signs or symptoms: they stop every fatiguing test that day.
    pub fn is_symptom(self) -> bool {
        use ReadinessItem::*;
        matches!(
            self,
            ChestPain | Dizziness | UnusualBreathlessness | Palpitations | OtherSymptoms
        )
    }
}

pub const REFERRAL_TEXT: &str = "Te recomendamos consultar con un profesional sanitario antes de hacer pruebas de alta intensidad.";
pub const STOP_TEXT: &str = "Detén la prueba ante dolor, mareo, dolor u opresión en el pecho, falta de aire desproporcionada, palpitaciones o cualquier síntoma inusual, y no la repitas ese día.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReadinessCheck {
    pub checked_on: String,
    pub outcome: ReadinessOutcome,
    pub flagged: Vec<ReadinessItem>,
}

/// Symptoms, known disease or pain in the area → not cleared; only lack of experience
/// → caution (submaximal alternatives first).
pub fn evaluate(flagged: &[ReadinessItem]) -> ReadinessOutcome {
    use ReadinessItem::*;
    if flagged.iter().any(|i| *i != NoExperience) {
        ReadinessOutcome::NotCleared
    } else if flagged.contains(&NoExperience) {
        ReadinessOutcome::Caution
    } else {
        ReadinessOutcome::Clear
    }
}

/// Removes duplicates and sorts, so what is stored is canonical.
pub fn normalize(mut flagged: Vec<ReadinessItem>) -> Vec<ReadinessItem> {
    flagged.sort();
    flagged.dedup();
    flagged
}

/// Maximal tests need today's check, not "not cleared". Submaximal tests are refused
/// when today's check marks a symptom. Non-fatiguing tests are always allowed.
pub fn check_allowed(
    intensity: Intensity,
    today: Option<&ReadinessCheck>,
) -> Result<(), ValidationError> {
    let symptom = today.is_some_and(|c| c.flagged.iter().any(|i| i.is_symptom()));
    match intensity {
        Intensity::NonFatiguing => Ok(()),
        Intensity::Submax if symptom => Err(ValidationError::new("readiness", REFERRAL_TEXT)),
        Intensity::Submax => Ok(()),
        Intensity::Max => match today.map(|c| c.outcome) {
            Some(ReadinessOutcome::Clear) | Some(ReadinessOutcome::Caution) => Ok(()),
            Some(ReadinessOutcome::NotCleared) => {
                Err(ValidationError::new("readiness", REFERRAL_TEXT))
            }
            None => Err(ValidationError::new(
                "readiness",
                "Haz la comprobación previa de hoy antes de una prueba máxima.",
            )),
        },
    }
}

/// A direct 1RM needs a clear check and intermediate or advanced experience; otherwise
/// the standardized submaximal set is proposed.
pub fn check_direct_max(
    today: Option<ReadinessOutcome>,
    experience: Option<TrainingExperience>,
) -> Result<(), ValidationError> {
    let experienced = matches!(
        experience,
        Some(TrainingExperience::Intermediate) | Some(TrainingExperience::Advanced)
    );
    if today == Some(ReadinessOutcome::Clear) && experienced {
        Ok(())
    } else {
        Err(ValidationError::new(
            "attempts",
            "El 1RM directo requiere experiencia intermedia o avanzada y una comprobación previa sin avisos. Usa la serie estandarizada submáxima.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ReadinessItem::*;

    fn check(flagged: Vec<ReadinessItem>) -> ReadinessCheck {
        ReadinessCheck {
            checked_on: "2026-12-10".into(),
            outcome: evaluate(&flagged),
            flagged,
        }
    }

    #[test]
    fn all_negative_is_clear() {
        let c = check(vec![]);
        assert_eq!(c.outcome, ReadinessOutcome::Clear);
        assert!(check_allowed(Intensity::Max, Some(&c)).is_ok());
    }

    #[test]
    fn symptom_blocks_fatiguing_tests_but_not_non_fatiguing() {
        for item in [
            ChestPain,
            Dizziness,
            UnusualBreathlessness,
            Palpitations,
            OtherSymptoms,
        ] {
            let c = check(vec![item]);
            assert_eq!(c.outcome, ReadinessOutcome::NotCleared);
            let e = check_allowed(Intensity::Max, Some(&c)).unwrap_err();
            assert_eq!(e.message, REFERRAL_TEXT);
            let e = check_allowed(Intensity::Submax, Some(&c)).unwrap_err();
            assert_eq!(e.message, REFERRAL_TEXT);
            assert!(check_allowed(Intensity::NonFatiguing, Some(&c)).is_ok());
        }
    }

    #[test]
    fn pain_or_disease_blocks_only_max_tests() {
        for item in [PainInArea, KnownDisease] {
            let c = check(vec![item]);
            assert!(check_allowed(Intensity::Max, Some(&c)).is_err());
            assert!(check_allowed(Intensity::Submax, Some(&c)).is_ok());
        }
    }

    #[test]
    fn max_test_without_check_is_refused() {
        assert!(check_allowed(Intensity::Max, None).is_err());
        assert!(check_allowed(Intensity::Submax, None).is_ok());
    }

    #[test]
    fn no_experience_is_caution() {
        assert_eq!(evaluate(&[NoExperience]), ReadinessOutcome::Caution);
    }

    #[test]
    fn beginner_cannot_do_direct_1rm() {
        let clear = Some(ReadinessOutcome::Clear);
        assert!(check_direct_max(clear, Some(TrainingExperience::Beginner)).is_err());
        assert!(check_direct_max(
            Some(ReadinessOutcome::Caution),
            Some(TrainingExperience::Advanced)
        )
        .is_err());
        assert!(check_direct_max(clear, Some(TrainingExperience::Intermediate)).is_ok());
    }

    #[test]
    fn normalize_dedups() {
        assert_eq!(
            normalize(vec![PainInArea, ChestPain, PainInArea]),
            vec![ChestPain, PainInArea]
        );
    }
}
