//! Deterministic recommendation engine (prompt 9). Pure rules over data that the
//! caller has already read from storage: the same inputs and the same local date
//! always give the same recommendations in the same order. Nothing here reads a
//! clock, the network or the database, and nothing here changes the plan: a
//! recommendation is only information plus options the user may act on by hand.
//!
//! Thresholds are configurable (`settings`). Their origin is shown next to them:
//! `skill-heuristic` (a heuristic written in a project skill) or `product` (product
//! criterion, no source). Confidence is computed from how much data a rule used and
//! its quality (`confidence`), never shown as a probability.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::assessment::compare::ErrorVerdict;
use crate::assessment::result::Conditions;
use crate::assessment::{Direction, DisplayUnit, Side};
use crate::goals::{CriterionKind, GoalKind};
use crate::workout::progression::MarkKind;

pub mod assistant;
pub mod confidence;
pub mod engine;
pub mod feedback;
pub mod goals;
pub mod settings;
pub mod sides;
pub mod stagnation;
pub mod trends;
pub mod volume;

pub use confidence::{Confidence, ConfidenceLevel, ConfidenceReason};
pub use engine::{evaluate, EngineInput, RuleCoverage};
pub use feedback::{DecisionInput, DecisionRecord, RuleUsefulness};
pub use settings::{ParamSpec, RecommendationSettings};

/// Version of every rule's logic. A change in what a rule detects raises it.
pub const RULE_VERSION: u32 = 1;

vocabulary!(
    /// The six rules, in the order the prompt lists them (also the display order).
    RuleId {
        ExerciseStagnation => "exercise-stagnation",
        VolumeDeficit => "volume-deficit",
        RecoveryDecline => "recovery-decline",
        SideDifference => "side-difference",
        GoalStalled => "goal-stalled",
        PowerDecline => "power-decline",
    }
);

impl RuleId {
    pub fn rank(self) -> usize {
        RuleId::ALL.iter().position(|r| *r == self).unwrap_or(0)
    }
}

vocabulary!(
    ParamOrigin { SkillHeuristic => "skill-heuristic", Product => "product", User => "user" }
);

vocabulary!(
    ParamUnit {
        Weeks => "weeks",
        Sessions => "sessions",
        Days => "days",
        Percent => "percent",
        Count => "count",
    }
);

/// One threshold a rule used, with its value and where it comes from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RuleParam {
    pub id: String,
    pub value: u32,
    pub unit: ParamUnit,
    pub origin: ParamOrigin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RuleRef {
    pub id: RuleId,
    pub version: u32,
    pub params: Vec<RuleParam>,
}

