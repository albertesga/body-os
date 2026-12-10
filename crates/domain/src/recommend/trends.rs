//! `recovery-decline` and `power-decline`: repeated worsening of measured series.
//!
//! A series is one metric with one measurement source, side and timing method (as
//! in the dashboard), or the training e1RM of one exercise. A change "worsens" when,
//! at display precision (`dashboard::card::change_of`), it goes against the metric's
//! direction of improvement. A change within a verified measurement error
//! (`assessment::compare::verdict`, MDC95) never counts; without a verified datum it
//! counts but lowers the confidence. Neutral metrics (body mass, waist, resting heart
//! rate) never count. Counts and windows are product criteria.
//!
//! Recovery uses every non-power series; power uses jumps, throws, sprints and
//! agility. A drop in power is never read as a lack of strength.

use super::confidence::{confidence, ConfidenceReason};
use super::{
    mean1, ActionCode, ActionOption, Destination, Evidence, PowerEvidence, QuestionKind,
    RecentSession, RecoveryEvidence, RuleId, RuleRecommendation, RuleRef, SeriesSource,
    StrengthChange, StrengthContext, Subject, SubjectKind, TrendPoint, TrendSeries, RULE_VERSION,
};
use crate::assessment::compare::{verdict, ErrorVerdict, Threshold};
use crate::assessment::result::Conditions;
use crate::assessment::{Direction, DisplayUnit, MetricCategory, Side};
use crate::civil_date::CivilDate;
use crate::dashboard::card::{change_of, round_to};
use crate::recommend::settings::RecommendationSettings;

/// Points shown per series.
pub const SHOWN_POINTS: usize = 6;
/// Days of recent sessions shown with a recovery recommendation.
pub const RECENT_DAYS: i64 = 14;

/// Jumps, throws, sprints and agility.
pub fn is_power(c: MetricCategory) -> bool {
    matches!(c, MetricCategory::PowerJumps | MetricCategory::SpeedAgility)
}

