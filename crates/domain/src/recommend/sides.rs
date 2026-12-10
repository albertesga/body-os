//! `side-difference`: right and left of the latest result of a per-side metric
//! differ by at least `asymmetry_pct` of the larger side (10 % by default, product
//! criterion without a source; published symmetry cut-offs come from clinical
//! populations and are not used). Only results that carry both sides in the same
//! measurement are compared. The difference is shown, never judged: no diagnosis and
//! no attribution to an injury. Ordinal units are not evaluated.
//!
//! For confidence the rule's minimum is 2 results with both sides, even though one
//! result is enough to show it (a single result says little about a pattern).

use super::confidence::{confidence, ConfidenceReason};
use super::{
    ActionCode, ActionOption, Destination, DiffTrend, Evidence, RuleId, RuleRecommendation,
    RuleRef, SideEvidence, SidePair, Subject, SubjectKind, RULE_VERSION,
};
use crate::assessment::compare::{verdict, ErrorVerdict, Threshold};
use crate::assessment::{Direction, DisplayUnit, Side};
use crate::dashboard::card::round_to;
use crate::recommend::settings::RecommendationSettings;

pub const SHOWN_PAIRS: usize = 4;
pub const CONFIDENCE_MINIMUM: u32 = 2;

#[derive(Debug, Clone, PartialEq)]
pub struct PairInput {
    pub on: String,
    pub at: String,
    pub right: f64,
    pub left: f64,
    pub estimated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidePairsInput {
    pub metric_id: String,
    pub name: String,
    pub unit: DisplayUnit,
    pub direction: Direction,
    pub step_si: f64,
    pub threshold: Option<Threshold>,
    pub threshold_source: Option<String>,
    /// Results with both sides, oldest first.
    pub pairs: Vec<PairInput>,
}

fn pair(p: &PairInput, step: f64) -> (SidePair, f64) {
    let diff = round_to((p.right - p.left).abs(), step);
    let max = p.right.abs().max(p.left.abs());
    let ratio = if max > 0.0 { diff / max * 100.0 } else { 0.0 };
    (
        SidePair {
            on: p.on.clone(),
            right: round_to(p.right, step),
            left: round_to(p.left, step),
            diff_abs: diff,
            diff_pct: ratio.round() as u32,
        },
        ratio,
    )
}

pub fn evaluate(m: &SidePairsInput, s: &RecommendationSettings) -> Option<RuleRecommendation> {
    if m.unit == DisplayUnit::Level {
        return None;
    }
    let latest = m.pairs.last()?;
    let (current, ratio) = pair(latest, m.step_si);
    if current.diff_abs <= m.step_si || ratio < f64::from(s.asymmetry_pct) {
        return None;
    }
    let shown: Vec<SidePair> = m
        .pairs
        .iter()
        .skip(m.pairs.len().saturating_sub(SHOWN_PAIRS))
        .map(|p| pair(p, m.step_si).0)
        .collect();
    let diff_trend = (shown.len() >= 3).then(|| {
        let (a, b) = (shown[0].diff_pct, shown[shown.len() - 1].diff_pct);
        if b < a {
            DiffTrend::Narrowing
        } else if b > a {
            DiffTrend::Widening
        } else {
            DiffTrend::Stable
        }
    });
    // The verified error is test-retest of one side; using it for right − left is an
    // approximation that assumes the same error on both sides (said in the UI).
    let v = verdict(
        current.diff_abs,
        current.right.max(current.left),
        m.threshold.as_ref(),
    );
    let mut q = Vec::new();
    if latest.estimated {
        q.push(ConfidenceReason::EstimatedValues);
    }
    match v {
        ErrorVerdict::Unknown => q.push(ConfidenceReason::NoReliability),
        ErrorVerdict::Within => q.push(ConfidenceReason::WithinError),
        ErrorVerdict::Beyond => {}
    }
    let conf = confidence(m.pairs.len() as u32, CONFIDENCE_MINIMUM, &q);
    Some(RuleRecommendation {
        key: format!("{}:{}", RuleId::SideDifference.as_id(), m.metric_id),
        rule: RuleRef {
            id: RuleId::SideDifference,
            version: RULE_VERSION,
            params: s.params_of(RuleId::SideDifference),
        },
        subject: Subject {
            kind: SubjectKind::Metric,
            ref_id: m.metric_id.clone(),
            side: Side::None,
            name: m.name.clone(),
        },
        evidence: Evidence::SideDifference(SideEvidence {
            metric_id: m.metric_id.clone(),
            unit: m.unit,
            direction: m.direction,
            step_si: m.step_si,
            pairs: shown,
            diff_trend,
            verdict: v,
            threshold_source: m.threshold_source.clone(),
        }),
        options: vec![
            ActionOption::to(
                ActionCode::RetestStandardized,
                Destination::Assessment,
                Some(m.metric_id.clone()),
            ),
            ActionOption::text(ActionCode::CompareSideTrends),
            ActionOption::text(ActionCode::SeeProfessionalIfSymptoms),
        ],
        confidence: conf,
        question: None,
        evidence_key: latest.at.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assessment::ReliabilityStatistic;
    use crate::recommend::ConfidenceLevel;

    fn p(on: &str, r: f64, l: f64) -> PairInput {
        PairInput {
            on: on.into(),
            at: format!("{on}T10:00:00Z"),
            right: r,
            left: l,
            estimated: false,
        }
    }

    fn hop(pairs: Vec<PairInput>) -> SidePairsInput {
        SidePairsInput {
            metric_id: "single-leg-hop".into(),
            name: "Salto a una pierna".into(),
            unit: DisplayUnit::Cm,
            direction: Direction::HigherBetter,
            step_si: 0.01,
            threshold: None,
            threshold_source: None,
            pairs,
        }
    }

    #[test]
    fn single_leg_hop_difference_is_shown_with_both_sides() {
        let r = evaluate(&hop(vec![p("2026-12-01", 1.50, 1.30)]), &Default::default()).unwrap();
        let Evidence::SideDifference(e) = &r.evidence else {
            panic!()
        };
        assert_eq!(e.pairs[0].diff_abs, 0.2);
        assert_eq!(e.pairs[0].diff_pct, 13);
        assert_eq!(e.diff_trend, None);
        assert_eq!(e.verdict, ErrorVerdict::Unknown);
        assert!(r
            .options
            .iter()
            .any(|o| o.code == ActionCode::SeeProfessionalIfSymptoms));
        // 1 result for a minimum of 2, no reliability datum.
        assert_eq!(r.confidence.level, ConfidenceLevel::Low);
    }

    #[test]
    fn below_the_threshold_nothing_is_shown() {
        assert!(evaluate(&hop(vec![p("2026-12-01", 1.50, 1.40)]), &Default::default()).is_none());
    }

    #[test]
    fn trend_of_the_difference_needs_three_results() {
        let r = evaluate(
            &hop(vec![
                p("2026-10-01", 1.50, 1.20),
                p("2026-11-01", 1.50, 1.25),
                p("2026-12-01", 1.50, 1.30),
            ]),
            &Default::default(),
        )
        .unwrap();
        let Evidence::SideDifference(e) = &r.evidence else {
            panic!()
        };
        assert_eq!(e.diff_trend, Some(DiffTrend::Narrowing));
        assert_eq!(e.pairs.len(), 3);
    }

    #[test]
    fn ordinal_units_are_not_evaluated() {
        let mut m = hop(vec![p("2026-12-01", 5.0, 2.0)]);
        m.unit = DisplayUnit::Level;
        assert!(evaluate(&m, &Default::default()).is_none());
    }

    #[test]
    fn within_the_verified_error_is_said_and_lowers_confidence() {
        let mut m = hop(vec![
            p("2026-11-01", 1.50, 1.30),
            p("2026-12-01", 1.50, 1.30),
        ]);
        m.threshold = Some(Threshold {
            statistic: ReliabilityStatistic::Mdc95,
            datum: 0.25,
            mdc95: 0.25,
            relative: false,
            population: "adults".into(),
            source_id: "x".into(),
        });
        let r = evaluate(&m, &Default::default()).unwrap();
        let Evidence::SideDifference(e) = &r.evidence else {
            panic!()
        };
        assert_eq!(e.verdict, ErrorVerdict::Within);
        assert!(r
            .confidence
            .reasons
            .contains(&ConfidenceReason::WithinError));
    }
}
