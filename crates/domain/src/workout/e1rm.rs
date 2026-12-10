//! Estimated one-repetition maximum (e1RM). Always an estimate, never a test.
//!
//! Epley: `1RM = w × (1 + r / 30)`, with `r = reps + RIR` (fitness-assessments skill;
//! Epley 1985 is a classic citation pending verification and is not shown to users).
//! Validity: only external-load exercises, 1–10 effective repetitions
//! (Reynolds, Gordon & Robergs 2006, J Strength Cond Res 20(3):584–592: "no more
//! than 10 repetitions should be used in linear equations"; studied with their own
//! linear equations in bench and leg press, so applying the limit to Epley is a
//! reasonable extrapolation, not a verified result), and sets close to
//! failure (RIR ≤ 2, fitness-assessments). Without RIR the reps done are used and
//! the estimate is flagged, since it may underestimate. RPE is never converted.
//! Comparisons only within one `exercise_id`: the reps–%1RM relation differs
//! between exercises (Nuzzo et al. 2024, Sports Med 54(2):303–321).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::SetValues;

/// Bumped whenever the definition below changes, so stored series can be recomputed.
pub const METRIC_VERSION: u32 = 1;
pub const MAX_EFFECTIVE_REPS: u32 = 10;
pub const MAX_RIR: u32 = 2;

vocabulary!(
    /// Why a set gives no e1RM. The UI shows the reason instead of a number.
    E1rmExclusion {
        Warmup => "warmup",
        NotExternalLoad => "not-external-load",
        NoLoad => "no-load",
        NoReps => "no-reps",
        TooManyReps => "too-many-reps",
        FarFromFailure => "far-from-failure",
    }
);

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct E1rmEstimate {
    /// Raw estimate in kg (round with [`floor_to`] before showing it).
    pub value_kg: f64,
    pub effective_reps: u32,
    /// No RIR was logged: computed with the reps done; may underestimate.
    pub without_rir: bool,
    pub metric_version: u32,
}

/// Epley estimate for one set, or the reason it is not valid.
pub fn estimate(set: &SetValues, external_load: bool) -> Result<E1rmEstimate, E1rmExclusion> {
    if set.is_warmup {
        return Err(E1rmExclusion::Warmup);
    }
    if !external_load {
        return Err(E1rmExclusion::NotExternalLoad);
    }
    let load = match set.load_kg {
        Some(l) if l > 0.0 => l,
        _ => return Err(E1rmExclusion::NoLoad),
    };
    let reps = match set.reps {
        Some(r) if r >= 1 => r,
        _ => return Err(E1rmExclusion::NoReps),
    };
    if set.rir.is_some_and(|rir| rir > MAX_RIR) {
        return Err(E1rmExclusion::FarFromFailure);
    }
    let effective = reps + set.rir.unwrap_or(0);
    if effective > MAX_EFFECTIVE_REPS {
        return Err(E1rmExclusion::TooManyReps);
    }
    let value_kg = if effective == 1 {
        load
    } else {
        load * (1.0 + f64::from(effective) / 30.0)
    };
    Ok(E1rmEstimate {
        value_kg,
        effective_reps: effective,
        without_rir: set.rir.is_none(),
        metric_version: METRIC_VERSION,
    })
}

/// Best valid estimate among sets (the session value for one exercise).
pub fn best<'a>(
    sets: impl IntoIterator<Item = &'a SetValues>,
    external_load: bool,
) -> Option<E1rmEstimate> {
    sets.into_iter()
        .filter_map(|s| estimate(s, external_load).ok())
        .max_by(|a, b| a.value_kg.total_cmp(&b.value_kg))
}

/// Why a session gives no e1RM (`None` when some set is valid or the exercise is
/// not external load). Prefers the reasons the user can act on: too many reps or
/// far from failure.
pub fn exclusion<'a>(
    sets: impl IntoIterator<Item = &'a SetValues>,
    external_load: bool,
) -> Option<E1rmExclusion> {
    if !external_load {
        return None;
    }
    let mut reasons = Vec::new();
    for s in sets {
        match estimate(s, true) {
            Ok(_) => return None,
            Err(E1rmExclusion::Warmup) => {}
            Err(r) => reasons.push(r),
        }
    }
    reasons
        .iter()
        .find(|r| {
            matches!(
                r,
                E1rmExclusion::TooManyReps | E1rmExclusion::FarFromFailure
            )
        })
        .or(reasons.first())
        .copied()
}

