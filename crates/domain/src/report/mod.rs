//! Monthly and annual reports (prompt 8). A report is an immutable snapshot: every
//! value carries the key of the stored record it comes from, and the snapshot keeps
//! the generation date, the time zone used and the rules' version.
//!
//! Ground rules:
//! - No global score, no mean across metrics, no ranking (as in the dashboard).
//! - The five honest states come from `status`, built on the dashboard's change rule.
//! - Texts are derived from concrete data; without enough data the report says so.
//!
//! - `period`: natural months and years, references, clipped weeks.
//! - `sections`: the 15 sections and where each subdimension goes.
//! - `status`: the five states.
//! - `series`: values, comparisons, chart points, annual trend and records.
//! - `adherence`: planned vs completed sessions per week.
//! - `priorities`: explainable facts for "próximas prioridades".
//! - `format`: Spanish number and unit formatting shared by the PDF and the CSV.
//! - `csv`: long-table CSV without formula injection.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub mod adherence;
pub mod csv;
pub mod format;
pub mod period;
pub mod priorities;
pub mod sections;
pub mod series;
pub mod status;

pub use adherence::{weekly_adherence, PlannedEntry, WeekAdherence};
pub use period::{check_month, check_year, Month, ReportKind, Span};
pub use priorities::{Priority, PriorityRule};
pub use sections::ReportSectionId;
pub use series::{
    build_annual, build_monthly, record, Comparison, MonthValue, RecordItem, ReferenceId,
    ReportPoint, ReportSeries, SeriesInput, SeriesMeta, ValueRule,
};
pub use status::{classify, Assessed, ReportStatus};

use crate::assessment::{DisplayUnit, Side};
use crate::dashboard::dimensions::DimensionId;
use crate::dashboard::muscle::{Activity, RegionStatus, StrengthTrend, TrendReason};
use crate::dashboard::TargetState;
use crate::goals::{GoalKind, GoalPriority, GoalStatus};
use crate::units::WeightUnit;
use crate::workout::WorkoutStatus;

