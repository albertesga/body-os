//! Long-term goals: skills with progressions (stages), performance goals that reuse the
//! per-metric targets of the dashboard, and free goals with the user's own unit.
//! No points, streaks or rankings anywhere in this module.
//!
//! - `catalog`: bundled skills and performance templates (`data/goals/skills.json`).
//! - `goal`: stored records and input validation.
//! - `progress`: level, next milestone, progress and completion hint.
//! - `plan`: what to train in each phase (practice and support exercises, doses).
//! - `phases`: phases, what is left per phase and in total, pace estimate.
//! - `media`: photo and video checks (signature, size, stored names, byte ranges).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub mod catalog;
pub mod goal;
pub mod media;
pub mod phases;
pub mod plan;
pub mod progress;

pub use catalog::{GoalCatalog, PerformanceOption, PerformanceTemplate, SkillDef, StageDef};
pub use goal::{
    Criterion, FreeTarget, GoalAttempt, GoalAttemptInput, GoalDetailsInput, GoalEvent, GoalInput,
    GoalMedia, GoalMilestone, GoalRecord, GoalStage, StageInput, TargetRef,
};

vocabulary!(
    SkillCategory {
        Calisthenics => "calisthenics",
        Mobility => "mobility",
        Movement => "movement",
    }
);

vocabulary!(
    GoalCategory {
        Calisthenics => "calisthenics",
        Mobility => "mobility",
        Movement => "movement",
        Performance => "performance",
        Other => "other",
    }
);

impl From<SkillCategory> for GoalCategory {
    fn from(c: SkillCategory) -> Self {
        match c {
            SkillCategory::Calisthenics => GoalCategory::Calisthenics,
            SkillCategory::Mobility => GoalCategory::Mobility,
            SkillCategory::Movement => GoalCategory::Movement,
        }
    }
}

vocabulary!(
    SkillLevel {
        Beginner => "beginner",
        Intermediate => "intermediate",
        Advanced => "advanced",
    }
);

vocabulary!(
    /// Skill: stages are the milestones. Performance: an assessment metric (and side)
    /// or the training e1RM of an exercise, through `metric_target`. Free: own unit.
    GoalKind {
        Skill => "skill",
        Performance => "performance",
        Free => "free",
    }
);

vocabulary!(
    GoalPriority {
        High => "high",
        Medium => "medium",
        Low => "low",
    }
);

impl GoalPriority {
    pub fn rank(self) -> u8 {
        match self {
            GoalPriority::High => 0,
            GoalPriority::Medium => 1,
            GoalPriority::Low => 2,
        }
    }
}

vocabulary!(
    GoalStatus {
        Active => "active",
        Paused => "paused",
        Completed => "completed",
        Abandoned => "abandoned",
    }
);

impl GoalStatus {
    /// Completed and abandoned goals are read-only until reopened.
    pub fn is_open(self) -> bool {
        matches!(self, GoalStatus::Active | GoalStatus::Paused)
    }

    /// Allowed status changes: pause/resume, complete or abandon an open goal, and
    /// reopen a closed one.
    pub fn can_change_to(self, to: GoalStatus) -> bool {
        use GoalStatus::*;
        matches!(
            (self, to),
            (Active, Paused)
                | (Paused, Active)
                | (Active | Paused, Completed | Abandoned)
                | (Completed | Abandoned, Active)
        )
    }
}

vocabulary!(
    /// Stage criterion: hold time in seconds or repetitions.
    CriterionKind {
        Seconds => "seconds",
        Reps => "reps",
    }
);

vocabulary!(
    /// History entries. Stored only by insertion; never edited.
    GoalEventKind {
        Created => "created",
        DetailsChanged => "details-changed",
        TargetChanged => "target-changed",
        StageReached => "stage-reached",
        StageUnreached => "stage-unreached",
        StagesEdited => "stages-edited",
        MilestonesEdited => "milestones-edited",
        MilestoneReached => "milestone-reached",
        StatusChanged => "status-changed",
        AttemptRecorded => "attempt-recorded",
        AttemptDeleted => "attempt-deleted",
        MediaAdded => "media-added",
        MediaRemoved => "media-removed",
    }
);

vocabulary!(
    MediaKind {
        Photo => "photo",
        Video => "video",
    }
);

/// Limits of a progression (stages) and of numeric milestones. Product limits.
pub const MIN_STAGES: usize = 2;
pub const MAX_STAGES: usize = 20;
pub const MAX_NAME_CHARS: usize = 120;
pub const MAX_MILESTONES: usize = 10;
pub const MAX_NOTES_CHARS: usize = 2000;
/// Duration of an attempt or hold (s) and repetitions: plausible input ranges.
pub const MAX_DURATION_S: f64 = 3600.0;
pub const MAX_REPS: f64 = 1000.0;
/// Upper bound of a stage criterion.
pub const MAX_CRITERION_SECONDS: f64 = 600.0;
pub const MAX_CRITERION_REPS: f64 = 100.0;

/// Stop guideline shown before recording an attempt of a demanding skill or a
/// performance goal (attempts there are usually maximal efforts), with referral. App
/// guideline without a verified reference (as in assessment); never medical advice.
pub const STOP_TEXT: &str = "Detén el intento ante dolor, mareo, dolor u opresión en el pecho, falta de aire desproporcionada, palpitaciones o cualquier síntoma inusual, y no lo repitas ese día. Si el dolor o los síntomas persisten o se repiten, consulta a un profesional sanitario.";