/// Rounds down to the load increment: no more precision than the data has.
pub fn floor_to(value_kg: f64, increment_kg: f64) -> f64 {
    if increment_kg <= 0.0 {
        return value_kg;
    }
    // Small epsilon so 120.0 / 2.5 does not floor to 47.999….
    ((value_kg / increment_kg) + 1e-9).floor() * increment_kg
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(load: f64, reps: u32, rir: Option<u32>) -> SetValues {
        SetValues {
            load_kg: Some(load),
            reps: Some(reps),
            rir,
            ..SetValues::default()
        }
    }

    #[test]
    fn valid_set() {
        // 100 kg × 5 at RIR 1 → 6 effective reps → 120 kg.
        let e = estimate(&s(100.0, 5, Some(1)), true).unwrap();
        assert!((e.value_kg - 120.0).abs() < 1e-9);
        assert_eq!(e.effective_reps, 6);
        assert!(!e.without_rir);
        assert_eq!(floor_to(e.value_kg, 2.5), 120.0);
    }

    #[test]
    fn one_effective_rep_is_the_load() {
        assert_eq!(
            estimate(&s(140.0, 1, Some(0)), true).unwrap().value_kg,
            140.0
        );
    }

    #[test]
    fn too_many_reps_and_far_from_failure_are_excluded() {
        assert_eq!(
            estimate(&s(60.0, 15, None), true),
            Err(E1rmExclusion::TooManyReps)
        );
        assert_eq!(
            estimate(&s(60.0, 9, Some(2)), true),
            Err(E1rmExclusion::TooManyReps)
        );
        assert_eq!(
            estimate(&s(80.0, 5, Some(4)), true),
            Err(E1rmExclusion::FarFromFailure)
        );
    }

    #[test]
    fn bodyweight_warmup_and_missing_values_are_excluded() {
        assert_eq!(
            estimate(&s(0.0, 10, Some(1)), false),
            Err(E1rmExclusion::NotExternalLoad)
        );
        let mut w = s(60.0, 5, Some(1));
        w.is_warmup = true;
        assert_eq!(estimate(&w, true), Err(E1rmExclusion::Warmup));
        assert_eq!(
            estimate(&s(0.0, 5, Some(1)), true),
            Err(E1rmExclusion::NoLoad)
        );
        assert_eq!(
            estimate(&s(60.0, 0, Some(1)), true),
            Err(E1rmExclusion::NoReps)
        );
    }

    #[test]
    fn without_rir_uses_reps_done_and_ignores_rpe() {
        let mut set = s(100.0, 5, None);
        set.rpe = Some(9.0);
        let e = estimate(&set, true).unwrap();
        assert!(e.without_rir);
        assert!((e.value_kg - 116.666_666).abs() < 1e-3);
        assert_eq!(floor_to(e.value_kg, 2.5), 115.0);
    }

    #[test]
    fn best_and_rounding() {
        let sets = [
            s(100.0, 5, Some(1)),
            s(102.5, 4, Some(1)),
            s(60.0, 15, None),
        ];
        let b = best(&sets, true).unwrap();
        // 102.5 × (1 + 5/30) = 119.58 < 120.
        assert!((b.value_kg - 120.0).abs() < 1e-9);
        assert_eq!(floor_to(121.3, 2.5), 120.0);
    }

    #[test]
    fn exclusion_reason_when_no_set_is_valid() {
        let set = |load: f64, reps: u32, rir: Option<u32>| SetValues {
            load_kg: Some(load),
            reps: Some(reps),
            rir,
            ..SetValues::default()
        };
        assert_eq!(
            exclusion(&[set(60.0, 15, Some(1))], true),
            Some(E1rmExclusion::TooManyReps)
        );
        assert_eq!(
            exclusion(&[set(80.0, 5, Some(4))], true),
            Some(E1rmExclusion::FarFromFailure)
        );
        assert_eq!(
            exclusion(&[set(80.0, 5, Some(4)), set(80.0, 5, Some(2))], true),
            None
        );
        assert_eq!(exclusion(&[set(80.0, 15, None)], false), None);
    }
}
