//! Configurable thresholds of the rules, with their default, range and origin.
//!
//! Origins: `stagnation_min_sessions` = 3 comes from the stagnation heuristic of the
//! performance-analytics and training-programming skills ("sin mejora de e1RM o
//! reps en 3 sesiones"); every other value is a product criterion without a source
//! and the UI says so.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{ParamOrigin, ParamUnit, RuleId, RuleParam};
use crate::ValidationError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RecommendationSettings {
    pub stagnation_weeks: u32,
    pub stagnation_min_sessions: u32,
    pub volume_weeks: u32,
    pub recovery_declines: u32,
    pub recovery_min_series: u32,
    pub recovery_window_days: u32,
    pub asymmetry_pct: u32,
    pub goal_stall_weeks: u32,
    pub power_declines: u32,
    pub power_window_days: u32,
    pub ignore_days: u32,
}

impl Default for RecommendationSettings {
    fn default() -> Self {
        RecommendationSettings {
            stagnation_weeks: 3,
            stagnation_min_sessions: 3,
            volume_weeks: 2,
            recovery_declines: 2,
            recovery_min_series: 2,
            recovery_window_days: 28,
            asymmetry_pct: 10,
            goal_stall_weeks: 4,
            power_declines: 2,
            power_window_days: 60,
            ignore_days: 14,
        }
    }
}

/// What the UI needs to edit one threshold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ParamSpec {
    pub id: String,
    /// None for `ignore_days`, which belongs to the decisions, not to a rule.
    pub rule: Option<RuleId>,
    pub default: u32,
    pub min: u32,
    pub max: u32,
    pub unit: ParamUnit,
    pub origin: ParamOrigin,
}

type Row = (
    &'static str,
    Option<RuleId>,
    u32,
    u32,
    ParamUnit,
    ParamOrigin,
);

const SPECS: &[Row] = &[
    (
        "stagnation_weeks",
        Some(RuleId::ExerciseStagnation),
        2,
        12,
        ParamUnit::Weeks,
        ParamOrigin::Product,
    ),
    (
        "stagnation_min_sessions",
        Some(RuleId::ExerciseStagnation),
        2,
        10,
        ParamUnit::Sessions,
        ParamOrigin::SkillHeuristic,
    ),
    (
        "volume_weeks",
        Some(RuleId::VolumeDeficit),
        1,
        8,
        ParamUnit::Weeks,
        ParamOrigin::Product,
    ),
    (
        "recovery_declines",
        Some(RuleId::RecoveryDecline),
        2,
        5,
        ParamUnit::Count,
        ParamOrigin::Product,
    ),
    (
        "recovery_min_series",
        Some(RuleId::RecoveryDecline),
        1,
        5,
        ParamUnit::Count,
        ParamOrigin::Product,
    ),
    (
        "recovery_window_days",
        Some(RuleId::RecoveryDecline),
        7,
        90,
        ParamUnit::Days,
        ParamOrigin::Product,
    ),
    (
        "asymmetry_pct",
        Some(RuleId::SideDifference),
        5,
        50,
        ParamUnit::Percent,
        ParamOrigin::Product,
    ),
    (
        "goal_stall_weeks",
        Some(RuleId::GoalStalled),
        2,
        26,
        ParamUnit::Weeks,
        ParamOrigin::Product,
    ),
    (
        "power_declines",
        Some(RuleId::PowerDecline),
        2,
        5,
        ParamUnit::Count,
        ParamOrigin::Product,
    ),
    (
        "power_window_days",
        Some(RuleId::PowerDecline),
        14,
        180,
        ParamUnit::Days,
        ParamOrigin::Product,
    ),
    (
        "ignore_days",
        None,
        1,
        90,
        ParamUnit::Days,
        ParamOrigin::Product,
    ),
];

