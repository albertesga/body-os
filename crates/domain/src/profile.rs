//! User profile captured by the onboarding and edited from Settings.
//!
//! Units are SI (`height_m`, `body_mass_kg`, `waist_circumference_m`, `*_duration_s`).
//! The UI converts from cm / minutes. Every rule here is re-checked in Rust even if
//! the UI already validated it (CLAUDE.md, IPC boundary).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ValidationError;

/// Declares a closed vocabulary with stable kebab-case ids, serde and TS bindings.
macro_rules! vocabulary {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $id:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
        #[serde(rename_all = "kebab-case")]
        #[ts(export)]
        pub enum $name { $($variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// Stable id stored in the database. Never change an existing one.
            pub fn as_id(self) -> &'static str {
                match self { $($name::$variant => $id),+ }
            }

            pub fn from_id(id: &str) -> Option<Self> {
                match id { $($id => Some($name::$variant),)+ _ => None }
            }
        }
    };
}

vocabulary!(
    /// Optional; `None` in the profile means "not provided".
    Sex { Female => "female", Male => "male" }
);

vocabulary!(
    /// Training experience. Cut-off of 6 months for beginner comes from the
    /// `training-programming` skill; the 3-year cut-off is a practical convention
    /// without verified reference.
    TrainingExperience {
        None => "none",
        Beginner => "beginner",
        Intermediate => "intermediate",
        Advanced => "advanced",
    }
);

vocabulary!(
    /// Equipment ids reuse the `exercise-library` vocabulary where it exists.
    EquipmentId {
        FullGym => "full-gym",
        Dumbbell => "dumbbell",
        Barbell => "barbell",
        Machine => "machine",
        Cable => "cable",
        Kettlebell => "kettlebell",
        Band => "band",
        PullUpBar => "pull-up-bar",
        DipBars => "dip-bars",
        MedicineBall => "medicine-ball",
        PlyoBox => "plyo-box",
        Bodyweight => "bodyweight",
    }
);

vocabulary!(
    GoalId {
        HealthLongevity => "health-longevity",
        Strength => "strength",
        Hypertrophy => "hypertrophy",
        Power => "power",
        Speed => "speed",
        CardiorespiratoryEndurance => "cardiorespiratory-endurance",
        Agility => "agility",
        Mobility => "mobility",
        Calisthenics => "calisthenics",
        BodyControl => "body-control",
    }
);

vocabulary!(
    /// ISO 8601 weekday (Monday = 1).
    Weekday {
        Monday => "monday",
        Tuesday => "tuesday",
        Wednesday => "wednesday",
        Thursday => "thursday",
        Friday => "friday",
        Saturday => "saturday",
        Sunday => "sunday",
    }
);

impl Weekday {
    pub fn iso_number(self) -> u8 {
        self as u8 + 1
    }

    pub fn from_iso_number(n: u8) -> Option<Self> {
        Self::ALL.get(usize::from(n).checked_sub(1)?).copied()
    }
}

/// Validation ranges. Mirrored in `src/features/onboarding/limits.ts` for instant UI
/// feedback; Rust is authoritative. Ranges are input plausibility bounds, not
/// physiological thresholds (no reference needed, none claimed). Ages 16-17 are
/// accepted; any future screening or intense plan must treat minors separately
/// (CLAUDE.md, rule 4).
pub mod limits {
    pub const NAME_MAX_CHARS: usize = 60;
    pub const AGE_MIN: u8 = 16;
    pub const AGE_MAX: u8 = 100;
    pub const HEIGHT_M_MIN: f64 = 1.0;
    pub const HEIGHT_M_MAX: f64 = 2.5;
    pub const BODY_MASS_KG_MIN: f64 = 30.0;
    pub const BODY_MASS_KG_MAX: f64 = 300.0;
    pub const WAIST_M_MIN: f64 = 0.4;
    pub const WAIST_M_MAX: f64 = 2.0;
    pub const SESSION_S_MIN: u32 = 10 * 60;
    pub const SESSION_S_MAX: u32 = 4 * 60 * 60;
}

