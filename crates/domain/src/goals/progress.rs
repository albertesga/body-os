//! Level, next milestone and progress of a goal, and what an attempt does to its
//! stage. Pure functions over stored data; nothing here is a score.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::goal::{check_reps, Criterion, GoalMilestone, GoalStage};
use super::{CriterionKind, GoalKind};
use crate::assessment::{Direction, Range};
use crate::dashboard::targets::NEAR_TARGET_PCT;
use crate::dashboard::TargetState;
use crate::ValidationError;

/// Progress of a skill goal: stages reached over stages of the current progression.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SkillProgress {
    pub reached: u32,
    pub total: u32,
    /// Highest reached stage (current level).
    pub level_position: Option<u32>,
    pub level_name: Option<String>,
    /// First stage not reached yet (next milestone).
    pub next_stage_id: Option<u32>,
    pub next_name: Option<String>,
    pub progress_pct: u32,
}

pub fn skill_progress(stages: &[GoalStage]) -> SkillProgress {
    let mut sorted: Vec<&GoalStage> = stages.iter().collect();
    sorted.sort_by_key(|s| s.position);
    let reached: Vec<&&GoalStage> = sorted.iter().filter(|s| s.reached_at.is_some()).collect();
    let level = reached.iter().max_by_key(|s| s.position);
    let next = sorted.iter().find(|s| s.reached_at.is_none());
    let total = sorted.len() as u32;
    let n = reached.len() as u32;
    SkillProgress {
        reached: n,
        total,
        level_position: level.map(|s| s.position),
        level_name: level.map(|s| s.name.clone()),
        next_stage_id: next.map(|s| s.id),
        next_name: next.map(|s| s.name.clone()),
        progress_pct: if total == 0 {
            0
        } else {
            (f64::from(n) / f64::from(total) * 100.0).round() as u32
        },
    }
}

/// Whether `v` is at least as good as `goal` in direction `dir`.
pub fn reaches(v: f64, goal: f64, dir: Direction) -> bool {
    match dir {
        Direction::LowerBetter => v <= goal,
        _ => v >= goal,
    }
}

/// Fraction of the way from `start` to `target` (0–100, whole percent) and state, as in
/// `performance-targets` ("near" ≥80 %, a product threshold).
pub fn numeric_progress(
    start: f64,
    target: f64,
    current: Option<f64>,
    dir: Direction,
) -> (Option<u32>, TargetState) {
    let Some(cur) = current else {
        return (None, TargetState::NoCurrent);
    };
    if reaches(cur, target, dir) {
        return (Some(100), TargetState::Reached);
    }
    let span = target - start;
    if span == 0.0 {
        return (Some(0), TargetState::InProgress);
    }
    let raw = (cur - start) / span * 100.0;
    let pct = raw.round().clamp(0.0, 100.0) as u32;
    let state = if raw < 0.0 {
        TargetState::BelowBaseline
    } else if pct >= NEAR_TARGET_PCT {
        TargetState::Near
    } else {
        TargetState::InProgress
    };
    (Some(pct), state)
}

/// A numeric milestone with the instant it was first reached, if ever. Once reached it
/// stays reached even if later values are worse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MilestoneStatus {
    pub milestone: GoalMilestone,
    pub reached_at: Option<String>,
}

/// `points`: (instant, value) of the goal's series, any order.
pub fn milestone_statuses(
    milestones: &[GoalMilestone],
    points: &[(String, f64)],
    dir: Direction,
) -> Vec<MilestoneStatus> {
    let mut pts: Vec<&(String, f64)> = points.iter().collect();
    pts.sort_by(|a, b| a.0.cmp(&b.0));
    milestones
        .iter()
        .map(|m| MilestoneStatus {
            milestone: m.clone(),
            reached_at: pts
                .iter()
                .find(|(_, v)| reaches(*v, m.value_si, dir))
                .map(|(at, _)| at.clone()),
        })
        .collect()
}

/// What an attempt does to its stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AttemptOutcome {
    /// The stage becomes reached with the attempt's instant.
    pub reaches_stage: bool,
    /// Logged as achieved but below the criterion: achieved and required values.
    pub unmet: Option<UnmetCriterion>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UnmetCriterion {
    pub kind: CriterionKind,
    pub achieved: Option<f64>,
    pub required: f64,
}

pub fn evaluate_attempt(
    criterion: Option<&Criterion>,
    success: bool,
    duration_s: Option<f64>,
    value: Option<f64>,
) -> AttemptOutcome {
    if !success {
        return AttemptOutcome {
            reaches_stage: false,
            unmet: None,
        };
    }
    match criterion {
        None => AttemptOutcome {
            reaches_stage: true,
            unmet: None,
        },
        Some(c) if c.is_met(duration_s, value) => AttemptOutcome {
            reaches_stage: true,
            unmet: None,
        },
        Some(c) => AttemptOutcome {
            reaches_stage: false,
            unmet: Some(UnmetCriterion {
                kind: c.kind,
                achieved: c.achieved(duration_s, value),
                required: c.value,
            }),
        },
    }
}

