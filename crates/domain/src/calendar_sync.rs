//! Week and the calendar of the Mac: what the events of others take, and the decision of what to
//! write, bring or remove so that the plan and the app's own calendar say the same.
//!
//! Pure: it compares three states (the plan, the calendar and what was last in sync) and returns
//! steps. Whoever runs them talks to the calendar and applies the rules of each module. Times are
//! local civil ones, as in the islands: the adapter converts them.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::civil_date::CivilDate;
use crate::week::{BusyTime, DAY_MIN};

/// Weeks that are published, from the Monday of the current one.
pub const PUBLISH_WEEKS: i64 = 8;
/// Losing more events than this at once, and more than half of them, stops the sync.
pub const MAX_LOST: usize = 3;
/// Characters shown of the title of an event of others.
const MAX_TITLE: usize = 200;

vocabulary!(
    /// What an event of the app stands for.
    ItemKind { Island => "island", Study => "study", Meal => "meal" }
);

/// Days whose items are published: `start <= date < end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncWindow {
    pub start: CivilDate,
    pub end: CivilDate,
}

impl SyncWindow {
    pub fn around(today: CivilDate) -> Self {
        let start = today.week_start();
        Self {
            start,
            end: start.add_days(7 * PUBLISH_WEEKS),
        }
    }

    pub fn contains(&self, date: &str) -> bool {
        CivilDate::parse(date).is_some_and(|d| self.start <= d && d < self.end)
    }
}

/// Time inside one day.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Slot {
    pub date: String,
    pub start_min: u32,
    pub duration_min: u32,
}

/// An instant of the user's clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LocalTime {
    pub date: CivilDate,
    pub min: u32,
}

/// An event as the calendar gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarEvent {
    pub event_id: String,
    /// Id of its server. Neither id is guaranteed to survive a sync.
    pub external_id: Option<String>,
    pub calendar_id: String,
    pub title: String,
    pub start: LocalTime,
    /// Exclusive.
    pub end: LocalTime,
    pub all_day: bool,
    /// `false` if it is marked as free, cancelled or declined by the user.
    pub busy: bool,
}

impl CalendarEvent {
    /// Its time, if it fits in one day.
    pub fn slot(&self) -> Option<Slot> {
        let to = match self.start.date.days_until(self.end.date) {
            0 => self.end.min,
            1 if self.end.min == 0 => DAY_MIN,
            _ => return None,
        };
        (!self.all_day && to > self.start.min).then(|| Slot {
            date: self.start.date.to_string(),
            start_min: self.start.min,
            duration_min: to - self.start.min,
        })
    }
}

/// Part of an event of another calendar that falls on one day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExternalEvent {
    /// Only to tell one from another on the screen.
    pub key: String,
    pub title: String,
    pub calendar: String,
    pub date: String,
    /// Both 0 in the ones that last all day.
    pub start_min: u32,
    pub duration_min: u32,
    pub all_day: bool,
    /// It takes time: the proposals avoid it.
    pub busy: bool,
}

/// The days of `event` from `start` to `end`, both included. One that crosses midnight gives a
/// part for each day.
pub fn external_days(
    event: &CalendarEvent,
    calendar: &str,
    start: CivilDate,
    end: CivilDate,
) -> Vec<ExternalEvent> {
    let (from, to) = (event.start, event.end);
    // The end does not count: an event until 00:00 does not touch the next day.
    let last = if to.min == 0 && to.date > from.date {
        to.date.add_days(-1)
    } else {
        to.date
    };
    let mut out = Vec::new();
    let mut day = from.date.max(start);
    while day <= last.min(end) {
        let a = if day == from.date { from.min } else { 0 };
        let b = if day == to.date { to.min } else { DAY_MIN };
        if event.all_day || b > a {
            out.push(ExternalEvent {
                key: format!("{}@{day}-{a}", event.event_id),
                title: clean(&event.title),
                calendar: calendar.to_string(),
                date: day.to_string(),
                start_min: if event.all_day { 0 } else { a },
                duration_min: if event.all_day { 0 } else { b - a },
                all_day: event.all_day,
                busy: event.busy && !event.all_day,
            });
        }
        day = day.add_days(1);
    }
    out
}

