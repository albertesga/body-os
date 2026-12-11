//! Folds sleep-analysis intervals into nights, per source.
//!
//! Apple gives one category per sample: `InBed` overlaps the detailed ones (awake, core,
//! deep, REM, unspecified), which do not overlap each other. To be robust against a file
//! that repeats samples, the seconds of every category are the length of the *union* of its
//! intervals, and the time asleep is the union of all asleep categories.
//!
//! The grouping rules are product rules, not physiological ones: a session is a run of
//! samples with gaps of at most `SESSION_GAP_S`, and the night is the local day on which the
//! session ends (the morning you wake up). Several sessions ending the same day (a nap) are
//! added to that day and counted.

use std::collections::BTreeMap;

use crate::model::{SleepCategory, SleepIn, SleepNight};

/// Largest gap inside one session.
pub const SESSION_GAP_S: i64 = 2 * 3600;

/// Length of the union of `[start, end)` intervals.
fn union_len(mut v: Vec<(i64, i64)>) -> i64 {
    v.sort_unstable();
    let (mut total, mut cur): (i64, Option<(i64, i64)>) = (0, None);
    for (s, e) in v {
        match cur {
            Some((cs, ce)) if s <= ce => cur = Some((cs, ce.max(e))),
            Some((cs, ce)) => {
                total += ce - cs;
                cur = Some((s, e));
            }
            None => cur = Some((s, e)),
        }
    }
    if let Some((cs, ce)) = cur {
        total += ce - cs;
    }
    total
}

pub fn build_nights(samples: Vec<SleepIn>) -> Vec<SleepNight> {
    let mut by_source: BTreeMap<String, Vec<SleepIn>> = BTreeMap::new();
    for s in samples.into_iter().filter(|s| s.end > s.start) {
        by_source.entry(s.source_name.clone()).or_default().push(s);
    }
    let mut nights: BTreeMap<(String, String), SleepNight> = BTreeMap::new();
    for (source, mut v) in by_source {
        v.sort_by_key(|s| (s.start, s.end));
        let mut i = 0;
        while i < v.len() {
            // One session: extend while the next sample starts within the gap.
            let mut j = i;
            let mut end = v[i].end;
            let mut end_day = v[i].end_day.clone();
            while j + 1 < v.len() && v[j + 1].start - end <= SESSION_GAP_S {
                j += 1;
                if v[j].end > end {
                    end = v[j].end;
                    end_day = v[j].end_day.clone();
                }
            }
            let session = &v[i..=j];
            let sec = |pred: &dyn Fn(SleepCategory) -> bool| {
                union_len(
                    session
                        .iter()
                        .filter(|s| pred(s.category))
                        .map(|s| (s.start, s.end))
                        .collect(),
                )
            };
            let n = nights
                .entry((end_day.clone(), source.clone()))
                .or_insert_with(|| SleepNight {
                    local_day: end_day.clone(),
                    source_name: source.clone(),
                    in_bed_s: 0,
                    asleep_s: 0,
                    core_s: 0,
                    deep_s: 0,
                    rem_s: 0,
                    unspecified_s: 0,
                    awake_s: 0,
                    sessions: 0,
                });
            n.in_bed_s += sec(&|c| c == SleepCategory::InBed);
            n.asleep_s += sec(&|c| c.is_asleep());
            n.core_s += sec(&|c| c == SleepCategory::Core);
            n.deep_s += sec(&|c| c == SleepCategory::Deep);
            n.rem_s += sec(&|c| c == SleepCategory::Rem);
            n.unspecified_s += sec(&|c| c == SleepCategory::Unspecified);
            n.awake_s += sec(&|c| c == SleepCategory::Awake);
            n.sessions += 1;
            i = j + 1;
        }
    }
    nights
        .into_values()
        .filter(|n| n.in_bed_s > 0 || n.asleep_s > 0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use SleepCategory::*;

    const H: i64 = 3600;

    fn s(c: SleepCategory, a: i64, b: i64, day: &str, src: &str) -> SleepIn {
        SleepIn {
            category: c,
            start: a,
            end: b,
            end_day: day.into(),
            source_name: src.into(),
        }
    }

    #[test]
    fn night_with_stages_sums_the_asleep_stages() {
        let v = vec![
            s(InBed, 0, 8 * H, "2026-03-02", "Watch"),
            s(Core, 0, 4 * H, "2026-03-02", "Watch"),
            s(Deep, 4 * H, 5 * H, "2026-03-02", "Watch"),
            s(Awake, 5 * H, 5 * H + 600, "2026-03-02", "Watch"),
            s(Rem, 5 * H + 600, 7 * H, "2026-03-02", "Watch"),
        ];
        let n = build_nights(v);
        assert_eq!(n.len(), 1);
        let n = &n[0];
        assert_eq!(n.local_day, "2026-03-02");
        assert_eq!(
            (n.in_bed_s, n.core_s, n.deep_s, n.rem_s, n.awake_s),
            (8 * H, 4 * H, H, 2 * H - 600, 600)
        );
        assert_eq!(n.asleep_s, 7 * H - 600);
        assert_eq!(n.sessions, 1);
    }

    #[test]
    fn repeated_samples_are_counted_once() {
        let v = vec![
            s(Core, 0, 2 * H, "d", "x"),
            s(Core, 0, 2 * H, "d", "x"),
            s(Core, H, 3 * H, "d", "x"),
        ];
        let n = build_nights(v);
        assert_eq!((n[0].core_s, n[0].asleep_s), (3 * H, 3 * H));
    }

    #[test]
    fn a_nap_ending_the_same_day_is_added_and_counted() {
        let v = vec![
            s(Core, 0, 7 * H, "2026-03-02", "x"),
            s(Core, 12 * H, 13 * H, "2026-03-02", "x"),
        ];
        let n = build_nights(v);
        assert_eq!(n.len(), 1);
        assert_eq!((n[0].asleep_s, n[0].sessions), (8 * H, 2));
    }

    #[test]
    fn a_gap_of_two_hours_keeps_one_session_and_more_splits() {
        let v = vec![s(Core, 0, H, "a", "x"), s(Core, 3 * H, 4 * H, "b", "x")];
        let n = build_nights(v);
        assert_eq!(n.len(), 1, "gap of exactly two hours: same session");
        assert_eq!(n[0].local_day, "b");
        let v = vec![s(Core, 0, H, "a", "x"), s(Core, 3 * H + 1, 4 * H, "b", "x")];
        assert_eq!(build_nights(v).len(), 2);
    }

    #[test]
    fn sources_stay_apart_and_old_unspecified_counts_as_asleep() {
        let v = vec![
            s(Unspecified, 0, 6 * H, "d", "iPhone"),
            s(Core, 0, 5 * H, "d", "Watch"),
        ];
        let n = build_nights(v);
        assert_eq!(n.len(), 2);
        let get = |src: &str| n.iter().find(|x| x.source_name == src).unwrap();
        assert_eq!(get("iPhone").asleep_s, 6 * H);
        assert_eq!(get("iPhone").unspecified_s, 6 * H);
        assert_eq!(get("Watch").asleep_s, 5 * H);
    }

    #[test]
    fn empty_and_zero_length_samples_make_no_night() {
        assert!(build_nights(vec![]).is_empty());
        assert!(build_nights(vec![s(Core, 5, 5, "d", "x")]).is_empty());
        assert!(build_nights(vec![s(Awake, 0, H, "d", "x")]).is_empty());
    }
}
