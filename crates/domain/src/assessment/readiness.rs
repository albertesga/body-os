//! Pre-test check before maximal tests, based on the ACSM preparticipation screening
//! (Riebe et al. 2015, verified): signs or symptoms, known cardiovascular, metabolic or
//! renal disease, plus pain in the area and experience with the test. Valid for the
//! local day it was answered. Not a diagnosis.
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

/// Maximal tests need today's check, not "not cleared".
pub fn check_allowed(
    intensity: Intensity,
    today: Option<ReadinessOutcome>,
) -> Result<(), ValidationError> {
    if intensity != Intensity::Max {
        return Ok(());
    }
    match today {
        Some(ReadinessOutcome::Clear) | Some(ReadinessOutcome::Caution) => Ok(()),
        Some(ReadinessOutcome::NotCleared) => Err(ValidationError::new("readiness", REFERRAL_TEXT)),
        None => Err(ValidationError::new(
            "readiness",
            "Haz la comprobación previa de hoy antes de una prueba máxima.",
        )),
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

    #[test]
    fn all_negative_is_clear() {
        assert_eq!(evaluate(&[]), ReadinessOutcome::Clear);
        assert!(check_allowed(Intensity::Max, Some(ReadinessOutcome::Clear)).is_ok());
    }

    #[test]
    fn symptom_blocks_max_tests_but_not_others() {
        let o = evaluate(&[Dizziness]);
        assert_eq!(o, ReadinessOutcome::NotCleared);
        let e = check_allowed(Intensity::Max, Some(o)).unwrap_err();
        assert_eq!(e.message, REFERRAL_TEXT);
        assert!(check_allowed(Intensity::NonFatiguing, Some(o)).is_ok());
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
