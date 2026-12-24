//! Personal marks: the best a user has done in each exercise, from closed workouts or
//! written down by hand ("80 kg × 5"). A written mark is one working set without a workout
//! around it: it counts for the evolution of its exercise and its e1RM (see `progress`),
//! never for volume, sessions or adherence.
//!
//! Which mark is the best depends on how the exercise is recorded and is always named with
//! it (performance-analytics skill: "indicar tipo de PR"). Marks of different repetitions
//! are shown as they are, without turning one into another.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::e1rm;
use super::progress::{
    point, ExercisePoint, ExerciseProgress, ExerciseSessionData, MIN_SESSIONS_FOR_TREND,
};
use super::{is_external, SetInput, SetValues};
use crate::assessment::result::is_utc_instant;
use crate::civil_date::CivilDate;
use crate::exercise::Exercise;
use crate::units::WeightUnit;
use crate::ValidationError;

vocabulary!(
    /// What makes a mark better than another of the same exercise.
    RecordKind { Load => "load", Reps => "reps", Duration => "duration" }
);

/// By time if it is recorded in seconds, by load with external load, else by repetitions.
pub fn record_kind(e: Option<&Exercise>) -> RecordKind {
    if e.is_some_and(Exercise::is_timed) {
        RecordKind::Duration
    } else if is_external(e) {
        RecordKind::Load
    } else {
        RecordKind::Reps
    }
}

/// A mark written down by hand, as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExerciseMark {
    pub id: u32,
    pub exercise_id: String,
    pub performed_at: String,
    /// Local calendar day of `performed_at`.
    pub performed_on: String,
    pub load_kg: Option<f64>,
    pub reps: Option<u32>,
    pub duration_s: Option<u32>,
    pub rir: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MarkInput {
    pub exercise_id: String,
    /// `YYYY-MM-DDTHH:MM:SSZ`.
    pub performed_at: String,
    /// Local calendar day of `performed_at`.
    pub performed_on: String,
    pub load: Option<f64>,
    pub unit: WeightUnit,
    pub reps: Option<u32>,
    pub duration_s: Option<u32>,
    pub rir: Option<u32>,
}

/// Validated values, ready to store.
#[derive(Debug, Clone, PartialEq)]
pub struct NewMark {
    pub exercise_id: String,
    pub performed_at: String,
    pub performed_on: String,
    pub load_kg: Option<f64>,
    pub reps: Option<u32>,
    pub duration_s: Option<u32>,
    pub rir: Option<u32>,
}

impl MarkInput {
    /// Same ranges as a set of a workout, plus what this kind of mark needs. Zero added
    /// load is no load.
    pub fn validate(self, kind: RecordKind, now_utc: &str) -> Result<NewMark, ValidationError> {
        if !is_utc_instant(&self.performed_at) {
            return Err(ValidationError::new("performed_at", "Fecha no válida."));
        }
        if self.performed_at.as_str() > now_utc {
            return Err(ValidationError::new(
                "performed_on",
                "La fecha de la marca no puede estar en el futuro.",
            ));
        }
        let on = CivilDate::parse_field(&self.performed_on, "performed_on")?;
        let at = CivilDate::parse(&self.performed_at[..10]).expect("checked above");
        if on.days_until(at).abs() > 1 {
            return Err(ValidationError::new(
                "performed_on",
                "La fecha local no coincide con la hora indicada.",
            ));
        }
        let set = SetInput {
            load: self.load,
            unit: self.unit,
            reps: self.reps,
            duration_s: self.duration_s,
            rir: self.rir,
            rpe: None,
            rest_s: None,
            pain: None,
            note: None,
            is_warmup: false,
        }
        .validate()?;
        let load_kg = set.load_kg.filter(|l| *l > 0.0);
        if kind == RecordKind::Duration {
            if set.duration_s.is_none() {
                return Err(ValidationError::new("duration_s", "Escribe los segundos."));
            }
        } else if !set.reps.is_some_and(|r| r > 0) {
            return Err(ValidationError::new("reps", "Escribe las repeticiones."));
        }
        if kind == RecordKind::Load && load_kg.is_none() {
            return Err(ValidationError::new("load", "Escribe el peso."));
        }
        let timed = kind == RecordKind::Duration;
        Ok(NewMark {
            exercise_id: self.exercise_id,
            performed_at: self.performed_at,
            performed_on: self.performed_on,
            load_kg,
            reps: set.reps.filter(|_| !timed),
            duration_s: set.duration_s.filter(|_| timed),
            rir: set.rir.filter(|_| !timed),
        })
    }
}

