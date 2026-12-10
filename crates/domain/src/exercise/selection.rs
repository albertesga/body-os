//! Exercise selection per muscle: reference, secondary and alternative roles.
//! The app never requires any exercise; it only checks consistency.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{ExerciseLookup, Participation};
use crate::anatomy::AnatomyCatalog;
use crate::ValidationError;

vocabulary!(
    SelectionRole { Reference => "reference", Secondary => "secondary", Alternative => "alternative" }
);

/// One exercise chosen for a muscle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SelectionEntry {
    pub exercise_id: String,
    pub role: SelectionRole,
    /// For alternatives: the selected exercise it stands in for.
    pub alternative_for: Option<String>,
}

/// A currently active selection row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ActiveSelection {
    pub muscle_id: String,
    pub exercise_id: String,
    pub role: SelectionRole,
    pub alternative_for: Option<String>,
    pub started_at: String,
}

/// A past or current period of a selection (history).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SelectionPeriod {
    pub exercise_id: String,
    pub role: SelectionRole,
    pub alternative_for: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
}

pub const MAX_ENTRIES_PER_MUSCLE: usize = 40;

/// Validates the full new selection of one muscle. `current` are the exercise ids
/// already selected for it: those may stay even if they were archived or retired
/// since, so an old choice never blocks editing the rest.
pub fn validate_muscle_selection(
    muscle_id: &str,
    entries: Vec<SelectionEntry>,
    current: &[String],
    anatomy: &AnatomyCatalog,
    lookup: &dyn ExerciseLookup,
) -> Result<Vec<SelectionEntry>, ValidationError> {
    let err = |m: &str| ValidationError::new("exercises", m);
    if !anatomy.regions.iter().any(|r| r.muscle_id == muscle_id) {
        return Err(ValidationError::new("muscle_id", "Músculo desconocido."));
    }
    if entries.len() > MAX_ENTRIES_PER_MUSCLE {
        return Err(err("Demasiados ejercicios para un músculo."));
    }
    let mut ids = HashSet::new();
    for e in &entries {
        if !ids.insert(e.exercise_id.as_str()) {
            return Err(err("Un ejercicio solo puede aparecer una vez por músculo."));
        }
        let Some(ex) = lookup.exercise(&e.exercise_id) else {
            return Err(err("Ejercicio desconocido."));
        };
        if ex.is_hidden() && !current.contains(&e.exercise_id) {
            return Err(err("Ese ejercicio ya no está disponible."));
        }
        match ex.participation_of(muscle_id) {
            Some(Participation::Primary | Participation::Secondary) => {}
            _ => {
                return Err(err(
                    "Ese ejercicio no trabaja este músculo como principal o secundario.",
                ))
            }
        }
    }
    if entries
        .iter()
        .filter(|e| e.role == SelectionRole::Reference)
        .count()
        > 1
    {
        return Err(err(
            "Solo puede haber un ejercicio de referencia por músculo.",
        ));
    }
    for e in &entries {
        match (&e.role, &e.alternative_for) {
            (SelectionRole::Alternative, Some(target)) => {
                let ok = entries
                    .iter()
                    .any(|t| &t.exercise_id == target && t.role != SelectionRole::Alternative);
                if !ok {
                    return Err(err(
                        "Una alternativa solo puede sustituir a un ejercicio de referencia o secundario de este músculo.",
                    ));
                }
            }
            (SelectionRole::Alternative, None) => {}
            (_, Some(_)) => {
                return Err(err(
                    "Solo las alternativas indican a qué ejercicio sustituyen.",
                ))
            }
            (_, None) => {}
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::{ExerciseCatalog, Library};

    fn entry(id: &str, role: SelectionRole, alt: Option<&str>) -> SelectionEntry {
        SelectionEntry {
            exercise_id: id.into(),
            role,
            alternative_for: alt.map(Into::into),
        }
    }

    fn check(
        muscle: &str,
        entries: Vec<SelectionEntry>,
    ) -> Result<Vec<SelectionEntry>, ValidationError> {
        let lib = Library {
            catalog: ExerciseCatalog::bundled(),
            custom: &[],
        };
        validate_muscle_selection(muscle, entries, &[], AnatomyCatalog::bundled(), &lib)
    }

    use SelectionRole::*;

    #[test]
    fn several_exercises_with_roles() {
        let out = check(
            "quadriceps",
            vec![
                entry("barbell-back-squat", Reference, None),
                entry("leg-press", Secondary, None),
                entry("goblet-squat", Alternative, Some("barbell-back-squat")),
            ],
        )
        .unwrap();
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn empty_selection_is_allowed() {
        assert!(check("gastrocnemius", vec![]).unwrap().is_empty());
    }

    #[test]
    fn exercise_must_work_the_muscle() {
        let e = check("quadriceps", vec![entry("barbell-curl", Secondary, None)]).unwrap_err();
        assert_eq!(e.field, "exercises");
        // Stabilizer only does not count either.
        assert!(check(
            "rectus-abdominis",
            vec![entry("barbell-back-squat", Secondary, None)]
        )
        .is_err());
    }

    #[test]
    fn same_exercise_for_two_muscles() {
        assert!(check(
            "pectoralis-major",
            vec![entry("barbell-bench-press", Reference, None)]
        )
        .is_ok());
        assert!(check(
            "triceps-brachii",
            vec![entry("barbell-bench-press", Secondary, None)]
        )
        .is_ok());
    }

    #[test]
    fn one_reference_and_consistent_alternatives() {
        assert!(check(
            "quadriceps",
            vec![
                entry("barbell-back-squat", Reference, None),
                entry("leg-press", Reference, None)
            ]
        )
        .is_err());
        assert!(check(
            "quadriceps",
            vec![entry("goblet-squat", Alternative, Some("leg-press"))]
        )
        .is_err());
        assert!(check(
            "quadriceps",
            vec![entry("leg-press", Secondary, Some("goblet-squat"))]
        )
        .is_err());
        assert!(check(
            "quadriceps",
            vec![
                entry("leg-press", Secondary, None),
                entry("leg-press", Reference, None)
            ]
        )
        .is_err());
    }

    #[test]
    fn unknown_muscle_or_exercise() {
        assert_eq!(check("serratus", vec![]).unwrap_err().field, "muscle_id");
        assert!(check("quadriceps", vec![entry("nope", Secondary, None)]).is_err());
    }
}
