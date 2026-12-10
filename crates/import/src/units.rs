//! Unit conversion by allow-list. An unknown unit rejects the value; nothing is guessed.

use crate::model::Kind;

/// Units accepted for each kind, as written in files (case-insensitive).
pub fn accepted_units(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::RestingHeartRate | Kind::HeartRate => &["bpm", "count/min"],
        Kind::Vo2maxEstimate => &["ml/kg/min", "mL/min·kg", "ml/(kg·min)"],
        Kind::Hrv => &["ms"],
        Kind::BodyMass => &["kg", "lb", "g"],
        Kind::Steps => &["count", "steps"],
        Kind::DistanceWalkRun => &["m", "km", "mi", "ft", "yd"],
        Kind::ActiveEnergy => &["kj", "j", "kcal"],
        Kind::ExerciseTime => &["s", "min", "h"],
    }
}

pub fn is_accepted(kind: Kind, unit: &str) -> bool {
    let u = unit.trim().to_lowercase();
    accepted_units(kind).iter().any(|a| a.to_lowercase() == u)
}

/// Value in SI for `kind`, or `None` when the unit is not allowed for that kind.
/// kcal (and the food "Cal") are 4.184 kJ (thermochemical calorie).
pub fn to_si(kind: Kind, unit: &str, v: f64) -> Option<f64> {
    if !is_accepted(kind, unit) {
        return None;
    }
    let u = unit.trim().to_lowercase();
    let f = match (kind, u.as_str()) {
        (Kind::BodyMass, "lb") => 0.453_592_37,
        (Kind::BodyMass, "g") => 0.001,
        (Kind::DistanceWalkRun, "km") => 1000.0,
        (Kind::DistanceWalkRun, "mi") => 1609.344,
        (Kind::DistanceWalkRun, "ft") => 0.3048,
        (Kind::DistanceWalkRun, "yd") => 0.9144,
        (Kind::ActiveEnergy, "j") => 0.001,
        (Kind::ActiveEnergy, "kcal") => 4.184,
        (Kind::ExerciseTime, "min") => 60.0,
        (Kind::ExerciseTime, "h") => 3600.0,
        _ => 1.0,
    };
    Some(v * f)
}

/// Plausibility range per kind for ONE record (product limits to catch unit mistakes,
/// not physiological norms). Body mass matches the assessment module's accepted range.
pub fn plausible(kind: Kind, si: f64) -> bool {
    if !si.is_finite() {
        return false;
    }
    let (lo, hi) = match kind {
        Kind::RestingHeartRate | Kind::HeartRate => (20.0, 260.0),
        Kind::Vo2maxEstimate => (5.0, 100.0),
        Kind::Hrv => (1.0, 500.0),
        Kind::BodyMass => (20.0, 400.0),
        Kind::Steps => (0.0, 100_000.0),
        Kind::DistanceWalkRun => (0.0, 1_000_000.0),
        Kind::ActiveEnergy => (0.0, 100_000.0),
        Kind::ExerciseTime => (0.0, 86_400.0),
    };
    (lo..=hi).contains(&si)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions() {
        assert!((to_si(Kind::BodyMass, "lb", 176.4).unwrap() - 80.01).abs() < 0.01);
        assert!((to_si(Kind::DistanceWalkRun, "mi", 10.0).unwrap() - 16093.44).abs() < 1e-9);
        // "cal" (small calorie) and "Cal" (food) cannot be told apart once lowercased: not accepted.
        assert_eq!(to_si(Kind::ActiveEnergy, "cal", 100.0), None);
        assert!((to_si(Kind::ActiveEnergy, "kcal", 100.0).unwrap() - 418.4).abs() < 1e-9);
        assert_eq!(to_si(Kind::ExerciseTime, "min", 2.0), Some(120.0));
    }

    #[test]
    fn unknown_or_wrong_unit_is_refused() {
        assert_eq!(to_si(Kind::BodyMass, "stone", 12.0), None);
        assert_eq!(to_si(Kind::BodyMass, "bpm", 70.0), None);
    }

    #[test]
    fn plausibility() {
        assert!(plausible(Kind::BodyMass, 80.0));
        assert!(!plausible(Kind::BodyMass, 800.0));
        assert!(!plausible(Kind::RestingHeartRate, f64::NAN));
    }
}