#[derive(Debug, Clone, PartialEq)]
pub struct InputPoint {
    pub on: String,
    pub at: String,
    pub value: f64,
    pub estimated: bool,
    pub conditions: Option<Conditions>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SeriesInput {
    pub key: String,
    pub source: SeriesSource,
    pub ref_id: String,
    pub name: String,
    pub side: Side,
    pub unit: DisplayUnit,
    pub direction: Direction,
    pub step_si: f64,
    pub power: bool,
    pub threshold: Option<Threshold>,
    pub threshold_source: Option<String>,
    /// Oldest first.
    pub points: Vec<InputPoint>,
}

fn change_verdict(s: &SeriesInput, prev: &InputPoint, cur: &InputPoint) -> (f64, ErrorVerdict) {
    let c = change_of(cur.value, prev.value, s.unit, s.step_si).abs;
    (c, verdict(c, prev.value, s.threshold.as_ref()))
}

/// Verdicts of the last `needed` changes when all of them worsen and the newest
/// point is on or after `from`; None otherwise.
pub fn declines(s: &SeriesInput, needed: u32, from: &str) -> Option<Vec<ErrorVerdict>> {
    let n = s.points.len();
    let needed = needed as usize;
    if s.direction == Direction::Neutral || needed == 0 || n < needed + 1 {
        return None;
    }
    if s.points[n - 1].on.as_str() < from {
        return None;
    }
    let mut out = Vec::new();
    for i in n - needed..n {
        let (c, v) = change_verdict(s, &s.points[i - 1], &s.points[i]);
        let worse = match s.direction {
            Direction::HigherBetter => c < 0.0,
            Direction::LowerBetter => c > 0.0,
            Direction::Neutral => false,
        };
        if !worse || v == ErrorVerdict::Within {
            return None;
        }
        out.push(v);
    }
    Some(out)
}

fn trend_series(s: &SeriesInput, needed: u32) -> TrendSeries {
    let n = s.points.len();
    let start = n.saturating_sub(SHOWN_POINTS);
    let run_start = n.saturating_sub(needed as usize + 1);
    TrendSeries {
        key: s.key.clone(),
        source: s.source,
        ref_id: s.ref_id.clone(),
        name: s.name.clone(),
        side: s.side,
        unit: s.unit,
        direction: s.direction,
        step_si: s.step_si,
        declines: needed,
        threshold_source: s.threshold_source.clone(),
        points: (start..n)
            .map(|i| {
                let p = &s.points[i];
                TrendPoint {
                    on: p.on.clone(),
                    value: round_to(p.value, s.step_si),
                    estimated: p.estimated,
                    in_decline: i >= run_start,
                    verdict: (i > 0).then(|| change_verdict(s, &s.points[i - 1], p).1),
                    conditions: p.conditions.clone(),
                }
            })
            .collect(),
    }
}

/// Whether recorded conditions differ between the points of the run (only fields
/// recorded on both sides of a comparison).
fn conditions_differ(points: &[&InputPoint]) -> bool {
    let c: Vec<&Conditions> = points
        .iter()
        .filter_map(|p| p.conditions.as_ref())
        .collect();
    fn differs<T: PartialEq>(v: Vec<Option<T>>) -> bool {
        let known: Vec<T> = v.into_iter().flatten().collect();
        known.windows(2).any(|w| w[0] != w[1])
    }
    differs(c.iter().map(|x| x.surface_or_equipment.clone()).collect())
        || differs(c.iter().map(|x| x.warmup_done).collect())
        || differs(c.iter().map(|x| x.hard_training_24h).collect())
}

fn quality(s: &SeriesInput, needed: u32, verdicts: &[ErrorVerdict]) -> Vec<ConfidenceReason> {
    let run: Vec<&InputPoint> = s
        .points
        .iter()
        .skip(s.points.len().saturating_sub(needed as usize + 1))
        .collect();
    let mut q = Vec::new();
    if run.iter().any(|p| p.estimated) {
        q.push(ConfidenceReason::EstimatedValues);
    }
    if verdicts.contains(&ErrorVerdict::Unknown) {
        q.push(ConfidenceReason::NoReliability);
    }
    if conditions_differ(&run) {
        q.push(ConfidenceReason::ConditionsDiffer);
    }
    q
}

fn last_at(s: &SeriesInput) -> &str {
    s.points.last().map_or("", |p| p.at.as_str())
}

pub fn recovery(
    series: &[SeriesInput],
    sessions: Vec<RecentSession>,
    st: &RecommendationSettings,
    today: CivilDate,
) -> Option<RuleRecommendation> {
    let from = today
        .add_days(-i64::from(st.recovery_window_days) + 1)
        .to_string();
    let found: Vec<(&SeriesInput, Vec<ErrorVerdict>)> = series
        .iter()
        .filter(|s| !s.power)
        .filter_map(|s| Some((s, declines(s, st.recovery_declines, &from)?)))
        .collect();
    // Both sides of one test (or two series of one metric) count as one metric.
    let metrics = found
        .iter()
        .map(|(s, _)| (s.source.as_id(), s.ref_id.as_str()))
        .collect::<std::collections::BTreeSet<_>>()
        .len() as u32;
    if metrics < st.recovery_min_series {
        return None;
    }
    let mut q: Vec<ConfidenceReason> = Vec::new();
    for (s, v) in &found {
        q.extend(quality(s, st.recovery_declines, v));
    }
    let conf = confidence(metrics, st.recovery_min_series, &q);
    let key: Vec<String> = found
        .iter()
        .map(|(s, _)| format!("{}@{}", s.key, last_at(s)))
        .collect();
    Some(RuleRecommendation {
        key: format!("{}:recovery", RuleId::RecoveryDecline.as_id()),
        rule: RuleRef {
            id: RuleId::RecoveryDecline,
            version: RULE_VERSION,
            params: st.params_of(RuleId::RecoveryDecline),
        },
        subject: Subject {
            kind: SubjectKind::Global,
            ref_id: "recovery".into(),
            side: Side::None,
            name: String::new(),
        },
        evidence: Evidence::RecoveryDecline(RecoveryEvidence {
            window_days: st.recovery_window_days,
            series: found
                .iter()
                .map(|(s, _)| trend_series(s, st.recovery_declines))
                .collect(),
            sessions,
        }),
        options: vec![
            ActionOption::text(ActionCode::ReviewSleepAndStress),
            ActionOption::to(ActionCode::ReviewRecentSessions, Destination::History, None),
            ActionOption::to(ActionCode::ConsiderLighterWeek, Destination::Plan, None),
            ActionOption::text(ActionCode::SeeProfessionalIfSymptoms),
        ],
        confidence: conf,
        question: Some(QuestionKind::Fatigue),
        evidence_key: key.join(","),
    })
}

pub fn power(
    series: &[SeriesInput],
    st: &RecommendationSettings,
    today: CivilDate,
) -> Vec<RuleRecommendation> {
    let from = today
        .add_days(-i64::from(st.power_window_days) + 1)
        .to_string();
    let mut out = Vec::new();
    for s in series.iter().filter(|s| s.power) {
        let Some(v) = declines(s, st.power_declines, &from) else {
            continue;
        };
        let run_from = &s.points[s.points.len() - st.power_declines as usize - 1].on;
        let run_to = &s.points[s.points.len() - 1].on;
        let strength = series
            .iter()
            .filter(|t| t.source == SeriesSource::Training)
            .filter_map(|t| {
                let pts: Vec<&InputPoint> = t
                    .points
                    .iter()
                    .filter(|p| p.on >= *run_from && p.on <= *run_to)
                    .collect();
                let (first, last) = (pts.first()?, pts.last()?);
                if pts.len() < 2 {
                    return None;
                }
                let (a, b) = (
                    round_to(first.value, t.step_si),
                    round_to(last.value, t.step_si),
                );
                let change = if b > a {
                    StrengthChange::Improved
                } else if b == a {
                    StrengthChange::Maintained
                } else {
                    return None;
                };
                Some(StrengthContext {
                    exercise_id: t.ref_id.clone(),
                    name: t.name.clone(),
                    first_kg: a,
                    last_kg: b,
                    change,
                })
            })
            .collect();
        // Only the measurements inside the rule's window count as data used.
        let in_window = s.points.iter().filter(|p| p.on >= from).count() as u32;
        let conf = confidence(
            in_window,
            st.power_declines + 1,
            &quality(s, st.power_declines, &v),
        );
        let metric = Some(s.ref_id.clone());
        out.push(RuleRecommendation {
            key: format!("{}:{}", RuleId::PowerDecline.as_id(), s.key),
            rule: RuleRef {
                id: RuleId::PowerDecline,
                version: RULE_VERSION,
                params: st.params_of(RuleId::PowerDecline),
            },
            subject: Subject {
                kind: SubjectKind::Metric,
                ref_id: s.ref_id.clone(),
                side: s.side,
                name: s.name.clone(),
            },
            evidence: Evidence::PowerDecline(PowerEvidence {
                series: trend_series(s, st.power_declines),
                strength,
            }),
            options: vec![
                ActionOption::to(
                    ActionCode::RetestStandardized,
                    Destination::Assessment,
                    metric,
                ),
                ActionOption::text(ActionCode::ReviewRestBeforeTest),
                ActionOption::text(ActionCode::CompareWithStrength),
            ],
            confidence: conf,
            question: None,
            evidence_key: format!("{}@{}", s.key, last_at(s)),
        });
    }
    out
}

/// One closed session as read from storage, with its local date.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionRow {
    pub session_id: u32,
    pub on: String,
    pub cancelled: bool,
    pub working_sets: u32,
    pub rir_sum: u32,
    pub rir_n: u32,
    pub rir_target_sum: u32,
    pub rir_target_n: u32,
    pub rest_sum: u32,
    pub rest_n: u32,
    pub pain: bool,
}