/// Payload of `save_user_profile`: the whole onboarding (all four steps).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserProfileInput {
    pub display_name: String,
    pub age_years: u8,
    pub sex: Option<Sex>,
    pub height_m: f64,
    pub body_mass_kg: f64,
    pub waist_circumference_m: Option<f64>,
    pub training_experience: TrainingExperience,
    pub equipment: Vec<EquipmentId>,
    pub goals: Vec<GoalId>,
    pub primary_goal: GoalId,
    pub available_days: Vec<Weekday>,
    pub preferred_session_duration_s: u32,
    pub max_session_duration_s: u32,
}

/// Stored profile as returned to the UI. Timestamps are ISO 8601 UTC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserProfile {
    pub display_name: String,
    pub age_years: u8,
    /// When the age was declared, so it can be derived later without a birth date.
    pub age_recorded_at: String,
    pub sex: Option<Sex>,
    pub height_m: f64,
    pub body_mass_kg: f64,
    pub waist_circumference_m: Option<f64>,
    pub training_experience: TrainingExperience,
    pub equipment: Vec<EquipmentId>,
    pub goals: Vec<GoalId>,
    pub primary_goal: GoalId,
    pub available_days: Vec<Weekday>,
    pub preferred_session_duration_s: u32,
    pub max_session_duration_s: u32,
    pub onboarding_completed_at: String,
    pub created_at: String,
    pub updated_at: String,
}

fn in_range(field: &str, value: f64, min: f64, max: f64, msg: &str) -> Result<(), ValidationError> {
    if value.is_finite() && (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(ValidationError::new(field, msg))
    }
}

fn sorted_unique<T: Ord>(mut v: Vec<T>) -> Vec<T> {
    v.sort();
    v.dedup();
    v
}

