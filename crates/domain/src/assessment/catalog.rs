//! Bundled assessment catalog and its integrity rules. Every reliability number has a
//! source; numbers from pending sources are never shown nor used for verdicts.

use std::collections::HashSet;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    is_kebab_case, AttemptLimits, DisplayUnit, EvidenceClass, ExtraField, Frequency,
    MeasurementSource, MetricCategory, MetricKind, MetricOrigin, MetricSpec, Range,
    ReliabilityStatistic, Scoring, SourceStatus, CUSTOM_METRIC_PREFIX,
};
use super::{Direction, Intensity};
use crate::anatomy::LocalizedName;
use crate::exercise::{ExerciseCatalog, ExerciseLookup};

const METRICS_JSON: &str = include_str!("../../../../data/assessments/metrics.json");
const SOURCES_JSON: &str = include_str!("../../../../data/assessments/sources.json");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MetricText {
    pub description: String,
    pub protocol: String,
    pub method: String,
    pub equipment: String,
    pub warmup: String,
    pub rest: String,
    pub limitations: String,
    pub evidence: String,
}

/// One published reliability datum: a point `value` or a `low`–`high` range, in the
/// metric's SI unit (ICC unitless, CV in %).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Reliability {
    pub statistic: ReliabilityStatistic,
    pub value: Option<f64>,
    pub low: Option<f64>,
    pub high: Option<f64>,
    pub population: String,
    pub protocol_note: String,
    pub source_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MetricDef {
    pub id: String,
    pub category: MetricCategory,
    pub name: LocalizedName,
    pub evidence_class: EvidenceClass,
    pub display_unit: DisplayUnit,
    pub range_si: Range,
    pub direction: Direction,
    pub per_side: bool,
    pub intensity: Intensity,
    pub kind: MetricKind,
    pub attempts: Option<AttemptLimits>,
    pub scoring: Scoring,
    pub default_frequency: Frequency,
    pub measurement_sources: Vec<MeasurementSource>,
    pub extras: Vec<ExtraField>,
    pub exercise_id: Option<String>,
    pub text: MetricText,
    pub reliability: Vec<Reliability>,
    pub sources: Vec<String>,
    pub deprecated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Source {
    pub id: String,
    pub authors: String,
    pub title: String,
    pub container: String,
    pub year: u32,
    #[serde(default)]
    pub volume: Option<String>,
    #[serde(default)]
    pub issue: Option<String>,
    #[serde(default)]
    pub pages: Option<String>,
    #[serde(default)]
    pub doi: Option<String>,
    #[serde(default)]
    pub pmid: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    pub status: SourceStatus,
    #[serde(default)]
    pub verified_on: Option<String>,
    pub checked: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AssessmentCatalog {
    pub version: u32,
    pub metrics: Vec<MetricDef>,
    pub sources: Vec<Source>,
}

#[derive(Deserialize)]
struct MetricsFile {
    version: u32,
    metrics: Vec<MetricDef>,
}

#[derive(Deserialize)]
struct SourcesFile {
    sources: Vec<Source>,
}

impl MetricDef {
    pub fn spec(&self, catalog_version: u32) -> MetricSpec {
        MetricSpec {
            id: self.id.clone(),
            name: self.name.es.clone(),
            category: self.category,
            evidence_class: self.evidence_class,
            display_unit: self.display_unit,
            range_si: self.range_si,
            direction: self.direction,
            per_side: self.per_side,
            intensity: self.intensity,
            kind: self.kind,
            attempts: self.attempts,
            scoring: self.scoring,
            measurement_sources: self.measurement_sources.clone(),
            extras: self.extras.clone(),
            version: catalog_version,
            origin: MetricOrigin::Catalog,
        }
    }
}

impl AssessmentCatalog {
    pub fn from_json(
        metrics: &str,
        sources: &str,
        exercises: &dyn ExerciseLookup,
    ) -> Result<Self, String> {
        let m: MetricsFile = serde_json::from_str(metrics).map_err(|e| e.to_string())?;
        let s: SourcesFile = serde_json::from_str(sources).map_err(|e| e.to_string())?;
        let catalog = Self {
            version: m.version,
            metrics: m.metrics,
            sources: s.sources,
        };
        catalog.check_integrity(exercises)?;
        Ok(catalog)
    }

    /// The catalog bundled with the app; the tests below keep it valid.
    pub fn bundled() -> &'static Self {
        static CATALOG: OnceLock<AssessmentCatalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            Self::from_json(METRICS_JSON, SOURCES_JSON, ExerciseCatalog::bundled())
                .expect("bundled assessment catalog is valid")
        })
    }

    pub fn metric(&self, id: &str) -> Option<&MetricDef> {
        self.metrics.iter().find(|m| m.id == id)
    }

    pub fn source(&self, id: &str) -> Option<&Source> {
        self.sources.iter().find(|s| s.id == id)
    }

    pub fn is_verified(&self, source_id: &str) -> bool {
        self.source(source_id)
            .is_some_and(|s| s.status == SourceStatus::Verified)
    }

    pub fn check_integrity(&self, exercises: &dyn ExerciseLookup) -> Result<(), String> {
        let source_ids: HashSet<&str> = self.sources.iter().map(|s| s.id.as_str()).collect();
        if source_ids.len() != self.sources.len() {
            return Err("ids de fuente duplicados".into());
        }
        for s in &self.sources {
            if !is_kebab_case(&s.id) || s.title.trim().is_empty() || s.checked.trim().is_empty() {
                return Err(format!("fuente {}: id o textos no válidos", s.id));
            }
            if (s.status == SourceStatus::Verified) != s.verified_on.is_some() {
                return Err(format!(
                    "fuente {}: verified_on solo y siempre si está verificada",
                    s.id
                ));
            }
        }
        let ids: HashSet<&str> = self.metrics.iter().map(|m| m.id.as_str()).collect();
        if ids.len() != self.metrics.len() {
            return Err("ids de métrica duplicados".into());
        }
        for m in &self.metrics {
            let id = &m.id;
            if !is_kebab_case(id) || id.starts_with(CUSTOM_METRIC_PREFIX) {
                return Err(format!("id inválido: {id}"));
            }
            let t = &m.text;
            let texts = [
                &m.name.es,
                &m.name.en,
                &t.description,
                &t.protocol,
                &t.method,
                &t.equipment,
                &t.warmup,
                &t.rest,
                &t.limitations,
                &t.evidence,
            ];
            if texts.iter().any(|s| s.trim().is_empty()) {
                return Err(format!("{id}: faltan textos"));
            }
            if !(m.range_si.min.is_finite() && m.range_si.max.is_finite())
                || m.range_si.min < 0.0
                || m.range_si.min >= m.range_si.max
            {
                return Err(format!("{id}: rango no válido"));
            }
            if m.measurement_sources.is_empty() {
                return Err(format!("{id}: sin origen de medida"));
            }
            check_shape(m)?;
            for s in &m.sources {
                if !source_ids.contains(s.as_str()) {
                    return Err(format!("{id}: fuente desconocida {s}"));
                }
            }
            if m.evidence_class == EvidenceClass::Personal && !m.reliability.is_empty() {
                return Err(format!("{id}: una métrica personal no lleva fiabilidad"));
            }
            for r in &m.reliability {
                if !source_ids.contains(r.source_id.as_str()) || !m.sources.contains(&r.source_id) {
                    return Err(format!("{id}: fiabilidad sin fuente válida"));
                }
                let point = r.value.is_some() && r.low.is_none() && r.high.is_none();
                let range =
                    r.value.is_none() && matches!((r.low, r.high), (Some(l), Some(h)) if l < h);
                if !(point || range) || r.population.trim().is_empty() {
                    return Err(format!("{id}: dato de fiabilidad mal formado"));
                }
            }
            if let Some(ex) = &m.exercise_id {
                if exercises.exercise(ex).is_none() {
                    return Err(format!("{id}: ejercicio desconocido {ex}"));
                }
            }
        }
        Ok(())
    }
}

