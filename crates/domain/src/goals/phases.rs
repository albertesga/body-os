//! Phases of a goal and how much is left: per phase (best mark against the stage
//! criterion, or what is left of a numeric stretch) and in total, plus a time estimate
//! from the person's own pace. Pure functions over stored data; nothing is a score.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::goal::{Criterion, GoalAttempt, GoalStage};
use super::plan::PhaseRef;
use super::progress::{reaches, MilestoneStatus};
use crate::assessment::Direction;
use crate::civil_date::CivilDate;

/// Phases reached during the goal needed before estimating (product criterion).
pub const MIN_PHASES_FOR_ESTIMATE: u32 = 2;
/// Days between creation and the last phase reached needed before estimating: phases
/// marked on the same day (filling in the past) say nothing about the pace.
pub const MIN_DAYS_FOR_ESTIMATE: i64 = 7;

vocabulary!(
    PhaseState {
        Reached => "reached",
        Current => "current",
        Pending => "pending",
    }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Phase {
    pub key: PhaseRef,
    /// 1-based.
    pub position: u32,
    pub name: String,
    pub state: PhaseState,
    pub reached_at: Option<String>,
    /// Skill: the stage criterion.
    pub criterion: Option<Criterion>,
    /// Numeric: stretch from → to in the goal's unit (SI). `from` is None when a
    /// performance goal has no starting point.
    pub from_si: Option<f64>,
    pub to_si: Option<f64>,
    /// Skill: best mark of the stage's attempts in the criterion's kind. Numeric: the
    /// goal's current value.
    pub best: Option<f64>,
    /// What is left to the end of the phase (seconds, repetitions or SI), 0 if met.
    pub left: Option<f64>,
    /// Share of the phase done (0–100, whole); None without a mark or a criterion.
    pub pct: Option<u32>,
}

fn pct_of(done: f64, span: f64) -> u32 {
    if span <= 0.0 {
        return 100;
    }
    (done / span * 100.0).round().clamp(0.0, 100.0) as u32
}

/// Skill: one phase per stage (removed stages already left out), by position. The first
/// stage not reached is the current one.
pub fn skill_phases(stages: &[GoalStage], attempts: &[GoalAttempt]) -> Vec<Phase> {
    let mut sorted: Vec<&GoalStage> = stages.iter().collect();
    sorted.sort_by_key(|s| s.position);
    let current = sorted.iter().position(|s| s.reached_at.is_none());
    sorted
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let state = if s.reached_at.is_some() {
                PhaseState::Reached
            } else if Some(i) == current {
                PhaseState::Current
            } else {
                PhaseState::Pending
            };
            let best = s.criterion.and_then(|c| {
                attempts
                    .iter()
                    .filter(|a| a.stage_id == Some(s.id))
                    .filter_map(|a| c.achieved(a.duration_s, a.value_si))
                    .fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.max(v))))
            });
            let open = match (s.criterion, best) {
                (Some(c), Some(b)) => Some(((c.value - b).max(0.0), pct_of(b, c.value))),
                _ => None,
            };
            let reached = state == PhaseState::Reached;
            Phase {
                key: PhaseRef::Stage { stage_id: s.id },
                position: i as u32 + 1,
                name: s.name.clone(),
                state,
                reached_at: s.reached_at.clone(),
                criterion: s.criterion,
                from_si: None,
                to_si: None,
                best,
                left: if reached {
                    s.criterion.map(|_| 0.0)
                } else {
                    open.map(|(l, _)| l)
                },
                pct: if reached {
                    Some(100)
                } else {
                    open.map(|(_, p)| p)
                },
            }
        })
        .collect()
}

