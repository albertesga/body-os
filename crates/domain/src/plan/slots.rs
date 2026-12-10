//! Slots of the generated routines: which movement patterns and primary muscles
//! fill each one. The catalog's patterns are coarse (`isolation-lower` covers leg
//! curls, leg extensions and calf raises), so slots also filter by primary muscle.
//! Slot lists and their order are Tito's product decision (prompt 3); main slots go
//! first because ACSM 2026 places exercises for strength at the start of a session.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::SlotId;
use crate::exercise::{Exercise, MovementPattern, Participation};

vocabulary!(
    /// Main (multi-joint, first in the session) or accessory (after the main ones).
    SlotRole { Main => "main", Accessory => "accessory" }
);

pub struct SlotSpec {
    pub id: SlotId,
    pub role: SlotRole,
    /// Spanish label shown in the UI.
    pub label: &'static str,
    /// Allowed patterns, in order of preference.
    pub patterns: &'static [MovementPattern],
    /// At least one of these must be a primary muscle of the exercise.
    pub primary_any: &'static [&'static str],
    /// Optional slots are filled only from the user's own selection.
    pub optional: bool,
}

use MovementPattern as P;

const CORE_MUSCLES: &[&str] = &["rectus-abdominis", "obliques", "transversus-abdominis"];

pub const SLOTS: &[SlotSpec] = &[
    SlotSpec {
        id: SlotId::HorizontalPush,
        role: SlotRole::Main,
        label: "Empuje horizontal",
        patterns: &[P::HorizontalPush],
        primary_any: &["pectoralis-major"],
        optional: false,
    },
    SlotSpec {
        id: SlotId::VerticalPull,
        role: SlotRole::Main,
        label: "Tracción vertical",
        patterns: &[P::VerticalPull],
        primary_any: &["latissimus-dorsi"],
        optional: false,
    },
    SlotSpec {
        id: SlotId::KneeDominant,
        role: SlotRole::Main,
        label: "Dominante de rodilla",
        patterns: &[P::Squat, P::Lunge],
        primary_any: &["quadriceps"],
        optional: false,
    },
    SlotSpec {
        id: SlotId::KneeFlexion,
        role: SlotRole::Accessory,
        label: "Flexión de rodilla",
        patterns: &[P::IsolationLower],
        primary_any: &["hamstrings"],
        optional: false,
    },
    SlotSpec {
        id: SlotId::Calf,
        role: SlotRole::Accessory,
        label: "Pantorrilla",
        patterns: &[P::IsolationLower],
        primary_any: &["gastrocnemius", "soleus"],
        optional: false,
    },
    SlotSpec {
        id: SlotId::Accessory,
        role: SlotRole::Accessory,
        label: "Accesorio opcional",
        patterns: &[P::IsolationUpper],
        primary_any: &[
            "deltoid-lateral",
            "deltoid-posterior",
            "biceps-brachii",
            "brachialis",
            "triceps-brachii",
            "pectoralis-major",
            "latissimus-dorsi",
            "trapezius",
        ],
        optional: true,
    },
    SlotSpec {
        id: SlotId::HipExtension,
        role: SlotRole::Main,
        label: "Extensión de cadera",
        patterns: &[P::Hinge],
        primary_any: &["gluteus-maximus", "hamstrings"],
        optional: false,
    },
    SlotSpec {
        id: SlotId::UpperPush,
        role: SlotRole::Main,
        label: "Empuje horizontal o vertical",
        patterns: &[P::VerticalPush, P::HorizontalPush],
        primary_any: &["pectoralis-major", "deltoid-anterior"],
        optional: false,
    },
    SlotSpec {
        id: SlotId::HorizontalPull,
        role: SlotRole::Main,
        label: "Tracción horizontal",
        patterns: &[P::HorizontalPull],
        primary_any: &["latissimus-dorsi", "rhomboids"],
        optional: false,
    },
    SlotSpec {
        id: SlotId::KneeExtension,
        role: SlotRole::Accessory,
        label: "Extensión de rodilla",
        patterns: &[P::IsolationLower, P::Lunge],
        primary_any: &["quadriceps"],
        optional: false,
    },
    SlotSpec {
        id: SlotId::ShouldersArms,
        role: SlotRole::Accessory,
        label: "Hombros o brazos",
        patterns: &[P::IsolationUpper],
        primary_any: &[
            "deltoid-lateral",
            "deltoid-posterior",
            "biceps-brachii",
            "brachialis",
            "triceps-brachii",
        ],
        optional: false,
    },
    SlotSpec {
        id: SlotId::Core,
        role: SlotRole::Accessory,
        label: "Core o estabilidad",
        patterns: &[
            P::AntiExtension,
            P::AntiRotation,
            P::AntiLateralFlexion,
            P::TrunkFlexion,
            P::Carry,
            P::Rotation,
        ],
        primary_any: CORE_MUSCLES,
        optional: false,
    },
];