/// Sessions of the last 14 days (oldest first) with rest days since the previous
/// closed session. `rows`: closed sessions, oldest first.
pub fn recent_sessions(rows: &[SessionRow], today: CivilDate) -> Vec<RecentSession> {
    let from = today.add_days(-RECENT_DAYS + 1).to_string();
    let to = today.to_string();
    let mut out = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        if r.on < from || r.on > to {
            continue;
        }
        let prev = rows[..i]
            .iter()
            .rev()
            .find(|p| !p.cancelled && p.on <= r.on);
        let days = |a: &str, b: &str| {
            u32::try_from(CivilDate::parse(a)?.days_until(CivilDate::parse(b)?)).ok()
        };
        out.push(RecentSession {
            session_id: r.session_id,
            on: r.on.clone(),
            cancelled: r.cancelled,
            working_sets: r.working_sets,
            avg_rir: mean1(r.rir_sum, r.rir_n),
            avg_rir_target: mean1(r.rir_target_sum, r.rir_target_n),
            rest_days_before: prev.and_then(|p| days(&p.on, &r.on)),
            avg_rest_s: (r.rest_n > 0).then(|| (r.rest_sum + r.rest_n / 2) / r.rest_n),
            pain_reported: r.pain,
        });
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::assessment::ReliabilityStatistic;
    use crate::recommend::ConfidenceLevel;

    pub(crate) fn pt(on: &str, v: f64) -> InputPoint {
        InputPoint {
            on: on.into(),
            at: format!("{on}T09:00:00Z"),
            value: v,
            estimated: false,
            conditions: None,
        }
    }

    pub(crate) fn series(
        key: &str,
        dir: Direction,
        unit: DisplayUnit,
        power: bool,
        pts: Vec<InputPoint>,
    ) -> SeriesInput {
        SeriesInput {
            key: key.into(),
            source: if key.starts_with("training:") {
                SeriesSource::Training
            } else {
                SeriesSource::Assessment
            },
            ref_id: key.split(':').nth(1).unwrap_or(key).into(),
            name: key.into(),
            side: Side::None,
            unit,
            direction: dir,
            step_si: if unit == DisplayUnit::Cm { 0.001 } else { 0.1 },
            power,
            threshold: None,
            threshold_source: None,
            points: pts,
        }
    }

    fn today() -> CivilDate {
        CivilDate::parse("2026-12-10").unwrap()
    }

    fn st() -> RecommendationSettings {
        RecommendationSettings::default()
    }

    #[test]
    fn two_declining_series_trigger_recovery_with_question() {
        let grip = series(
            "assessment:grip-strength:right",
            Direction::HigherBetter,
            DisplayUnit::Kg,
            false,
            vec![
                pt("2026-11-10", 50.0),
                pt("2026-11-20", 48.0),
                pt("2026-12-05", 46.0),
            ],
        );
        let squat = series(
            "training:barbell-back-squat",
            Direction::HigherBetter,
            DisplayUnit::Kg,
            false,
            vec![
                pt("2026-11-25", 120.0),
                pt("2026-12-01", 117.5),
                pt("2026-12-08", 115.0),
            ],
        );
        let r = recovery(&[grip, squat], vec![], &st(), today()).unwrap();
        let Evidence::RecoveryDecline(e) = &r.evidence else {
            panic!()
        };
        assert_eq!(e.series.len(), 2);
        assert!(e.series[0].points.iter().all(|p| p.in_decline));
        assert_eq!(r.question, Some(QuestionKind::Fatigue));
        // No verified reliability datum: one level down from moderate.
        assert_eq!(r.confidence.level, ConfidenceLevel::Low);
        assert!(r
            .options
            .iter()
            .any(|o| o.code == ActionCode::SeeProfessionalIfSymptoms));
    }

    #[test]
    fn one_declining_series_is_not_enough_by_default() {
        let grip = series(
            "assessment:grip-strength:right",
            Direction::HigherBetter,
            DisplayUnit::Kg,
            false,
            vec![
                pt("2026-11-10", 50.0),
                pt("2026-11-20", 48.0),
                pt("2026-12-05", 46.0),
            ],
        );
        assert!(recovery(&[grip], vec![], &st(), today()).is_none());
    }

    #[test]
    fn a_change_within_the_verified_error_does_not_count() {
        let mut grip = series(
            "assessment:grip-strength:right",
            Direction::HigherBetter,
            DisplayUnit::Kg,
            false,
            vec![
                pt("2026-11-10", 50.0),
                pt("2026-11-20", 48.0),
                pt("2026-12-05", 46.0),
            ],
        );
        assert!(declines(&grip, 2, "2026-11-13").is_some());
        grip.threshold = Some(Threshold {
            statistic: ReliabilityStatistic::Mdc95,
            datum: 3.0,
            mdc95: 3.0,
            relative: false,
            population: "adults".into(),
            source_id: "x".into(),
        });
        assert!(declines(&grip, 2, "2026-11-13").is_none());
    }

    #[test]
    fn neutral_metrics_never_count() {
        let mass = series(
            "assessment:body-mass:none",
            Direction::Neutral,
            DisplayUnit::Kg,
            false,
            vec![
                pt("2026-11-10", 80.0),
                pt("2026-11-20", 81.0),
                pt("2026-12-05", 82.0),
            ],
        );
        assert!(declines(&mass, 2, "2026-11-13").is_none());
    }

    #[test]
    fn old_declines_are_outside_the_window() {
        let grip = series(
            "assessment:grip-strength:right",
            Direction::HigherBetter,
            DisplayUnit::Kg,
            false,
            vec![
                pt("2026-09-10", 50.0),
                pt("2026-09-20", 48.0),
                pt("2026-10-05", 46.0),
            ],
        );
        assert!(declines(&grip, 2, "2026-11-13").is_none());
    }

    #[test]
    fn cmj_decline_warns_without_reading_it_as_strength_and_shows_held_e1rm() {
        let cmj = series(
            "assessment:countermovement-jump:none",
            Direction::HigherBetter,
            DisplayUnit::Cm,
            true,
            vec![
                pt("2026-10-21", 0.40),
                pt("2026-11-20", 0.38),
                pt("2026-12-10", 0.36),
            ],
        );
        let squat = series(
            "training:barbell-back-squat",
            Direction::HigherBetter,
            DisplayUnit::Kg,
            false,
            vec![pt("2026-10-25", 120.0), pt("2026-12-01", 122.5)],
        );
        let recs = power(&[cmj, squat], &st(), today());
        assert_eq!(recs.len(), 1);
        let Evidence::PowerDecline(e) = &recs[0].evidence else {
            panic!()
        };
        assert_eq!(e.series.points.len(), 3);
        assert_eq!(e.strength.len(), 1);
        assert_eq!(e.strength[0].change, StrengthChange::Improved);
        assert!(!recs[0]
            .options
            .iter()
            .any(|o| o.code == ActionCode::ReviewVolume));
    }

    #[test]
    fn power_series_are_not_used_for_recovery() {
        let mk = |k: &str| {
            series(
                k,
                Direction::HigherBetter,
                DisplayUnit::Cm,
                true,
                vec![
                    pt("2026-11-10", 0.40),
                    pt("2026-11-20", 0.38),
                    pt("2026-12-05", 0.36),
                ],
            )
        };
        assert!(recovery(
            &[mk("assessment:a:none"), mk("assessment:b:none")],
            vec![],
            &st(),
            today()
        )
        .is_none());
    }

    #[test]
    fn different_surfaces_lower_confidence() {
        let cond = |s: &str| Conditions {
            local_time: None,
            warmup_done: Some(true),
            surface_or_equipment: Some(s.into()),
            sleep_quality: None,
            hard_training_24h: None,
            discomfort: None,
            discomfort_area: None,
            notes: None,
        };
        let mut pts = vec![
            pt("2026-10-21", 0.40),
            pt("2026-11-20", 0.38),
            pt("2026-12-10", 0.36),
        ];
        pts[2].conditions = Some(cond("césped"));
        pts[1].conditions = Some(cond("tartán"));
        let cmj = series(
            "assessment:countermovement-jump:none",
            Direction::HigherBetter,
            DisplayUnit::Cm,
            true,
            pts,
        );
        let r = &power(&[cmj], &st(), today())[0];
        assert!(r
            .confidence
            .reasons
            .contains(&ConfidenceReason::ConditionsDiffer));
    }

    #[test]
    fn recent_sessions_have_rest_days_and_rir() {
        let row = |id, on: &str| SessionRow {
            session_id: id,
            on: on.into(),
            cancelled: false,
            working_sets: 10,
            rir_sum: 15,
            rir_n: 10,
            rir_target_sum: 20,
            rir_target_n: 10,
            rest_sum: 900,
            rest_n: 9,
            pain: false,
        };
        let v = recent_sessions(
            &[
                row(1, "2026-11-20"),
                row(2, "2026-11-30"),
                row(3, "2026-12-03"),
            ],
            today(),
        );
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].rest_days_before, Some(10));
        assert_eq!(v[1].rest_days_before, Some(3));
        assert_eq!(v[1].avg_rir, Some(1.5));
        assert_eq!(v[1].avg_rir_target, Some(2.0));
        assert_eq!(v[1].avg_rest_s, Some(100));
    }
}
