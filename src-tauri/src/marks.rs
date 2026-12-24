//! Personal marks: the best of each exercise, from closed workouts or written down by
//! hand. Rules live in `body_os_domain::workout::marks`.

use body_os_domain::exercise::ExerciseLookup;
use body_os_domain::workout::marks::{
    record_kind, summarize_marks, ExerciseMark, ExerciseMarks, MarkInput, RecordKind,
};
use body_os_domain::ValidationError;
use tauri::State;

use crate::commands::{now_utc, AppState};
use crate::error::AppError;
use crate::workout::check_id;

fn not_found() -> AppError {
    ValidationError::new("mark_id", "Esta marca ya no existe.").into()
}

impl AppState {
    pub(crate) fn record_kind(&self, exercise_id: &str) -> Result<RecordKind, AppError> {
        self.with_library(|lib| Ok(record_kind(lib.exercise(exercise_id))))
    }

    /// Exercises done in a closed workout or with a mark written by hand.
    pub(crate) fn exercise_ids_with_marks(&self) -> Result<Vec<String>, AppError> {
        let db = self.db()?;
        let mut ids = db.trained_exercise_ids()?;
        ids.extend(db.marked_exercise_ids()?);
        ids.sort();
        ids.dedup();
        Ok(ids)
    }

    /// Marks of every exercise, the most recent first, or only those of one.
    pub fn list_exercise_marks(
        &self,
        exercise_id: Option<&str>,
    ) -> Result<Vec<ExerciseMarks>, AppError> {
        let ids = match exercise_id {
            Some(id) => {
                check_id(id, "exercise_id")?;
                vec![id.to_string()]
            }
            None => self.exercise_ids_with_marks()?,
        };
        let mut out = Vec::new();
        for id in ids {
            let db = self.db()?;
            let sessions = db.exercise_sessions(&id, None, None)?;
            let marks = db.exercise_marks(&id, None, None)?;
            let progress = self.progress_of(&id, &sessions, &marks)?;
            out.extend(summarize_marks(
                &id,
                self.record_kind(&id)?,
                &sessions,
                marks,
                &progress,
            ));
        }
        out.sort_by(|a, b| b.last_at.cmp(&a.last_at));
        Ok(out)
    }

    /// Writes a mark down, or corrects `mark_id`.
    pub fn save_exercise_mark(
        &self,
        mark_id: Option<u32>,
        input: MarkInput,
        now: &str,
    ) -> Result<ExerciseMark, AppError> {
        check_id(&input.exercise_id, "exercise_id")?;
        if !self.with_library(|lib| Ok(lib.exercise(&input.exercise_id).is_some()))? {
            return Err(ValidationError::new("exercise_id", "Ejercicio desconocido.").into());
        }
        let kind = self.record_kind(&input.exercise_id)?;
        let mark = input.validate(kind, now)?;
        self.db()?
            .save_exercise_mark(mark_id, &mark, now)?
            .ok_or_else(not_found)
    }

    pub fn delete_exercise_mark(&self, mark_id: u32) -> Result<(), AppError> {
        if self.db()?.delete_exercise_mark(mark_id)? {
            Ok(())
        } else {
            Err(not_found())
        }
    }
}

#[tauri::command]
pub fn list_exercise_marks(
    state: State<'_, AppState>,
    exercise_id: Option<String>,
) -> Result<Vec<ExerciseMarks>, AppError> {
    state.list_exercise_marks(exercise_id.as_deref())
}

#[tauri::command]
pub fn save_exercise_mark(
    state: State<'_, AppState>,
    mark_id: Option<u32>,
    input: MarkInput,
) -> Result<ExerciseMark, AppError> {
    state.save_exercise_mark(mark_id, input, &now_utc())
}

#[tauri::command]
pub fn delete_exercise_mark(state: State<'_, AppState>, mark_id: u32) -> Result<(), AppError> {
    state.delete_exercise_mark(mark_id)
}

#[cfg(test)]
mod tests {
    use body_os_domain::assessment::Side;
    use body_os_domain::dashboard::{PeriodKind, TargetInput, TargetKind, TargetState};
    use body_os_domain::profile::GoalId;
    use body_os_domain::units::WeightUnit;
    use body_os_domain::workout::HistoryFilter;

    use super::*;
    use crate::dashboard::tests::train;
    use crate::plan::tests::state_with_profile;
    use crate::workout::Period;

