//! Weight units. Loads are always stored in kilograms (CLAUDE.md: SI internally);
//! pounds are a display and input preference only.
//!
//! 1 lb = 0.45359237 kg exactly (international yard and pound agreement, 1959).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

vocabulary!(
    /// Unit the UI shows and accepts loads in. Storage is always kg.
    WeightUnit { Kg => "kg", Lb => "lb" }
);

// The `vocabulary!` macro cannot take `#[default]`.
#[allow(clippy::derivable_impls)]
impl Default for WeightUnit {
    fn default() -> Self {
        WeightUnit::Kg
    }
}

pub const KG_PER_LB: f64 = 0.453_592_37;
/// Display steps: 0.25 kg or 0.5 lb, so no false decimals are shown.
pub const DISPLAY_STEP_KG: f64 = 0.25;
pub const DISPLAY_STEP_LB: f64 = 0.5;

/// Rounds to grams, the precision loads are stored with.
pub fn round_grams(kg: f64) -> f64 {
    (kg * 1000.0).round() / 1000.0
}

/// Converts a value typed in `unit` to kilograms (rounded to grams).
pub fn to_kg(value: f64, unit: WeightUnit) -> f64 {
    match unit {
        WeightUnit::Kg => round_grams(value),
        WeightUnit::Lb => round_grams(value * KG_PER_LB),
    }
}

/// Converts kilograms to `unit` without rounding.
pub fn from_kg(kg: f64, unit: WeightUnit) -> f64 {
    match unit {
        WeightUnit::Kg => kg,
        WeightUnit::Lb => kg / KG_PER_LB,
    }
}

fn round_to(value: f64, step: f64) -> f64 {
    (value / step).round() * step
}

/// Value to show for a stored load: in `unit`, rounded to its display step.
pub fn display(kg: f64, unit: WeightUnit) -> f64 {
    match unit {
        WeightUnit::Kg => round_to(kg, DISPLAY_STEP_KG),
        WeightUnit::Lb => round_to(from_kg(kg, unit), DISPLAY_STEP_LB),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pounds_are_stored_in_kg_and_shown_back() {
        // Scenario "Registrar en libras": 135 lb → 61.235 kg; shown as 135 lb / 61.25 kg.
        let kg = to_kg(135.0, WeightUnit::Lb);
        assert_eq!(kg, 61.235);
        assert_eq!(display(kg, WeightUnit::Lb), 135.0);
        assert_eq!(display(kg, WeightUnit::Kg), 61.25);
    }

    #[test]
    fn round_trip_is_stable_for_common_loads() {
        for lb in [5.0, 45.0, 95.0, 135.0, 225.0, 315.0, 402.5] {
            assert_eq!(display(to_kg(lb, WeightUnit::Lb), WeightUnit::Lb), lb);
        }
        for kg in [2.5, 20.0, 61.25, 102.5, 140.0] {
            assert_eq!(display(to_kg(kg, WeightUnit::Kg), WeightUnit::Kg), kg);
        }
    }

    #[test]
    fn changing_unit_does_not_change_stored_value() {
        let kg = to_kg(100.0, WeightUnit::Kg);
        let shown_lb = display(kg, WeightUnit::Lb);
        assert_eq!(shown_lb, 220.5);
        assert_eq!(kg, 100.0);
    }
}
