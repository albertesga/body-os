//! Which domain is studied each day of a week. Finding the hour is up to who knows the rest of
//! the day.
use serde::Serialize;

/// Time a domain should get this week and the time it already has, done or planned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainShare {
    pub domain_id: String,
    pub weekly_minutes: u32,
    pub has_minutes: u32,
}

/// A day that can still get study, with the time it has left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudyDay {
    pub date: String,
    pub free_minutes: u32,
    /// Domain already planned or studied that day.
    pub has: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DayShare {
    pub date: String,
    pub domain_id: String,
    pub minutes: u32,
}

/// One session a day, of the domain that is furthest from its weekly time. On a draw, the one
/// that was not studied the day before, and then the preferred one (`domains` come in order).
/// Sessions last a multiple of 5 minutes between `min` and `max`.
pub fn share_week(days: &[StudyDay], domains: &[DomainShare], min: u32, max: u32) -> Vec<DayShare> {
    let mut has: Vec<u32> = domains.iter().map(|d| d.has_minutes).collect();
    let mut out: Vec<DayShare> = vec![];
    let mut last: Vec<String> = vec![];
    for day in days {
        let minutes = day.free_minutes.min(max) / 5 * 5;
        let pick = (minutes >= min)
            .then(|| {
                (0..domains.len()).max_by_key(|i| {
                    let d = &domains[*i];
                    let missing = d.weekly_minutes.saturating_sub(has[*i]);
                    let fresh = !last.contains(&d.domain_id) && !day.has.contains(&d.domain_id);
                    (missing.min(minutes), fresh, missing, std::cmp::Reverse(*i))
                })
            })
            .flatten();
        last = day.has.clone();
        if let Some(i) = pick {
            has[i] += minutes;
            last.push(domains[i].domain_id.clone());
            out.push(DayShare {
                date: day.date.clone(),
                domain_id: domains[i].domain_id.clone(),
                minutes,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(n: u32, free_minutes: u32) -> StudyDay {
        StudyDay {
            date: format!("2026-12-{n}"),
            free_minutes,
            has: vec![],
        }
    }

    fn domain(id: &str, weekly_minutes: u32, has_minutes: u32) -> DomainShare {
        DomainShare {
            domain_id: id.into(),
            weekly_minutes,
            has_minutes,
        }
    }

    fn ids(v: &[DayShare]) -> Vec<&str> {
        v.iter().map(|s| s.domain_id.as_str()).collect()
    }

    #[test]
    fn domains_take_turns_and_the_preferred_one_gets_the_odd_day() {
        let days: Vec<_> = (14..19).map(|n| day(n, 15)).collect();
        let domains = [domain("english", 40, 0), domain("history", 35, 0)];
        let v = share_week(&days, &domains, 5, 45);
        assert_eq!(
            ids(&v),
            ["english", "history", "english", "history", "english"]
        );
        assert!(v.iter().all(|s| s.minutes == 15));
        assert_eq!(v, share_week(&days, &domains, 5, 45));
    }

    #[test]
    fn what_is_already_there_counts() {
        let days = [day(17, 15), day(18, 15)];
        let domains = [domain("english", 40, 45), domain("history", 35, 0)];
        assert_eq!(
            ids(&share_week(&days, &domains, 5, 45)),
            ["history", "history"]
        );
    }

    #[test]
    fn a_day_without_time_is_left_alone_and_a_long_one_is_cut() {
        let days = [day(14, 4), day(15, 90), day(16, 13)];
        let v = share_week(&days, &[domain("english", 100, 0)], 5, 45);
        let got: Vec<_> = v.iter().map(|s| (s.date.as_str(), s.minutes)).collect();
        assert_eq!(got, [("2026-12-15", 45), ("2026-12-16", 10)]);
        assert!(share_week(&days, &[], 5, 45).is_empty());
    }
}
