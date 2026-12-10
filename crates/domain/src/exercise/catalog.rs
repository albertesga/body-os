//! Bundled exercise catalog and its integrity rules.

use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    is_kebab_case, Exercise, ExerciseLookup, ExerciseOrigin, Participation, PrescriptionKind,
    TrackingField, CUSTOM_PREFIX,
};
use crate::anatomy::AnatomyCatalog;

const CATALOG_JSON: &str = include_str!("../../../../data/exercises/catalog.json");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExerciseCatalog {
    pub version: u32,
    pub sources: BTreeMap<String, String>,
    pub exercises: Vec<Exercise>,
}

impl ExerciseLookup for ExerciseCatalog {
    fn exercise(&self, id: &str) -> Option<&Exercise> {
        self.exercises.iter().find(|e| e.id == id)
    }
}

impl ExerciseCatalog {
    pub fn from_json(json: &str, anatomy: &AnatomyCatalog) -> Result<Self, String> {
        let catalog: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        catalog.check_integrity(anatomy)?;
        Ok(catalog)
    }

    /// The catalog bundled with the app. Panics at first use if the embedded JSON is
    /// invalid, which the tests below prevent from ever shipping.
    pub fn bundled() -> &'static Self {
        static CATALOG: OnceLock<ExerciseCatalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            Self::from_json(CATALOG_JSON, AnatomyCatalog::bundled())
                .expect("bundled exercise catalog is valid")
        })
    }

    pub fn check_integrity(&self, anatomy: &AnatomyCatalog) -> Result<(), String> {
        let muscles: HashSet<&str> = anatomy
            .regions
            .iter()
            .map(|r| r.muscle_id.as_str())
            .collect();
        let ids: HashSet<&str> = self.exercises.iter().map(|e| e.id.as_str()).collect();
        if ids.len() != self.exercises.len() {
            return Err("ids de ejercicio duplicados".into());
        }
        for e in &self.exercises {
            let id = &e.id;
            if !is_kebab_case(id) || id.starts_with(CUSTOM_PREFIX) {
                return Err(format!("id inválido: {id}"));
            }
            if e.origin != ExerciseOrigin::Catalog || e.archived.is_some() || e.based_on.is_some() {
                return Err(format!("{id}: campos de ejercicio propio en el catálogo"));
            }
            let texts = [&e.name.es, &e.name.en, &e.description];
            if texts.iter().any(|t| t.trim().is_empty())
                || e.technique.is_empty()
                || e.requirements.is_empty()
                || e.technique
                    .iter()
                    .chain(&e.requirements)
                    .any(|t| t.trim().is_empty())
            {
                return Err(format!("{id}: faltan textos"));
            }
            check_muscles(e, &muscles)?;
            if e.equipment.is_empty() || e.equipment.iter().any(|set| set.is_empty()) {
                return Err(format!("{id}: equipamiento vacío"));
            }
            let isometric = e.prescription_kind == PrescriptionKind::Isometric;
            if isometric != e.tracking.contains(&TrackingField::DurationS) {
                return Err(format!(
                    "{id}: isométrico y registro por tiempo no coinciden"
                ));
            }
            for r in e
                .progressions
                .iter()
                .chain(&e.regressions)
                .chain(&e.variants)
            {
                if r == id || !ids.contains(r.as_str()) {
                    return Err(format!("{id}: referencia inexistente {r}"));
                }
            }
            if let Some(s) = &e.source {
                if !self.sources.contains_key(&s.id) || s.locator.trim().is_empty() {
                    return Err(format!("{id}: fuente desconocida"));
                }
            }
            if e.is_deprecated() {
                match &e.replaced_by {
                    Some(r) if ids.contains(r.as_str()) && r != id => {}
                    _ => return Err(format!("{id}: obsoleto sin sustituto válido")),
                }
            }
        }
        Ok(())
    }
}

