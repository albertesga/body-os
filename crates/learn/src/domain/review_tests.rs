use super::*;

const T0: i64 = 1_796_000_000; // 2026-11-30T... UTC

fn s() -> Settings {
    Settings::default()
}

#[test]
fn iso_round_trip_and_sqlite_shape() {
    for secs in [0, 86_399, 1_796_000_000, 4_102_444_800, -86_400] {
        assert_eq!(parse_iso_secs(&iso_from_secs(secs)), Some(secs));
    }
    assert_eq!(iso_from_secs(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(
        parse_iso_secs("2026-12-10"),
        Some(days_from_civil(2026, 12, 10) * 86_400)
    );
    assert_eq!(
        parse_iso_secs("2026-12-10T10:30:00Z"),
        Some(days_from_civil(2026, 12, 10) * 86_400 + 37_800)
    );
    assert_eq!(parse_iso_secs("2026-13-10"), None);
    assert_eq!(parse_iso_secs("hola"), None);
    assert_eq!(parse_iso_secs("2026-12-10X10:30:00Z"), None);
}

#[test]
fn local_days_follow_the_offset() {
    // 23:30 UTC on Dec 10 is already Dec 11 at UTC+2.
    let t = parse_iso_secs("2026-12-10T23:30:00Z").unwrap();
    assert_eq!(local_date_string(local_day(t, 0)), "2026-12-10");
    assert_eq!(local_date_string(local_day(t, 120)), "2026-12-11");
    assert_eq!(local_date_string(local_day(t, -300)), "2026-12-10");
    let midnight = local_midnight(local_day(t, 120), 120);
    assert_eq!(iso_from_secs(midnight), "2026-12-10T22:00:00.000Z");
    assert_eq!(local_minutes(t, 120), 90);
}

#[test]
fn first_review_schedules_in_whole_local_days() {
    let step = schedule(None, None, Rating::Good, T0, &s()).unwrap();
    assert_eq!(step.phase, Phase::Review);
    assert!(step.interval_days >= 1.0);
    assert_eq!(
        step.due_secs % 86_400,
        0,
        "vence a medianoche local (UTC+0)"
    );
    assert!(step.before.is_none());
    assert!(step.after.stability > 0.0 && step.after.difficulty >= 1.0);
}

#[test]
fn again_returns_after_the_relearn_step() {
    let first = schedule(None, None, Rating::Again, T0, &s()).unwrap();
    assert_eq!(first.phase, Phase::Learning);
    assert_eq!(first.due_secs, T0 + 600);
    let good = schedule(None, None, Rating::Good, T0, &s()).unwrap();
    let lapse = schedule(
        Some(&good.after),
        Some(T0),
        Rating::Again,
        T0 + 5 * 86_400,
        &s(),
    )
    .unwrap();
    assert_eq!(lapse.phase, Phase::Relearning);
    assert_eq!(lapse.due_secs, T0 + 5 * 86_400 + 600);
    let mut custom = s();
    custom.relearn_minutes = 30;
    assert_eq!(
        schedule(None, None, Rating::Again, T0, &custom)
            .unwrap()
            .due_secs,
        T0 + 1800
    );
}

#[test]
fn intervals_grow_with_the_rating_and_respect_the_cap() {
    let first = schedule(None, None, Rating::Good, T0, &s()).unwrap();
    let all = schedule_all(Some(&first.after), Some(T0), T0 + 3 * 86_400, &s()).unwrap();
    assert!(all[1].interval_days <= all[2].interval_days);
    assert!(all[2].interval_days <= all[3].interval_days);
    assert_eq!(all[0].interval_days, 0.0);
    let mut capped = s();
    capped.max_interval_days = 5;
    let all = schedule_all(Some(&first.after), Some(T0), T0 + 3 * 86_400, &capped).unwrap();
    assert!(all.iter().all(|x| x.interval_days <= 5.0));
    assert_eq!(all[3].interval_days, 5.0);
}

#[test]
fn higher_retention_gives_shorter_intervals() {
    let first = schedule(None, None, Rating::Good, T0, &s()).unwrap();
    let at = |r: f32| {
        let mut st = s();
        st.desired_retention = r;
        schedule(
            Some(&first.after),
            Some(T0),
            Rating::Good,
            T0 + 3 * 86_400,
            &st,
        )
        .unwrap()
        .interval_days
    };
    assert!(at(0.97) < at(0.80));
}

#[test]
fn utc_offset_moves_the_due_time() {
    let mut plus2 = s();
    plus2.utc_offset_minutes = 120;
    let a = schedule(None, None, Rating::Good, T0, &s()).unwrap();
    let b = schedule(None, None, Rating::Good, T0, &plus2).unwrap();
    assert_eq!(local_minutes(b.due_secs, 120), 0, "00:00 locales");
    assert_ne!(a.due_secs, b.due_secs);
}

#[test]
fn replay_is_deterministic_and_matches_stepwise_scheduling() {
    let entries = vec![
        LogEntry {
            rating: Rating::Good,
            reviewed_secs: T0,
        },
        LogEntry {
            rating: Rating::Hard,
            reviewed_secs: T0 + 2 * 86_400,
        },
        LogEntry {
            rating: Rating::Again,
            reviewed_secs: T0 + 6 * 86_400,
        },
        LogEntry {
            rating: Rating::Easy,
            reviewed_secs: T0 + 6 * 86_400 + 700,
        },
    ];
    let a = replay(&entries, &s()).unwrap();
    let b = replay(&entries, &s()).unwrap();
    assert_eq!(a, b);
    // Paso a paso, igual que hace record_review.
    let mut prev: Option<MemState> = None;
    let mut last: Option<i64> = None;
    for (i, e) in entries.iter().enumerate() {
        let step = schedule(prev.as_ref(), last, e.rating, e.reviewed_secs, &s()).unwrap();
        assert_eq!(step, a[i]);
        prev = Some(step.after);
        last = Some(e.reviewed_secs);
    }
    assert_eq!(lapses(&entries), 1);
}

#[test]
fn correcting_a_rating_changes_the_following_schedule() {
    let base = vec![
        LogEntry {
            rating: Rating::Again,
            reviewed_secs: T0,
        },
        LogEntry {
            rating: Rating::Good,
            reviewed_secs: T0 + 86_400,
        },
    ];
    let mut fixed = base.clone();
    fixed[0].rating = Rating::Good;
    let a = replay(&base, &s()).unwrap();
    let b = replay(&fixed, &s()).unwrap();
    assert_ne!(a[1].due_secs, b[1].due_secs);
}

#[test]
fn retrievability_decays_with_time_and_is_a_probability() {
    let first = schedule(None, None, Rating::Good, T0, &s()).unwrap();
    let soon = retrievability(&first.after, T0, T0 + 86_400).unwrap();
    let late = retrievability(&first.after, T0, T0 + 60 * 86_400).unwrap();
    assert!(0.0 < late && late < soon && soon <= 1.0);
}

#[test]
fn ratings_map_to_evidence_conservatively() {
    use RetrievalOutcome::*;
    assert_eq!(Rating::Again.outcome(), Fail);
    assert_eq!(Rating::Hard.outcome(), Partial);
    assert_eq!(Rating::Good.outcome(), Success);
    assert_eq!(Rating::Easy.outcome(), Success);
    for r in Rating::ALL {
        assert_eq!(Rating::from_number(r.number()), Some(r));
    }
    assert_eq!(Rating::from_number(0), None);
}

#[test]
fn settings_are_validated() {
    assert!(validate_settings(&s()).is_empty());
    let mut bad = s();
    bad.max_reviews_per_day = 0;
    bad.desired_retention = 0.99;
    bad.windows = vec![Window {
        start: "09:00".into(),
        end: "08:00".into(),
    }];
    let paths: Vec<_> = validate_settings(&bad)
        .into_iter()
        .map(|i| i.path)
        .collect();
    assert!(paths.contains(&"maxReviewsPerDay".to_string()));
    assert!(paths.contains(&"desiredRetention".to_string()));
    assert!(paths.contains(&"windows.0".to_string()));
    assert_eq!(parse_hhmm("08:30"), Some(510));
    assert_eq!(parse_hhmm("8:30"), None);
    assert_eq!(parse_hhmm("24:00"), None);
}