impl ExerciseMark {
    fn as_set(&self) -> SetValues {
        SetValues {
            load_kg: self.load_kg,
            reps: self.reps,
            duration_s: self.duration_s,
            rir: self.rir,
            rpe: None,
            rest_s: None,
            pain: None,
            note: None,
            is_warmup: false,
        }
    }
}

/// Points of the marks written by hand: those of one local day are a single point.
/// `marks` must come in chronological order.
fn mark_points(marks: &[ExerciseMark], external: bool, increment_kg: f64) -> Vec<ExercisePoint> {
    marks
        .chunk_by(|a, b| a.performed_on == b.performed_on)
        .map(|day| {
            let data = ExerciseSessionData {
                session_id: 0,
                started_at: day[0].performed_at.clone(),
                sets: day.iter().map(ExerciseMark::as_set).collect(),
            };
            // The mark that gives the values of the day, so they can be traced back to it.
            let value = |m: &ExerciseMark| {
                let set = m.as_set();
                let estimate = e1rm::estimate(&set, external).map_or(0.0, |e| e.value_kg);
                (estimate, m.load_kg.unwrap_or(0.0))
            };
            let source = day.iter().max_by(|a, b| {
                let (a, b) = (value(a), value(b));
                a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
            });
            ExercisePoint {
                session_id: None,
                mark_id: source.map(|m| m.id),
                ..point(&data, external, increment_kg)
            }
        })
        .collect()
}

/// Adds the marks written by hand to the evolution of their exercise, in order of date.
pub fn with_marks(mut p: ExerciseProgress, marks: &[ExerciseMark]) -> ExerciseProgress {
    p.points
        .extend(mark_points(marks, p.external_load, p.increment_kg));
    p.points.sort_by(|a, b| a.started_at.cmp(&b.started_at));
    p.enough_for_trend = p.points.len() as u32 >= MIN_SESSIONS_FOR_TREND;
    p
}

/// One mark to show: the values of a real set and when it was done.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MarkValue {
    pub performed_at: String,
    pub load_kg: Option<f64>,
    pub reps: Option<u32>,
    pub duration_s: Option<u32>,
}

/// What is known about the marks of one exercise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExerciseMarks {
    pub exercise_id: String,
    pub kind: RecordKind,
    pub best: MarkValue,
    /// The best of the first day, when it is not the best of all.
    pub first: Option<MarkValue>,
    /// Bodyweight exercises: the heaviest added load, when the best mark is not that one.
    pub heaviest: Option<MarkValue>,
    /// Best estimate so far, rounded down to the increment; `None` when it says no more
    /// than the best mark.
    pub best_e1rm_kg: Option<f64>,
    pub last_at: String,
    /// Written by hand, newest first.
    pub marks: Vec<ExerciseMark>,
}

/// Best first; `None` cannot win over a value.
fn compare(kind: RecordKind, a: &SetValues, b: &SetValues) -> Ordering {
    let load = |s: &SetValues| s.load_kg.unwrap_or(0.0);
    match kind {
        RecordKind::Load => load(a).total_cmp(&load(b)).then(a.reps.cmp(&b.reps)),
        RecordKind::Reps => a.reps.cmp(&b.reps).then(load(a).total_cmp(&load(b))),
        RecordKind::Duration => a
            .duration_s
            .cmp(&b.duration_s)
            .then(load(a).total_cmp(&load(b))),
    }
}

