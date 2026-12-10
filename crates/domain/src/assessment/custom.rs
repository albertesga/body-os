//! The user's own metrics. Always "personal", never with reliability data. Editing
//! name, protocol or notes creates a new version; results keep the version they used.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    AttemptLimits, Direction, DisplayUnit, EvidenceClass, Intensity, MeasurementSource,
    MetricCategory, MetricKind, MetricOrigin, MetricSpec, Range, Scoring,
};
use crate::ValidationError;

pub const NAME_MAX: usize = 80;
pub const TEXT_MAX: usize = 2000;
pub const MAX_CUSTOM_METRICS: u32 = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CustomMetricInput {
    pub name: String,
    pub category: MetricCategory,
    pub display_unit: DisplayUnit,
    pub direction: Direction,
    pub per_side: bool,
    pub intensity: Intensity,
    pub protocol: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CustomMetric {
    pub id: String,
    pub version: u32,
    pub name: String,
    pub category: MetricCategory,
    pub display_unit: DisplayUnit,
    pub direction: Direction,
    pub per_side: bool,
    pub intensity: Intensity,
    pub protocol: Option<String>,
    pub notes: Option<String>,
    pub archived: bool,
}

fn text(v: Option<String>, field: &str) -> Result<Option<String>, ValidationError> {
    match v.map(|s| s.trim().to_string()) {
        Some(s) if s.is_empty() => Ok(None),
        Some(s) if s.chars().count() > TEXT_MAX => Err(ValidationError::new(
            field,
            "Texto demasiado largo (máximo 2000 caracteres).",
        )),
        other => Ok(other),
    }
}

impl CustomMetricInput {
    pub fn validate(self) -> Result<Self, ValidationError> {
        let name = self.name.trim().to_string();
        if name.is_empty() || name.chars().count() > NAME_MAX {
            return Err(ValidationError::new(
                "name",
                "El nombre es obligatorio (máximo 80 caracteres).",
            ));
        }
        Ok(Self {
            name,
            protocol: text(self.protocol, "protocol")?,
            notes: text(self.notes, "notes")?,
            ..self
        })
    }
}

/// Plausible SI range for a custom metric: wide, only to catch typing errors.
pub fn generic_range(unit: DisplayUnit) -> Range {
    let max = match unit {
        DisplayUnit::Kg => 1000.0,
        DisplayUnit::Cm => 10.0,
        DisplayUnit::M => 100_000.0,
        DisplayUnit::S => 86_400.0,
        DisplayUnit::Reps => 10_000.0,
        DisplayUnit::Bpm => 250.0,
        DisplayUnit::MlKgMin => 100.0,
        DisplayUnit::Deg => 360.0,
        DisplayUnit::Level => 100.0,
    };
    Range { min: 0.0, max }
}

impl CustomMetric {
    pub fn spec(&self) -> MetricSpec {
        MetricSpec {
            id: self.id.clone(),
            name: self.name.clone(),
            category: self.category,
            evidence_class: EvidenceClass::Personal,
            display_unit: self.display_unit,
            range_si: generic_range(self.display_unit),
            direction: self.direction,
            per_side: self.per_side,
            intensity: self.intensity,
            kind: MetricKind::Attempts,
            attempts: Some(AttemptLimits { min: 1, max: 5 }),
            scoring: Scoring::Best,
            measurement_sources: vec![MeasurementSource::Field, MeasurementSource::Manual],
            extras: vec![],
            version: self.version,
            origin: MetricOrigin::Custom,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn muscle_up() -> CustomMetricInput {
        CustomMetricInput {
            name: "  Muscle-up estricto ".into(),
            category: MetricCategory::SkillsCalisthenics,
            display_unit: DisplayUnit::Reps,
            direction: Direction::HigherBetter,
            per_side: false,
            intensity: Intensity::Max,
            protocol: Some(" ".into()),
            notes: None,
        }
    }

    #[test]
    fn create_custom_metric_is_personal() {
        let v = muscle_up().validate().unwrap();
        assert_eq!(v.name, "Muscle-up estricto");
        assert_eq!(v.protocol, None);
        let m = CustomMetric {
            id: "custom-1".into(),
            version: 1,
            name: v.name,
            category: v.category,
            display_unit: v.display_unit,
            direction: v.direction,
            per_side: v.per_side,
            intensity: v.intensity,
            protocol: v.protocol,
            notes: v.notes,
            archived: false,
        };
        let s = m.spec();
        assert_eq!(s.evidence_class, EvidenceClass::Personal);
        assert_eq!(s.category, MetricCategory::SkillsCalisthenics);
        assert_eq!(s.origin, MetricOrigin::Custom);
    }

    #[test]
    fn empty_name_is_rejected() {
        let mut i = muscle_up();
        i.name = "   ".into();
        assert_eq!(i.validate().unwrap_err().field, "name");
    }
}
