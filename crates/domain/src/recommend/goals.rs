//! `goal-stalled`: an active goal created at least `goal_stall_weeks` weeks ago with no
//! progress in those weeks (no stage or milestone reached, no better value). Paused,
//! completed and abandoned goals are left alone.
//!
//! Next step (product criterion): the next pending stage or milestone; with a numeric
//! criterion and a best value short of it, an intermediate step halfway, rounded
//! towards the goal to 1 s or 1 repetition (or to the display step for other units).
//! The user decides whether to add it as a stage: nothing is changed here.

use super::confidence::confidence;
use super::{
    ActionCode, ActionOption, Destination, Evidence, GoalEvidence, NextStep, NextStepKind, RuleId,
    RuleRecommendation, RuleRef, StageInfo, Subject, SubjectKind, RULE_VERSION,
};
use crate::assessment::{Direction, DisplayUnit, Side};
use crate::civil_date::CivilDate;
use crate::goals::{Criterion, GoalKind};
use crate::recommend::settings::RecommendationSettings;

/// Entries in the window for full confidence: twice this number (product criterion).
pub const CONFIDENCE_MINIMUM: u32 = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct StageIn {
    pub position: u32,
    pub name: String,
    pub criterion: Option<Criterion>,
    pub reached_on: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttemptIn {
    pub on: String,
    pub stage_position: Option<u32>,
    pub duration_s: Option<f64>,
    pub value: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GoalIn {
    pub goal_id: u32,
    pub title: String,
    pub kind: GoalKind,
    pub active: bool,
    pub created_on: String,
    pub stages: Vec<StageIn>,
    /// Milestones (SI) with the local date first reached.
    pub milestones: Vec<(f64, Option<String>)>,
    pub attempts: Vec<AttemptIn>,
    /// Values that count for progress (free: attempts; performance: results), oldest first.
    pub series: Vec<(String, f64)>,
    pub unit: Option<DisplayUnit>,
    pub step_si: Option<f64>,
    pub direction: Direction,
    pub start_si: Option<f64>,
    pub current_si: Option<f64>,
    pub target_si: Option<f64>,
}

fn better(a: f64, b: f64, d: Direction) -> bool {
    match d {
        Direction::LowerBetter => a < b,
        _ => a > b,
    }
}

fn best(vals: impl Iterator<Item = f64>, d: Direction) -> Option<f64> {
    vals.reduce(|a, b| if better(b, a, d) { b } else { a })
}

/// Halfway from `from` to `to`, rounded towards `to` on `step`; None when it does
/// not fall strictly between them.
pub fn halfway(from: f64, to: f64, step: f64) -> Option<f64> {
    if step <= 0.0 {
        return None;
    }
    let mid = (from + to) / 2.0 / step;
    let r = if to > from { mid.ceil() } else { mid.floor() } * step;
    let r = (r * 1e6).round() / 1e6;
    let between = if to > from {
        r > from && r < to
    } else {
        r < from && r > to
    };
    between.then_some(r)
}

fn unit_step(unit: Option<DisplayUnit>, step: Option<f64>) -> f64 {
    match unit {
        Some(DisplayUnit::S) | Some(DisplayUnit::Reps) => 1.0,
        _ => step.unwrap_or(1.0),
    }
}

/// Last local date with progress, ever.
fn last_progress(g: &GoalIn) -> Option<String> {
    let mut dates: Vec<String> = g
        .stages
        .iter()
        .filter_map(|s| s.reached_on.clone())
        .chain(g.milestones.iter().filter_map(|m| m.1.clone()))
        .collect();
    let mut best_so_far = g.start_si;
    for (on, v) in &g.series {
        if best_so_far.is_none_or(|b| better(*v, b, g.direction)) {
            if best_so_far.is_some() {
                dates.push(on.clone());
            }
            best_so_far = Some(*v);
        }
    }
    dates.into_iter().max()
}

fn next_step(g: &GoalIn, best_value: Option<f64>) -> Option<NextStep> {
    match g.kind {
        GoalKind::Skill => {
            let mut st: Vec<&StageIn> = g.stages.iter().collect();
            st.sort_by_key(|s| s.position);
            let next = st.into_iter().find(|s| s.reached_on.is_none())?;
            let inter = next.criterion.and_then(|c| {
                Some(NextStep {
                    kind: NextStepKind::Intermediate,
                    stage_name: Some(next.name.clone()),
                    value: Some(halfway(best_value?, c.value, 1.0)?),
                    criterion_kind: Some(c.kind),
                })
            });
            inter.or(Some(NextStep {
                kind: NextStepKind::NextStage,
                stage_name: Some(next.name.clone()),
                value: next.criterion.map(|c| c.value),
                criterion_kind: next.criterion.map(|c| c.kind),
            }))
        }
        GoalKind::Free | GoalKind::Performance => {
            let current = g.current_si.or(g.start_si)?;
            if g.kind == GoalKind::Free {
                let mut pending: Vec<f64> = g
                    .milestones
                    .iter()
                    .filter(|m| m.1.is_none() && better(m.0, current, g.direction))
                    .map(|m| m.0)
                    .collect();
                pending.sort_by(|a, b| match g.direction {
                    Direction::LowerBetter => b.total_cmp(a),
                    _ => a.total_cmp(b),
                });
                if let Some(m) = pending.first() {
                    return Some(NextStep {
                        kind: NextStepKind::NextMilestone,
                        stage_name: None,
                        value: Some(*m),
                        criterion_kind: None,
                    });
                }
            }
            let v = halfway(current, g.target_si?, unit_step(g.unit, g.step_si))?;
            Some(NextStep {
                kind: NextStepKind::Intermediate,
                stage_name: None,
                value: Some(v),
                criterion_kind: None,
            })
        }
    }
}

pub fn evaluate(
    g: &GoalIn,
    s: &RecommendationSettings,
    today: CivilDate,
) -> Option<RuleRecommendation> {
    if !g.active {
        return None;
    }
    let weeks = i64::from(s.goal_stall_weeks);
    let created = CivilDate::parse(&g.created_on)?;
    if created > today.add_days(-7 * weeks) {
        return None;
    }
    if g.kind == GoalKind::Skill && g.stages.iter().all(|st| st.reached_on.is_some()) {
        return None;
    }
    let from = today.add_days(-7 * weeks + 1).to_string();
    let last = last_progress(g);
    if last.as_ref().is_some_and(|d| *d >= from) {
        return None;
    }
    let (entries, best_value) = match g.kind {
        GoalKind::Skill => {
            let next = g
                .stages
                .iter()
                .filter(|s| s.reached_on.is_none())
                .min_by_key(|s| s.position);
            let crit = next.and_then(|n| n.criterion);
            let best_on_stage = crit.and_then(|c| {
                best(
                    g.attempts
                        .iter()
                        .filter(|a| a.stage_position == next.map(|n| n.position))
                        .filter_map(|a| c.achieved(a.duration_s, a.value)),
                    Direction::HigherBetter,
                )
            });
            (
                g.attempts.iter().filter(|a| a.on >= from).count() as u32,
                best_on_stage,
            )
        }
        GoalKind::Free | GoalKind::Performance => {
            let inside: Vec<f64> = g
                .series
                .iter()
                .filter(|(on, _)| *on >= from)
                .map(|(_, v)| *v)
                .collect();
            let n = if g.kind == GoalKind::Free {
                g.attempts.iter().filter(|a| a.on >= from).count() as u32
            } else {
                inside.len() as u32
            };
            (n, best(inside.into_iter(), g.direction))
        }
    };
    let next = next_step(g, best_value);
    let goal_id = Some(g.goal_id.to_string());
    let mut options = Vec::new();
    if entries == 0 {
        options.push(ActionOption::to(
            ActionCode::LogAttempts,
            Destination::Goal,
            goal_id.clone(),
        ));
    }
    options.push(ActionOption::to(
        ActionCode::ReviewProgression,
        Destination::Goal,
        goal_id.clone(),
    ));
    if let Some(n) = &next {
        let code = if n.kind == NextStepKind::Intermediate && g.kind == GoalKind::Skill {
            ActionCode::AddIntermediateStage
        } else {
            ActionCode::TryNextStep
        };
        options.push(ActionOption::to(code, Destination::Goal, goal_id));
    }
    let conf = confidence(entries, CONFIDENCE_MINIMUM, &[]);
    let stages = {
        let mut v: Vec<StageInfo> = g
            .stages
            .iter()
            .map(|s| StageInfo {
                position: s.position,
                name: s.name.clone(),
                criterion_kind: s.criterion.map(|c| c.kind),
                criterion_value: s.criterion.map(|c| c.value),
                reached_on: s.reached_on.clone(),
            })
            .collect();
        v.sort_by_key(|s| s.position);
        v
    };
    let last_entry = g
        .attempts
        .iter()
        .map(|a| a.on.as_str())
        .chain(g.series.iter().map(|p| p.0.as_str()))
        .max()
        .unwrap_or("")
        .to_string();
    Some(RuleRecommendation {
        key: format!("{}:{}", RuleId::GoalStalled.as_id(), g.goal_id),
        rule: RuleRef {
            id: RuleId::GoalStalled,
            version: RULE_VERSION,
            params: s.params_of(RuleId::GoalStalled),
        },
        subject: Subject {
            kind: SubjectKind::Goal,
            ref_id: g.goal_id.to_string(),
            side: Side::None,
            name: g.title.clone(),
        },
        evidence: Evidence::GoalStalled(GoalEvidence {
            goal_id: g.goal_id,
            kind: g.kind,
            created_on: g.created_on.clone(),
            window_from: from,
            last_progress_on: last.clone(),
            stages,
            entries_in_window: entries,
            best_value,
            unit: g.unit,
            step_si: g.step_si,
            current_si: g.current_si,
            target_si: g.target_si,
            next_step: next,
        }),
        options,
        confidence: conf,
        question: None,
        evidence_key: format!(
            "n:{}:{}|last:{}|p:{}",
            g.attempts.len(),
            g.series.len(),
            last_entry,
            last.unwrap_or_default()
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::goals::CriterionKind;

    fn today() -> CivilDate {
        CivilDate::parse("2026-12-10").unwrap()
    }

    fn stage(pos: u32, name: &str, secs: Option<f64>, reached: Option<&str>) -> StageIn {
        StageIn {
            position: pos,
            name: name.into(),
            criterion: secs.map(|v| Criterion {
                kind: CriterionKind::Seconds,
                value: v,
            }),
            reached_on: reached.map(String::from),
        }
    }

    fn lsit(attempts: Vec<AttemptIn>, created: &str) -> GoalIn {
        GoalIn {
            goal_id: 7,
            title: "L-sit".into(),
            kind: GoalKind::Skill,
            active: true,
            created_on: created.into(),
            stages: vec![
                stage(1, "Support hold", None, Some("2026-10-01")),
                stage(4, "Full L-sit", None, Some("2026-10-20")),
                stage(5, "L-sit de 10 segundos", Some(10.0), None),
            ],
            milestones: vec![],
            attempts,
            series: vec![],
            unit: None,
            step_si: None,
            direction: Direction::HigherBetter,
            start_si: None,
            current_si: None,
            target_si: None,
        }
    }

    fn att(on: &str, secs: f64) -> AttemptIn {
        AttemptIn {
            on: on.into(),
            stage_position: Some(5),
            duration_s: Some(secs),
            value: None,
        }
    }

    #[test]
    fn stalled_l_sit_proposes_a_9_second_step() {
        let g = lsit(
            vec![
                att("2026-11-15", 6.0),
                att("2026-11-25", 7.0),
                att("2026-12-05", 6.5),
            ],
            "2026-09-20",
        );
        let r = evaluate(&g, &RecommendationSettings::default(), today()).unwrap();
        let Evidence::GoalStalled(e) = &r.evidence else {
            panic!()
        };
        let n = e.next_step.as_ref().unwrap();
        assert_eq!(n.kind, NextStepKind::Intermediate);
        assert_eq!(n.value, Some(9.0));
        assert_eq!(e.best_value, Some(7.0));
        assert_eq!(e.entries_in_window, 3);
        assert!(r
            .options
            .iter()
            .any(|o| o.code == ActionCode::AddIntermediateStage));
    }

    #[test]
    fn recent_goal_is_not_evaluated() {
        let g = lsit(vec![], "2026-11-26");
        assert!(evaluate(&g, &RecommendationSettings::default(), today()).is_none());
    }

    #[test]
    fn without_attempts_it_asks_to_log_them() {
        let g = lsit(vec![], "2026-09-20");
        let r = evaluate(&g, &RecommendationSettings::default(), today()).unwrap();
        let Evidence::GoalStalled(e) = &r.evidence else {
            panic!()
        };
        assert_eq!(e.entries_in_window, 0);
        assert_eq!(r.options[0].code, ActionCode::LogAttempts);
        assert_eq!(e.next_step.as_ref().unwrap().kind, NextStepKind::NextStage);
    }

    #[test]
    fn a_stage_reached_in_the_window_is_progress() {
        let mut g = lsit(vec![], "2026-09-20");
        g.stages[1].reached_on = Some("2026-12-01".into());
        assert!(evaluate(&g, &RecommendationSettings::default(), today()).is_none());
    }

    #[test]
    fn paused_goals_are_left_alone() {
        let mut g = lsit(vec![], "2026-09-20");
        g.active = false;
        assert!(evaluate(&g, &RecommendationSettings::default(), today()).is_none());
    }

    #[test]
    fn free_goal_better_value_in_window_is_progress_and_milestone_comes_first() {
        let mut g = GoalIn {
            goal_id: 3,
            title: "Remo 2 km".into(),
            kind: GoalKind::Free,
            active: true,
            created_on: "2026-09-01".into(),
            stages: vec![],
            milestones: vec![(470.0, None), (450.0, None)],
            attempts: vec![AttemptIn {
                on: "2026-10-01".into(),
                stage_position: None,
                duration_s: None,
                value: Some(480.0),
            }],
            series: vec![("2026-10-01".into(), 480.0)],
            unit: Some(DisplayUnit::S),
            step_si: Some(0.01),
            direction: Direction::LowerBetter,
            start_si: Some(500.0),
            current_si: Some(480.0),
            target_si: Some(440.0),
        };
        let r = evaluate(&g, &RecommendationSettings::default(), today()).unwrap();
        let Evidence::GoalStalled(e) = &r.evidence else {
            panic!()
        };
        let n = e.next_step.as_ref().unwrap();
        assert_eq!(
            (n.kind, n.value),
            (NextStepKind::NextMilestone, Some(470.0))
        );
        g.series.push(("2026-12-01".into(), 475.0));
        assert!(evaluate(&g, &RecommendationSettings::default(), today()).is_none());
    }

    #[test]
    fn halfway_rounds_towards_the_goal() {
        assert_eq!(halfway(7.0, 10.0, 1.0), Some(9.0));
        assert_eq!(halfway(9.0, 10.0, 1.0), None);
        assert_eq!(halfway(480.0, 440.0, 1.0), Some(460.0));
        assert_eq!(halfway(481.0, 440.0, 1.0), Some(460.0));
    }
}