fn counts(kind: RecordKind, s: &SetValues) -> bool {
    let reps = s.reps.is_some_and(|r| r > 0);
    !s.is_warmup
        && match kind {
            RecordKind::Load => reps && s.load_kg.is_some_and(|l| l > 0.0),
            RecordKind::Reps => reps,
            RecordKind::Duration => s.duration_s.is_some_and(|d| d > 0),
        }
}

/// One set done, for the comparison of marks.
#[derive(Clone)]
struct Done<'a> {
    at: &'a str,
    day: &'a str,
    set: SetValues,
}

/// Best mark, first one and evolution data of an exercise; `None` when nothing done in it
/// can be a mark. Both lists must come in chronological order.
pub fn summarize_marks(
    exercise_id: &str,
    kind: RecordKind,
    sessions: &[ExerciseSessionData],
    marks: Vec<ExerciseMark>,
    progress: &ExerciseProgress,
) -> Option<ExerciseMarks> {
    // Every set done, with its instant and its day (local for marks written by hand).
    let mut all: Vec<Done> = sessions
        .iter()
        .flat_map(|d| {
            d.sets.iter().map(|s| Done {
                at: &d.started_at,
                day: &d.started_at[..10],
                set: s.clone(),
            })
        })
        .chain(marks.iter().map(|m| Done {
            at: &m.performed_at,
            day: &m.performed_on,
            set: m.as_set(),
        }))
        .collect();
    // An own exercise can change from repetitions to seconds: what was written down before
    // is still shown, the way it was recorded.
    let kind = [
        kind,
        RecordKind::Load,
        RecordKind::Reps,
        RecordKind::Duration,
    ]
    .into_iter()
    .find(|k| all.iter().any(|d| counts(*k, &d.set)))?;
    all.retain(|d| counts(kind, &d.set));
    all.sort_by(|a, b| a.at.cmp(b.at));
    let value = |d: &Done| MarkValue {
        performed_at: d.at.to_string(),
        load_kg: d.set.load_kg.filter(|l| *l > 0.0),
        reps: d.set.reps.filter(|_| kind != RecordKind::Duration),
        duration_s: d.set.duration_s.filter(|_| kind == RecordKind::Duration),
    };
    // Ties keep the first time it was done: that is when the mark was set.
    let best_of = |list: &[Done], by: RecordKind| -> Option<MarkValue> {
        list.iter()
            .rev()
            .max_by(|a, b| compare(by, &a.set, &b.set))
            .map(value)
    };
    let best = best_of(&all, kind)?;
    let first_day = all.partition_point(|d| d.day == all[0].day);
    let first = best_of(&all[..first_day], kind).filter(|f| !same_values(f, &best));
    let loaded: Vec<_> = all
        .iter()
        .filter(|d| d.set.load_kg.is_some_and(|l| l > 0.0))
        .cloned()
        .collect();
    let heaviest = (kind != RecordKind::Load)
        .then(|| best_of(&loaded, RecordKind::Load))
        .flatten()
        .filter(|h| !same_values(h, &best));
    let last_at = all.last()?.at.to_string();
    let mut marks = marks;
    marks.reverse();
    Some(ExerciseMarks {
        exercise_id: exercise_id.to_string(),
        kind,
        first,
        heaviest,
        best_e1rm_kg: progress
            .points
            .iter()
            .filter_map(|p| p.e1rm_kg.filter(|_| kind == RecordKind::Load))
            .max_by(f64::total_cmp)
            // Rounded down, a single would "estimate" less than what was lifted.
            .filter(|e| *e > best.load_kg.unwrap_or(0.0)),
        best,
        last_at,
        marks,
    })
}

fn same_values(a: &MarkValue, b: &MarkValue) -> bool {
    (a.load_kg, a.reps, a.duration_s) == (b.load_kg, b.reps, b.duration_s)
}