/// Numeric (free or performance with a target): stretches start → milestones → target in
/// the goal's direction. A milestone phase is reached when its milestone was; the last
/// one when the target is reached now.
pub fn numeric_phases(
    start: Option<f64>,
    target: f64,
    current: Option<f64>,
    dir: Direction,
    milestones: &[MilestoneStatus],
) -> Vec<Phase> {
    let mut ms: Vec<&MilestoneStatus> = milestones.iter().collect();
    ms.sort_by(|a, b| {
        let (x, y) = (a.milestone.value_si, b.milestone.value_si);
        match dir {
            Direction::LowerBetter => y.total_cmp(&x),
            _ => x.total_cmp(&y),
        }
    });
    let mut ends: Vec<(PhaseRef, f64, Option<String>)> = ms
        .iter()
        .map(|m| {
            (
                PhaseRef::Milestone {
                    milestone_id: m.milestone.id,
                },
                m.milestone.value_si,
                m.reached_at.clone(),
            )
        })
        .collect();
    let target_reached = current.is_some_and(|c| reaches(c, target, dir));
    ends.push((PhaseRef::Final, target, None));
    let mut from = start;
    let mut current_set = false;
    let n = ends.len();
    ends.into_iter()
        .enumerate()
        .map(|(i, (key, to, reached_at))| {
            let reached = if i + 1 == n {
                target_reached
            } else {
                reached_at.is_some()
            };
            let state = if reached {
                PhaseState::Reached
            } else if !current_set {
                current_set = true;
                PhaseState::Current
            } else {
                PhaseState::Pending
            };
            let left = if reached {
                Some(0.0)
            } else {
                current.map(|c| (to - c).abs())
            };
            let pct = if reached {
                Some(100)
            } else {
                match (from, current) {
                    (Some(f), Some(c)) => {
                        let span = (to - f).abs();
                        let done = match dir {
                            Direction::LowerBetter => f - c,
                            _ => c - f,
                        };
                        Some(pct_of(done.max(0.0), span))
                    }
                    _ => None,
                }
            };
            let p = Phase {
                key,
                position: i as u32 + 1,
                name: String::new(),
                state,
                reached_at: if reached { reached_at } else { None },
                criterion: None,
                from_si: from,
                to_si: Some(to),
                best: current,
                left,
                pct,
            };
            from = Some(to);
            p
        })
        .collect()
}

vocabulary!(
    EstimateStatus {
        Estimated => "estimated",
        NotEnoughData => "not-enough-data",
        NotApplicable => "not-applicable",
        Done => "done",
    }
);

/// Time left at the person's own pace. Only for skills: numeric values can go back and
/// forth and are not extrapolated.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PaceEstimate {
    pub status: EstimateStatus,
    /// Mean days per phase reached during the goal.
    pub days_per_phase: Option<f64>,
    pub days_left: Option<u32>,
    /// Rounded to whole weeks (at least 1 while phases are left).
    pub weeks_left: Option<u32>,
    /// The estimated date falls after the goal's due date.
    pub after_due: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalRemaining {
    /// 1-based current phase; None when every phase is reached.
    pub current_phase: Option<u32>,
    pub total_phases: u32,
    pub phases_left: u32,
    /// Numeric goals: distance from the current value to the target (SI), 0 if reached.
    pub left_si: Option<f64>,
    pub estimate: PaceEstimate,
}

fn day_of(instant: &str) -> Option<CivilDate> {
    instant.get(..10).and_then(CivilDate::parse)
}

