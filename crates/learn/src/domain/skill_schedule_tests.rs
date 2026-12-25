use super::*;

const D: i64 = SECS_PER_DAY;

fn perf(outcome: RetrievalOutcome, ratio: Option<f64>, difficulty: i64, day: i64) -> Perf {
    Perf {
        outcome,
        rubric_ratio: ratio,
        difficulty,
        at_secs: day * D,
    }
}

#[test]
fn plan_without_practices_is_due_now() {
    let (due, r) = next_plan_due(3, None, 5 * D, 0, &SkillSettings::default());
    assert_eq!(due, 5 * D);
    assert!(r.last_outcome.is_none());
}

#[test]
fn failure_brings_the_next_practice_forward_rounding_up() {
    // 2 per week: base 3.5 days, fail ×0.5 = 1.75 → 2 days
    let last = perf(RetrievalOutcome::Fail, None, 2, 10);
    let (due, r) = next_plan_due(2, Some(&last), 11 * D, 0, &SkillSettings::default());
    assert_eq!(r.interval_days, 2);
    assert_eq!(due, 12 * D);
}

#[test]
fn partial_and_success_factors_and_minimum_one_day() {
    let s = SkillSettings::default();
    let p = perf(RetrievalOutcome::Partial, None, 1, 0);
    assert_eq!(next_plan_due(1, Some(&p), 0, 0, &s).1.interval_days, 6); // 7×0.75 = 5.25 → 6
    let ok = perf(RetrievalOutcome::Success, None, 1, 0);
    assert_eq!(next_plan_due(1, Some(&ok), 0, 0, &s).1.interval_days, 7);
    let f = perf(RetrievalOutcome::Fail, None, 1, 0);
    assert_eq!(next_plan_due(7, Some(&f), 0, 0, &s).1.interval_days, 1);
}

#[test]
fn due_dates_land_on_local_midnight() {
    let last = Perf {
        at_secs: 10 * D + 23 * 3600,
        ..perf(RetrievalOutcome::Success, None, 1, 0)
    };
    // UTC+2: 23:00 UTC is already day 11 locally
    let (due, _) = next_plan_due(7, Some(&last), 0, 120, &SkillSettings::default());
    assert_eq!(due, local_midnight(local_day(last.at_secs, 120) + 1, 120));
}

#[test]
fn ladder_climbs_stays_and_drops() {
    let l = [1, 3, 7, 14, 30];
    assert_eq!(next_prompt_step(1, RetrievalOutcome::Success, &l), (2, 7)); // 3 d → 7 d
    assert_eq!(next_prompt_step(1, RetrievalOutcome::Partial, &l), (1, 3));
    assert_eq!(next_prompt_step(1, RetrievalOutcome::Fail, &l), (0, 1));
    assert_eq!(next_prompt_step(0, RetrievalOutcome::Fail, &l), (0, 1));
    assert_eq!(next_prompt_step(4, RetrievalOutcome::Success, &l), (4, 30));
}

#[test]
fn suggests_raising_after_two_good_practices_and_never_applies_it() {
    let s = SkillSettings::default();
    let recent = [
        perf(RetrievalOutcome::Success, Some(1.0), 2, 1),
        perf(RetrievalOutcome::Success, Some(1.0), 2, 4),
    ];
    assert_eq!(
        difficulty_suggestion(&recent, 2, &s),
        Some(Suggestion {
            direction: Direction::Up,
            from: 2,
            to: 3
        })
    );
    let weak = [
        perf(RetrievalOutcome::Success, Some(0.6), 2, 1),
        perf(RetrievalOutcome::Success, Some(1.0), 2, 4),
    ];
    assert_eq!(difficulty_suggestion(&weak, 2, &s), None);
}

#[test]
fn suggests_lowering_after_two_failures_and_respects_bounds() {
    let s = SkillSettings::default();
    let fails = [
        perf(RetrievalOutcome::Fail, None, 3, 1),
        perf(RetrievalOutcome::Fail, None, 3, 4),
    ];
    assert_eq!(difficulty_suggestion(&fails, 3, &s).map(|x| x.to), Some(2));
    let at_min = [
        perf(RetrievalOutcome::Fail, None, 1, 1),
        perf(RetrievalOutcome::Fail, None, 1, 4),
    ];
    assert_eq!(difficulty_suggestion(&at_min, 1, &s), None);
    let at_max = [
        perf(RetrievalOutcome::Success, Some(1.0), 5, 1),
        perf(RetrievalOutcome::Success, Some(1.0), 5, 4),
    ];
    assert_eq!(difficulty_suggestion(&at_max, 5, &s), None);
}

#[test]
fn practices_at_another_difficulty_do_not_count() {
    let s = SkillSettings::default();
    let mixed = [
        perf(RetrievalOutcome::Success, Some(1.0), 1, 1),
        perf(RetrievalOutcome::Success, Some(1.0), 2, 4),
    ];
    assert_eq!(difficulty_suggestion(&mixed, 2, &s), None);
}

#[test]
fn daily_limit_keeps_the_most_overdue() {
    let p: Vec<Pending> = [(1, 1.0), (2, 3.0), (3, 2.0), (4, 0.5), (5, 2.5)]
        .iter()
        .map(|&(id, overdue_ratio)| Pending { id, overdue_ratio })
        .collect();
    let (today, deferred) = pick_today(&p, 3);
    assert_eq!(today, vec![2, 5, 3]);
    assert_eq!(deferred, vec![1, 4]);
}

#[test]
fn settings_validation() {
    assert!(validate_settings(&SkillSettings::default()).is_empty());
    let bad = SkillSettings {
        ladder: vec![3, 1],
        fail_factor: 0.0,
        ..Default::default()
    };
    assert_eq!(validate_settings(&bad).len(), 2);
}
