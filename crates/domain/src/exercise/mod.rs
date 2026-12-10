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
pub use prescription::{
    prescription, prescriptions_for, Prescription, PrescriptionBasis, PrescriptionGoal, ValueRange,
};
pub use search::{available_with, normalize, search, ExerciseFilters};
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
    }
);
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
    pub requirements: Vec<String>,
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
