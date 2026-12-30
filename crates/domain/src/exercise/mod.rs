//! Exercise library: the bundled catalog (`data/exercises/catalog.json`) and the
//! user's own exercises, which live in SQLite and are turned into the same
//! [`Exercise`] shape. The catalog is data, not tables: updating it never touches
//! user data, and user data references catalog exercises by id.
//!
//! Muscle participation (primary, secondary, stabilizer) is a functional
//! classification from joint actions and NSCA technique, never an EMG magnitude:
//! sEMG amplitude is not a direct measure of activation (Vigotsky et al. 2018,
//! Front Physiol 8:985).

mod catalog;
mod coverage;
mod custom;
mod flexibility;
mod prescription;
mod search;
mod selection;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::anatomy::LocalizedName;

pub use catalog::ExerciseCatalog;
pub use coverage::{coverage, Coverage, MuscleCoverage};
pub use custom::{
    CustomExerciseInput, CustomExerciseMuscleInput, CustomExerciseRecord, ValidCustomExercise,
};
pub use flexibility::{
    flexibility_dose, flexibility_doses, FlexibilityDose, FlexibilityMark, FlexibilityRole,
    FlexibilityZone, STRETCH_SESSION_MAX_S,
};
pub use prescription::{
    prescription, prescriptions_for, Prescription, PrescriptionBasis, PrescriptionGoal, ValueRange,
    PRE_EFFORT_STRETCH_MAX_S,
};
pub use search::{available_with, loadable_with, normalize, search, ExerciseFilters};
pub use selection::{
    validate_muscle_selection, ActiveSelection, SelectionEntry, SelectionPeriod, SelectionRole,
};

/// Prefix reserved for the user's own exercises. Catalog ids never use it.
pub const CUSTOM_PREFIX: &str = "custom-";

vocabulary!(
    /// Movement pattern (closed vocabulary of the `exercise-library` skill).
    MovementPattern {
        Squat => "squat",
        Hinge => "hinge",
        Lunge => "lunge",
        HorizontalPush => "horizontal-push",
        VerticalPush => "vertical-push",
        HorizontalPull => "horizontal-pull",
        VerticalPull => "vertical-pull",
        TrunkFlexion => "trunk-flexion",
        AntiLateralFlexion => "anti-lateral-flexion",
        Carry => "carry",
        Rotation => "rotation",
        AntiRotation => "anti-rotation",
        AntiExtension => "anti-extension",
        IsolationUpper => "isolation-upper",
        IsolationLower => "isolation-lower",
        Locomotion => "locomotion",
        CardioMachine => "cardio-machine",
        Mobility => "mobility",
        Jump => "jump",
    }
);

vocabulary!(
    /// Equipment an exercise needs (superset of the profile's `EquipmentId`, minus
    /// the `full-gym` shortcut).
    EquipmentKind {
        Bodyweight => "bodyweight",
        Barbell => "barbell",
        Dumbbell => "dumbbell",
        Kettlebell => "kettlebell",
        Cable => "cable",
        Machine => "machine",
        Band => "band",
        Smith => "smith",
        Rack => "rack",
        Bench => "bench",
        PullUpBar => "pull-up-bar",
        DipBars => "dip-bars",
        MedicineBall => "medicine-ball",
        PlyoBox => "plyo-box",
        Trx => "trx",
        Sled => "sled",
        Bike => "bike",
        Rower => "rower",
        Treadmill => "treadmill",
        Other => "other",
    }
);

impl EquipmentKind {
    /// Accessories that the "only my equipment" filter does not require (the profile
    /// does not ask about them).
    pub fn is_accessory(self) -> bool {
        matches!(self, EquipmentKind::Bench | EquipmentKind::Rack)
    }
}

vocabulary!(Laterality { Bilateral => "bilateral", Unilateral => "unilateral", Alternating => "alternating" });
vocabulary!(LoadType { External => "external", Bodyweight => "bodyweight", Assisted => "assisted", Time => "time", Distance => "distance" });
vocabulary!(ExerciseLevel { Beginner => "beginner", Intermediate => "intermediate", Advanced => "advanced" });
/// What gets recorded per set. Ids are the CLAUDE.md field names (snake_case).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TrackingField {
    LoadKg,
    Reps,
    Rir,
    Rpe,
    DurationS,
    DistanceM,
    HeartRateBpm,
    Side,
}

