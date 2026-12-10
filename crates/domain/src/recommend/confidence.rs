//! Confidence of a recommendation (product criterion, `CONFIDENCE_VERSION`).
//!
//! 1. Base: high when the data used are at least twice the rule's minimum,
//!    moderate otherwise ("few data").
//! 2. One level down (never below low) for each quality reason present: estimated
//!    values, changes without a verified reliability datum, different conditions
//!    between compared measurements, or more than half of the working sets without
//!    RIR, or a difference that does not exceed the verified measurement error.
//! 3. `planned-reference` is informative only: it never lowers the level.
//!
//! It is never shown as a percentage or a probability.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const CONFIDENCE_VERSION: u32 = 1;

vocabulary!(
    ConfidenceLevel { Low => "low", Moderate => "moderate", High => "high" }
);

vocabulary!(
    ConfidenceReason {
        FewData => "few-data",
        EstimatedValues => "estimated-values",
        NoReliability => "no-reliability",
        ConditionsDiffer => "conditions-differ",
        MissingRir => "missing-rir",
        PlannedReference => "planned-reference",
        WithinError => "within-error",
    }
);

impl ConfidenceReason {
    fn lowers(self) -> bool {
        !matches!(
            self,
            ConfidenceReason::PlannedReference | ConfidenceReason::FewData
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Confidence {
    pub level: ConfidenceLevel,
    pub reasons: Vec<ConfidenceReason>,
    /// Data the rule used and the rule's minimum, shown next to the level.
    pub data_used: u32,
    pub minimum: u32,
    pub version: u32,
}

/// `quality`: reasons present besides the amount of data (duplicates are ignored).
pub fn confidence(data_used: u32, minimum: u32, quality: &[ConfidenceReason]) -> Confidence {
    let mut reasons: Vec<ConfidenceReason> = Vec::new();
    // Below the minimum: low; from the minimum: moderate; from twice it: high.
    let mut level = if data_used >= minimum.saturating_mul(2).max(1) {
        2
    } else {
        reasons.push(ConfidenceReason::FewData);
        u32::from(data_used >= minimum)
    };
    for r in quality {
        if reasons.contains(r) || *r == ConfidenceReason::FewData {
            continue;
        }
        reasons.push(*r);
        if r.lowers() {
            level = (level as i32 - 1).max(0) as u32;
        }
    }
    Confidence {
        level: match level {
            0 => ConfidenceLevel::Low,
            1 => ConfidenceLevel::Moderate,
            _ => ConfidenceLevel::High,
        },
        reasons,
        data_used,
        minimum,
        version: CONFIDENCE_VERSION,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn below_the_minimum_is_low() {
        let c = confidence(1, 2, &[]);
        assert_eq!(c.level, ConfidenceLevel::Low);
        assert_eq!(c.reasons, vec![ConfidenceReason::FewData]);
    }
    use ConfidenceReason::*;

    #[test]
    fn few_and_estimated_is_low() {
        let c = confidence(4, 3, &[EstimatedValues]);
        assert_eq!(c.level, ConfidenceLevel::Low);
        assert_eq!(c.reasons, vec![FewData, EstimatedValues]);
    }

    #[test]
    fn abundant_measured_is_high() {
        let c = confidence(6, 3, &[]);
        assert_eq!(c.level, ConfidenceLevel::High);
        assert!(c.reasons.is_empty());
    }

    #[test]
    fn each_quality_reason_lowers_one_level_down_to_low() {
        assert_eq!(
            confidence(6, 3, &[MissingRir]).level,
            ConfidenceLevel::Moderate
        );
        assert_eq!(
            confidence(6, 3, &[MissingRir, NoReliability]).level,
            ConfidenceLevel::Low
        );
        assert_eq!(
            confidence(6, 3, &[MissingRir, NoReliability, ConditionsDiffer]).level,
            ConfidenceLevel::Low
        );
    }

    #[test]
    fn planned_reference_informs_without_lowering() {
        let c = confidence(4, 2, &[PlannedReference]);
        assert_eq!(c.level, ConfidenceLevel::High);
        assert_eq!(c.reasons, vec![PlannedReference]);
    }

    #[test]
    fn duplicates_count_once() {
        let c = confidence(6, 3, &[EstimatedValues, EstimatedValues]);
        assert_eq!(c.level, ConfidenceLevel::Moderate);
        assert_eq!(c.reasons.len(), 1);
    }
}