#[cfg(test)]
mod tests {
    use super::super::progress::exercise_progress;
    use super::*;

    const NOW: &str = "2026-12-10T18:00:00Z";

    fn input() -> MarkInput {
        MarkInput {
            exercise_id: "barbell-bench-press".into(),
            performed_at: "2026-12-10T12:00:00Z".into(),
            performed_on: "2026-12-10".into(),
            load: Some(80.0),
            unit: WeightUnit::Kg,
            reps: Some(5),
            duration_s: None,
            rir: None,
        }
    }

    fn mark(id: u32, on: &str, load_kg: Option<f64>, reps: Option<u32>) -> ExerciseMark {
        ExerciseMark {
            id,
            exercise_id: "x".into(),
            performed_at: format!("{on}T12:00:00Z"),
            performed_on: on.into(),
            load_kg,
            reps,
            duration_s: None,
            rir: None,
        }
    }

    fn session(
        id: u32,
        on: &str,
        sets: &[(Option<f64>, Option<u32>, Option<u32>)],
    ) -> ExerciseSessionData {
        ExerciseSessionData {
            session_id: id,
            started_at: format!("{on}T17:00:00Z"),
            sets: sets
                .iter()
                .map(|(load_kg, reps, duration_s)| SetValues {
                    load_kg: *load_kg,
                    reps: *reps,
                    duration_s: *duration_s,
                    ..SetValues::default()
                })
                .collect(),
        }
    }

    fn summary(
        kind: RecordKind,
        sessions: &[ExerciseSessionData],
        marks: Vec<ExerciseMark>,
    ) -> Option<ExerciseMarks> {
        let p = with_marks(
            exercise_progress("x", sessions, kind == RecordKind::Load, kind, 2.5),
            &marks,
        );
        summarize_marks("x", kind, sessions, marks, &p)
    }

    #[test]
    fn the_kind_of_mark_follows_how_the_exercise_is_recorded() {
        use crate::exercise::ExerciseLookup;
        let lib = crate::exercise::Library {
            catalog: crate::exercise::ExerciseCatalog::bundled(),
            custom: &[],
        };
        let kind = |id: &str| record_kind(lib.exercise(id));
        assert_eq!(kind("barbell-bench-press"), RecordKind::Load);
        assert_eq!(kind("smith-squat"), RecordKind::Load);
        assert_eq!(kind("pull-up"), RecordKind::Reps);
        assert_eq!(kind("weighted-pull-up"), RecordKind::Reps);
        assert_eq!(kind("band-row"), RecordKind::Reps);
        assert_eq!(kind("medicine-ball-slam"), RecordKind::Reps);
        for id in [
            "band-row",
            "medicine-ball-slam",
            "pull-up",
            "chin-up",
            "parallel-bar-dip",
        ] {
            assert!(!is_external(lib.exercise(id)), "{id}");
        }
        assert_eq!(kind("front-plank"), RecordKind::Duration);
        assert_eq!(kind("cable-pallof-press"), RecordKind::Duration);
    }

    #[test]
    fn each_kind_of_mark_needs_its_values() {
        let field = |i: MarkInput, k| i.validate(k, NOW).unwrap_err().field;
        assert_eq!(
            field(
                MarkInput {
                    load: None,
                    ..input()
                },
                RecordKind::Load
            ),
            "load"
        );
        assert_eq!(
            field(
                MarkInput {
                    load: Some(0.0),
                    ..input()
                },
                RecordKind::Load
            ),
            "load"
        );
        assert_eq!(
            field(
                MarkInput {
                    reps: None,
                    ..input()
                },
                RecordKind::Load
            ),
            "reps"
        );
        assert_eq!(
            field(
                MarkInput {
                    reps: Some(0),
                    ..input()
                },
                RecordKind::Reps
            ),
            "reps"
        );
        assert_eq!(field(input(), RecordKind::Duration), "duration_s");
        assert_eq!(
            field(
                MarkInput {
                    load: Some(1001.0),
                    ..input()
                },
                RecordKind::Load
            ),
            "load"
        );
        assert_eq!(
            field(
                MarkInput {
                    rir: Some(11),
                    ..input()
                },
                RecordKind::Load
            ),
            "rir"
        );
        // Bodyweight: the added load is optional and zero is none.
        let free = MarkInput {
            load: Some(0.0),
            ..input()
        }
        .validate(RecordKind::Reps, NOW)
        .unwrap();
        assert_eq!((free.load_kg, free.reps), (None, Some(5)));
        // By time only the seconds (and the load) are kept.
        let plank = MarkInput {
            duration_s: Some(90),
            load: None,
            rir: Some(1),
            ..input()
        }
        .validate(RecordKind::Duration, NOW)
        .unwrap();
        assert_eq!(
            (plank.duration_s, plank.reps, plank.rir),
            (Some(90), None, None)
        );
    }

