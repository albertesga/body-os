use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Kinds of measurement that can be imported. Internal unit is SI (see `units`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    RestingHeartRate,
    Vo2maxEstimate,
    Hrv,
    BodyMass,
    HeartRate,
    Steps,
    DistanceWalkRun,
    ActiveEnergy,
    ExerciseTime,
}

pub const ALL_KINDS: [Kind; 9] = [
    Kind::RestingHeartRate,
    Kind::Vo2maxEstimate,
    Kind::Hrv,
    Kind::BodyMass,
    Kind::HeartRate,
    Kind::Steps,
    Kind::DistanceWalkRun,
    Kind::ActiveEnergy,
    Kind::ExerciseTime,
];

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::RestingHeartRate => "resting_heart_rate",
            Kind::Vo2maxEstimate => "vo2max_estimate",
            Kind::Hrv => "hrv",
            Kind::BodyMass => "body_mass",
            Kind::HeartRate => "heart_rate",
            Kind::Steps => "steps",
            Kind::DistanceWalkRun => "distance_walk_run",
            Kind::ActiveEnergy => "active_energy",
            Kind::ExerciseTime => "exercise_time",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        ALL_KINDS.into_iter().find(|k| k.as_str() == s)
    }

    /// Dense kinds (one value every few seconds or minutes) are stored as daily
    /// aggregates per source; sparse ones one row per record.
    pub fn is_dense(self) -> bool {
        matches!(
            self,
            Kind::HeartRate
                | Kind::Steps
                | Kind::DistanceWalkRun
                | Kind::ActiveEnergy
                | Kind::ExerciseTime
        )
    }

    /// Internal SI unit.
    pub fn si_unit(self) -> &'static str {
        match self {
            Kind::RestingHeartRate | Kind::HeartRate => "bpm",
            Kind::Vo2maxEstimate => "ml/kg/min",
            Kind::Hrv => "ms",
            Kind::BodyMass => "kg",
            Kind::Steps => "count",
            Kind::DistanceWalkRun => "m",
            Kind::ActiveEnergy => "kJ",
            Kind::ExerciseTime => "s",
        }
    }
}

/// What the user can consent to: a measurement kind or whole activities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum DataKind {
    RestingHeartRate,
    Vo2maxEstimate,
    Hrv,
    BodyMass,
    HeartRate,
    Steps,
    DistanceWalkRun,
    ActiveEnergy,
    ExerciseTime,
    Activity,
    Sleep,
}

impl DataKind {
    pub fn of(kind: Kind) -> DataKind {
        match kind {
            Kind::RestingHeartRate => DataKind::RestingHeartRate,
            Kind::Vo2maxEstimate => DataKind::Vo2maxEstimate,
            Kind::Hrv => DataKind::Hrv,
            Kind::BodyMass => DataKind::BodyMass,
            Kind::HeartRate => DataKind::HeartRate,
            Kind::Steps => DataKind::Steps,
            Kind::DistanceWalkRun => DataKind::DistanceWalkRun,
            Kind::ActiveEnergy => DataKind::ActiveEnergy,
            Kind::ExerciseTime => DataKind::ExerciseTime,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            DataKind::Activity => "activity",
            DataKind::RestingHeartRate => "resting_heart_rate",
            DataKind::Vo2maxEstimate => "vo2max_estimate",
            DataKind::Hrv => "hrv",
            DataKind::BodyMass => "body_mass",
            DataKind::HeartRate => "heart_rate",
            DataKind::Steps => "steps",
            DataKind::DistanceWalkRun => "distance_walk_run",
            DataKind::ActiveEnergy => "active_energy",
            DataKind::ExerciseTime => "exercise_time",
            DataKind::Sleep => "sleep",
        }
    }
}

/// HRV is not one metric: SDNN (what HealthKit exposes) and RMSSD never compare; the method is stored with each value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum HrvMethod {
    Sdnn,
    Rmssd,
}