/// At least one primary, known muscles, each muscle once, with function text.
pub(super) fn check_muscles(e: &Exercise, muscles: &HashSet<&str>) -> Result<(), String> {
    let mut seen = HashSet::new();
    for m in &e.muscles {
        if !muscles.contains(m.muscle_id.as_str()) {
            return Err(format!("{}: músculo desconocido {}", e.id, m.muscle_id));
        }
        if !seen.insert(m.muscle_id.as_str()) {
            return Err(format!("{}: músculo repetido {}", e.id, m.muscle_id));
        }
        if e.origin == ExerciseOrigin::Catalog
            && m.function.as_deref().is_none_or(|f| f.trim().is_empty())
        {
            return Err(format!("{}: falta la función de {}", e.id, m.muscle_id));
        }
    }
    if !e
        .muscles
        .iter()
        .any(|m| m.participation == Participation::Primary)
    {
        return Err(format!("{}: sin músculo principal", e.id));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::{EquipmentKind, Participation};

    fn catalog() -> &'static ExerciseCatalog {
        ExerciseCatalog::bundled()
    }

    /// The 14 groups of the request, as muscle ids (see proposal.md, assumptions).
    const GROUPS: &[(&str, &[&str])] = &[
        ("pectoral", &["pectoralis-major"]),
        ("espalda", &["latissimus-dorsi", "trapezius", "rhomboids"]),
        (
            "hombros",
            &["deltoid-anterior", "deltoid-lateral", "deltoid-posterior"],
        ),
        ("bíceps", &["biceps-brachii", "brachialis"]),
        ("tríceps", &["triceps-brachii"]),
        ("antebrazos", &["forearm-flexors", "forearm-extensors"]),
        ("abdominales", &["rectus-abdominis", "obliques"]),
        ("core", &["transversus-abdominis", "erector-spinae"]),
        ("glúteos", &["gluteus-maximus"]),
        ("cuádriceps", &["quadriceps"]),
        ("isquiotibiales", &["hamstrings"]),
        ("aductores", &["adductors"]),
        ("abductores", &["gluteus-medius"]),
        ("gemelos", &["gastrocnemius", "soleus"]),
        ("tibial anterior", &["tibialis-anterior"]),
    ];

    #[test]
    fn bundled_catalog_is_valid() {
        assert!(catalog().exercises.len() >= 90);
    }

    #[test]
    fn every_group_has_three_exercises_with_a_primary_muscle() {
        for (group, muscles) in GROUPS {
            let n = catalog()
                .exercises
                .iter()
                .filter(|e| {
                    muscles
                        .iter()
                        .any(|m| e.participation_of(m) == Some(Participation::Primary))
                })
                .count();
            assert!(n >= 3, "{group}: {n} ejercicios");
        }
    }

    #[test]
    fn every_requested_equipment_is_used() {
        use EquipmentKind::*;
        for kind in [
            Barbell, Dumbbell, Machine, Cable, Bodyweight, Kettlebell, Band,
        ] {
            assert!(
                catalog()
                    .exercises
                    .iter()
                    .any(|e| e.equipment.iter().any(|s| s.contains(&kind))),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn unknown_reference_is_rejected() {
        let mut c = catalog().clone();
        c.exercises[0].variants.push("no-such-exercise".into());
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_err());
    }

    #[test]
    fn duplicate_muscle_and_missing_primary_are_rejected() {
        let mut c = catalog().clone();
        let first = c.exercises[0].muscles[0].clone();
        c.exercises[0].muscles.push(first);
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_err());

        let mut c = catalog().clone();
        for m in &mut c.exercises[0].muscles {
            m.participation = Participation::Secondary;
        }
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_err());
    }

    #[test]
    fn custom_prefix_is_reserved() {
        let mut c = catalog().clone();
        c.exercises[0].id = "custom-abc".into();
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_err());
    }

    #[test]
    fn deprecated_needs_an_existing_replacement() {
        let mut c = catalog().clone();
        c.exercises[0].deprecated = Some(true);
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_err());
        c.exercises[0].replaced_by = Some(c.exercises[1].id.clone());
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_ok());
    }

    #[test]
    fn unknown_muscle_is_rejected() {
        let mut c = catalog().clone();
        c.exercises[0].muscles[0].muscle_id = "pectoralis-minor".into();
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_err());
    }

    #[test]
    fn bench_press_sheet_is_complete() {
        let e = catalog().exercise("barbell-bench-press").unwrap();
        assert_eq!(
            e.participation_of("pectoralis-major"),
            Some(Participation::Primary)
        );
        assert_eq!(
            e.participation_of("triceps-brachii"),
            Some(Participation::Secondary)
        );
        assert!(!e.variants.is_empty() && !e.regressions.is_empty());
        assert!(e.source.is_some());
    }

    #[test]
    fn no_emg_numbers_or_rankings_in_texts() {
        for e in &catalog().exercises {
            let mut texts = vec![e.description.clone()];
            texts.extend(e.technique.iter().cloned());
            texts.extend(e.muscles.iter().filter_map(|m| m.function.clone()));
            for t in texts {
                let l = t.to_lowercase();
                assert!(
                    !l.contains('%') && !l.contains("emg") && !l.contains("mejor ejercicio"),
                    "{}: {t}",
                    e.id
                );
            }
        }
    }
}