vocabulary!(
    /// How a muscle takes part in an exercise. Functional, not an activation level.
    Participation { Primary => "primary", Secondary => "secondary", Stabilizer => "stabilizer" }
);
vocabulary!(
    /// Exercise type used to pick an orientative prescription.
    PrescriptionKind {
        CompoundFree => "compound-free",
        Compound => "compound",
        Isolation => "isolation",
        Isometric => "isometric",
        Mobility => "mobility",
        Plyometric => "plyometric",
    }
);

impl PrescriptionKind {
    /// Strength work: its sets count as training volume and cover a muscle. Mobility
    /// and plyometrics are trained for other reasons and never do.
    pub fn is_strength(self) -> bool {
        !matches!(
            self,
            PrescriptionKind::Mobility | PrescriptionKind::Plyometric
        )
    }
}

vocabulary!(ExerciseOrigin { Catalog => "catalog", Custom => "custom" });

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExerciseMuscle {
    pub muscle_id: String,
    pub participation: Participation,
    /// What the muscle does in this exercise (Spanish). Optional for custom exercises.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub function: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SourceRef {
    /// Key of `ExerciseCatalog::sources`.
    pub id: String,
    /// Section or page in the source.
    pub locator: String,
}

vocabulary!(
    /// Which moment of the repetition an execution image shows.
    MediaRole { Start => "start", End => "end", Single => "single" }
);
vocabulary!(
    /// Whether the illustration shows this exact exercise or a close variant.
    MediaMatch { Exact => "exact", Similar => "similar" }
);

/// Licences accepted for third-party illustrations (redistributable, with attribution).
pub const ALLOWED_MEDIA_LICENSES: &[&str] = &["CC0 1.0", "CC BY 4.0", "CC BY-SA 4.0"];

/// Licences accepted for bundled clips. YouTube's "Creative Commons" option was CC BY 3.0
/// until August 2025.
pub const ALLOWED_CLIP_LICENSES: &[&str] = &["CC0 1.0", "CC BY 3.0", "CC BY 4.0", "CC BY-SA 4.0"];

/// Attribution of one bundled illustration or clip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MediaCredit {
    pub creator: String,
    pub source_name: String,
    pub source_url: String,
    pub license: String,
    pub license_url: String,
    /// What was changed from the original (required by CC BY-SA).
    pub changes: String,
    /// Upstream work the image derives from, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on: Option<String>,
}

/// One execution image bundled under `data/exercises/media/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExerciseMedia {
    /// Path relative to `data/exercises/media/`.
    pub file: String,
    pub role: MediaRole,
    #[serde(rename = "match")]
    #[ts(rename = "match")]
    pub match_kind: MediaMatch,
    /// Spanish note shown when the image is a close variant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note_es: Option<String>,
    pub credit: MediaCredit,
}

/// Short silent loop of the whole movement, bundled with the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExerciseClip {
    /// Path relative to `data/exercises/media/`.
    pub file: String,
    pub credit: MediaCredit,
}

/// YouTube tutorial played on demand. Chosen by title, channel and permission to embed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Tutorial {
    pub youtube_id: String,
    pub title: String,
    pub channel: String,
    /// `es` or `en`.
    pub lang: String,
    /// Civil date when it was last checked.
    pub reviewed_on: String,
}

/// Shape of a YouTube video id: 11 characters of `A-Z a-z 0-9 - _`.
pub fn is_youtube_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// What usually goes wrong and how to put it right.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Mistake {
    pub wrong: String,
    pub fix: String,
}

/// How to do an exercise well: practical criteria, never a health promise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Coaching {
    /// Two or three.
    pub mistakes: Vec<Mistake>,
    /// Sign that it is going well.
    pub check: String,
    /// When and how to make it harder.
    pub advance: String,
    /// What it is for on a padel court.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub on_court: Option<String>,
}

