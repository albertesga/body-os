//! `exercise-stagnation`: an exercise whose best mark in the last weeks does not beat
//! its best earlier mark. Marks come from `workout::progression::mark` (e1RM > load >
//! reps > duration) and only marks of the same kind are compared, at display
//! precision (e1RM floored to the load increment; load then reps at that load).
//!
//! Heuristic of the performance-analytics and training-programming skills: no
//! improvement of e1RM or reps in 3 sessions of the same exercise. The weeks of the
//! window are a product criterion.

use super::confidence::{confidence, ConfidenceReason};
use super::{
    mean1, ActionCode, ActionOption, Destination, Evidence, RuleId, RuleRecommendation, RuleRef,
    StagnationEvidence, StagnationSession, Subject, SubjectKind, RULE_VERSION,
};
use crate::assessment::Side;
use crate::civil_date::CivilDate;
use crate::recommend::settings::RecommendationSettings;
use crate::workout::e1rm::floor_to;
use crate::workout::progress::ExerciseSessionData;
use crate::workout::progression::{mark, Mark, MarkKind};

/// Sessions shown in the evidence.
pub const SHOWN_SESSIONS: usize = 8;

struct Marked<'a> {
    on: &'a String,
    data: &'a ExerciseSessionData,
    mark: Mark,
}

pub struct ExerciseHistory {
    pub exercise_id: String,
    pub name: String,
    pub external: bool,
    pub increment_kg: f64,
    /// Closed sessions, oldest first, with their local date `YYYY-MM-DD`.
    pub sessions: Vec<(String, ExerciseSessionData)>,
}

/// Comparable value of a mark at display precision.
fn key(m: &Mark, increment: f64) -> (f64, u32) {
    match m.kind {
        MarkKind::E1rm => (floor_to(m.value, increment), 0),
        MarkKind::Load => (m.value, m.reps.unwrap_or(0)),
        MarkKind::Reps | MarkKind::Duration => (m.value, 0),
    }
}

fn greater(a: (f64, u32), b: (f64, u32)) -> bool {
    a.0 > b.0 || (a.0 == b.0 && a.1 > b.1)
}