impl UserProfileInput {
    /// Checks every rule and returns a normalized copy (trimmed name, sorted and
    /// de-duplicated lists). Returns the first broken rule.
    pub fn validate(self) -> Result<Self, ValidationError> {
        use limits::*;

        let display_name = self.display_name.trim().to_string();
        if display_name.is_empty() {
            return Err(ValidationError::new(
                "display_name",
                "El nombre es obligatorio.",
            ));
        }
        let is_unsafe = |c: char| {
            c.is_control()
                || ('\u{202A}'..='\u{202E}').contains(&c)
                || ('\u{2066}'..='\u{2069}').contains(&c)
        };
        if display_name.chars().any(is_unsafe) {
            return Err(ValidationError::new(
                "display_name",
                "El nombre contiene caracteres no permitidos.",
            ));
        }
        if display_name.chars().count() > NAME_MAX_CHARS {
            return Err(ValidationError::new(
                "display_name",
                format!("El nombre admite como máximo {NAME_MAX_CHARS} caracteres."),
            ));
        }
        if !(AGE_MIN..=AGE_MAX).contains(&self.age_years) {
            return Err(ValidationError::new(
                "age_years",
                format!("La edad debe estar entre {AGE_MIN} y {AGE_MAX} años."),
            ));
        }
        in_range(
            "height_m",
            self.height_m,
            HEIGHT_M_MIN,
            HEIGHT_M_MAX,
            "La altura debe estar entre 100 y 250 cm.",
        )?;
        in_range(
            "body_mass_kg",
            self.body_mass_kg,
            BODY_MASS_KG_MIN,
            BODY_MASS_KG_MAX,
            "El peso debe estar entre 30 y 300 kg.",
        )?;
        if let Some(waist) = self.waist_circumference_m {
            in_range(
                "waist_circumference_m",
                waist,
                WAIST_M_MIN,
                WAIST_M_MAX,
                "La cintura debe estar entre 40 y 200 cm.",
            )?;
        }

        let equipment = sorted_unique(self.equipment);
        if equipment.is_empty() {
            return Err(ValidationError::new(
                "equipment",
                "Marca al menos una opción (puede ser «Sin material»).",
            ));
        }

        let goals = sorted_unique(self.goals);
        if goals.is_empty() {
            return Err(ValidationError::new("goals", "Elige al menos un objetivo."));
        }
        if !goals.contains(&self.primary_goal) {
            return Err(ValidationError::new(
                "primary_goal",
                "El objetivo principal debe estar entre los objetivos elegidos.",
            ));
        }

        let available_days = sorted_unique(self.available_days);
        if available_days.is_empty() {
            return Err(ValidationError::new(
                "available_days",
                "Elige al menos un día disponible.",
            ));
        }

        let session_range = SESSION_S_MIN..=SESSION_S_MAX;
        if !session_range.contains(&self.preferred_session_duration_s) {
            return Err(ValidationError::new(
                "preferred_session_duration_s",
                "La duración preferida debe estar entre 10 minutos y 4 horas.",
            ));
        }
        if !session_range.contains(&self.max_session_duration_s) {
            return Err(ValidationError::new(
                "max_session_duration_s",
                "La duración máxima debe estar entre 10 minutos y 4 horas.",
            ));
        }
        if self.preferred_session_duration_s > self.max_session_duration_s {
            return Err(ValidationError::new(
                "preferred_session_duration_s",
                "La duración preferida no puede superar la máxima.",
            ));
        }

        Ok(Self {
            display_name,
            equipment,
            goals,
            available_days,
            ..self
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn valid_input() -> UserProfileInput {
        UserProfileInput {
            display_name: "  Alex ".into(),
            age_years: 34,
            sex: None,
            height_m: 1.78,
            body_mass_kg: 74.5,
            waist_circumference_m: Some(0.82),
            training_experience: TrainingExperience::Intermediate,
            equipment: vec![
                EquipmentId::PullUpBar,
                EquipmentId::Dumbbell,
                EquipmentId::Band,
                EquipmentId::Dumbbell,
            ],
            goals: vec![GoalId::Strength, GoalId::Mobility, GoalId::Hypertrophy],
            primary_goal: GoalId::Hypertrophy,
            available_days: vec![Weekday::Friday, Weekday::Monday, Weekday::Wednesday],
            preferred_session_duration_s: 3600,
            max_session_duration_s: 5400,
        }
    }

    fn field_of(r: Result<UserProfileInput, ValidationError>) -> String {
        r.expect_err("should fail").field
    }

    #[test]
    fn valid_input_is_normalized() {
        let v = valid_input().validate().unwrap();
        assert_eq!(v.display_name, "Alex");
        assert_eq!(
            v.equipment,
            vec![
                EquipmentId::Dumbbell,
                EquipmentId::Band,
                EquipmentId::PullUpBar
            ]
        );
        assert_eq!(
            v.goals,
            vec![GoalId::Strength, GoalId::Hypertrophy, GoalId::Mobility]
        );
        assert_eq!(
            v.available_days,
            vec![Weekday::Monday, Weekday::Wednesday, Weekday::Friday]
        );
        assert_eq!(v.primary_goal, GoalId::Hypertrophy);
    }

    #[test]
    fn optional_fields_may_be_empty() {
        let mut i = valid_input();
        i.sex = None;
        i.waist_circumference_m = None;
        assert!(i.validate().is_ok());
    }

    #[test]
    fn name_is_required() {
        let mut i = valid_input();
        i.display_name = "   ".into();
        assert_eq!(field_of(i.validate()), "display_name");
        for bad in ["Al\u{0}ex", "Al\nex", "Alex\u{202E}gnp"] {
            let mut i = valid_input();
            i.display_name = bad.into();
            assert_eq!(field_of(i.validate()), "display_name", "{bad:?}");
        }
    }

    #[test]
    fn out_of_range_values_are_rejected() {
        type Mutation = fn(&mut UserProfileInput);
        let cases: Vec<(Mutation, &str)> = vec![
            (|i| i.age_years = 15, "age_years"),
            (|i| i.age_years = 101, "age_years"),
            (|i| i.height_m = 0.99, "height_m"),
            (|i| i.height_m = 2.51, "height_m"),
            (|i| i.height_m = f64::NAN, "height_m"),
            (|i| i.body_mass_kg = 29.9, "body_mass_kg"),
            (|i| i.body_mass_kg = 300.1, "body_mass_kg"),
            (
                |i| i.waist_circumference_m = Some(0.39),
                "waist_circumference_m",
            ),
            (
                |i| i.waist_circumference_m = Some(2.01),
                "waist_circumference_m",
            ),
        ];
        for (mutate, field) in cases {
            let mut i = valid_input();
            mutate(&mut i);
            assert_eq!(field_of(i.validate()), field);
        }
    }

    #[test]
    fn range_bounds_are_inclusive() {
        let mut i = valid_input();
        i.age_years = 16;
        i.height_m = 2.5;
        i.body_mass_kg = 30.0;
        i.waist_circumference_m = Some(2.0);
        i.preferred_session_duration_s = 600;
        i.max_session_duration_s = 14400;
        assert!(i.validate().is_ok());
    }

    #[test]
    fn at_least_one_equipment() {
        let mut i = valid_input();
        i.equipment.clear();
        assert_eq!(field_of(i.validate()), "equipment");
    }

    #[test]
    fn primary_goal_must_be_selected() {
        let mut i = valid_input();
        i.primary_goal = GoalId::Speed;
        assert_eq!(field_of(i.validate()), "primary_goal");
        let mut i = valid_input();
        i.goals.clear();
        assert_eq!(field_of(i.validate()), "goals");
    }

    #[test]
    fn availability_rules() {
        let mut i = valid_input();
        i.available_days.clear();
        assert_eq!(field_of(i.validate()), "available_days");

        let mut i = valid_input();
        i.preferred_session_duration_s = 5400;
        i.max_session_duration_s = 3600;
        assert_eq!(field_of(i.validate()), "preferred_session_duration_s");

        let mut i = valid_input();
        i.max_session_duration_s = 14401;
        assert_eq!(field_of(i.validate()), "max_session_duration_s");

        let mut i = valid_input();
        i.preferred_session_duration_s = 599;
        assert_eq!(field_of(i.validate()), "preferred_session_duration_s");
    }

    #[test]
    fn vocabulary_ids_roundtrip_and_serialize_kebab_case() {
        for e in EquipmentId::ALL {
            assert_eq!(EquipmentId::from_id(e.as_id()), Some(*e));
            assert_eq!(
                serde_json::to_value(e).unwrap(),
                serde_json::json!(e.as_id())
            );
        }
        for g in GoalId::ALL {
            assert_eq!(GoalId::from_id(g.as_id()), Some(*g));
            assert_eq!(
                serde_json::to_value(g).unwrap(),
                serde_json::json!(g.as_id())
            );
        }
        for t in TrainingExperience::ALL {
            assert_eq!(
                serde_json::to_value(t).unwrap(),
                serde_json::json!(t.as_id())
            );
        }
        for s in Sex::ALL {
            assert_eq!(
                serde_json::to_value(s).unwrap(),
                serde_json::json!(s.as_id())
            );
        }
        assert_eq!(EquipmentId::ALL.len(), 12);
        assert_eq!(GoalId::ALL.len(), 10);
        assert_eq!(EquipmentId::from_id("laser"), None);
    }

    #[test]
    fn weekdays_use_iso_numbers() {
        assert_eq!(Weekday::Monday.iso_number(), 1);
        assert_eq!(Weekday::Sunday.iso_number(), 7);
        for d in Weekday::ALL {
            assert_eq!(Weekday::from_iso_number(d.iso_number()), Some(*d));
        }
        assert_eq!(Weekday::from_iso_number(0), None);
        assert_eq!(Weekday::from_iso_number(8), None);
    }
}