/// A title anyone may have written, such as the one of an invitation: one line, without marks that
/// change the direction of the text, and not endless.
fn clean(title: &str) -> String {
    let marks = |c: char| matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    title
        .chars()
        .filter(|c| !marks(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(MAX_TITLE)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Time the events of others take.
pub fn external_busy(events: &[ExternalEvent]) -> Vec<BusyTime> {
    events
        .iter()
        .filter(|e| e.busy)
        .map(|e| BusyTime {
            date: e.date.clone(),
            start_min: e.start_min,
            end_min: e.start_min + e.duration_min,
        })
        .collect()
}

/// Something of the plan with an hour.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlanItem {
    pub kind: ItemKind,
    pub id: u32,
    pub title: String,
    pub slot: Slot,
}

/// An event the app wrote, with what both sides said the last time they agreed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarLink {
    pub kind: ItemKind,
    pub item_id: u32,
    pub event_id: String,
    pub external_id: Option<String>,
    pub title: String,
    pub slot: Slot,
    /// The user deleted its event and the item stays in the plan: it is not published again
    /// until it changes.
    pub muted: bool,
}

/// Why an event of the app is written over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rewrite {
    /// Only the plan changed.
    PlanChanged,
    /// Both changed: the plan wins.
    Conflict,
    /// The event no longer fits in one day.
    DoesNotFit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncStep {
    Create(PlanItem),
    /// Its event was deleted, but the item changed in the plan: the plan wins.
    Recreate(PlanItem),
    Write {
        event_id: String,
        item: PlanItem,
        why: Rewrite,
    },
    /// The event moved: take its time to the plan. `link` carries the ids to keep.
    Bring {
        item: PlanItem,
        to: Slot,
        link: CalendarLink,
    },
    /// The event was deleted in the calendar.
    Lost {
        item: PlanItem,
        link: CalendarLink,
    },
    /// The item left the plan: delete its event, if there is one left.
    Erase {
        link: CalendarLink,
        event_id: Option<String>,
    },
    /// Same content; only what is remembered changes.
    Remember(CalendarLink),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncPlan {
    Steps(Vec<SyncStep>),
    /// Too many events are gone at once: nothing is touched until the user says so.
    Stop {
        lost: usize,
        published: usize,
    },
}

pub struct SyncInput<'a> {
    pub window: SyncWindow,
    /// Items to publish. Only those inside the window count.
    pub items: &'a [PlanItem],
    pub links: &'a [CalendarLink],
    /// Events of the app's own calendar: those of the window and those of the links.
    pub events: &'a [CalendarEvent],
    /// Kinds that could not be read: nothing of theirs is touched.
    pub unread: &'a [ItemKind],
    pub missing: Missing,
    /// The time zone changed: the events look moved and nobody moved them. They are written again
    /// at the hours of the plan.
    pub new_zone: bool,
}

/// What an event that is not there means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// It was deleted, unless there are too many at once.
    Ask,
    /// It was deleted: the user confirmed it.
    Deleted,
    /// Nothing can be told from it, as with a calendar just chosen: it is published again.
    PublishAgain,
}

/// Ids of the events that belong to `links`, also the ones that changed their id.
pub fn linked_events(links: &[CalendarLink], events: &[CalendarEvent]) -> HashSet<String> {
    let mut taken = known_ids(links, events);
    for link in links.iter().filter(|l| !l.muted) {
        if let Some(e) = find_event(link, events, &taken) {
            taken.insert(&e.event_id);
        }
    }
    taken.into_iter().map(str::to_string).collect()
}

/// Events whose id a link still has: no other link takes them.
fn known_ids<'a>(links: &[CalendarLink], events: &'a [CalendarEvent]) -> HashSet<&'a str> {
    events
        .iter()
        .map(|e| e.event_id.as_str())
        .filter(|id| links.iter().any(|l| l.event_id == *id))
        .collect()
}