/// `created_at`: the goal's instant. Stages reached at creation (same instant) do not
/// count for the pace.
pub fn skill_estimate(
    phases: &[Phase],
    created_at: &str,
    today: CivilDate,
    due_date: Option<CivilDate>,
) -> PaceEstimate {
    let left = phases
        .iter()
        .filter(|p| p.state != PhaseState::Reached)
        .count() as u32;
    let none = |status| PaceEstimate {
        status,
        days_per_phase: None,
        days_left: None,
        weeks_left: None,
        after_due: false,
    };
    if left == 0 {
        return none(EstimateStatus::Done);
    }
    let during: Vec<&str> = phases
        .iter()
        .filter_map(|p| p.reached_at.as_deref())
        .filter(|at| *at > created_at)
        .collect();
    let (Some(start), Some(last)) = (
        day_of(created_at),
        during.iter().max().and_then(|at| day_of(at)),
    ) else {
        return none(EstimateStatus::NotEnoughData);
    };
    let n = during.len() as u32;
    let span = start.days_until(last);
    if n < MIN_PHASES_FOR_ESTIMATE || span < MIN_DAYS_FOR_ESTIMATE {
        return none(EstimateStatus::NotEnoughData);
    }
    let per = span as f64 / f64::from(n);
    let days = (per * f64::from(left)).ceil().max(0.0) as u32;
    let weeks = ((f64::from(days) / 7.0).round() as u32).max(1);
    PaceEstimate {
        status: EstimateStatus::Estimated,
        days_per_phase: Some(per),
        days_left: Some(days),
        weeks_left: Some(weeks),
        after_due: due_date.is_some_and(|d| today.add_days(i64::from(days)) > d),
    }
}

pub fn remaining(phases: &[Phase], left_si: Option<f64>, estimate: PaceEstimate) -> GoalRemaining {
    GoalRemaining {
        current_phase: phases
            .iter()
            .find(|p| p.state == PhaseState::Current)
            .map(|p| p.position),
        total_phases: phases.len() as u32,
        phases_left: phases
            .iter()
            .filter(|p| p.state != PhaseState::Reached)
            .count() as u32,
        left_si,
        estimate,
    }
}