vocabulary!(
    SubjectKind {
        Exercise => "exercise",
        MuscleGroup => "muscle-group",
        Metric => "metric",
        Goal => "goal",
        Global => "global",
    }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Subject {
    pub kind: SubjectKind,
    /// exercise_id, group_id, metric_id or series key, goal id, or "recovery".
    pub ref_id: String,
    pub side: Side,
    /// Display name captured when computed (exercise, group, metric or goal title).
    pub name: String,
}

vocabulary!(
    /// What the user could do. The UI turns each code into Spanish text.
    ActionCode {
        ReviewLoad => "review-load",
        ReviewReps => "review-reps",
        ReviewTechnique => "review-technique",
        ReviewRecovery => "review-recovery",
        ReviewVolume => "review-volume",
        AddSetsToExisting => "add-sets-to-existing",
        AddExercise => "add-exercise",
        KeepVolume => "keep-volume",
        ReviewSleepAndStress => "review-sleep-and-stress",
        ReviewRecentSessions => "review-recent-sessions",
        ConsiderLighterWeek => "consider-lighter-week",
        SeeProfessionalIfSymptoms => "see-professional-if-symptoms",
        RetestStandardized => "retest-standardized",
        CompareSideTrends => "compare-side-trends",
        TryNextStep => "try-next-step",
        AddIntermediateStage => "add-intermediate-stage",
        LogAttempts => "log-attempts",
        ReviewProgression => "review-progression",
        ReviewRestBeforeTest => "review-rest-before-test",
        CompareWithStrength => "compare-with-strength",
    }
);

vocabulary!(
    /// Screen where the user can act by hand. Never an automatic change.
    Destination {
        Plan => "plan",
        Library => "library",
        Goal => "goal",
        Assessment => "assessment",
        History => "history",
    }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ActionOption {
    pub code: ActionCode,
    pub destination: Option<Destination>,
    /// Exercise, group, goal id or metric id the destination opens.
    pub target_id: Option<String>,
}

impl ActionOption {
    pub fn text(code: ActionCode) -> Self {
        ActionOption {
            code,
            destination: None,
            target_id: None,
        }
    }

    pub fn to(code: ActionCode, d: Destination, id: Option<String>) -> Self {
        ActionOption {
            code,
            destination: Some(d),
            target_id: id,
        }
    }
}

vocabulary!(QuestionKind { Fatigue => "fatigue" });

// ---------- Evidence per rule ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StagnationSession {
    pub session_id: u32,
    /// Local date.
    pub on: String,
    pub in_window: bool,
    pub mark_value: f64,
    /// Reps at that load (`load` marks).
    pub mark_reps: Option<u32>,
    pub without_rir: bool,
    pub best_load_kg: Option<f64>,
    pub best_load_reps: Option<u32>,
    /// Mean RIR of the working sets that have one, one decimal.
    pub avg_rir: Option<f64>,
    pub working_sets: u32,
    pub sets_with_rir: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StagnationEvidence {
    pub exercise_id: String,
    pub mark_kind: MarkKind,
    /// First local date of the window.
    pub window_from: String,
    pub increment_kg: f64,
    pub sessions_in_window: u32,
    pub sessions_before: u32,
    pub best_before: f64,
    pub best_before_reps: Option<u32>,
    pub best_in_window: f64,
    pub best_in_window_reps: Option<u32>,
    /// Up to 8 most recent sessions, oldest first.
    pub sessions: Vec<StagnationSession>,
}

vocabulary!(VolumeReference { Target => "target", Planned => "planned" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VolumeWeek {
    pub week_start: String,
    pub done_direct: u32,
    pub done_indirect: u32,
    pub reference_sets: u32,
    pub deficit: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Alternative {
    pub exercise_id: String,
    pub name: String,
    /// Selected by the user for a muscle of the group, or a favourite.
    pub preferred: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VolumeEvidence {
    pub group_id: String,
    pub reference: VolumeReference,
    /// Consecutive complete weeks below the reference, oldest first.
    pub weeks: Vec<VolumeWeek>,
    pub alternatives: Vec<Alternative>,
}

vocabulary!(SeriesSource { Assessment => "assessment", Training => "training" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrendPoint {
    pub on: String,
    pub value: f64,
    /// Estimated value (assessment estimate, or e1RM without RIR).
    pub estimated: bool,
    /// Part of the run of consecutive worsenings that triggered the rule.
    pub in_decline: bool,
    /// Measurement-error verdict of the change from the previous point.
    pub verdict: Option<ErrorVerdict>,
    pub conditions: Option<Conditions>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrendSeries {
    pub key: String,
    pub source: SeriesSource,
    pub ref_id: String,
    pub name: String,
    pub side: Side,
    pub unit: DisplayUnit,
    pub direction: Direction,
    pub step_si: f64,
    pub declines: u32,
    /// Short citation of the verified measurement error, if any.
    pub threshold_source: Option<String>,
    /// Up to 6 most recent points, oldest first.
    pub points: Vec<TrendPoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RecentSession {
    pub session_id: u32,
    pub on: String,
    pub cancelled: bool,
    pub working_sets: u32,
    pub avg_rir: Option<f64>,
    pub avg_rir_target: Option<f64>,
    /// Whole days since the previous closed session (None for the first one).
    pub rest_days_before: Option<u32>,
    /// Mean recorded rest between sets, seconds.
    pub avg_rest_s: Option<u32>,
    pub pain_reported: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RecoveryEvidence {
    pub window_days: u32,
    pub series: Vec<TrendSeries>,
    /// Closed sessions of the last 14 days, oldest first.
    pub sessions: Vec<RecentSession>,
}

vocabulary!(DiffTrend { Narrowing => "narrowing", Widening => "widening", Stable => "stable" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SidePair {
    pub on: String,
    pub right: f64,
    pub left: f64,
    /// |right − left| at display precision, SI.
    pub diff_abs: f64,
    /// |right − left| / max(right, left), whole percent.
    pub diff_pct: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SideEvidence {
    pub metric_id: String,
    pub unit: DisplayUnit,
    pub direction: Direction,
    pub step_si: f64,
    /// Up to 4 most recent results with both sides, oldest first; the last is current.
    pub pairs: Vec<SidePair>,
    /// Only with 3 or more pairs.
    pub diff_trend: Option<DiffTrend>,
    /// Difference of the latest result against the verified measurement error.
    pub verdict: ErrorVerdict,
    pub threshold_source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StageInfo {
    pub position: u32,
    pub name: String,
    pub criterion_kind: Option<CriterionKind>,
    pub criterion_value: Option<f64>,
    pub reached_on: Option<String>,
}

vocabulary!(
    NextStepKind {
        NextStage => "next-stage",
        NextMilestone => "next-milestone",
        Intermediate => "intermediate",
    }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NextStep {
    pub kind: NextStepKind,
    /// Stage name (next stage) or the stage the intermediate step leads to.
    pub stage_name: Option<String>,
    /// Seconds or reps for stages; SI value in the goal's unit otherwise.
    pub value: Option<f64>,
    pub criterion_kind: Option<CriterionKind>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalEvidence {
    pub goal_id: u32,
    pub kind: GoalKind,
    pub created_on: String,
    pub window_from: String,
    /// Latest local date with progress, if any ever.
    pub last_progress_on: Option<String>,
    pub stages: Vec<StageInfo>,
    /// Attempts (skill, free) or new results (performance) in the window.
    pub entries_in_window: u32,
    /// Best value on the pending stage (skill) or best value in the window.
    pub best_value: Option<f64>,
    pub unit: Option<DisplayUnit>,
    pub step_si: Option<f64>,
    pub current_si: Option<f64>,
    pub target_si: Option<f64>,
    pub next_step: Option<NextStep>,
}

vocabulary!(StrengthChange { Improved => "improved", Maintained => "maintained" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StrengthContext {
    pub exercise_id: String,
    pub name: String,
    pub first_kg: f64,
    pub last_kg: f64,
    pub change: StrengthChange,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PowerEvidence {
    pub series: TrendSeries,
    /// Training e1RM that held or improved over the same dates (shown as data).
    pub strength: Vec<StrengthContext>,
}

/// Data behind one recommendation, by rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "rule", rename_all = "kebab-case")]
#[ts(export)]
pub enum Evidence {
    ExerciseStagnation(StagnationEvidence),
    VolumeDeficit(VolumeEvidence),
    RecoveryDecline(RecoveryEvidence),
    SideDifference(SideEvidence),
    GoalStalled(GoalEvidence),
    PowerDecline(PowerEvidence),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RuleRecommendation {
    /// "<rule>:<subject>", stable while the subject exists.
    pub key: String,
    pub rule: RuleRef,
    pub subject: Subject,
    pub evidence: Evidence,
    pub options: Vec<ActionOption>,
    pub confidence: Confidence,
    pub question: Option<QuestionKind>,
    /// Deterministic fingerprint of the data that triggered it.
    pub evidence_key: String,
}

/// Mean of whole numbers to one decimal.
pub(crate) fn mean1(sum: u32, n: u32) -> Option<f64> {
    (n > 0).then(|| (f64::from(sum) / f64::from(n) * 10.0).round() / 10.0)
}