impl RecommendationSettings {
    pub fn value(&self, id: &str) -> Option<u32> {
        Some(match id {
            "stagnation_weeks" => self.stagnation_weeks,
            "stagnation_min_sessions" => self.stagnation_min_sessions,
            "volume_weeks" => self.volume_weeks,
            "recovery_declines" => self.recovery_declines,
            "recovery_min_series" => self.recovery_min_series,
            "recovery_window_days" => self.recovery_window_days,
            "asymmetry_pct" => self.asymmetry_pct,
            "goal_stall_weeks" => self.goal_stall_weeks,
            "power_declines" => self.power_declines,
            "power_window_days" => self.power_window_days,
            "ignore_days" => self.ignore_days,
            _ => return None,
        })
    }

    pub fn specs() -> Vec<ParamSpec> {
        let d = Self::default();
        SPECS
            .iter()
            .map(|(id, rule, min, max, unit, origin)| ParamSpec {
                id: id.to_string(),
                rule: *rule,
                default: d.value(id).unwrap_or(*min),
                min: *min,
                max: *max,
                unit: *unit,
                origin: *origin,
            })
            .collect()
    }

    /// Every value inside its range, or a validation error naming the field.
    pub fn validate(self) -> Result<Self, ValidationError> {
        for (id, _, min, max, _, _) in SPECS {
            let v = self.value(id).unwrap_or(0);
            if v < *min || v > *max {
                return Err(ValidationError::new(
                    *id,
                    format!("Valor fuera de rango ({min}–{max})."),
                ));
            }
        }
        Ok(self)
    }

    /// Thresholds a rule used, with their origin, for the recommendation card.
    /// A value the user changed from its default is labelled as theirs, not as the
    /// default's origin.
    pub fn params_of(&self, rule: RuleId) -> Vec<RuleParam> {
        let defaults = Self::default();
        SPECS
            .iter()
            .filter(|row| row.1 == Some(rule))
            .map(|(id, _, _, _, unit, origin)| {
                let value = self.value(id).unwrap_or(0);
                RuleParam {
                    id: id.to_string(),
                    value,
                    unit: *unit,
                    origin: if Some(value) == defaults.value(id) {
                        *origin
                    } else {
                        ParamOrigin::User
                    },
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_value_is_labelled_as_the_users() {
        let s = RecommendationSettings {
            stagnation_min_sessions: 4,
            ..Default::default()
        };
        let p = s.params_of(RuleId::ExerciseStagnation);
        assert_eq!(p[0].origin, ParamOrigin::Product);
        assert_eq!(p[1].origin, ParamOrigin::User);
    }

    #[test]
    fn defaults_are_valid_and_inside_their_ranges() {
        let d = RecommendationSettings::default();
        assert_eq!(d.validate(), Ok(d));
        for s in RecommendationSettings::specs() {
            assert!(s.min <= s.default && s.default <= s.max, "{}", s.id);
        }
        assert_eq!(RecommendationSettings::specs().len(), 11);
    }

    #[test]
    fn out_of_range_is_rejected_with_the_field() {
        let s = RecommendationSettings {
            stagnation_weeks: 1,
            ..Default::default()
        };
        let e = s.validate().unwrap_err();
        assert_eq!(e.field, "stagnation_weeks");
        let s = RecommendationSettings {
            asymmetry_pct: 51,
            ..Default::default()
        };
        assert_eq!(s.validate().unwrap_err().field, "asymmetry_pct");
    }

    #[test]
    fn only_the_session_minimum_is_a_skill_heuristic() {
        let p = RecommendationSettings::default().params_of(RuleId::ExerciseStagnation);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].origin, ParamOrigin::Product);
        assert_eq!(p[1].origin, ParamOrigin::SkillHeuristic);
        let others = RecommendationSettings::specs()
            .into_iter()
            .filter(|s| s.id != "stagnation_min_sessions");
        for s in others {
            assert_eq!(s.origin, ParamOrigin::Product, "{}", s.id);
        }
    }
}