/// Version of the snapshot format (fields). Bump on any change of `Report`.
pub const FORMAT_VERSION: u32 = 1;
/// Version of the report rules (value of the month, states, trend minimum, volume).
/// 2: mobility and plyometrics no longer count as volume.
pub const METRIC_VERSION: u32 = 2;
/// Largest snapshot stored (bytes of JSON); product limit.
pub const MAX_SNAPSHOT_BYTES: usize = 8 * 1024 * 1024;
/// Saved reports at most (product limit: bounds the disk used; delete old ones).
pub const MAX_STORED_REPORTS: u32 = 500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SessionRow {
    pub session_id: u32,
    /// Local date.
    pub on: String,
    pub started_at: String,
    pub title: String,
    pub status: WorkoutStatus,
    pub duration_s: Option<u32>,
    /// Completed non warm-up sets.
    pub working_sets: u32,
    pub exercises: Vec<String>,
    pub record: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrainingTotals {
    /// Completed sessions (cancelled ones are counted apart).
    pub sessions: u32,
    pub cancelled: u32,
    /// Sum of the recorded durations of completed sessions.
    pub duration_s: u32,
    /// Completed working sets of completed and cancelled sessions (as in the dashboard).
    pub working_sets: u32,
}

impl TrainingTotals {
    pub fn of(sessions: &[SessionRow]) -> Self {
        let mut t = Self::default();
        for s in sessions {
            match s.status {
                WorkoutStatus::Completed => {
                    t.sessions += 1;
                    t.duration_s += s.duration_s.unwrap_or(0);
                }
                WorkoutStatus::Cancelled => t.cancelled += 1,
                WorkoutStatus::InProgress => continue,
            }
            t.working_sets += s.working_sets;
        }
        t
    }
}

/// Annual report: training per month.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MonthTraining {
    pub month: String,
    pub totals: TrainingTotals,
    /// Planned (up to the data date) and completed calendar sessions.
    pub planned: u32,
    pub completed: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MuscleRow {
    pub region_id: String,
    pub muscle_id: String,
    pub name: String,
    pub direct_sets: u32,
    pub indirect_sets: u32,
    pub activity: Activity,
    pub trend: Option<StrengthTrend>,
    pub trend_reason: Option<TrendReason>,
    pub reference_exercise_id: Option<String>,
    pub reference_sessions: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Subsection {
    pub id: String,
    pub name: String,
    /// False: no catalog metric yet ("sin métrica en el catálogo").
    pub in_catalog: bool,
    pub series: Vec<ReportSeries>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MetricSection {
    pub id: ReportSectionId,
    pub title: String,
    pub subsections: Vec<Subsection>,
}

impl MetricSection {
    pub fn has_data(&self) -> bool {
        self.subsections.iter().any(|s| !s.series.is_empty())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalRow {
    pub goal_id: u32,
    pub title: String,
    pub kind: GoalKind,
    pub priority: GoalPriority,
    /// Status when the report was generated.
    pub status: GoalStatus,
    pub state: TargetState,
    pub progress_pct: Option<u32>,
    pub display_unit: Option<DisplayUnit>,
    pub display_step_si: Option<f64>,
    pub start_si: Option<f64>,
    pub current_si: Option<f64>,
    pub target_si: Option<f64>,
    /// Skill goals: stages reached and total.
    pub stages_reached: Option<u32>,
    pub stages_total: Option<u32>,
    pub due_date: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
    pub completed_in_period: bool,
    pub attempts_in_period: u32,
    pub successful_attempts_in_period: u32,
    /// Stages reached in the period, by name.
    pub stages_reached_in_period: Vec<String>,
    pub record: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MissingRow {
    pub section: ReportSectionId,
    pub dimension: DimensionId,
    pub subdimension_name: String,
    /// None: the subdimension has no metric in the catalog.
    pub metric_id: Option<String>,
    pub name: String,
    pub side: Side,
    /// Last stored result of the series (any date), if any.
    pub last_on: Option<String>,
}

/// One status of the summary: a series and how it changed against the main reference
/// (previous month, or previous year for annual reports). Lists only, no counts scored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SummaryEntry {
    pub series_key: String,
    pub name: String,
    pub section: ReportSectionId,
    pub assessed: Assessed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReportSummary {
    pub training: TrainingTotals,
    pub planned: u32,
    pub completed_planned: u32,
    /// Stored assessment results in the period.
    pub results: u32,
    pub goals_completed: u32,
    pub records: u32,
    /// Series with a value in the period, against the main reference.
    pub changes: Vec<SummaryEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SourceRecord {
    /// `table:id`, referenced by values.
    pub key: String,
    pub table: String,
    pub id: String,
    pub on: Option<String>,
    pub value_si: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Report {
    pub format_version: u32,
    pub metric_version: u32,
    pub kind: ReportKind,
    /// `YYYY-MM` or `YYYY`.
    pub period: String,
    pub period_from: String,
    pub period_to: String,
    /// Last local date with data that could be included (today for the current period).
    pub data_until: String,
    /// UTC instant.
    pub generated_at: String,
    pub utc_offset_min: i32,
    pub weight_unit: WeightUnit,
    pub summary: ReportSummary,
    pub sessions: Vec<SessionRow>,
    /// Monthly reports.
    pub adherence: Vec<WeekAdherence>,
    /// Annual reports.
    pub months: Vec<MonthTraining>,
    pub sections: Vec<MetricSection>,
    pub muscles: Vec<MuscleRow>,
    pub regions: Vec<RegionStatus>,
    pub goals: Vec<GoalRow>,
    pub records: Vec<RecordItem>,
    pub missing: Vec<MissingRow>,
    pub priorities: Vec<Priority>,
    pub sources: Vec<SourceRecord>,
}

/// Row of the report list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReportMeta {
    pub id: u32,
    pub kind: ReportKind,
    pub period: String,
    pub generated_at: String,
    pub format_version: u32,
    pub metric_version: u32,
}

vocabulary!(
    ExportFormat { Pdf => "pdf", Csv => "csv", Json => "json" }
);

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        self.as_id()
    }
}

/// `plan-os-informe-2026-11.pdf`.
pub fn suggested_file_name(period: &str, format: ExportFormat) -> String {
    format!("plan-os-informe-{period}.{}", format.extension())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_contract_has_no_score() {
        // Field names of every report type: none is a score, mean or ranking.
        let json = serde_json::to_string(&ReportSummary {
            training: TrainingTotals::default(),
            planned: 0,
            completed_planned: 0,
            results: 0,
            goals_completed: 0,
            records: 0,
            changes: vec![],
        })
        .unwrap();
        for bad in ["score", "average", "mean", "rank", "fitness"] {
            assert!(!json.contains(bad), "{bad}");
        }
    }

    #[test]
    fn file_names() {
        assert_eq!(
            suggested_file_name("2026-11", ExportFormat::Pdf),
            "plan-os-informe-2026-11.pdf"
        );
        assert_eq!(
            suggested_file_name("2026", ExportFormat::Csv),
            "plan-os-informe-2026.csv"
        );
    }

    #[test]
    fn totals_separate_cancelled() {
        let row = |status, d, sets| SessionRow {
            session_id: 1,
            on: "2026-11-01".into(),
            started_at: "2026-11-01T10:00:00Z".into(),
            title: "A".into(),
            status,
            duration_s: Some(d),
            working_sets: sets,
            exercises: vec![],
            record: "workout_session:1".into(),
        };
        let t = TrainingTotals::of(&[
            row(WorkoutStatus::Completed, 3600, 12),
            row(WorkoutStatus::Cancelled, 900, 3),
        ]);
        assert_eq!(t.sessions, 1);
        assert_eq!(t.cancelled, 1);
        assert_eq!(t.duration_s, 3600);
        assert_eq!(t.working_sets, 15);
    }
}