impl HrvMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            HrvMethod::Sdnn => "sdnn",
            HrvMethod::Rmssd => "rmssd",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "sdnn" => Some(HrvMethod::Sdnn),
            "rmssd" => Some(HrvMethod::Rmssd),
            _ => None,
        }
    }
}

/// One measurement. `value_si` is normalized; `raw_*` is exactly what the file said.
#[derive(Debug, Clone, PartialEq)]
pub struct SampleIn {
    pub kind: Kind,
    pub start_utc: String,
    pub end_utc: Option<String>,
    pub local_day: String,
    pub value_si: f64,
    pub raw_value: String,
    pub raw_unit: String,
    pub source_name: String,
    pub hrv_method: Option<HrvMethod>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActivityIn {
    pub sport: String,
    pub start_utc: String,
    pub local_day: String,
    pub duration_s: f64,
    pub distance_m: Option<f64>,
    pub energy_kj: Option<f64>,
    pub avg_hr: Option<f64>,
    pub max_hr: Option<f64>,
    pub ascent_m: Option<f64>,
    pub source_name: String,
    /// How the summary was obtained (e.g. "distance summed from track points").
    pub origin_note: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Record {
    Sample(SampleIn),
    Activity(ActivityIn),
    /// One sleep-analysis interval; `prepare` folds them into nights.
    Sleep(SleepIn),
}

/// Categories of a sleep-analysis sample. Apple gives one value per sample; `InBed`
/// overlaps the detailed ones, which do not overlap each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SleepCategory {
    InBed,
    Awake,
    Core,
    Deep,
    Rem,
    Unspecified,
}

impl SleepCategory {
    pub fn is_asleep(self) -> bool {
        matches!(
            self,
            Self::Core | Self::Deep | Self::Rem | Self::Unspecified
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SleepIn {
    pub category: SleepCategory,
    /// Unix seconds (UTC).
    pub start: i64,
    pub end: i64,
    /// Local day of `end`, in the zone the file recorded for that instant.
    pub end_day: String,
    pub source_name: String,
}

/// One night of one source, in seconds. Product rules, not physiological ones: a session
/// is a run of samples with gaps of at most two hours, and the night is the local day on
/// which the session ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SleepNight {
    pub local_day: String,
    pub source_name: String,
    pub in_bed_s: i64,
    pub asleep_s: i64,
    pub core_s: i64,
    pub deep_s: i64,
    pub rem_s: i64,
    pub unspecified_s: i64,
    pub awake_s: i64,
    pub sessions: u32,
}

/// Why one record was rejected (the rest of the file continues).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum RejectReason {
    InvalidValue,
    InvalidTimestamp,
    UnknownUnit,
    OutOfRange,
    MissingField,
    UnknownKind,
    NoSession,
    EntityIgnored,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RejectCount {
    pub reason: RejectReason,
    pub count: u64,
    /// First record/row numbers (1-based), never their content.
    pub first_at: Vec<u64>,
}

/// What an adapter emits while reading.
pub enum Item {
    Record(Record),
    Rejected { reason: RejectReason, at: u64 },
}

pub trait Sink {
    /// Returning an error aborts the read (cancellation, row limit).
    fn push(&mut self, item: Item) -> Result<(), crate::ImportError>;
}

// --- mapping (CSV and generic JSON) ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Decimal {
    Dot,
    Comma,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ColumnMap {
    pub column: String,
    pub kind: Kind,
    /// Unit used in the file (`kg`, `lb`, `bpm`, `kcal`…). Validated against a list.
    pub unit: String,
    /// Required when `kind` is `hrv`.
    pub hrv_method: Option<HrvMethod>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Mapping {
    pub timestamp_column: String,
    /// Offset (minutes east of UTC) for timestamps without a zone.
    pub timezone_offset_min: i32,
    pub decimal: Decimal,
    pub source_name: String,
    pub columns: Vec<ColumnMap>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ColumnInfo {
    pub name: String,
    /// Up to 3 example values from the first rows.
    pub examples: Vec<String>,
}