    #[test]
    fn pounds_are_stored_in_kilos() {
        let m = MarkInput {
            load: Some(100.0),
            unit: WeightUnit::Lb,
            ..input()
        }
        .validate(RecordKind::Load, NOW)
        .unwrap();
        assert_eq!(m.load_kg, Some(crate::units::to_kg(100.0, WeightUnit::Lb)));
    }

    #[test]
    fn rejects_the_future_and_dates_that_do_not_match() {
        let at = |performed_at: &str, performed_on: &str| {
            MarkInput {
                performed_at: performed_at.into(),
                performed_on: performed_on.into(),
                ..input()
            }
            .validate(RecordKind::Load, NOW)
        };
        assert_eq!(
            at("2026-12-11T12:00:00Z", "2026-12-11").unwrap_err().field,
            "performed_on"
        );
        assert_eq!(
            at("2026-12-01T12:00:00Z", "2026-12-05").unwrap_err().field,
            "performed_on"
        );
        assert_eq!(at("ayer", "2026-12-09").unwrap_err().field, "performed_at");
        assert!(at("2020-03-01T12:00:00Z", "2020-03-01").is_ok());
    }

    #[test]
    fn best_mark_by_load_comes_from_workouts_or_by_hand() {
        let gym = [
            session(
                1,
                "2026-11-01",
                &[(Some(60.0), Some(8), None), (Some(55.0), Some(10), None)],
            ),
            session(2, "2026-11-20", &[(Some(80.0), Some(4), None)]),
        ];
        let m = summary(
            RecordKind::Load,
            &gym,
            vec![mark(1, "2026-12-01", Some(80.0), Some(5))],
        )
        .unwrap();
        assert_eq!((m.best.load_kg, m.best.reps), (Some(80.0), Some(5)));
        assert_eq!(m.best.performed_at, "2026-12-01T12:00:00Z");
        let first = m.first.unwrap();
        assert_eq!((first.load_kg, first.reps), (Some(60.0), Some(8)));
        // 80 kg × 5 without RIR: 80 × (1 + 5/30) = 93.3, down to the 2.5 kg increment.
        assert_eq!(m.best_e1rm_kg, Some(92.5));
        assert_eq!(m.heaviest, None);
        assert_eq!(m.last_at, "2026-12-01T12:00:00Z");
    }

    #[test]
    fn a_repeated_mark_keeps_the_day_it_was_set() {
        let m = summary(
            RecordKind::Load,
            &[],
            vec![
                mark(1, "2026-10-01", Some(80.0), Some(5)),
                mark(2, "2026-12-01", Some(80.0), Some(5)),
            ],
        )
        .unwrap();
        assert_eq!(m.best.performed_at, "2026-10-01T12:00:00Z");
        assert_eq!(m.first, None);
        assert_eq!(m.marks.iter().map(|x| x.id).collect::<Vec<_>>(), [2, 1]);
    }

