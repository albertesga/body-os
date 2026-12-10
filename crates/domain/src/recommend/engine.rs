//! Runs every rule over the prepared inputs and orders the result: by rule (prompt
//! order), then confidence (high first), then key. Also says, per rule, whether
//! there were enough data to evaluate it (for an honest empty state).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::goals::GoalIn;
use super::sides::SidePairsInput;
use super::stagnation::ExerciseHistory;
use super::trends::{recent_sessions, SeriesInput, SessionRow};
use super::volume::GroupWeeks;
use super::{Alternative, ConfidenceLevel, RecommendationSettings, RuleId, RuleRecommendation};
use crate::assessment::{Direction, DisplayUnit};
use crate::civil_date::CivilDate;

pub struct EngineInput<'a> {
    pub today: CivilDate,
    pub settings: RecommendationSettings,
    pub exercises: Vec<ExerciseHistory>,
    pub groups: Vec<GroupWeeks>,
    /// Assessment series (one per metric, source, side and method) and training e1RM.
    pub series: Vec<SeriesInput>,
    /// Closed sessions, oldest first.
    pub sessions: Vec<SessionRow>,
    pub side_pairs: Vec<SidePairsInput>,
    pub goals: Vec<GoalIn>,
    /// Alternatives for a muscle group, only asked for groups that trigger.
    pub alternatives: &'a dyn Fn(&str) -> Vec<Alternative>,
}