fn check_shape(m: &MetricDef) -> Result<(), String> {
    let id = &m.id;
    let ok = match m.kind {
        MetricKind::Single => m.attempts.is_none() && m.scoring == Scoring::Single,
        MetricKind::Attempts => {
            m.attempts
                .is_some_and(|a| a.min >= 1 && a.min <= a.max && a.max <= 10)
                && m.scoring != Scoring::Single
        }
        MetricKind::LoadReps => {
            m.attempts.is_some() && m.display_unit == DisplayUnit::Kg && m.exercise_id.is_some()
        }
        MetricKind::Reps => m.attempts.is_some() && m.display_unit == DisplayUnit::Reps,
    };
    if ok {
        Ok(())
    } else {
        Err(format!(
            "{id}: forma (kind, intentos, puntuación) incoherente"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundled() -> &'static AssessmentCatalog {
        AssessmentCatalog::bundled()
    }

    #[test]
    fn bundled_catalog_is_valid() {
        let c = bundled();
        assert!(c.metrics.len() >= 37);
        assert_eq!(c.version, 1);
    }

    #[test]
    fn contains_every_test_of_the_prompt() {
        let ids = [
            "bench-press-e1rm",
            "pull-up-max-reps",
            "dip-max-reps",
            "leg-press-e1rm",
            "hip-thrust-e1rm",
            "grip-strength",
            "dead-hang",
            "front-plank",
            "side-plank",
            "sorensen-hold",
            "countermovement-jump",
            "squat-jump",
            "standing-broad-jump",
            "single-leg-hop",
            "lateral-jump",
            "medicine-ball-throw",
            "sprint-5m",
            "sprint-10m",
            "sprint-20m",
            "sprint-30m",
            "t-test",
            "pro-agility-505",
            "vo2max-lab",
            "vo2max-wearable",
            "cooper-12min",
            "six-minute-walk",
            "resting-heart-rate",
            "heart-rate-recovery",
            "knee-to-wall",
            "hip-rotation",
            "shoulder-mobility",
            "thoracic-rotation",
            "bridge-progression",
            "body-mass",
            "waist-circumference",
            "fat-mass-estimated",
            "fat-free-mass-estimated",
        ];
        for id in ids {
            assert!(bundled().metric(id).is_some(), "falta {id}");
        }
    }

    #[test]
    fn power_category_lists_the_six_tests() {
        let n = bundled()
            .metrics
            .iter()
            .filter(|m| m.category == MetricCategory::PowerJumps)
            .count();
        assert_eq!(n, 6);
    }

    #[test]
    fn cmj_card_matches_spec() {
        let m = bundled().metric("countermovement-jump").unwrap();
        assert_eq!(m.display_unit, DisplayUnit::Cm);
        assert_eq!(m.attempts.unwrap().min, 3);
        assert_eq!(m.scoring, Scoring::BestAndMean);
        assert_eq!(m.intensity, Intensity::Max);
        assert!(m.sources.contains(&"markovic-2004".to_string()));
        assert!(bundled().is_verified("markovic-2004"));
        let cv = &m.reliability[0];
        assert_eq!((cv.low, cv.high, cv.value), (Some(2.4), Some(4.6), None));
    }

    #[test]
    fn wearable_vo2max_is_an_estimate() {
        let m = bundled().metric("vo2max-wearable").unwrap();
        assert_eq!(m.evidence_class, EvidenceClass::Estimate);
        assert_eq!(m.measurement_sources, vec![MeasurementSource::Wearable]);
    }

    #[test]
    fn reliability_without_source_is_rejected() {
        let mut c = bundled().clone();
        let m = c
            .metrics
            .iter_mut()
            .find(|m| m.id == "knee-to-wall")
            .unwrap();
        m.reliability[0].source_id = "no-existe".into();
        assert!(c.check_integrity(ExerciseCatalog::bundled()).is_err());
    }

    #[test]
    fn personal_metric_with_reliability_is_rejected() {
        let mut c = bundled().clone();
        let r = c.metric("knee-to-wall").unwrap().reliability[0].clone();
        let m = c.metrics.iter_mut().find(|m| m.id == "dead-hang").unwrap();
        m.sources.push(r.source_id.clone());
        m.reliability.push(r);
        assert!(c.check_integrity(ExerciseCatalog::bundled()).is_err());
    }

    #[test]
    fn unknown_exercise_is_rejected() {
        let mut c = bundled().clone();
        let m = c
            .metrics
            .iter_mut()
            .find(|m| m.id == "bench-press-e1rm")
            .unwrap();
        m.exercise_id = Some("no-existe".into());
        assert!(c.check_integrity(ExerciseCatalog::bundled()).is_err());
    }

    #[test]
    fn pending_sources_have_no_verification_date() {
        for s in &bundled().sources {
            assert_eq!(s.status == SourceStatus::Verified, s.verified_on.is_some());
        }
        assert!(!bundled().is_verified("weir-2005"));
    }

    /// Stable ids: every id ever published (`published-ids.txt`, append-only) must stay
    /// in the catalog; retired metrics are marked `deprecated` instead.
    #[test]
    fn published_ids_never_disappear() {
        let published = include_str!("../../../../data/assessments/published-ids.txt");
        for id in published.lines().filter(|l| !l.trim().is_empty()) {
            assert!(bundled().metric(id.trim()).is_some(), "desapareció {id}");
        }
    }
}