/// Goal-dependent checks of an attempt's value. Skill: repetitions (whole, 0–1000).
/// Free and performance: the unit's plausible range.
pub fn check_attempt_value(
    kind: GoalKind,
    value: Option<f64>,
    unit_range: Option<Range>,
) -> Result<(), ValidationError> {
    let Some(v) = value else {
        return Ok(());
    };
    match kind {
        GoalKind::Skill => check_reps(v),
        GoalKind::Free | GoalKind::Performance => match unit_range {
            Some(r) if v >= r.min && v <= r.max => Ok(()),
            _ => Err(ValidationError::new(
                "value",
                "El valor está fuera del rango plausible de la unidad.",
            )),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(id: u32, pos: u32, name: &str, reached: bool) -> GoalStage {
        GoalStage {
            id,
            position: pos,
            name: name.into(),
            criterion: None,
            reached_at: reached.then(|| "2026-12-01T10:00:00Z".into()),
        }
    }

    #[test]
    fn level_and_next_milestone() {
        let names = [
            "Support hold",
            "Tuck L-sit",
            "One-leg L-sit",
            "Full L-sit",
            "L-sit de 10 segundos",
            "L-sit de 20 segundos",
        ];
        let stages: Vec<GoalStage> = names
            .iter()
            .enumerate()
            .map(|(i, n)| st(i as u32 + 10, i as u32 + 1, n, i < 3))
            .collect();
        let p = skill_progress(&stages);
        assert_eq!(p.level_position, Some(3));
        assert_eq!(p.level_name.as_deref(), Some("One-leg L-sit"));
        assert_eq!(p.next_name.as_deref(), Some("Full L-sit"));
        assert_eq!((p.reached, p.total, p.progress_pct), (3, 6, 50));
    }

    #[test]
    fn two_of_six_is_33_and_any_order() {
        let stages: Vec<GoalStage> = (1..=6).map(|i| st(i, i, "x", i == 1 || i == 4)).collect();
        let p = skill_progress(&stages);
        assert_eq!(p.progress_pct, 33);
        assert_eq!(p.level_position, Some(4));
        assert_eq!(p.next_stage_id, Some(2));
    }

    #[test]
    fn free_progress_lower_is_better() {
        assert_eq!(
            numeric_progress(1800.0, 1500.0, Some(1650.0), Direction::LowerBetter),
            (Some(50), TargetState::InProgress)
        );
        assert_eq!(
            numeric_progress(60.0, 180.0, Some(60.0), Direction::HigherBetter),
            (Some(0), TargetState::InProgress)
        );
        assert_eq!(
            numeric_progress(60.0, 180.0, Some(40.0), Direction::HigherBetter),
            (Some(0), TargetState::BelowBaseline)
        );
        assert_eq!(
            numeric_progress(60.0, 180.0, Some(200.0), Direction::HigherBetter).1,
            TargetState::Reached
        );
    }

    #[test]
    fn milestones_stay_reached() {
        let ms: Vec<GoalMilestone> = [3.0, 5.0, 8.0]
            .iter()
            .enumerate()
            .map(|(i, v)| GoalMilestone {
                id: i as u32,
                value_si: *v,
            })
            .collect();
        let pts = vec![
            ("2026-12-02T10:00:00Z".to_string(), 4.0),
            ("2026-12-05T10:00:00Z".to_string(), 5.0),
            ("2026-12-08T10:00:00Z".to_string(), 2.0),
        ];
        let s = milestone_statuses(&ms, &pts, Direction::HigherBetter);
        assert_eq!(s[0].reached_at.as_deref(), Some("2026-12-02T10:00:00Z"));
        assert_eq!(s[1].reached_at.as_deref(), Some("2026-12-05T10:00:00Z"));
        assert_eq!(s[2].reached_at, None);
    }

    #[test]
    fn attempt_against_criterion() {
        let c = Criterion {
            kind: CriterionKind::Seconds,
            value: 10.0,
        };
        assert!(evaluate_attempt(Some(&c), true, Some(11.0), None).reaches_stage);
        let o = evaluate_attempt(Some(&c), true, Some(7.0), None);
        assert!(!o.reaches_stage);
        assert_eq!(
            o.unmet,
            Some(UnmetCriterion {
                kind: CriterionKind::Seconds,
                achieved: Some(7.0),
                required: 10.0
            })
        );
        assert!(evaluate_attempt(None, true, None, None).reaches_stage);
        assert!(!evaluate_attempt(None, false, None, None).reaches_stage);
    }

    #[test]
    fn attempt_value_ranges() {
        assert!(check_attempt_value(GoalKind::Skill, Some(5.0), None).is_ok());
        assert!(check_attempt_value(GoalKind::Skill, Some(5.5), None).is_err());
        let r = Range {
            min: 1.0,
            max: 900.0,
        };
        assert!(check_attempt_value(GoalKind::Performance, Some(50.0), Some(r)).is_ok());
        assert!(check_attempt_value(GoalKind::Performance, Some(950.0), Some(r)).is_err());
        assert!(check_attempt_value(GoalKind::Free, None, None).is_ok());
    }
}