    const BENCH: &str = "barbell-bench-press";
    const TODAY: &str = "2026-12-10";
    const NOW: &str = "2026-12-10T12:00:00Z";

    fn input(exercise_id: &str, on: &str, load: Option<f64>, reps: Option<u32>) -> MarkInput {
        MarkInput {
            exercise_id: exercise_id.into(),
            performed_at: format!("{on}T11:00:00Z"),
            performed_on: on.into(),
            load,
            unit: WeightUnit::Kg,
            reps,
            duration_s: None,
            rir: None,
        }
    }

    #[test]
    fn marks_join_workouts_and_the_latest_goes_first() {
        let s = state_with_profile(GoalId::Strength, 5400);
        train(&s, "2026-11-09", BENCH, 80.0, 3);
        s.save_exercise_mark(
            None,
            input("pull-up", "2026-12-01", Some(20.0), Some(5)),
            NOW,
        )
        .unwrap();
        let all = s.list_exercise_marks(None).unwrap();
        let ids: Vec<&str> = all.iter().map(|m| m.exercise_id.as_str()).collect();
        assert_eq!(ids, ["pull-up", BENCH]);
        assert_eq!(all[0].kind, RecordKind::Reps);
        assert_eq!(all[1].best.load_kg, Some(80.0));
        assert!(all[1].marks.is_empty());
        assert!(s
            .list_exercise_marks(Some("deadlift-none"))
            .unwrap()
            .is_empty());
        assert!(s.list_exercise_marks(Some("No válido")).is_err());
    }

    #[test]
    fn a_mark_moves_the_estimate_and_the_target_but_is_not_a_workout() {
        let s = state_with_profile(GoalId::Strength, 5400);
        train(&s, "2026-11-09", BENCH, 80.0, 3);
        let volume = |s: &AppState| {
            serde_json::to_string(&s.get_weekly_volume("2026-12-07").unwrap()).unwrap()
        };
        let before = volume(&s);
        s.save_metric_target(
            TargetInput {
                kind: TargetKind::ExerciseE1rm,
                ref_id: BENCH.into(),
                side: Side::None,
                value_si: 100.0,
                due_date: None,
            },
            TODAY,
            NOW,
        )
        .unwrap();
        let m = s
            .save_exercise_mark(None, input(BENCH, TODAY, Some(100.0), Some(1)), NOW)
            .unwrap();
        let p = s.get_exercise_progress(BENCH, None).unwrap();
        assert_eq!(p.points.len(), 2);
        assert_eq!(p.points[1].session_id, None);
        let v = s
            .get_dashboard(PeriodKind::ThreeMonths, false, TODAY, 60, NOW)
            .unwrap();
        let card = v
            .dimensions
            .iter()
            .flat_map(|d| d.subdimensions.iter().flat_map(|x| x.cards.iter()))
            .find(|c| c.key == format!("training:{BENCH}"))
            .unwrap();
        assert_eq!(card.current.as_ref().unwrap().value, 100.0);
        assert_eq!(card.target.as_ref().unwrap().state, TargetState::Reached);

        assert_eq!(volume(&s), before);
        let history = s
            .list_workout_history(HistoryFilter {
                from: None,
                to: None,
                exercise_id: None,
                limit: 10,
                offset: 0,
            })
            .unwrap();
        assert_eq!(history.total, 1);

        s.delete_exercise_mark(m.id).unwrap();
        assert!(s.delete_exercise_mark(m.id).is_err());
        assert_eq!(
            s.get_exercise_progress(BENCH, None).unwrap().points.len(),
            1
        );
    }

    #[test]
    fn a_mark_of_an_exercise_only_written_by_hand_has_its_estimate() {
        let s = state_with_profile(GoalId::Strength, 5400);
        s.save_exercise_mark(
            None,
            input("barbell-back-squat", TODAY, Some(100.0), Some(3)),
            NOW,
        )
        .unwrap();
        let v = s
            .get_dashboard(PeriodKind::ThreeMonths, false, TODAY, 60, NOW)
            .unwrap();
        let mut cards = v
            .dimensions
            .iter()
            .flat_map(|d| d.subdimensions.iter().flat_map(|x| x.cards.iter()));
        assert!(cards.any(|c| c.key == "training:barbell-back-squat"));
    }