vocabulary!(
    CoverageStatus {
        Triggered => "triggered",
        NothingDetected => "nothing-detected",
        MissingData => "missing-data",
    }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RuleCoverage {
    pub rule_id: RuleId,
    pub status: CoverageStatus,
}

fn level_rank(l: ConfidenceLevel) -> u8 {
    match l {
        ConfidenceLevel::High => 0,
        ConfidenceLevel::Moderate => 1,
        ConfidenceLevel::Low => 2,
    }
}

/// Whether a series has enough recent points to be judged by a decline rule.
fn judgeable(s: &SeriesInput, declines: u32, from: &str) -> bool {
    s.direction != Direction::Neutral
        && s.points.len() > declines as usize
        && s.points.last().is_some_and(|p| p.on.as_str() >= from)
}

pub fn evaluate(input: &EngineInput) -> (Vec<RuleRecommendation>, Vec<RuleCoverage>) {
    let st = &input.settings;
    let today = input.today;
    let mut out: Vec<RuleRecommendation> = Vec::new();
    let mut evaluable: Vec<(RuleId, bool)> = Vec::new();

    // Stagnation.
    let from_stag = today
        .add_days(-7 * i64::from(st.stagnation_weeks) + 1)
        .to_string();
    evaluable.push((
        RuleId::ExerciseStagnation,
        input.exercises.iter().any(|e| {
            let inside = e.sessions.iter().filter(|(on, _)| *on >= from_stag).count() as u32;
            inside >= st.stagnation_min_sessions && e.sessions.iter().any(|(on, _)| *on < from_stag)
        }),
    ));
    out.extend(
        input
            .exercises
            .iter()
            .filter_map(|e| super::stagnation::evaluate(e, st, today)),
    );

    // Volume.
    evaluable.push((
        RuleId::VolumeDeficit,
        input.groups.iter().any(|g| {
            let n = st.volume_weeks as usize;
            g.weeks.len() >= n
                && g.weeks[g.weeks.len() - n..]
                    .iter()
                    .all(|w| g.target.is_some() || w.planned_direct.is_some_and(|p| p > 0))
        }),
    ));
    for g in &input.groups {
        let alt = || (input.alternatives)(&g.group_id);
        if let Some(r) = super::volume::evaluate(g, st, alt) {
            out.push(r);
        }
    }

    // Recovery.
    let from_rec = today
        .add_days(-i64::from(st.recovery_window_days) + 1)
        .to_string();
    evaluable.push((
        RuleId::RecoveryDecline,
        input
            .series
            .iter()
            .filter(|s| !s.power && judgeable(s, st.recovery_declines, &from_rec))
            .count() as u32
            >= st.recovery_min_series,
    ));
    let sessions = recent_sessions(&input.sessions, today);
    out.extend(super::trends::recovery(&input.series, sessions, st, today));

    // Sides.
    evaluable.push((
        RuleId::SideDifference,
        input
            .side_pairs
            .iter()
            .any(|m| m.unit != DisplayUnit::Level && !m.pairs.is_empty()),
    ));
    out.extend(
        input
            .side_pairs
            .iter()
            .filter_map(|m| super::sides::evaluate(m, st)),
    );

    // Goals.
    let created_before = today.add_days(-7 * i64::from(st.goal_stall_weeks));
    evaluable.push((
        RuleId::GoalStalled,
        input.goals.iter().any(|g| {
            g.active && CivilDate::parse(&g.created_on).is_some_and(|c| c <= created_before)
        }),
    ));
    out.extend(
        input
            .goals
            .iter()
            .filter_map(|g| super::goals::evaluate(g, st, today)),
    );

    // Power.
    let from_pow = today
        .add_days(-i64::from(st.power_window_days) + 1)
        .to_string();
    evaluable.push((
        RuleId::PowerDecline,
        input
            .series
            .iter()
            .any(|s| s.power && judgeable(s, st.power_declines, &from_pow)),
    ));
    out.extend(super::trends::power(&input.series, st, today));

    out.sort_by(|a, b| {
        a.rule
            .id
            .rank()
            .cmp(&b.rule.id.rank())
            .then(level_rank(a.confidence.level).cmp(&level_rank(b.confidence.level)))
            .then(a.key.cmp(&b.key))
    });
    let coverage = evaluable
        .into_iter()
        .map(|(rule, ok)| RuleCoverage {
            rule_id: rule,
            status: if out.iter().any(|r| r.rule.id == rule) {
                CoverageStatus::Triggered
            } else if ok {
                CoverageStatus::NothingDetected
            } else {
                CoverageStatus::MissingData
            },
        })
        .collect();
    (out, coverage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recommend::stagnation::tests::{session, set};

    fn empty<'a>(alt: &'a dyn Fn(&str) -> Vec<Alternative>) -> EngineInput<'a> {
        EngineInput {
            today: CivilDate::parse("2026-12-10").unwrap(),
            settings: RecommendationSettings::default(),
            exercises: vec![],
            groups: vec![],
            series: vec![],
            sessions: vec![],
            side_pairs: vec![],
            goals: vec![],
            alternatives: alt,
        }
    }

    #[test]
    fn new_user_gets_no_recommendations_and_missing_data_everywhere() {
        let alt = |_: &str| vec![];
        let (recs, cov) = evaluate(&empty(&alt));
        assert!(recs.is_empty());
        assert_eq!(cov.len(), 6);
        assert!(cov.iter().all(|c| c.status == CoverageStatus::MissingData));
    }

    #[test]
    fn same_inputs_give_identical_output() {
        let alt = |_: &str| vec![];
        let mut i = empty(&alt);
        i.exercises.push(ExerciseHistory {
            exercise_id: "barbell-bench-press".into(),
            name: "Press de banca".into(),
            external: true,
            increment_kg: 2.5,
            sessions: vec![
                session(1, "2026-11-12", vec![set(70.0, 5, Some(2))]),
                session(2, "2026-11-23", vec![set(70.0, 5, Some(2))]),
                session(3, "2026-11-30", vec![set(70.0, 5, Some(2))]),
                session(4, "2026-12-07", vec![set(67.5, 5, Some(2))]),
            ],
        });
        let a = evaluate(&i);
        let b = evaluate(&i);
        assert_eq!(a, b);
        assert_eq!(a.0.len(), 1);
        let stag =
            a.1.iter()
                .find(|c| c.rule_id == RuleId::ExerciseStagnation)
                .unwrap();
        assert_eq!(stag.status, CoverageStatus::Triggered);
        assert_eq!(
            serde_json::to_string(&a.0).unwrap(),
            serde_json::to_string(&b.0).unwrap()
        );
    }
}