    #[test]
    fn bodyweight_marks_name_repetitions_and_the_heaviest_added_load() {
        let m = summary(
            RecordKind::Reps,
            &[session(1, "2026-11-01", &[(None, Some(12), None)])],
            vec![mark(1, "2026-12-01", Some(20.0), Some(5))],
        )
        .unwrap();
        assert_eq!((m.best.load_kg, m.best.reps), (None, Some(12)));
        let h = m.heaviest.unwrap();
        assert_eq!((h.load_kg, h.reps), (Some(20.0), Some(5)));
        assert_eq!(m.best_e1rm_kg, None);
    }

    #[test]
    fn an_estimate_below_the_single_lifted_is_not_shown() {
        let single = |kg| {
            summary(
                RecordKind::Load,
                &[],
                vec![mark(1, "2026-12-01", Some(kg), Some(1))],
            )
            .unwrap()
            .best_e1rm_kg
        };
        assert_eq!((single(81.0), single(80.0)), (None, None));
    }

    #[test]
    fn the_first_day_of_marks_is_the_local_one() {
        // 17:00 and 20:00 of the same day in UTC−5: two UTC days.
        let late = ExerciseMark {
            performed_at: "2026-12-02T01:00:00Z".into(),
            ..mark(2, "2026-12-01", Some(70.0), Some(5))
        };
        let m = summary(
            RecordKind::Load,
            &[],
            vec![
                mark(1, "2026-12-01", Some(60.0), Some(8)),
                late,
                mark(3, "2026-12-08", Some(75.0), Some(5)),
            ],
        )
        .unwrap();
        assert_eq!(m.first.unwrap().load_kg, Some(70.0));
    }

    #[test]
    fn marks_of_an_exercise_that_now_goes_by_time_are_kept() {
        let m = summary(
            RecordKind::Duration,
            &[],
            vec![mark(1, "2026-12-01", None, Some(12))],
        )
        .unwrap();
        assert_eq!(
            (m.kind, m.best.reps, m.marks.len()),
            (RecordKind::Reps, Some(12), 1)
        );
    }

    #[test]
    fn marks_by_time_and_nothing_done() {
        let plank = [session(
            1,
            "2026-11-01",
            &[(None, None, Some(60)), (None, None, Some(75))],
        )];
        let m = summary(RecordKind::Duration, &plank, vec![]).unwrap();
        assert_eq!((m.best.duration_s, m.best.reps), (Some(75), None));
        assert_eq!(summary(RecordKind::Load, &[], vec![]), None);
        let warm = ExerciseSessionData {
            sets: vec![SetValues {
                load_kg: Some(20.0),
                reps: Some(10),
                is_warmup: true,
                ..SetValues::default()
            }],
            ..session(1, "2026-11-01", &[])
        };
        assert_eq!(summary(RecordKind::Load, &[warm], vec![]), None);
    }

    #[test]
    fn marks_of_a_day_are_one_point_among_the_workouts() {
        let gym = [
            session(1, "2026-11-01", &[(Some(60.0), Some(8), None)]),
            session(2, "2026-12-01", &[(Some(75.0), Some(5), None)]),
        ];
        let marks = [
            mark(1, "2026-11-15", Some(70.0), Some(5)),
            mark(2, "2026-11-15", Some(75.0), Some(1)),
        ];
        let p = with_marks(
            exercise_progress("x", &gym, true, RecordKind::Load, 2.5),
            &marks,
        );
        assert_eq!(
            p.points.iter().map(|x| x.session_id).collect::<Vec<_>>(),
            [Some(1), None, Some(2)]
        );
        assert_eq!(
            (p.points[1].best_load_kg, p.points[1].working_sets),
            (Some(75.0), 2)
        );
        // 70 × (1 + 5/30) = 81.7 beats the single of 75.
        assert_eq!(p.points[1].e1rm_kg, Some(80.0));
        assert!(p.enough_for_trend);
        // The five give the estimate of the day: that is the record to trace.
        assert_eq!(
            p.points.iter().map(|x| x.mark_id).collect::<Vec<_>>(),
            [None, Some(1), None]
        );
    }
}
