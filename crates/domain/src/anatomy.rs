//! Anatomy catalog: muscle groups and selectable muscle regions with stable ids.
//!
//! The catalog lives in `data/anatomy/regions.json` (versioned, embedded at compile
//! time). It knows nothing about drawings, exercises or measurements: the body map
//! geometry, and future modules, reference regions by `id`. Adding a muscle means
//! adding an entry here plus its geometry; no database migration is needed because
//! user data stores region ids validated against this catalog.

use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ValidationError;

const CATALOG_JSON: &str = include_str!("../../../data/anatomy/regions.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum BodySection {
    UpperBody,
    Core,
    LowerBody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum BodyView {
    Anterior,
    Posterior,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum MuscleLayer {
    Superficial,
    Deep,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LocalizedName {
    pub es: String,
    pub en: String,
}

/// Training-oriented grouping (matches the "grupo" column of exercise-library's
/// muscles.md, used later for weekly volume).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MuscleGroup {
    pub id: String,
    pub section: BodySection,
    pub name: LocalizedName,
}

/// A selectable anatomical zone. Left and right sides share one region.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MuscleRegion {
    pub id: String,
    /// Muscle id from exercise-library's vocabulary (several regions may share one,
    /// e.g. the two heads of pectoralis major).
    pub muscle_id: String,
    pub group_id: String,
    pub anatomical_name: String,
    pub common_name: LocalizedName,
    /// Main function, Spanish.
    pub function: String,
    /// Location, Spanish.
    pub location: String,
    pub views: Vec<BodyView>,
    pub layer: MuscleLayer,
    /// Keys of `AnatomyCatalog::sources`.
    pub sources: Vec<String>,
    /// Retired ids stay in the catalog so they are never reused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub deprecated: Option<bool>,
}

impl MuscleRegion {
    pub fn is_deprecated(&self) -> bool {
        self.deprecated.unwrap_or(false)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AnatomyCatalog {
    pub version: u32,
    pub sources: BTreeMap<String, String>,
    pub groups: Vec<MuscleGroup>,
    pub regions: Vec<MuscleRegion>,
}

fn is_kebab_case(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl AnatomyCatalog {
    pub fn from_json(json: &str) -> Result<Self, String> {
        let catalog: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        catalog.check_integrity()?;
        Ok(catalog)
    }

    /// The catalog bundled with the app. Panics at first use if the embedded JSON is
    /// invalid, which the tests below prevent from ever shipping.
    pub fn bundled() -> &'static Self {
        static CATALOG: OnceLock<AnatomyCatalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            Self::from_json(CATALOG_JSON).expect("bundled anatomy catalog is valid")
        })
    }

    pub fn region(&self, id: &str) -> Option<&MuscleRegion> {
        self.regions.iter().find(|r| r.id == id)
    }

    /// Unique kebab-case ids, existing groups and sources, at least one view and
    /// non-empty Spanish texts.
    pub fn check_integrity(&self) -> Result<(), String> {
        let mut group_ids = HashSet::new();
        for g in &self.groups {
            if !is_kebab_case(&g.id) || !group_ids.insert(g.id.as_str()) {
                return Err(format!("grupo con id inválido o duplicado: {}", g.id));
            }
        }
        let mut region_ids = HashSet::new();
        for r in &self.regions {
            if !is_kebab_case(&r.id) || !region_ids.insert(r.id.as_str()) {
                return Err(format!("región con id inválido o duplicado: {}", r.id));
            }
            if !is_kebab_case(&r.muscle_id) {
                return Err(format!("{}: muscle_id inválido", r.id));
            }
            if !group_ids.contains(r.group_id.as_str()) {
                return Err(format!("{}: grupo inexistente {}", r.id, r.group_id));
            }
            if r.views.is_empty() {
                return Err(format!("{}: sin vistas", r.id));
            }
            let texts = [
                &r.anatomical_name,
                &r.common_name.es,
                &r.function,
                &r.location,
            ];
            if texts.iter().any(|t| t.trim().is_empty()) {
                return Err(format!("{}: faltan textos", r.id));
            }
            if r.sources.is_empty() || r.sources.iter().any(|s| !self.sources.contains_key(s)) {
                return Err(format!("{}: fuente ausente o desconocida", r.id));
            }
        }
        Ok(())
    }

    /// Keeps only ids that exist and are not deprecated (used when reading a stored
    /// selection, so a region retired later never blocks future saves).
    pub fn retain_active(&self, ids: Vec<String>) -> Vec<String> {
        ids.into_iter()
            .filter(|id| self.region(id).is_some_and(|r| !r.is_deprecated()))
            .collect()
    }

    /// Validates a muscle selection: every id must exist and not be deprecated.
    /// Returns the ids sorted and de-duplicated.
    pub fn validate_selection(&self, ids: Vec<String>) -> Result<Vec<String>, ValidationError> {
        // Bound the work done on untrusted input before sorting it.
        const MAX_ID_BYTES: usize = 64;
        if ids.len() > self.regions.len() * 2 || ids.iter().any(|id| id.len() > MAX_ID_BYTES) {
            return Err(ValidationError::new(
                "region_ids",
                "Selección muscular no válida.",
            ));
        }
        let mut ids = ids;
        ids.sort();
        ids.dedup();
        for id in &ids {
            match self.region(id) {
                Some(r) if !r.is_deprecated() => {}
                _ => {
                    // The id is not echoed back: it is untrusted input.
                    return Err(ValidationError::new(
                        "region_ids",
                        "Región muscular desconocida.",
                    ));
                }
            }
        }
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_REGIONS: [&str; 27] = [
        "pectoralis-major-clavicular",
        "pectoralis-major-sternocostal",
        "latissimus-dorsi",
        "trapezius-upper",
        "trapezius-middle",
        "trapezius-lower",
        "rhomboids",
        "deltoid-anterior",
        "deltoid-lateral",
        "deltoid-posterior",
        "biceps-brachii",
        "brachialis",
        "triceps-brachii",
        "forearm-flexors",
        "forearm-extensors",
        "rectus-abdominis",
        "obliques",
        "transversus-abdominis",
        "erector-spinae",
        "gluteus-maximus",
        "gluteus-medius",
        "adductors",
        "quadriceps",
        "hamstrings",
        "gastrocnemius",
        "soleus",
        "tibialis-anterior",
    ];

    #[test]
    fn bundled_catalog_is_valid() {
        let c = AnatomyCatalog::bundled();
        assert!(c.check_integrity().is_ok());
        assert_eq!(c.version, 1);
    }

    #[test]
    fn bundled_catalog_has_requested_regions() {
        let c = AnatomyCatalog::bundled();
        let mut ids: Vec<_> = c.regions.iter().map(|r| r.id.as_str()).collect();
        ids.sort();
        let mut expected = EXPECTED_REGIONS.to_vec();
        expected.sort();
        assert_eq!(ids, expected);
    }

    #[test]
    fn deep_regions_are_the_expected_ones() {
        let c = AnatomyCatalog::bundled();
        let mut deep: Vec<_> = c
            .regions
            .iter()
            .filter(|r| r.layer == MuscleLayer::Deep)
            .map(|r| r.id.as_str())
            .collect();
        deep.sort();
        assert_eq!(deep, vec!["rhomboids", "transversus-abdominis"]);
    }

    #[test]
    fn integrity_detects_broken_catalogs() {
        let base = AnatomyCatalog::bundled().clone();

        let mut dup = base.clone();
        dup.regions.push(dup.regions[0].clone());
        assert!(dup.check_integrity().is_err());

        let mut bad_group = base.clone();
        bad_group.regions[0].group_id = "nope".into();
        assert!(bad_group.check_integrity().is_err());

        let mut no_views = base.clone();
        no_views.regions[0].views.clear();
        assert!(no_views.check_integrity().is_err());

        let mut bad_id = base.clone();
        bad_id.regions[0].id = "Pectoral_Mayor".into();
        assert!(bad_id.check_integrity().is_err());

        let mut no_text = base.clone();
        no_text.regions[0].function = " ".into();
        assert!(no_text.check_integrity().is_err());

        let mut bad_source = base;
        bad_source.regions[0].sources = vec!["made-up".into()];
        assert!(bad_source.check_integrity().is_err());
    }

    #[test]
    fn kebab_case_check() {
        assert!(is_kebab_case("trapezius-upper"));
        for bad in ["", "-a", "a-", "a--b", "A", "a_b", "a b"] {
            assert!(!is_kebab_case(bad), "{bad}");
        }
    }

    #[test]
    fn selection_accepts_known_ids_and_normalizes() {
        let c = AnatomyCatalog::bundled();
        let out = c
            .validate_selection(vec![
                "rhomboids".into(),
                "latissimus-dorsi".into(),
                "rhomboids".into(),
            ])
            .unwrap();
        assert_eq!(out, vec!["latissimus-dorsi", "rhomboids"]);
        assert_eq!(c.validate_selection(vec![]).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn selection_rejects_unknown_and_deprecated_ids() {
        let c = AnatomyCatalog::bundled();
        let err = c
            .validate_selection(vec!["latissimus-dorsi".into(), "made-up".into()])
            .unwrap_err();
        assert_eq!(err.field, "region_ids");

        let too_long = "x".repeat(65);
        assert!(c.validate_selection(vec![too_long]).is_err());
        let too_many = vec!["soleus".to_string(); c.regions.len() * 2 + 1];
        assert!(c.validate_selection(too_many).is_err());

        let mut retired = c.clone();
        retired.regions[0].deprecated = Some(true);
        let id = retired.regions[0].id.clone();
        assert!(retired.validate_selection(vec![id.clone()]).is_err());
        assert_eq!(
            retired.retain_active(vec![id, "soleus".into(), "x".into()]),
            vec!["soleus"]
        );
    }

    #[test]
    fn new_regions_need_only_a_catalog_entry() {
        let mut c = AnatomyCatalog::bundled().clone();
        let mut new = c.regions[0].clone();
        new.id = "serratus-anterior".into();
        new.muscle_id = "serratus-anterior".into();
        c.regions.push(new);
        assert!(c.check_integrity().is_ok());
        assert_eq!(
            c.validate_selection(vec!["serratus-anterior".into()])
                .unwrap(),
            vec!["serratus-anterior"]
        );
    }
}
