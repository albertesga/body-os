//! Per-metric targets: a value (SI) and an optional due date for an assessment
//! metric (and side) or the training e1RM of one exercise. Editing archives the active
//! target and creates a new one, so history is kept.
//!
//! "Near": at least 80 % of the way from the starting value to the target. A product
//! threshold without a scientific reference; the UI labels it as such.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::card::{better, round_to};
use crate::assessment::{Direction, Range, Side};
use crate::civil_date::CivilDate;
use crate::ValidationError;

/// Upper bound for a target date (5 years of 366 days); product limit, not evidence.
pub const MAX_DUE_DAYS: i64 = 5 * 366;

/// "Cerca del objetivo" from this share of the way: product threshold, no reference.
pub const NEAR_TARGET_PCT: u32 = 80;
/// Plausible e1RM range for a target (kg).
pub const E1RM_TARGET_RANGE: Range = Range {
    min: 1.0,
    max: 600.0,
};

vocabulary!(
    TargetKind { Assessment => "assessment", ExerciseE1rm => "exercise-e1rm" }
);

vocabulary!(
    TargetState {
        Reached => "reached",
        Near => "near",
        InProgress => "in-progress",
        BelowBaseline => "below-baseline",
        NoBaseline => "no-baseline",
        NoCurrent => "no-current",
    }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MetricTarget {
    pub id: u32,
    pub kind: TargetKind,
    pub ref_id: String,
    pub side: Side,
    pub value_si: f64,
    /// Latest value of the series when the target was set.
    pub baseline_si: Option<f64>,
    /// Local `YYYY-MM-DD`.
    pub due_date: Option<String>,
    pub created_at: String,
    pub archived_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TargetInput {
    pub kind: TargetKind,
    pub ref_id: String,
    pub side: Side,
    pub value_si: f64,
    pub due_date: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TargetStatus {
    pub target: MetricTarget,
    pub state: TargetState,
    /// 0–100, whole percent, when there is a baseline and a current value.
    pub progress_pct: Option<u32>,
}

impl TargetInput {
    /// `range`: plausible SI range of the metric; `per_side`: whether the metric is
    /// measured by side. Exercise targets use [`E1RM_TARGET_RANGE`] and no side.
    pub fn validate(
        mut self,
        range: Range,
        per_side: bool,
        today: CivilDate,
    ) -> Result<Self, ValidationError> {
        if !self.value_si.is_finite() || self.value_si < range.min || self.value_si > range.max {
            return Err(ValidationError::new(
                "value",
                "El objetivo está fuera del rango plausible de la métrica.",
            ));
        }
        let side_ok = match self.kind {
            TargetKind::ExerciseE1rm => self.side == Side::None,
            TargetKind::Assessment => (self.side != Side::None) == per_side,
        };
        if !side_ok {
            return Err(ValidationError::new(
                "side",
                if per_side {
                    "Elige el lado del objetivo."
                } else {
                    "Esta métrica no se mide por lado."
                },
            ));
        }
        if let Some(d) = self.due_date.as_deref() {
            let d = CivilDate::parse_field(d, "due_date")?;
            if d < today {
                return Err(ValidationError::new(
                    "due_date",
                    "La fecha del objetivo no puede ser pasada.",
                ));
            }
            if d > today.add_days(MAX_DUE_DAYS) {
                return Err(ValidationError::new(
                    "due_date",
                    "La fecha del objetivo es demasiado lejana (máximo 5 años).",
                ));
            }
        }
        self.due_date = self.due_date.filter(|d| !d.is_empty());
        Ok(self)
    }
}

/// Status against the current value (already at display precision). `dir` is the
/// metric's own direction; for neutral metrics the target sets the direction.
pub fn status(t: MetricTarget, current: Option<f64>, dir: Direction, step: f64) -> TargetStatus {
    let Some(cur) = current else {
        return TargetStatus {
            target: t,
            state: TargetState::NoCurrent,
            progress_pct: None,
        };
    };
    let goal = round_to(t.value_si, step);
    let dir = match (dir, t.baseline_si) {
        (Direction::Neutral, Some(b)) if goal < b => Direction::LowerBetter,
        (Direction::Neutral, Some(b)) if goal > b => Direction::HigherBetter,
        (d, _) => d,
    };
    let reached = match dir {
        Direction::Neutral => (cur - goal).abs() < step / 2.0,
        d => cur == goal || better(cur, goal, d),
    };
    if reached {
        return TargetStatus {
            target: t,
            state: TargetState::Reached,
            progress_pct: Some(100),
        };
    }
    let Some(base) = t.baseline_si else {
        return TargetStatus {
            target: t,
            state: TargetState::NoBaseline,
            progress_pct: None,
        };
    };
    let span = goal - base;
    if span == 0.0 {
        return TargetStatus {
            target: t,
            state: TargetState::InProgress,
            progress_pct: Some(0),
        };
    }
    let raw = (cur - base) / span * 100.0;
    let pct = raw.round().clamp(0.0, 100.0) as u32;
    let state = if raw < 0.0 {
        TargetState::BelowBaseline
    } else if pct >= NEAR_TARGET_PCT {
        TargetState::Near
    } else {
        TargetState::InProgress
    };
    TargetStatus {
        target: t,
        state,
        progress_pct: Some(pct),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(value: f64, baseline: Option<f64>) -> MetricTarget {
        MetricTarget {
            id: 1,
            kind: TargetKind::Assessment,
            ref_id: "body-mass".into(),
            side: Side::None,
            value_si: value,
            baseline_si: baseline,
            due_date: None,
            created_at: "2026-10-01T00:00:00Z".into(),
            archived_at: None,
        }
    }

    #[test]
    fn near_target_for_a_neutral_metric() {
        let s = status(
            target(73.0, Some(78.0)),
            Some(74.0),
            Direction::Neutral,
            0.1,
        );
        assert_eq!(s.progress_pct, Some(80));
        assert_eq!(s.state, TargetState::Near);
    }

    #[test]
    fn reached_when_better_than_target() {
        let mut t = target(1.80, Some(1.93));
        t.ref_id = "sprint-10m".into();
        let s = status(t, Some(1.79), Direction::LowerBetter, 0.01);
        assert_eq!(s.state, TargetState::Reached);
        assert_eq!(s.progress_pct, Some(100));
    }

    #[test]
    fn going_backwards_is_zero_and_said_so() {
        let s = status(
            target(73.0, Some(78.0)),
            Some(79.0),
            Direction::Neutral,
            0.1,
        );
        assert_eq!(s.progress_pct, Some(0));
        assert_eq!(s.state, TargetState::BelowBaseline);
    }

    #[test]
    fn without_baseline_or_current() {
        assert_eq!(
            status(target(73.0, None), Some(75.0), Direction::Neutral, 0.1).state,
            TargetState::NoBaseline
        );
        assert_eq!(
            status(target(73.0, Some(78.0)), None, Direction::Neutral, 0.1).state,
            TargetState::NoCurrent
        );
    }

    fn today() -> CivilDate {
        CivilDate::parse("2026-12-10").unwrap()
    }

    fn input(value: f64, side: Side, due: Option<&str>) -> TargetInput {
        TargetInput {
            kind: TargetKind::Assessment,
            ref_id: "countermovement-jump".into(),
            side,
            value_si: value,
            due_date: due.map(String::from),
        }
    }

    #[test]
    fn validation() {
        let r = Range {
            min: 0.05,
            max: 1.2,
        };
        assert!(input(0.45, Side::None, Some("2027-03-30"))
            .validate(r, false, today())
            .is_ok());
        assert_eq!(
            input(3.0, Side::None, None)
                .validate(r, false, today())
                .unwrap_err()
                .field,
            "value"
        );
        assert_eq!(
            input(0.45, Side::None, Some("2026-12-09"))
                .validate(r, false, today())
                .unwrap_err()
                .field,
            "due_date"
        );
        assert_eq!(
            input(0.45, Side::None, Some("2032-01-01"))
                .validate(r, false, today())
                .unwrap_err()
                .field,
            "due_date"
        );
        assert_eq!(
            input(0.45, Side::None, None)
                .validate(r, true, today())
                .unwrap_err()
                .field,
            "side"
        );
        assert!(input(0.45, Side::Left, None)
            .validate(r, true, today())
            .is_ok());
        assert!(input(f64::NAN, Side::None, None)
            .validate(r, false, today())
            .is_err());
    }
}