/// One exercise, from the catalog or created by the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Exercise {
    pub id: String,
    #[serde(default = "default_origin")]
    pub origin: ExerciseOrigin,
    pub name: LocalizedName,
    pub pattern: MovementPattern,
    /// Alternative equipment sets: the exercise can be done with any one of them, and
    /// each set lists everything it needs.
    pub equipment: Vec<Vec<EquipmentKind>>,
    pub laterality: Laterality,
    pub load_type: LoadType,
    pub level: ExerciseLevel,
    pub tracking: Vec<TrackingField>,
    pub prescription_kind: PrescriptionKind,
    pub muscles: Vec<ExerciseMuscle>,
    pub description: String,
    pub technique: Vec<String>,
    /// Short practical advice: the usual mistake, an easier version or when to do it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub tips: Vec<String>,
    pub requirements: Vec<String>,
    /// Usual mistakes and when to progress (catalog only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub coaching: Option<Coaching>,
    /// Whether it helps to gain flexibility, and how to do it for that (catalog only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub flexibility: Option<FlexibilityMark>,
    /// Execution images (catalog only). Empty when there is no licensed illustration.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ExerciseMedia>>", optional)]
    pub media: Vec<ExerciseMedia>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub clip: Option<ExerciseClip>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tutorial: Option<Tutorial>,
    /// Other videos of the same exercise (technique or common mistakes), after `tutorial`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Tutorial>>", optional)]
    pub more_tutorials: Vec<Tutorial>,
    /// Power or very demanding exercise: the user can choose it, the app never proposes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub only_on_request: Option<bool>,
    pub progressions: Vec<String>,
    pub regressions: Vec<String>,
    pub variants: Vec<String>,
    /// `None` means "no verified source": the UI says so instead of citing anything.
    pub source: Option<SourceRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub deprecated: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub replaced_by: Option<String>,
    /// Custom exercises: catalog exercise it was derived from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on: Option<String>,
    /// Custom exercises: archived (hidden from the library, kept for history).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub archived: Option<bool>,
}

fn default_origin() -> ExerciseOrigin {
    ExerciseOrigin::Catalog
}

impl Exercise {
    pub fn is_deprecated(&self) -> bool {
        self.deprecated.unwrap_or(false)
    }

    /// Every tutorial, the main one first.
    pub fn tutorials(&self) -> impl Iterator<Item = &Tutorial> {
        self.tutorial.iter().chain(&self.more_tutorials)
    }

    pub fn is_only_on_request(&self) -> bool {
        self.only_on_request.unwrap_or(false)
    }

    /// Recorded in seconds instead of repetitions.
    pub fn is_timed(&self) -> bool {
        self.tracking.contains(&TrackingField::DurationS)
    }

    pub fn is_strength(&self) -> bool {
        self.prescription_kind.is_strength()
    }

    pub fn is_archived(&self) -> bool {
        self.archived.unwrap_or(false)
    }

    /// Hidden from the library lists (still resolvable by id for history).
    pub fn is_hidden(&self) -> bool {
        self.is_deprecated() || self.is_archived()
    }

    pub fn participation_of(&self, muscle_id: &str) -> Option<Participation> {
        self.muscles
            .iter()
            .find(|m| m.muscle_id == muscle_id)
            .map(|m| m.participation)
    }
}

/// Looks exercises up by id across the catalog and the user's exercises.
pub trait ExerciseLookup {
    fn exercise(&self, id: &str) -> Option<&Exercise>;
}

/// Catalog plus the user's custom exercises.
pub struct Library<'a> {
    pub catalog: &'a ExerciseCatalog,
    pub custom: &'a [Exercise],
}

impl ExerciseLookup for Library<'_> {
    fn exercise(&self, id: &str) -> Option<&Exercise> {
        if id.starts_with(CUSTOM_PREFIX) {
            self.custom.iter().find(|e| e.id == id)
        } else {
            self.catalog.exercise(id)
        }
    }
}

impl Library<'_> {
    pub fn all(&self) -> impl Iterator<Item = &Exercise> {
        self.catalog.exercises.iter().chain(self.custom.iter())
    }
}

pub(crate) fn is_kebab_case(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