    #[test]
    fn corrections_and_wrong_marks() {
        let s = state_with_profile(GoalId::Strength, 5400);
        let m = s
            .save_exercise_mark(None, input(BENCH, TODAY, Some(800.0), Some(5)), NOW)
            .unwrap();
        s.save_exercise_mark(Some(m.id), input(BENCH, TODAY, Some(80.0), Some(5)), NOW)
            .unwrap();
        assert_eq!(
            s.list_exercise_marks(Some(BENCH)).unwrap()[0].best.load_kg,
            Some(80.0)
        );
        let field = |r: Result<ExerciseMark, AppError>| r.unwrap_err().field.unwrap();
        assert_eq!(
            field(s.save_exercise_mark(Some(99), input(BENCH, TODAY, Some(80.0), Some(5)), NOW)),
            "mark_id"
        );
        assert_eq!(
            field(s.save_exercise_mark(None, input("nothing", TODAY, None, Some(5)), NOW)),
            "exercise_id"
        );
        assert_eq!(
            field(s.save_exercise_mark(None, input(BENCH, TODAY, None, Some(5)), NOW)),
            "load"
        );
        assert_eq!(
            field(s.save_exercise_mark(None, input("front-plank", TODAY, None, Some(5)), NOW)),
            "duration_s"
        );
    }

    #[test]
    fn marks_stay_out_of_training_advice_periods_and_calendar() {
        let s = state_with_profile(GoalId::Strength, 5400);
        for on in ["2026-10-06", "2026-11-09", "2026-11-23", "2026-12-07"] {
            train(&s, on, BENCH, 80.0, 3);
        }
        let period = |from: &str, to: &str| Period {
            from: format!("{from}T00:00:00Z"),
            to: format!("{to}T00:00:00Z"),
        };
        let seen = |s: &AppState| {
            let advice = s.get_recommendations(TODAY, 60, NOW).unwrap();
            let periods = s
                .compare_exercise_periods(
                    BENCH,
                    period("2026-10-01", "2026-11-01"),
                    period("2026-11-01", "2026-12-11"),
                )
                .unwrap();
            let calendar = s
                .get_calendar("2026-12-07", "2026-12-14", TODAY, NOW)
                .unwrap();
            serde_json::to_string(&(advice.items, periods, calendar)).unwrap()
        };
        let before = seen(&s);
        s.save_exercise_mark(None, input(BENCH, "2026-12-08", Some(100.0), Some(3)), NOW)
            .unwrap();
        assert_eq!(seen(&s), before);
    }

    #[test]
    fn bands_give_no_estimate_nor_accept_a_target_of_it() {
        let s = state_with_profile(GoalId::Strength, 5400);
        s.save_exercise_mark(None, input("band-row", TODAY, None, Some(15)), NOW)
            .unwrap();
        s.save_exercise_mark(None, input("band-row", TODAY, Some(20.0), Some(8)), NOW)
            .unwrap();
        let v = s
            .get_dashboard(PeriodKind::ThreeMonths, false, TODAY, 60, NOW)
            .unwrap();
        assert!(!serde_json::to_string(&v)
            .unwrap()
            .contains("training:band-row"));
        let target = TargetInput {
            kind: TargetKind::ExerciseE1rm,
            ref_id: "band-row".into(),
            side: Side::None,
            value_si: 40.0,
            due_date: None,
        };
        assert!(s.save_metric_target(target, TODAY, NOW).is_err());
    }

    #[test]
    fn a_report_traces_its_value_back_to_the_mark() {
        let s = state_with_profile(GoalId::Strength, 5400);
        train(&s, "2026-11-03", BENCH, 80.0, 3);
        let m = s
            .save_exercise_mark(None, input(BENCH, "2026-11-20", Some(100.0), Some(1)), NOW)
            .unwrap();
        let id = s
            .generate_monthly_report("2026-11", TODAY, 60, NOW)
            .unwrap()
            .id;
        let sources = s.get_report(id).unwrap().sources;
        let origin = |table: &str| {
            sources
                .iter()
                .filter(|x| x.table == table && x.key.ends_with(BENCH))
                .map(|x| (x.id.clone(), x.value_si))
                .collect::<Vec<_>>()
        };
        assert_eq!(origin("exercise_mark"), [(m.id.to_string(), Some(100.0))]);
        assert!(origin("workout_session").iter().all(|(id, _)| id == "1"));
    }
}