/// Finds the event of a link by either id: the one of the Mac can change when the account comes
/// back, the one of the server stays. Never by its content: the user may have written one alike.
fn find_event<'a>(
    link: &CalendarLink,
    events: &'a [CalendarEvent],
    taken: &HashSet<&str>,
) -> Option<&'a CalendarEvent> {
    let external = |e: &CalendarEvent| e.external_id.is_some() && e.external_id == link.external_id;
    let free = |e: &&CalendarEvent| !taken.contains(e.event_id.as_str());
    events
        .iter()
        .find(|e| e.event_id == link.event_id)
        .or_else(|| events.iter().filter(free).find(|e| external(e)))
}

/// The event of a link among `events`; none if the item is not published.
pub fn event_of<'a>(link: &CalendarLink, events: &'a [CalendarEvent]) -> Option<&'a CalendarEvent> {
    if link.muted {
        return None;
    }
    find_event(link, events, &HashSet::new())
}

pub fn plan_sync(input: &SyncInput<'_>) -> SyncPlan {
    let read = |k: ItemKind| !input.unread.contains(&k);
    let items: Vec<&PlanItem> = input
        .items
        .iter()
        .filter(|i| read(i.kind) && input.window.contains(&i.slot.date))
        .collect();
    let mut taken = known_ids(input.links, input.events);

    let mut steps = Vec::new();
    let (mut lost, mut published) = (0, 0);
    for item in &items {
        let link = input
            .links
            .iter()
            .find(|l| l.kind == item.kind && l.item_id == item.id);
        let Some(link) = link else {
            steps.push(SyncStep::Create((*item).clone()));
            continue;
        };
        let plan_moved = item.slot != link.slot;
        if link.muted {
            if plan_moved || item.title != link.title {
                steps.push(SyncStep::Create((*item).clone()));
            }
            continue;
        }
        published += 1;
        let Some(event) = find_event(link, input.events, &taken) else {
            if input.missing == Missing::PublishAgain {
                steps.push(SyncStep::Create((*item).clone()));
                continue;
            }
            lost += 1;
            if plan_moved {
                steps.push(SyncStep::Recreate((*item).clone()));
                continue;
            }
            // There is one alike that the app did not write: it stays, and so does the item.
            let alike = |e: &CalendarEvent| {
                !taken.contains(e.event_id.as_str())
                    && e.title == link.title
                    && e.slot().as_ref() == Some(&link.slot)
            };
            if input.events.iter().any(alike) {
                steps.push(SyncStep::Remember(CalendarLink {
                    muted: true,
                    ..link.clone()
                }));
                continue;
            }
            steps.push(SyncStep::Lost {
                item: (*item).clone(),
                link: link.clone(),
            });
            continue;
        };
        taken.insert(&event.event_id);
        let found = CalendarLink {
            event_id: event.event_id.clone(),
            external_id: event.external_id.clone(),
            ..link.clone()
        };
        let write = |why| SyncStep::Write {
            event_id: event.event_id.clone(),
            item: (*item).clone(),
            why,
        };
        let there = event.slot();
        let event_moved = there.as_ref() != Some(&link.slot);
        let agree = there.as_ref() == Some(&item.slot);
        // A title changed only in the calendar stays there: the plan keeps its own.
        let renamed = item.title != link.title;
        steps.push(match (event_moved, plan_moved, there) {
            _ if input.new_zone && !agree => write(Rewrite::PlanChanged),
            (true, false, Some(to)) => SyncStep::Bring {
                item: (*item).clone(),
                to,
                link: found,
            },
            (true, false, None) => write(Rewrite::DoesNotFit),
            (true, true, _) if !agree => write(Rewrite::Conflict),
            _ if renamed || !agree => write(Rewrite::PlanChanged),
            _ => {
                let now = CalendarLink {
                    slot: item.slot.clone(),
                    ..found
                };
                if now == *link {
                    continue;
                }
                SyncStep::Remember(now)
            }
        });
    }
    for link in input.links {
        let gone = !items
            .iter()
            .any(|i| i.kind == link.kind && i.id == link.item_id);
        // Those of past weeks stay as they were.
        if gone && read(link.kind) && input.window.contains(&link.slot.date) {
            let event = if link.muted {
                None
            } else {
                find_event(link, input.events, &taken)
            };
            if let Some(e) = event {
                taken.insert(&e.event_id);
            }
            steps.push(SyncStep::Erase {
                link: link.clone(),
                event_id: event.map(|e| e.event_id.clone()),
            });
        }
    }
    if input.missing == Missing::Ask && lost > MAX_LOST && lost * 2 > published {
        return SyncPlan::Stop { lost, published };
    }
    SyncPlan::Steps(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TUESDAY: &str = "2026-12-29";

    fn d(s: &str) -> CivilDate {
        CivilDate::parse(s).unwrap()
    }

    fn at(date: &str, min: u32) -> LocalTime {
        LocalTime { date: d(date), min }
    }

    fn slot(date: &str, start_min: u32, duration_min: u32) -> Slot {
        Slot {
            date: date.into(),
            start_min,
            duration_min,
        }
    }

    fn event(id: &str, title: &str, from: LocalTime, to: LocalTime) -> CalendarEvent {
        CalendarEvent {
            event_id: id.into(),
            external_id: Some(format!("x-{id}")),
            calendar_id: "own".into(),
            title: title.into(),
            start: from,
            end: to,
            all_day: false,
            busy: true,
        }
    }

    /// One hour on a day, from `min`.
    fn hour(id: &str, title: &str, date: &str, min: u32) -> CalendarEvent {
        event(id, title, at(date, min), at(date, min + 60))
    }

    fn item(id: u32, date: &str, min: u32) -> PlanItem {
        PlanItem {
            kind: ItemKind::Island,
            id,
            title: format!("I{id}"),
            slot: slot(date, min, 60),
        }
    }

    fn link(id: u32, date: &str, min: u32) -> CalendarLink {
        CalendarLink {
            kind: ItemKind::Island,
            item_id: id,
            event_id: format!("e{id}"),
            external_id: Some(format!("x-e{id}")),
            title: format!("I{id}"),
            slot: slot(date, min, 60),
            muted: false,
        }
    }

    fn input<'a>(
        items: &'a [PlanItem],
        links: &'a [CalendarLink],
        events: &'a [CalendarEvent],
    ) -> SyncInput<'a> {
        SyncInput {
            window: SyncWindow::around(d(TUESDAY)),
            items,
            links,
            events,
            unread: &[],
            missing: Missing::Ask,
            new_zone: false,
        }
    }

    fn steps(
        items: &[PlanItem],
        links: &[CalendarLink],
        events: &[CalendarEvent],
    ) -> Vec<SyncStep> {
        match plan_sync(&input(items, links, events)) {
            SyncPlan::Steps(s) => s,
            stop => panic!("{stop:?}"),
        }
    }

    #[test]
    fn the_window_goes_from_this_monday_eight_weeks_on() {
        let w = SyncWindow::around(d(TUESDAY));
        assert!(w.contains("2026-12-28") && w.contains("2027-02-21"));
        assert!(!w.contains("2026-12-27") && !w.contains("2027-02-22") && !w.contains("?"));
    }

    #[test]
    fn an_event_across_midnight_has_a_part_in_each_day() {
        let e = event("a", "Cena", at("2027-01-01", 1380), at("2027-01-02", 60));
        let days = external_days(&e, "Casa", d("2026-12-28"), d("2027-01-03"));
        let parts: Vec<_> = days
            .iter()
            .map(|p| (p.date.as_str(), p.start_min, p.duration_min))
            .collect();
        assert_eq!(parts, [("2027-01-01", 1380, 60), ("2027-01-02", 0, 60)]);
        assert_eq!(external_busy(&days).len(), 2);
        // Only the part of the week asked for.
        assert_eq!(
            external_days(&e, "Casa", d("2027-01-02"), d("2027-01-03")).len(),
            1
        );
        assert_eq!(e.slot(), None);
    }

    #[test]
    fn until_midnight_is_only_one_day() {
        let e = event("a", "Cine", at("2027-01-01", 1320), at("2027-01-02", 0));
        let days = external_days(&e, "Casa", d("2026-12-28"), d("2027-01-03"));
        assert_eq!(days.len(), 1);
        assert_eq!(days[0].duration_min, 120);
        assert_eq!(e.slot(), Some(slot("2027-01-01", 1320, 120)));
    }

    #[test]
    fn all_day_and_free_events_are_seen_and_take_no_time() {
        let mut birthday = event("a", "Cumple", at("2026-12-31", 0), at("2027-01-01", 0));
        birthday.all_day = true;
        let mut free = hour("b", "Opcional", "2026-12-31", 600);
        free.busy = false;
        let days: Vec<_> = [&birthday, &free]
            .into_iter()
            .flat_map(|e| external_days(e, "Casa", d("2026-12-28"), d("2027-01-03")))
            .collect();
        assert_eq!(days.len(), 2);
        assert!(days[0].all_day && birthday.slot().is_none());
        assert!(external_busy(&days).is_empty());
    }

    #[test]
    fn new_items_are_created_and_a_second_pass_does_nothing() {
        let items = [item(1, TUESDAY, 600)];
        assert_eq!(
            steps(&items, &[], &[]),
            [SyncStep::Create(items[0].clone())]
        );
        let events = [hour("e1", "I1", TUESDAY, 600)];
        assert!(steps(&items, &[link(1, TUESDAY, 600)], &events).is_empty());
    }

    #[test]
    fn events_written_by_hand_are_left_alone() {
        let events = [hour("mine", "Dentista", TUESDAY, 600)];
        assert!(steps(&[], &[], &events).is_empty());
        // Not even if it looks like an item without an event.
        let same = [hour("mine", "I1", TUESDAY, 600)];
        let items = [item(1, TUESDAY, 600)];
        assert_eq!(
            steps(&items, &[], &same),
            [SyncStep::Create(items[0].clone())]
        );
    }

    #[test]
    fn items_outside_the_window_are_not_published() {
        let items = [item(1, "2026-12-27", 600), item(2, "2027-02-22", 600)];
        assert!(steps(&items, &[], &[]).is_empty());
    }

    #[test]
    fn moving_in_the_plan_rewrites_the_event() {
        let items = [item(1, TUESDAY, 720)];
        let events = [hour("e1", "I1", TUESDAY, 600)];
        assert_eq!(
            steps(&items, &[link(1, TUESDAY, 600)], &events),
            [SyncStep::Write {
                event_id: "e1".into(),
                item: items[0].clone(),
                why: Rewrite::PlanChanged
            }]
        );
    }

    #[test]
    fn moving_in_the_calendar_brings_the_time() {
        let items = [item(1, TUESDAY, 600)];
        let events = [event(
            "e1",
            "I1",
            at("2026-12-31", 1140),
            at("2026-12-31", 1230),
        )];
        let l = link(1, TUESDAY, 600);
        assert_eq!(
            steps(&items, std::slice::from_ref(&l), &events),
            [SyncStep::Bring {
                item: items[0].clone(),
                to: slot("2026-12-31", 1140, 90),
                link: l
            }]
        );
    }

    #[test]
    fn both_moved_keeps_the_plan_unless_they_agree() {
        let l = [link(1, TUESDAY, 600)];
        let items = [item(1, TUESDAY, 1020)];
        let there = [hour("e1", "I1", TUESDAY, 1200)];
        assert_eq!(
            steps(&items, &l, &there),
            [SyncStep::Write {
                event_id: "e1".into(),
                item: items[0].clone(),
                why: Rewrite::Conflict
            }]
        );
        let same = [hour("e1", "I1", TUESDAY, 1020)];
        assert_eq!(
            steps(&items, &l, &same),
            [SyncStep::Remember(link(1, TUESDAY, 1020))]
        );
    }

    #[test]
    fn an_event_that_no_longer_fits_in_a_day_goes_back() {
        let items = [item(1, TUESDAY, 600)];
        let events = [event("e1", "I1", at(TUESDAY, 1400), at("2026-12-30", 30))];
        assert!(matches!(
            steps(&items, &[link(1, TUESDAY, 600)], &events)[..],
            [SyncStep::Write {
                why: Rewrite::DoesNotFit,
                ..
            }]
        ));
    }

    #[test]
    fn titles_go_only_from_the_plan_to_the_calendar() {
        let l = [link(1, TUESDAY, 600)];
        let items = [item(1, TUESDAY, 600)];
        let renamed_there = [hour("e1", "Otro nombre", TUESDAY, 600)];
        assert!(steps(&items, &l, &renamed_there).is_empty());
        let mut renamed = items[0].clone();
        renamed.title = "Leer".into();
        let events = [hour("e1", "I1", TUESDAY, 600)];
        assert!(matches!(
            steps(&[renamed], &l, &events)[..],
            [SyncStep::Write { .. }]
        ));
    }

    #[test]
    fn an_event_with_new_ids_is_found_again() {
        let items = [item(1, TUESDAY, 600)];
        let l = [link(1, TUESDAY, 600)];
        let mut e = hour("new", "I1", TUESDAY, 600);
        e.external_id = Some("x-e1".into());
        let got = steps(&items, &l, std::slice::from_ref(&e));
        let [SyncStep::Remember(now)] = &got[..] else {
            panic!("{got:?}")
        };
        assert_eq!(now.event_id, "new");
    }

    #[test]
    fn an_event_alike_is_not_taken_and_keeps_the_item() {
        let hand = hour("hand", "I1", TUESDAY, 600);
        let got = steps(
            &[item(1, TUESDAY, 600)],
            &[link(1, TUESDAY, 600)],
            std::slice::from_ref(&hand),
        );
        assert!(matches!(&got[..], [SyncStep::Remember(l)] if l.muted && l.event_id == "e1"));
        // Taken off the plan later, the one written by hand stays.
        let later = steps(&[], &got_links(&got), &[hand]);
        assert!(matches!(
            &later[..],
            [SyncStep::Erase { event_id: None, .. }]
        ));
    }

    fn got_links(steps: &[SyncStep]) -> Vec<CalendarLink> {
        let links = steps.iter().filter_map(|s| match s {
            SyncStep::Remember(l) => Some(l.clone()),
            _ => None,
        });
        links.collect()
    }

    #[test]
    fn changed_here_and_deleted_there_keeps_the_plan() {
        let i = item(1, TUESDAY, 700);
        let got = steps(std::slice::from_ref(&i), &[link(1, TUESDAY, 600)], &[]);
        assert_eq!(got, [SyncStep::Recreate(i)]);
    }

    #[test]
    fn a_calendar_just_chosen_or_another_zone_never_change_the_plan() {
        let items: Vec<_> = (1..=5).map(|i| item(i, TUESDAY, 60 * i)).collect();
        let links: Vec<_> = (1..=5).map(|i| link(i, TUESDAY, 60 * i)).collect();
        let mut chosen = input(&items, &links, &[]);
        chosen.missing = Missing::PublishAgain;
        let SyncPlan::Steps(got) = plan_sync(&chosen) else {
            panic!()
        };
        assert!(got.iter().all(|s| matches!(s, SyncStep::Create(_))));
        let moved: Vec<_> = (1..=5)
            .map(|i| hour(&format!("e{i}"), &format!("I{i}"), TUESDAY, 60 * i + 360))
            .collect();
        let mut travelling = input(&items, &links, &moved);
        travelling.new_zone = true;
        let SyncPlan::Steps(got) = plan_sync(&travelling) else {
            panic!()
        };
        assert_eq!(got.len(), 5);
        for s in got {
            assert!(matches!(
                s,
                SyncStep::Write {
                    why: Rewrite::PlanChanged,
                    ..
                }
            ));
        }
    }

    #[test]
    fn titles_of_others_are_one_short_line() {
        let mut e = hour("e1", "", TUESDAY, 600);
        e.title = format!("A\n\u{202E}B{}", "x".repeat(500));
        let day = d(TUESDAY);
        let title = external_days(&e, "", day, day).remove(0).title;
        assert!(title.starts_with("A Bx") && title.chars().count() == 200);
    }

    #[test]
    fn two_equal_items_never_share_an_event() {
        let twin = |id| PlanItem {
            title: "Leer".into(),
            ..item(id, TUESDAY, 600)
        };
        let tie = |id| CalendarLink {
            title: "Leer".into(),
            ..link(id, TUESDAY, 600)
        };
        // Only the event of the second one is left: the first is lost, not taken from it.
        let got = steps(
            &[twin(1), twin(2)],
            &[tie(1), tie(2)],
            &[hour("e2", "Leer", TUESDAY, 600)],
        );
        assert!(matches!(&got[..], [SyncStep::Lost { item, .. }] if item.id == 1));
    }

    #[test]
    fn deleted_there_is_lost_and_deleted_here_is_erased() {
        let items = [item(1, TUESDAY, 600)];
        let l = [link(1, TUESDAY, 600)];
        assert!(matches!(
            steps(&items, &l, &[])[..],
            [SyncStep::Lost { .. }]
        ));
        let events = [hour("e1", "I1", TUESDAY, 600)];
        assert_eq!(
            steps(&[], &l, &events),
            [SyncStep::Erase {
                link: l[0].clone(),
                event_id: Some("e1".into())
            }]
        );
        assert!(matches!(
            steps(&[], &l, &[])[..],
            [SyncStep::Erase { event_id: None, .. }]
        ));
    }

    #[test]
    fn past_weeks_stay_as_they_were() {
        let l = [link(1, "2026-12-22", 600)];
        let events = [hour("e1", "I1", "2026-12-22", 600)];
        assert!(steps(&[], &l, &events).is_empty());
        // Moved to this week, its event follows it instead of being repeated.
        let items = [item(1, TUESDAY, 600)];
        assert!(matches!(
            steps(&items, &l, &events)[..],
            [SyncStep::Write { .. }]
        ));
    }

    #[test]
    fn a_muted_item_comes_back_only_when_it_changes() {
        let mut l = link(1, TUESDAY, 600);
        l.muted = true;
        let l = [l];
        assert!(steps(&[item(1, TUESDAY, 600)], &l, &[]).is_empty());
        assert!(matches!(
            steps(&[item(1, TUESDAY, 720)], &l, &[])[..],
            [SyncStep::Create(_)]
        ));
    }

    #[test]
    fn what_cannot_be_read_is_not_taken_for_deleted() {
        let mut study = link(1, TUESDAY, 600);
        study.kind = ItemKind::Study;
        let l = [study];
        let events = [hour("e1", "I1", TUESDAY, 600)];
        let mut i = input(&[], &l, &events);
        i.unread = &[ItemKind::Study];
        assert_eq!(plan_sync(&i), SyncPlan::Steps(vec![]));
    }

    #[test]
    fn a_mass_loss_stops_everything_until_it_is_accepted() {
        let items: Vec<_> = (1..=7).map(|n| item(n, TUESDAY, 60 * n)).collect();
        let links: Vec<_> = (1..=7).map(|n| link(n, TUESDAY, 60 * n)).collect();
        let events: Vec<_> = (1..=7)
            .map(|n| hour(&format!("e{n}"), &format!("I{n}"), TUESDAY, 60 * n))
            .collect();
        // Four of seven are gone; three of seven are a normal clean-up.
        assert_eq!(
            plan_sync(&input(&items, &links, &events[..3])),
            SyncPlan::Stop {
                lost: 4,
                published: 7
            }
        );
        assert_eq!(steps(&items, &links, &events[..4]).len(), 3);
        let mut ok = input(&items, &links, &events[..3]);
        ok.missing = Missing::Deleted;
        assert!(matches!(plan_sync(&ok), SyncPlan::Steps(s) if s.len() == 4));
    }
}