pub fn evaluate(
    h: &ExerciseHistory,
    s: &RecommendationSettings,
    today: CivilDate,
) -> Option<RuleRecommendation> {
    let window_from = today.add_days(-7 * i64::from(s.stagnation_weeks) + 1);
    let from = window_from.to_string();
    let today_s = today.to_string();
    // Sessions with a mark of the kind of the latest one, oldest first.
    let all: Vec<Marked> = h
        .sessions
        .iter()
        .filter(|(on, _)| *on <= today_s)
        .filter_map(|(on, d)| {
            Some(Marked {
                on,
                data: d,
                mark: mark(&d.sets, h.external)?,
            })
        })
        .collect();
    let kind = all.last()?.mark.kind;
    let same: Vec<&Marked> = all.iter().filter(|m| m.mark.kind == kind).collect();
    let window: Vec<&Marked> = same.iter().copied().filter(|m| *m.on >= from).collect();
    // The comparison only reaches back twice the window (criterio de producto): an old
    // best before a break or a deload is not "stagnation".
    let prior_from = window_from
        .add_days(-14 * i64::from(s.stagnation_weeks))
        .to_string();
    let before: Vec<&Marked> = same
        .iter()
        .copied()
        .filter(|m| *m.on < from && *m.on >= prior_from)
        .collect();
    if (window.len() as u32) < s.stagnation_min_sessions || before.is_empty() {
        return None;
    }
    let best = |v: &[&Marked]| -> Option<((f64, u32), Option<u32>)> {
        v.iter()
            .map(|m| (key(&m.mark, h.increment_kg), m.mark.reps))
            .reduce(|a, b| if greater(b.0, a.0) { b } else { a })
    };
    let (bw, bw_reps) = best(&window)?;
    let (bb, bb_reps) = best(&before)?;
    if greater(bw, bb) {
        return None;
    }

    let shown: Vec<&Marked> = same
        .iter()
        .copied()
        .filter(|m| *m.on >= prior_from)
        .collect();
    let sessions: Vec<StagnationSession> = shown
        .iter()
        .skip(shown.len().saturating_sub(SHOWN_SESSIONS))
        .map(|m| {
            let work: Vec<_> = m.data.sets.iter().filter(|x| !x.is_warmup).collect();
            let rirs: Vec<u32> = work.iter().filter_map(|x| x.rir).collect();
            let best_load = work
                .iter()
                .filter_map(|x| Some((x.load_kg.filter(|l| *l > 0.0)?, x.reps.unwrap_or(0))))
                .max_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            StagnationSession {
                session_id: m.data.session_id,
                on: m.on.clone(),
                in_window: *m.on >= from,
                mark_value: key(&m.mark, h.increment_kg).0,
                mark_reps: m.mark.reps,
                without_rir: m.mark.without_rir,
                best_load_kg: best_load.map(|b| b.0),
                best_load_reps: best_load.map(|b| b.1),
                avg_rir: mean1(rirs.iter().sum(), rirs.len() as u32),
                working_sets: work.len() as u32,
                sets_with_rir: rirs.len() as u32,
            }
        })
        .collect();

    // Quality over the sessions the decision used: the window and the earlier best.
    let used: Vec<&Marked> = window
        .iter()
        .copied()
        .chain(
            before
                .iter()
                .copied()
                .filter(|m| key(&m.mark, h.increment_kg) == bb)
                .take(1),
        )
        .collect();
    let mut quality = Vec::new();
    if used.iter().any(|m| m.mark.without_rir) {
        quality.push(ConfidenceReason::EstimatedValues);
    }
    let (sets, with_rir) = used.iter().fold((0, 0), |(a, b), m| {
        let w: Vec<_> = m.data.sets.iter().filter(|x| !x.is_warmup).collect();
        (
            a + w.len(),
            b + w.iter().filter(|x| x.rir.is_some()).count(),
        )
    });
    if with_rir * 2 < sets {
        quality.push(ConfidenceReason::MissingRir);
    }
    let conf = confidence(window.len() as u32 + 1, s.stagnation_min_sessions, &quality);

    let ids: Vec<String> = window
        .iter()
        .map(|m| m.data.session_id.to_string())
        .collect();
    let id = Some(h.exercise_id.clone());
    Some(RuleRecommendation {
        key: format!("{}:{}", RuleId::ExerciseStagnation.as_id(), h.exercise_id),
        rule: RuleRef {
            id: RuleId::ExerciseStagnation,
            version: RULE_VERSION,
            params: s.params_of(RuleId::ExerciseStagnation),
        },
        subject: Subject {
            kind: SubjectKind::Exercise,
            ref_id: h.exercise_id.clone(),
            side: Side::None,
            name: h.name.clone(),
        },
        evidence: Evidence::ExerciseStagnation(StagnationEvidence {
            exercise_id: h.exercise_id.clone(),
            mark_kind: kind,
            window_from: from,
            increment_kg: h.increment_kg,
            sessions_in_window: window.len() as u32,
            sessions_before: before.len() as u32,
            best_before: bb.0,
            best_before_reps: bb_reps,
            best_in_window: bw.0,
            best_in_window_reps: bw_reps,
            sessions,
        }),
        options: vec![
            ActionOption::to(ActionCode::ReviewLoad, Destination::History, id.clone()),
            ActionOption::text(ActionCode::ReviewReps),
            ActionOption::to(ActionCode::ReviewTechnique, Destination::Library, id),
            ActionOption::text(ActionCode::ReviewRecovery),
            ActionOption::to(ActionCode::ReviewVolume, Destination::Plan, None),
        ],
        confidence: conf,
        question: None,
        evidence_key: format!("w:{}|b:{}", ids.join(","), bb.0),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::recommend::ConfidenceLevel;
    use crate::workout::SetValues;

    pub(crate) fn set(load: f64, reps: u32, rir: Option<u32>) -> SetValues {
        SetValues {
            load_kg: Some(load),
            reps: Some(reps),
            rir,
            ..Default::default()
        }
    }

    pub(crate) fn session(
        id: u32,
        on: &str,
        sets: Vec<SetValues>,
    ) -> (String, ExerciseSessionData) {
        (
            on.to_string(),
            ExerciseSessionData {
                session_id: id,
                started_at: format!("{on}T10:00:00Z"),
                sets,
            },
        )
    }

    /// Bench press sessions whose e1RM (Epley with RIR) gives the wanted value.
    fn history(sessions: Vec<(String, ExerciseSessionData)>) -> ExerciseHistory {
        ExerciseHistory {
            exercise_id: "barbell-bench-press".into(),
            name: "Press de banca".into(),
            external: true,
            increment_kg: 2.5,
            sessions,
        }
    }

    fn today() -> CivilDate {
        CivilDate::parse("2026-12-10").unwrap()
    }

    #[test]
    fn stalled_bench_press_is_detected_with_history_and_five_suggestions() {
        // Same sets → same e1RM; the last one is a bit lower.
        let h = history(vec![
            session(1, "2026-11-12", vec![set(70.0, 5, Some(2))]),
            session(2, "2026-11-23", vec![set(70.0, 5, Some(2))]),
            session(3, "2026-11-30", vec![set(70.0, 5, Some(2))]),
            session(4, "2026-12-07", vec![set(67.5, 5, Some(2))]),
        ]);
        let r = evaluate(&h, &RecommendationSettings::default(), today()).unwrap();
        let Evidence::ExerciseStagnation(e) = &r.evidence else {
            panic!()
        };
        assert_eq!(e.sessions_in_window, 3);
        assert_eq!(e.sessions.len(), 4);
        assert!(!e.sessions[0].in_window && e.sessions[3].in_window);
        assert_eq!(e.best_in_window, e.best_before);
        assert_eq!(r.options.len(), 5);
        assert_eq!(r.key, "exercise-stagnation:barbell-bench-press");
        assert_eq!(r.evidence_key, format!("w:2,3,4|b:{}", e.best_before));
        assert_eq!(r.rule.params.len(), 2);
        // 3 in the window + the earlier best = 4 data for a minimum of 3.
        assert_eq!(r.confidence.level, ConfidenceLevel::Moderate);
    }

    #[test]
    fn improvement_in_the_window_clears_it() {
        let h = history(vec![
            session(1, "2026-11-12", vec![set(70.0, 5, Some(2))]),
            session(2, "2026-11-23", vec![set(70.0, 5, Some(2))]),
            session(3, "2026-11-30", vec![set(70.0, 5, Some(2))]),
            session(4, "2026-12-07", vec![set(75.0, 5, Some(2))]),
        ]);
        assert!(evaluate(&h, &RecommendationSettings::default(), today()).is_none());
    }

    #[test]
    fn two_sessions_in_the_window_are_not_enough() {
        let h = history(vec![
            session(1, "2026-11-12", vec![set(70.0, 5, Some(2))]),
            session(3, "2026-11-30", vec![set(70.0, 5, Some(2))]),
            session(4, "2026-12-07", vec![set(67.5, 5, Some(2))]),
        ]);
        assert!(evaluate(&h, &RecommendationSettings::default(), today()).is_none());
    }

    #[test]
    fn an_old_best_before_a_break_is_not_compared() {
        // Prior window: 6 weeks before the 3-week window (from 2026-10-09).
        let h = history(vec![
            session(1, "2026-09-01", vec![set(80.0, 5, Some(2))]),
            session(2, "2026-11-23", vec![set(70.0, 5, Some(2))]),
            session(3, "2026-11-30", vec![set(70.0, 5, Some(2))]),
            session(4, "2026-12-07", vec![set(67.5, 5, Some(2))]),
        ]);
        assert!(evaluate(&h, &RecommendationSettings::default(), today()).is_none());
    }

    #[test]
    fn no_earlier_session_means_no_comparison() {
        let h = history(vec![
            session(2, "2026-11-23", vec![set(70.0, 5, Some(2))]),
            session(3, "2026-11-30", vec![set(70.0, 5, Some(2))]),
            session(4, "2026-12-07", vec![set(67.5, 5, Some(2))]),
        ]);
        assert!(evaluate(&h, &RecommendationSettings::default(), today()).is_none());
    }

    #[test]
    fn e1rm_without_rir_lowers_confidence() {
        let h = history(vec![
            session(1, "2026-11-12", vec![set(70.0, 5, Some(2))]),
            session(2, "2026-11-23", vec![set(70.0, 5, None)]),
            session(3, "2026-11-30", vec![set(70.0, 5, Some(2))]),
            session(4, "2026-12-07", vec![set(67.5, 5, Some(2))]),
        ]);
        let r = evaluate(&h, &RecommendationSettings::default(), today()).unwrap();
        assert_eq!(r.confidence.level, ConfidenceLevel::Low);
        assert!(r
            .confidence
            .reasons
            .contains(&ConfidenceReason::EstimatedValues));
    }

    #[test]
    fn many_measured_sessions_give_high_confidence() {
        let mut v = vec![session(1, "2026-11-01", vec![set(70.0, 5, Some(2))])];
        for (i, d) in ["11-20", "11-22", "11-24", "11-27", "12-01", "12-04"]
            .iter()
            .enumerate()
        {
            v.push(session(
                i as u32 + 2,
                &format!("2026-{d}"),
                vec![set(70.0, 5, Some(2))],
            ));
        }
        let r = evaluate(&history(v), &RecommendationSettings::default(), today()).unwrap();
        assert_eq!(r.confidence.level, ConfidenceLevel::High);
        assert!(r.confidence.reasons.is_empty());
    }

    #[test]
    fn bodyweight_reps_are_compared_as_reps() {
        let bw = |id, on: &str, reps| {
            session(
                id,
                on,
                vec![SetValues {
                    reps: Some(reps),
                    rir: Some(1),
                    ..Default::default()
                }],
            )
        };
        let h = ExerciseHistory {
            exercise_id: "pull-up".into(),
            name: "Dominada".into(),
            external: false,
            increment_kg: 2.5,
            sessions: vec![
                bw(1, "2026-11-10", 8),
                bw(2, "2026-11-25", 7),
                bw(3, "2026-12-01", 8),
                bw(4, "2026-12-08", 8),
            ],
        };
        let r = evaluate(&h, &RecommendationSettings::default(), today()).unwrap();
        let Evidence::ExerciseStagnation(e) = &r.evidence else {
            panic!()
        };
        assert_eq!(e.mark_kind, MarkKind::Reps);
        assert_eq!(e.best_before, 8.0);
    }
}