/// Workout A slots, in session order.
pub const ROUTINE_A: &[SlotId] = &[
    SlotId::HorizontalPush,
    SlotId::VerticalPull,
    SlotId::KneeDominant,
    SlotId::KneeFlexion,
    SlotId::Calf,
    SlotId::Accessory,
];

/// Workout B slots, in session order.
pub const ROUTINE_B: &[SlotId] = &[
    SlotId::HipExtension,
    SlotId::UpperPush,
    SlotId::HorizontalPull,
    SlotId::KneeExtension,
    SlotId::Calf,
    SlotId::ShouldersArms,
    SlotId::Core,
];

pub fn slot_spec(id: SlotId) -> &'static SlotSpec {
    SLOTS
        .iter()
        .find(|s| s.id == id)
        .expect("every slot id has a spec")
}

impl SlotSpec {
    /// Pattern preference rank, `None` when the exercise does not fit.
    pub fn fit(&self, e: &Exercise) -> Option<usize> {
        let rank = self.patterns.iter().position(|p| *p == e.pattern)?;
        e.muscles
            .iter()
            .any(|m| {
                m.participation == Participation::Primary
                    && self.primary_any.contains(&m.muscle_id.as_str())
            })
            .then_some(rank)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::{ExerciseCatalog, ExerciseLookup};

    fn fits(slot: SlotId, id: &str) -> bool {
        slot_spec(slot)
            .fit(ExerciseCatalog::bundled().exercise(id).unwrap())
            .is_some()
    }

    #[test]
    fn every_slot_has_a_spec_and_slots_are_unique() {
        for s in SlotId::ALL {
            assert_eq!(slot_spec(*s).id, *s);
        }
        assert_eq!(SLOTS.len(), SlotId::ALL.len());
    }

    #[test]
    fn coarse_patterns_are_split_by_primary_muscle() {
        assert!(fits(SlotId::KneeFlexion, "lying-leg-curl"));
        assert!(!fits(SlotId::KneeFlexion, "leg-extension"));
        assert!(fits(SlotId::KneeExtension, "leg-extension"));
        assert!(fits(SlotId::Calf, "standing-calf-raise"));
        assert!(!fits(SlotId::Calf, "lying-leg-curl"));
        assert!(fits(SlotId::KneeDominant, "barbell-back-squat"));
        assert!(fits(SlotId::HipExtension, "barbell-romanian-deadlift"));
        assert!(fits(SlotId::Core, "front-plank"));
        assert!(!fits(SlotId::Core, "farmers-carry"));
        assert!(!fits(SlotId::HorizontalPull, "face-pull"));
        assert!(!fits(SlotId::ShouldersArms, "wrist-curl"));
    }

    #[test]
    fn main_slots_come_first_in_both_routines() {
        for routine in [ROUTINE_A, ROUTINE_B] {
            let roles: Vec<_> = routine.iter().map(|s| slot_spec(*s).role).collect();
            let first_acc = roles
                .iter()
                .position(|r| *r == SlotRole::Accessory)
                .unwrap();
            assert!(roles[first_acc..].iter().all(|r| *r == SlotRole::Accessory));
        }
    }
}
