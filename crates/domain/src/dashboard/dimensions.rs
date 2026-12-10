//! Versioned map of assessment metrics to the five dashboard dimensions
//! (`data/dashboard/dimensions.json`). The user's own metrics go to a dimension by
//! their category, in the "Propias" subdimension.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::assessment::{AssessmentCatalog, MetricCategory};

const DIMENSIONS_JSON: &str = include_str!("../../../../data/dashboard/dimensions.json");

/// Subdimension id of the user's own metrics in every dimension.
pub const CUSTOM_SUBDIMENSION: &str = "custom";

vocabulary!(
    DimensionId {
        Muscular => "muscular",
        Cardiorespiratory => "cardiorespiratory",
        SpeedAgility => "speed-agility",
        MobilityBalance => "mobility-balance",
        BodyComposition => "body-composition",
    }
);

impl DimensionId {
    /// Dimension of a custom metric, by its category.
    pub fn for_category(c: MetricCategory) -> Self {
        use MetricCategory::*;
        match c {
            StrengthEndurance | PowerJumps | SkillsCalisthenics => DimensionId::Muscular,
            SpeedAgility => DimensionId::SpeedAgility,
            Cardio => DimensionId::Cardiorespiratory,
            Mobility | BalanceCoordination => DimensionId::MobilityBalance,
            BodyComposition => DimensionId::BodyComposition,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Subdimension {
    pub id: String,
    pub name: String,
    pub metrics: Vec<String>,
    /// Training e1RM cards (one per exercise) belong here.
    #[serde(default)]
    pub training_e1rm: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Dimension {
    pub id: DimensionId,
    pub name: String,
    pub name_en: String,
    pub subdimensions: Vec<Subdimension>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DimensionMap {
    pub version: u32,
    pub dimensions: Vec<Dimension>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum DimensionMapError {
    #[error("json: {0}")]
    Json(String),
    #[error("dimensions must be the five of the prompt, in order")]
    Dimensions,
    #[error("metric {0} is not in the assessment catalog")]
    UnknownMetric(String),
    #[error("metric {0} appears more than once")]
    Duplicate(String),
    #[error("catalog metric {0} has no dimension")]
    Missing(String),
    #[error("subdimension id {0} is not unique or not kebab-case")]
    Subdimension(String),
    #[error("exactly one subdimension must hold training e1RM")]
    TrainingE1rm,
}

impl DimensionMap {
    pub fn from_json(json: &str, catalog: &AssessmentCatalog) -> Result<Self, DimensionMapError> {
        let map: DimensionMap =
            serde_json::from_str(json).map_err(|e| DimensionMapError::Json(e.to_string()))?;
        map.validate(catalog)?;
        Ok(map)
    }

    pub fn bundled() -> &'static Self {
        static MAP: OnceLock<DimensionMap> = OnceLock::new();
        MAP.get_or_init(|| {
            Self::from_json(DIMENSIONS_JSON, AssessmentCatalog::bundled())
                .expect("bundled dimension map is valid")
        })
    }

    fn validate(&self, catalog: &AssessmentCatalog) -> Result<(), DimensionMapError> {
        let ids: Vec<DimensionId> = self.dimensions.iter().map(|d| d.id).collect();
        if ids != DimensionId::ALL {
            return Err(DimensionMapError::Dimensions);
        }
        let mut seen = BTreeSet::new();
        let mut subs = BTreeSet::new();
        let mut training = 0;
        for s in self.dimensions.iter().flat_map(|d| &d.subdimensions) {
            if !crate::assessment::is_kebab_case(&s.id)
                || s.id == CUSTOM_SUBDIMENSION
                || !subs.insert(s.id.clone())
            {
                return Err(DimensionMapError::Subdimension(s.id.clone()));
            }
            training += usize::from(s.training_e1rm);
            for m in &s.metrics {
                if catalog.metric(m).is_none() {
                    return Err(DimensionMapError::UnknownMetric(m.clone()));
                }
                if !seen.insert(m.clone()) {
                    return Err(DimensionMapError::Duplicate(m.clone()));
                }
            }
        }
        if training != 1 {
            return Err(DimensionMapError::TrainingE1rm);
        }
        if let Some(m) = catalog
            .metrics
            .iter()
            .find(|m| !m.deprecated && !seen.contains(&m.id))
        {
            return Err(DimensionMapError::Missing(m.id.clone()));
        }
        Ok(())
    }

    /// (dimension, subdimension) of a catalog metric.
    pub fn place(&self, metric_id: &str) -> Option<(DimensionId, &str)> {
        self.dimensions.iter().find_map(|d| {
            d.subdimensions
                .iter()
                .find(|s| s.metrics.iter().any(|m| m == metric_id))
                .map(|s| (d.id, s.id.as_str()))
        })
    }

    /// (dimension, subdimension) of training e1RM cards.
    pub fn training_place(&self) -> (DimensionId, &str) {
        self.dimensions
            .iter()
            .find_map(|d| {
                d.subdimensions
                    .iter()
                    .find(|s| s.training_e1rm)
                    .map(|s| (d.id, s.id.as_str()))
            })
            .unwrap_or((DimensionId::Muscular, "strength"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(map: &DimensionMap, d: DimensionId) -> Vec<&str> {
        map.dimensions
            .iter()
            .find(|x| x.id == d)
            .unwrap()
            .subdimensions
            .iter()
            .map(|s| s.name.as_str())
            .collect()
    }

    #[test]
    fn bundled_map_has_the_prompt_subdimensions() {
        let m = DimensionMap::bundled();
        assert_eq!(
            names(m, DimensionId::Muscular),
            [
                "Fuerza",
                "Hipertrofia y medidas",
                "Resistencia muscular",
                "Potencia"
            ]
        );
        assert_eq!(
            names(m, DimensionId::Cardiorespiratory),
            [
                "VO2max",
                "FC en reposo",
                "Recuperación cardiaca",
                "Tests de resistencia"
            ]
        );
        assert_eq!(
            names(m, DimensionId::SpeedAgility),
            ["Sprint", "Cambio de dirección", "Agilidad", "Reactividad"]
        );
        assert_eq!(
            names(m, DimensionId::MobilityBalance),
            [
                "Tobillo",
                "Cadera",
                "Hombros",
                "Columna torácica",
                "Equilibrio"
            ]
        );
        assert_eq!(
            names(m, DimensionId::BodyComposition),
            ["Peso", "Cintura", "Grasa estimada", "Masa libre de grasa"]
        );
    }

    #[test]
    fn every_catalog_metric_is_placed_once() {
        let m = DimensionMap::bundled();
        assert_eq!(
            m.place("sprint-10m"),
            Some((DimensionId::SpeedAgility, "sprint"))
        );
        assert_eq!(m.training_place(), (DimensionId::Muscular, "strength"));
        for metric in &AssessmentCatalog::bundled().metrics {
            assert!(m.place(&metric.id).is_some(), "{}", metric.id);
        }
    }

    #[test]
    fn subdimensions_without_catalog_metric() {
        let m = DimensionMap::bundled();
        let empty: Vec<&str> = m
            .dimensions
            .iter()
            .flat_map(|d| &d.subdimensions)
            .filter(|s| s.metrics.is_empty() && !s.training_e1rm)
            .map(|s| s.id.as_str())
            .collect();
        assert_eq!(empty, ["hypertrophy", "reactivity", "balance"]);
    }

    #[test]
    fn invalid_maps_are_rejected() {
        let c = AssessmentCatalog::bundled();
        let bad = DIMENSIONS_JSON.replace("\"sprint-5m\"", "\"sprint-99m\"");
        assert_eq!(
            DimensionMap::from_json(&bad, c),
            Err(DimensionMapError::UnknownMetric("sprint-99m".into()))
        );
        let dup = DIMENSIONS_JSON.replace("\"sprint-5m\"", "\"sprint-10m\"");
        assert!(matches!(
            DimensionMap::from_json(&dup, c),
            Err(DimensionMapError::Duplicate(_))
        ));
        let missing = DIMENSIONS_JSON.replace("\"sprint-5m\", ", "");
        assert_eq!(
            DimensionMap::from_json(&missing, c),
            Err(DimensionMapError::Missing("sprint-5m".into()))
        );
    }

    #[test]
    fn custom_metrics_go_by_category() {
        assert_eq!(
            DimensionId::for_category(MetricCategory::SkillsCalisthenics),
            DimensionId::Muscular
        );
        assert_eq!(
            DimensionId::for_category(MetricCategory::BalanceCoordination),
            DimensionId::MobilityBalance
        );
    }
}
