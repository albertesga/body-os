//! Monthly Assessment: a module independent from training. Measuring is not training:
//! nothing here reads or writes workout logs. It only reuses the Epley e1RM rule of
//! `workout::e1rm` so strength estimates stay comparable.
//!
//! - `catalog`: bundled metrics (`data/assessments/metrics.json`) and sources with
//!   their verification status (`data/assessments/sources.json`).
//! - `custom`: the user's own metrics (always "personal").
//! - `result`: validation and scoring of a measurement.
//! - `compare`: comparison references and the measurement-error verdict.
//! - `readiness`: pre-test check before maximal tests.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub mod catalog;
pub mod compare;
pub mod custom;
pub mod readiness;
pub mod result;

pub use catalog::{AssessmentCatalog, MetricDef, MetricText, Reliability, Source};

vocabulary!(
    /// Categories A–H of the prompt.
    MetricCategory {
        StrengthEndurance => "strength-endurance",
        PowerJumps => "power-jumps",
        SpeedAgility => "speed-agility",
        Cardio => "cardio",
        Mobility => "mobility",
        BalanceCoordination => "balance-coordination",
        BodyComposition => "body-composition",
        SkillsCalisthenics => "skills-calisthenics",
    }
);

vocabulary!(
    /// Validated: published reliability or validity, verified. Estimate: derived from a
    /// model. Personal: no verified validation, or created by the user.
    EvidenceClass {
        Validated => "validated",
        Estimate => "estimate",
        Personal => "personal",
    }
);

vocabulary!(
    /// Unit shown and typed in the UI. Storage uses the SI unit of [`Self::si_factor`].
    DisplayUnit {
        Kg => "kg",
        Cm => "cm",
        M => "m",
        S => "s",
        Reps => "reps",
        Bpm => "bpm",
        MlKgMin => "ml-kg-min",
        Deg => "deg",
        Level => "level",
    }
);

impl DisplayUnit {
    /// SI value = display value × factor.
    pub fn si_factor(self) -> f64 {
        match self {
            DisplayUnit::Cm => 0.01,
            _ => 1.0,
        }
    }

    pub fn to_si(self, v: f64) -> f64 {
        v * self.si_factor()
    }

    /// Counts and levels are whole numbers.
    pub fn is_integer(self) -> bool {
        matches!(self, DisplayUnit::Reps | DisplayUnit::Level)
    }
}

vocabulary!(
    Direction {
        HigherBetter => "higher-better",
        LowerBetter => "lower-better",
        Neutral => "neutral",
    }
);

vocabulary!(
    /// Max tests need the pre-test check. Non-fatiguing ones can be done any day.
    Intensity {
        Max => "max",
        Submax => "submax",
        NonFatiguing => "non-fatiguing",
    }
);

vocabulary!(
    /// Shape of the recording form: single value; attempts scored by best and/or mean;
    /// strength sets (load, reps, RIR) scored by e1RM; max clean reps.
    MetricKind {
        Single => "single",
        Attempts => "attempts",
        LoadReps => "load-reps",
        Reps => "reps",
    }
);

vocabulary!(
    Scoring {
        Single => "single",
        Best => "best",
        Mean => "mean",
        BestAndMean => "best-and-mean",
    }
);

vocabulary!(
    /// Default of the app, not evidence.
    Frequency {
        Monthly => "monthly",
        Quarterly => "quarterly",
    }
);

vocabulary!(
    MeasurementSource {
        Lab => "lab",
        Field => "field",
        Manual => "manual",
        Wearable => "wearable",
        Formula => "formula",
        BiaScale => "bia-scale",
    }
);

impl MeasurementSource {
    pub fn value_kind(self) -> ValueKind {
        match self {
            MeasurementSource::Lab | MeasurementSource::Field | MeasurementSource::Manual => {
                ValueKind::Measured
            }
            _ => ValueKind::Estimated,
        }
    }
}

vocabulary!(
    ValueKind {
        Measured => "measured",
        Estimated => "estimated",
    }
);

vocabulary!(
    /// Extra fields a metric asks for.
    ExtraField {
        BodyMass => "body-mass",
        ExternalLoad => "external-load",
        GripType => "grip-type",
        TimingMethod => "timing-method",
    }
);

vocabulary!(
    Side {
        None => "none",
        Left => "left",
        Right => "right",
    }
);

vocabulary!(
    GripType {
        Pronated => "pronated",
        Supinated => "supinated",
        Mixed => "mixed",
        Straps => "straps",
    }
);

vocabulary!(
    TimingMethod {
        Photocells => "photocells",
        ContactMat => "contact-mat",
        VideoApp => "video-app",
        Stopwatch => "stopwatch",
        Other => "other",
    }
);

vocabulary!(
    /// Why an attempt stopped early. Symptoms always invalidate the attempt.
    StopReason {
        Symptoms => "symptoms",
        Pain => "pain",
        Technique => "technique",
    }
);

vocabulary!(
    ReliabilityStatistic {
        Icc => "icc",
        CvPercent => "cv-percent",
        TypicalError => "typical-error",
        Sem => "sem",
        Mdc95 => "mdc95",
        Mdc90 => "mdc90",
    }
);

vocabulary!(
    /// Verified (V): checked online on `verified_on`. Pending (C): its numbers are hidden.
    SourceStatus { Verified => "verified", Pending => "pending" }
);

/// Ids of the user's metrics start with this prefix, so they never clash with the catalog.
pub const CUSTOM_METRIC_PREFIX: &str = "custom-";

pub fn is_kebab_case(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// What the UI and the scoring need to know about any metric, catalog or custom.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MetricSpec {
    pub id: String,
    pub name: String,
    pub category: MetricCategory,
    pub evidence_class: EvidenceClass,
    pub display_unit: DisplayUnit,
    pub range_si: Range,
    pub direction: Direction,
    pub per_side: bool,
    pub intensity: Intensity,
    pub kind: MetricKind,
    pub attempts: Option<AttemptLimits>,
    pub scoring: Scoring,
    pub measurement_sources: Vec<MeasurementSource>,
    pub extras: Vec<ExtraField>,
    /// Catalog version or custom-metric version the spec comes from.
    pub version: u32,
    pub origin: MetricOrigin,
}

vocabulary!(
    MetricOrigin { Catalog => "catalog", Custom => "custom" }
);

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Range {
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AttemptLimits {
    pub min: u32,
    pub max: u32,
}