pub fn not_applicable() -> PaceEstimate {
    PaceEstimate {
        status: EstimateStatus::NotApplicable,
        days_per_phase: None,
        days_left: None,
        weeks_left: None,
        after_due: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::goals::goal::GoalMilestone;
    use crate::goals::CriterionKind;

    fn stage(id: u32, pos: u32, crit: Option<(CriterionKind, f64)>, at: Option<&str>) -> GoalStage {
        GoalStage {
            id,
            position: pos,
            name: format!("Etapa {pos}"),
            criterion: crit.map(|(kind, value)| Criterion { kind, value }),
            reached_at: at.map(str::to_string),
        }
    }

    fn attempt(stage_id: u32, duration: Option<f64>, value: Option<f64>, ok: bool) -> GoalAttempt {
        GoalAttempt {
            id: 1,
            goal_id: 1,
            stage_id: Some(stage_id),
            performed_at: "2026-12-01T10:00:00Z".into(),
            performed_on: "2026-12-01".into(),
            success: ok,
            value_si: value,
            duration_s: duration,
            notes: None,
            practice: false,
            created_at: "2026-12-01T10:00:00Z".into(),
            media: vec![],
        }
    }

    #[test]
    fn hold_below_the_criterion() {
        let stages = [
            stage(1, 1, None, Some("2026-11-01T00:00:00Z")),
            stage(2, 2, Some((CriterionKind::Seconds, 10.0)), None),
            stage(3, 3, Some((CriterionKind::Seconds, 20.0)), None),
        ];
        let attempts = [
            attempt(2, Some(4.0), None, false),
            attempt(2, Some(6.0), None, true),
            attempt(3, Some(30.0), None, true),
        ];
        let p = skill_phases(&stages, &attempts);
        assert_eq!(p[0].state, PhaseState::Reached);
        assert_eq!(p[1].state, PhaseState::Current);
        assert_eq!(p[1].best, Some(6.0));
        assert_eq!(p[1].left, Some(4.0));
        assert_eq!(p[1].pct, Some(60));
        assert_eq!(p[2].state, PhaseState::Pending);
        assert_eq!(p[1].key, PhaseRef::Stage { stage_id: 2 });
    }

    #[test]
    fn no_mark_and_no_criterion() {
        let stages = [
            stage(1, 1, Some((CriterionKind::Reps, 5.0)), None),
            stage(2, 2, None, None),
        ];
        let p = skill_phases(&stages, &[]);
        assert_eq!(p[0].best, None);
        assert_eq!(p[0].left, None);
        assert_eq!(p[0].pct, None);
        assert_eq!(p[1].criterion, None);
        assert_eq!(p[1].left, None);
    }

    fn ms(id: u32, v: f64, at: Option<&str>) -> MilestoneStatus {
        MilestoneStatus {
            milestone: GoalMilestone { id, value_si: v },
            reached_at: at.map(str::to_string),
        }
    }

    #[test]
    fn numeric_stretches() {
        let m = [ms(7, 6.0, None), ms(5, 3.0, Some("2026-12-01T10:00:00Z"))];
        let p = numeric_phases(Some(0.0), 10.0, Some(4.0), Direction::HigherBetter, &m);
        assert_eq!(p.len(), 3);
        assert_eq!((p[0].from_si, p[0].to_si), (Some(0.0), Some(3.0)));
        assert_eq!(p[0].state, PhaseState::Reached);
        assert_eq!((p[1].from_si, p[1].to_si), (Some(3.0), Some(6.0)));
        assert_eq!(p[1].state, PhaseState::Current);
        assert_eq!(p[1].left, Some(2.0));
        assert_eq!(p[1].pct, Some(33));
        assert_eq!(p[2].key, PhaseRef::Final);
        assert_eq!(p[2].state, PhaseState::Pending);
        // Without milestones: one phase.
        let one = numeric_phases(
            Some(1800.0),
            1500.0,
            Some(1650.0),
            Direction::LowerBetter,
            &[],
        );
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].left, Some(150.0));
        assert_eq!(one[0].pct, Some(50));
    }

    fn phases_reached(created: &str, at: &[&str], total: usize) -> Vec<Phase> {
        let stages: Vec<GoalStage> = (0..total)
            .map(|i| stage(i as u32 + 1, i as u32 + 1, None, at.get(i).copied()))
            .collect();
        let _ = created;
        skill_phases(&stages, &[])
    }

    #[test]
    fn estimate_from_own_pace() {
        let created = "2026-10-12T09:00:00Z";
        let today = CivilDate::parse("2026-12-11").unwrap();
        let p = phases_reached(
            created,
            &["2026-11-01T09:00:00Z", "2026-12-11T08:00:00Z"],
            6,
        );
        let e = skill_estimate(&p, created, today, None);
        assert_eq!(e.status, EstimateStatus::Estimated);
        assert_eq!(e.days_per_phase, Some(30.0));
        assert_eq!(e.days_left, Some(120));
        assert_eq!(e.weeks_left, Some(17));
        assert!(!e.after_due);
        let due = CivilDate::parse("2027-02-01");
        assert!(skill_estimate(&p, created, today, due).after_due);
        let r = remaining(&p, None, e);
        assert_eq!(r.current_phase, Some(3));
        assert_eq!(r.phases_left, 4);
    }

    #[test]
    fn too_few_phases_or_reached_at_creation() {
        let created = "2026-10-12T09:00:00Z";
        let today = CivilDate::parse("2026-12-11").unwrap();
        let one = phases_reached(created, &["2026-11-01T09:00:00Z"], 6);
        assert_eq!(
            skill_estimate(&one, created, today, None).status,
            EstimateStatus::NotEnoughData
        );
        // Two stages marked at creation do not count.
        let initial = phases_reached(created, &[created, created], 6);
        assert_eq!(
            skill_estimate(&initial, created, today, None).status,
            EstimateStatus::NotEnoughData
        );
        // Two phases marked within the first week.
        let quick = phases_reached(
            created,
            &["2026-10-12T10:00:00Z", "2026-10-13T09:00:00Z"],
            6,
        );
        assert_eq!(
            skill_estimate(&quick, created, today, None).status,
            EstimateStatus::NotEnoughData
        );
        let all = phases_reached(
            created,
            &["2026-11-01T09:00:00Z", "2026-11-02T09:00:00Z"],
            2,
        );
        assert_eq!(
            skill_estimate(&all, created, today, None).status,
            EstimateStatus::Done
        );
    }
}
