use std::sync::Arc;

use body_os_domain::calendar_sync::LocalTime;
use body_os_domain::profile::GoalId;
use body_os_domain::week::overlaps;
use body_os_mac_calendar::CalendarInfo;

use super::*;
use crate::calendar::EntryAction;
use crate::plan::tests::state_with_profile;

const MONDAY: &str = "2026-12-07";
const WEDNESDAY: &str = "2026-12-09";
const OWN: &str = "own";
const WORK: &str = "work";

/// A calendar in memory. The test plays the part of the user in Google through `Shared`.
#[derive(Default)]
struct Fake {
    access: Option<Access>,
    calendars: Vec<CalendarInfo>,
    events: Vec<CalendarEvent>,
    next: u32,
    writes: u32,
    changed: bool,
    broken: bool,
    /// The events with this title cannot be written.
    refused: Option<String>,
    zone: &'static str,
}

type Shared = Arc<Mutex<Fake>>;
struct FakeStore(Shared);

fn times(slot: &Slot) -> (LocalTime, LocalTime) {
    let date = d(&slot.date);
    let end = slot.start_min + slot.duration_min;
    let at = |min: u32| LocalTime {
        date: date.add_days(i64::from(min / 1440)),
        min: min % 1440,
    };
    (at(slot.start_min), at(end))
}

impl FakeStore {
    fn fake(&self) -> MutexGuard<'_, Fake> {
        self.0.lock().unwrap()
    }

    fn write(
        &self,
        f: impl FnOnce(&mut Fake) -> Result<EventIds, CalendarError>,
    ) -> Result<EventIds, CalendarError> {
        let mut fake = self.fake();
        if fake.broken {
            return Err(CalendarError::NoAnswer);
        }
        fake.writes += 1;
        f(&mut fake)
    }
}

impl CalendarStore for FakeStore {
    fn access(&self) -> Access {
        self.fake().access.unwrap_or(Access::NotAsked)
    }
    fn request_access(&self) -> Result<Access, CalendarError> {
        Ok(*self.fake().access.get_or_insert(Access::Granted))
    }
    fn calendars(&self) -> Result<Vec<CalendarInfo>, CalendarError> {
        Ok(self.fake().calendars.clone())
    }
    fn events(
        &self,
        ids: &[String],
        from: CivilDate,
        to: CivilDate,
    ) -> Result<Vec<CalendarEvent>, CalendarError> {
        let start = LocalTime { date: from, min: 0 };
        let end = LocalTime { date: to, min: 0 };
        let all = self.fake().events.clone();
        Ok(all
            .into_iter()
            .filter(|e| ids.contains(&e.calendar_id) && e.start < end && e.end > start)
            .collect())
    }
    fn find(&self, calendar: &str, ids: &[EventIds]) -> Result<Vec<CalendarEvent>, CalendarError> {
        let all = self.fake().events.clone();
        Ok(all
            .into_iter()
            .filter(|e| {
                let same = |i: &EventIds| {
                    i.event_id == e.event_id
                        || (i.external_id.is_some() && i.external_id == e.external_id)
                };
                e.calendar_id == calendar && ids.iter().any(same)
            })
            .collect())
    }
    fn create(&self, calendar: &str, title: &str, slot: &Slot) -> Result<EventIds, CalendarError> {
        self.write(|f| {
            if f.refused.as_deref() == Some(title) {
                return Err(CalendarError::System(1));
            }
            f.next += 1;
            let ids = EventIds {
                event_id: format!("e{}", f.next),
                external_id: Some(format!("x{}", f.next)),
            };
            let (start, end) = times(slot);
            f.events.push(CalendarEvent {
                event_id: ids.event_id.clone(),
                external_id: ids.external_id.clone(),
                calendar_id: calendar.into(),
                title: title.into(),
                start,
                end,
                all_day: false,
                busy: true,
            });
            Ok(ids)
        })
    }
    fn update(
        &self,
        calendar: &str,
        id: &str,
        title: &str,
        slot: &Slot,
    ) -> Result<EventIds, CalendarError> {
        self.write(|f| {
            let e = f
                .events
                .iter_mut()
                .find(|e| e.event_id == id && e.calendar_id == calendar)
                .ok_or(CalendarError::NoEvent)?;
            (e.start, e.end) = times(slot);
            e.title = title.into();
            Ok(EventIds {
                event_id: id.into(),
                external_id: e.external_id.clone(),
            })
        })
    }
    fn delete(&self, calendar: &str, id: &str) -> Result<(), CalendarError> {
        self.write(|f| {
            let n = f.events.len();
            f.events
                .retain(|e| !(e.event_id == id && e.calendar_id == calendar));
            if f.events.len() == n {
                return Err(CalendarError::NoEvent);
            }
            Ok(EventIds {
                event_id: id.into(),
                external_id: None,
            })
        })
        .map(|_| ())
    }
    fn zone(&self) -> Result<String, CalendarError> {
        Ok(self.fake().zone.into())
    }
    fn take_changed(&self) -> bool {
        std::mem::take(&mut self.fake().changed)
    }
    fn refresh(&self) {}
}

fn d(s: &str) -> CivilDate {
    CivilDate::parse(s).unwrap()
}

fn slot(date: &str, start_min: u32, duration_min: u32) -> Slot {
    Slot {
        date: date.into(),
        start_min,
        duration_min,
    }
}

fn info(id: &str, title: &str, writable: bool) -> CalendarInfo {
    CalendarInfo {
        id: id.into(),
        title: title.into(),
        account: "Google".into(),
        writable,
    }
}

fn attach(s: AppState) -> (AppState, Shared) {
    let fake = Shared::default();
    fake.lock().unwrap().calendars = vec![
        info(OWN, "Plan OS", true),
        info(WORK, "Trabajo", true),
        info("holidays", "Festivos", false),
    ];
    (s.with_calendar(Box::new(FakeStore(fake.clone()))), fake)
}

fn settings() -> CalendarSyncInput {
    CalendarSyncInput {
        read_ids: vec![WORK.into()],
        target_id: Some(OWN.into()),
        publish_study: true,
        publish_meals: true,
    }
}

fn connected(s: AppState) -> (AppState, Shared) {
    let (s, fake) = attach(s);
    s.connect_calendar("t").unwrap();
    s.save_calendar_settings(settings(), "t").unwrap();
    (s, fake)
}

/// Workout A on Monday and Workout B on Thursday, without an hour, and the calendar connected.
fn setup() -> (AppState, Shared) {
    let s = state_with_profile(GoalId::Strength, 5400);
    s.apply_training_plan(MONDAY, "t").unwrap();
    connected(s)
}

fn sync(s: &AppState) -> SyncReport {
    s.sync_calendar(MONDAY, true, "t").unwrap()
}

fn put(s: &AppState, title: &str, at: Slot) -> PlanIsland {
    save(s, None, Some(title), at, None)
}

fn save(
    s: &AppState,
    id: Option<u32>,
    title: Option<&str>,
    at: Slot,
    entry: Option<u32>,
) -> PlanIsland {
    let input = IslandInput {
        id,
        date: at.date,
        start_min: at.start_min,
        duration_min: at.duration_min,
        theme_id: 1,
        title: title.map(Into::into),
        note: Some("algo privado".into()),
        done: false,
        calendar_entry_id: entry,
    };
    s.save_island(input, true, "t").unwrap().island.unwrap()
}

/// Gives an hour to the first session of the week, on its own day.
fn place_session(s: &AppState) -> PlanIsland {
    let e = s.get_week(MONDAY, MONDAY, "t").unwrap().unplaced.remove(0);
    save(
        s,
        None,
        None,
        slot(&e.date, 1080, 60),
        Some(e.calendar_entry_id),
    )
}

fn event(fake: &Shared, title: &str) -> CalendarEvent {
    let f = fake.lock().unwrap();
    f.events.iter().find(|e| e.title == title).unwrap().clone()
}

fn move_event(fake: &Shared, title: &str, to: &Slot) {
    let mut f = fake.lock().unwrap();
    let e = f.events.iter_mut().find(|e| e.title == title).unwrap();
    (e.start, e.end) = times(to);
}

fn delete_event(fake: &Shared, title: &str) {
    fake.lock().unwrap().events.retain(|e| e.title != title);
}

fn by_hand(fake: &Shared, calendar: &str, title: &str, at: &Slot) {
    let (start, end) = times(at);
    fake.lock().unwrap().events.push(CalendarEvent {
        event_id: format!("hand-{title}"),
        external_id: None,
        calendar_id: calendar.into(),
        title: title.into(),
        start,
        end,
        all_day: false,
        busy: true,
    });
}

fn islands(s: &AppState) -> Vec<PlanIsland> {
    s.get_week(MONDAY, MONDAY, "t").unwrap().islands
}

#[test]
fn without_connecting_nothing_is_asked_nor_written() {
    let (s, fake) = attach(state_with_profile(GoalId::Strength, 5400));
    put(&s, "Leer", slot(MONDAY, 600, 60));
    assert_eq!(sync(&s), SyncReport::default());
    assert_eq!(fake.lock().unwrap().access, None);
    assert!(fake.lock().unwrap().events.is_empty());
    assert_eq!(
        s.get_week(MONDAY, MONDAY, "t").unwrap().external_status,
        MealsStatus::Off
    );
    assert!(s.save_calendar_settings(settings(), "t").is_err());
}

#[test]
fn a_refusal_leaves_everything_as_it_was() {
    let (s, fake) = attach(state_with_profile(GoalId::Strength, 5400));
    fake.lock().unwrap().access = Some(Access::Denied);
    let st = s.connect_calendar("t").unwrap();
    assert_eq!((st.access, st.connected), (CalendarAccess::Denied, false));
    assert!(st.calendars.is_empty());
}

#[test]
fn other_systems_say_so() {
    let s = state_with_profile(GoalId::Strength, 5400);
    let st = s.connect_calendar("t").unwrap();
    assert_eq!(st.access, CalendarAccess::Unsupported);
    let card = s.calendar_integration().unwrap();
    assert_eq!(card.status, IntegrationStatus::NotAvailable);
    assert_eq!(card.sync, SyncState::Off);
}

#[test]
fn only_seeing_writes_nothing() {
    let (s, fake) = attach(state_with_profile(GoalId::Strength, 5400));
    s.connect_calendar("t").unwrap();
    let only_read = CalendarSyncInput {
        target_id: None,
        ..settings()
    };
    s.save_calendar_settings(only_read, "t").unwrap();
    put(&s, "Leer", slot(MONDAY, 600, 60));
    by_hand(&fake, WORK, "Comité", &slot(MONDAY, 600, 60));
    sync(&s);
    assert_eq!(fake.lock().unwrap().writes, 0);
    assert_eq!(s.get_week(MONDAY, MONDAY, "t").unwrap().external.len(), 1);
    assert_eq!(s.calendar_integration().unwrap().sync, SyncState::On);
}

#[test]
fn the_target_must_be_its_own_and_writable() {
    let (s, _) = attach(state_with_profile(GoalId::Strength, 5400));
    s.connect_calendar("t").unwrap();
    for target in ["holidays", "nope", WORK] {
        let bad = CalendarSyncInput {
            target_id: Some(target.into()),
            ..settings()
        };
        let e = s.save_calendar_settings(bad, "t").unwrap_err();
        assert_eq!(e.field.as_deref(), Some("target_id"), "{target}");
    }
}

#[test]
fn publishes_title_and_hour_once() {
    let (s, fake) = setup();
    place_session(&s);
    put(&s, "Leer", slot(WEDNESDAY, 1400, 40));
    by_hand(&fake, OWN, "Dentista", &slot(WEDNESDAY, 600, 30));
    let r = sync(&s);
    assert!(r.notices.is_empty() && r.error.is_none());
    let session = event(&fake, "Sesión A");
    assert_eq!(session.slot(), Some(slot(MONDAY, 1080, 60)));
    assert_eq!(event(&fake, "Leer").slot(), Some(slot(WEDNESDAY, 1400, 40)));
    assert_eq!(fake.lock().unwrap().events.len(), 3);
    // Again, forced: nothing to write.
    let writes = fake.lock().unwrap().writes;
    sync(&s);
    assert_eq!(fake.lock().unwrap().writes, writes);
    // The event written by hand is seen as one of others; the app's own ones are not repeated.
    let w = s.get_week(MONDAY, MONDAY, "t").unwrap();
    let seen: Vec<_> = w.external.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(seen, ["Dentista"]);
}

#[test]
fn changes_of_the_plan_reach_the_event() {
    let (s, fake) = setup();
    let i = put(&s, "Leer", slot(MONDAY, 600, 60));
    sync(&s);
    save(
        &s,
        Some(i.id),
        Some("Leer más"),
        slot(WEDNESDAY, 720, 90),
        None,
    );
    // Not forced: the change of the plan is enough.
    s.sync_calendar(MONDAY, false, "t").unwrap();
    assert_eq!(
        event(&fake, "Leer más").slot(),
        Some(slot(WEDNESDAY, 720, 90))
    );
    s.delete_island(i.id).unwrap();
    s.sync_calendar(MONDAY, false, "t").unwrap();
    assert!(fake.lock().unwrap().events.is_empty());
}

#[test]
fn moving_a_session_in_the_calendar_moves_it_in_the_plan() {
    let (s, fake) = setup();
    let i = place_session(&s);
    sync(&s);
    move_event(&fake, "Sesión A", &slot("2026-12-08", 1140, 75));
    let r = sync(&s);
    assert!(r.changed && r.notices.is_empty(), "{r:?}");
    let now = &islands(&s)[0];
    assert_eq!(
        (now.id, now.date.as_str(), now.start_min, now.duration_min),
        (i.id, "2026-12-08", 1140, 75)
    );
    assert_eq!(now.note.as_deref(), Some("algo privado"));
    let entry = s
        .entry_or_err(i.session.unwrap().calendar_entry_id)
        .unwrap();
    assert_eq!(entry.date, "2026-12-08");
}

#[test]
fn a_finished_session_goes_back_to_its_hour() {
    let (s, fake) = setup();
    let i = place_session(&s);
    sync(&s);
    let entry = i.session.unwrap().calendar_entry_id;
    s.update_calendar_entry(entry, EntryAction::Complete, false, "t")
        .unwrap();
    move_event(&fake, "Sesión A", &slot(WEDNESDAY, 600, 60));
    let r = sync(&s);
    assert_eq!(r.notices.len(), 1);
    assert_eq!(r.notices[0].kind, SyncNoticeKind::Rejected);
    assert!(r.notices[0]
        .reason
        .as_deref()
        .is_some_and(|t| !t.is_empty()));
    assert_eq!(
        event(&fake, "Sesión A").slot(),
        Some(slot(MONDAY, 1080, 60))
    );
    assert_eq!(islands(&s)[0].date, MONDAY);
    // Deleting its event does not take it off either.
    delete_event(&fake, "Sesión A");
    assert_eq!(sync(&s).notices[0].kind, SyncNoticeKind::Kept);
    assert_eq!(islands(&s).len(), 1);
    assert!(sync(&s).notices.is_empty());
}

#[test]
fn the_plan_wins_when_both_change() {
    let (s, fake) = setup();
    let i = put(&s, "Leer", slot(MONDAY, 600, 60));
    sync(&s);
    save(&s, Some(i.id), Some("Leer"), slot(MONDAY, 1020, 60), None);
    move_event(&fake, "Leer", &slot(MONDAY, 1200, 60));
    let r = sync(&s);
    assert_eq!(r.notices[0].kind, SyncNoticeKind::Conflict);
    assert_eq!(event(&fake, "Leer").slot(), Some(slot(MONDAY, 1020, 60)));
    assert_eq!(islands(&s)[0].start_min, 1020);
}

#[test]
fn what_the_rules_do_not_allow_is_undone() {
    let (s, fake) = setup();
    put(&s, "Leer", slot(MONDAY, 600, 60));
    sync(&s);
    // Shorter than an island can be.
    move_event(&fake, "Leer", &slot(MONDAY, 600, 5));
    assert_eq!(sync(&s).notices[0].kind, SyncNoticeKind::Rejected);
    assert_eq!(event(&fake, "Leer").slot(), Some(slot(MONDAY, 600, 60)));
}

#[test]
fn deleting_in_the_calendar_takes_the_island_off() {
    let (s, fake) = setup();
    place_session(&s);
    let own = put(&s, "Leer", slot(MONDAY, 600, 60));
    sync(&s);
    delete_event(&fake, "Leer");
    let r = sync(&s);
    assert_eq!(r.notices[0].kind, SyncNoticeKind::Removed);
    assert_eq!(r.notices[0].island, Some(own));
    delete_event(&fake, "Sesión A");
    sync(&s);
    let w = s.get_week(MONDAY, MONDAY, "t").unwrap();
    assert!(w.islands.is_empty());
    // The session is still pending and waits for an hour.
    assert_eq!(w.unplaced.len(), 2);
}

#[test]
fn a_mass_loss_waits_for_the_user() {
    let (s, fake) = setup();
    for k in 0..5 {
        put(&s, &format!("Isla {k}"), slot(MONDAY, 600 + 60 * k, 60));
    }
    sync(&s);
    fake.lock().unwrap().events.clear();
    assert_eq!(sync(&s).paused, Some(CalendarPause::EventsMissing));
    assert_eq!(islands(&s).len(), 5);
    let r = s
        .resolve_calendar_pause(PauseAnswer::PublishAgain, MONDAY, "t")
        .unwrap();
    assert_eq!((r.paused, r.notices.len()), (None, 0));
    assert_eq!(fake.lock().unwrap().events.len(), 5);

    fake.lock().unwrap().events.clear();
    sync(&s);
    let r = s
        .resolve_calendar_pause(PauseAnswer::TakeOff, MONDAY, "t")
        .unwrap();
    assert_eq!(r.notices.len(), 5);
    assert!(islands(&s).is_empty());
    assert!(s
        .resolve_calendar_pause(PauseAnswer::TakeOff, MONDAY, "t")
        .is_err());
}

#[test]
fn a_lost_account_never_empties_the_week() {
    let (s, fake) = setup();
    put(&s, "Leer", slot(MONDAY, 600, 60));
    sync(&s);
    let (calendars, events) = {
        let mut f = fake.lock().unwrap();
        (
            std::mem::take(&mut f.calendars),
            std::mem::take(&mut f.events),
        )
    };
    assert_eq!(sync(&s).paused, Some(CalendarPause::CalendarMissing));
    assert_eq!(islands(&s).len(), 1);
    // The account is back with another id for the same calendar: its events are recognised.
    {
        let mut f = fake.lock().unwrap();
        f.calendars = calendars;
        f.calendars[0].id = "own-2".into();
        f.events = events;
        for e in &mut f.events {
            e.calendar_id = "own-2".into();
            e.event_id = format!("new-{}", e.event_id);
        }
    }
    let again = CalendarSyncInput {
        target_id: Some("own-2".into()),
        ..settings()
    };
    s.save_calendar_settings(again, "t").unwrap();
    let r = sync(&s);
    assert_eq!((r.paused, r.notices.len()), (None, 0));
    assert_eq!(fake.lock().unwrap().events.len(), 1);
}

#[test]
fn a_failure_keeps_the_plan_and_is_tried_again() {
    let (s, fake) = setup();
    fake.lock().unwrap().broken = true;
    put(&s, "Leer", slot(MONDAY, 600, 60));
    let r = sync(&s);
    assert!(r.error.is_some());
    assert_eq!(s.calendar_state().unwrap().last_error, r.error);
    assert_eq!(islands(&s).len(), 1);
    fake.lock().unwrap().broken = false;
    let r = s.sync_calendar(MONDAY, false, "t").unwrap();
    assert_eq!(r.error, None);
    assert_eq!(fake.lock().unwrap().events.len(), 1);
}

#[test]
fn what_cannot_be_read_is_said_and_its_events_stay() {
    let (s, fake) = connected(crate::learn::testing::ready());
    s.learn_save_study(&StudyBlockInput {
        id: None,
        domain_id: Some("english".into()),
        date: MONDAY.into(),
        start_min: Some(1140),
        duration_min: 20,
    })
    .unwrap();
    sync(&s);
    s.learn(|c| Ok(c.execute_batch("ALTER TABLE calendar_entry RENAME TO gone")?))
        .unwrap();
    assert!(sync(&s).error.is_some_and(|e| e.contains("estudio")));
    assert_eq!(fake.lock().unwrap().events.len(), 1);
}

#[test]
fn losing_the_permission_is_said() {
    let (s, fake) = setup();
    fake.lock().unwrap().access = Some(Access::NotAsked);
    let r = sync(&s);
    assert!(r.access_lost && r.error.is_some());
    let w = s.get_week(MONDAY, MONDAY, "t").unwrap();
    assert_eq!(w.external_status, MealsStatus::Failed);
    // Given again, everything goes on with what was chosen.
    fake.lock().unwrap().access = Some(Access::Granted);
    let st = s.connect_calendar("t").unwrap();
    assert_eq!(st.target_id.as_deref(), Some(OWN));
    let r = sync(&s);
    assert!(!r.access_lost && r.error.is_none());
    let w = s.get_week(MONDAY, MONDAY, "t").unwrap();
    assert_eq!(w.external_status, MealsStatus::Ready);
}

#[test]
fn never_connected_is_not_a_lost_permission() {
    let (s, _) = setup();
    s.disconnect_calendar(false, "t").unwrap();
    assert!(!sync(&s).access_lost);
}

#[test]
fn disconnecting_keeps_the_plan() {
    for remove in [false, true] {
        let (s, fake) = setup();
        put(&s, "Leer", slot(MONDAY, 600, 60));
        by_hand(&fake, OWN, "Dentista", &slot(MONDAY, 720, 30));
        sync(&s);
        assert!(!s.disconnect_calendar(remove, "t").unwrap().connected);
        let left = fake.lock().unwrap().events.len();
        assert_eq!(left, if remove { 1 } else { 2 });
        assert_eq!(islands(&s).len(), 1);
        // Connecting again does not repeat what was left there.
        s.connect_calendar("t").unwrap();
        sync(&s);
        assert_eq!(fake.lock().unwrap().events.len(), 2);
    }
}

#[test]
fn another_calendar_takes_the_events_with_it() {
    let (s, fake) = setup();
    put(&s, "Leer", slot(MONDAY, 600, 60));
    sync(&s);
    let other = CalendarSyncInput {
        read_ids: vec![],
        target_id: Some(WORK.into()),
        ..settings()
    };
    s.save_calendar_settings(other, "t").unwrap();
    sync(&s);
    let f = fake.lock().unwrap();
    assert_eq!(f.events.len(), 1);
    assert_eq!(f.events[0].calendar_id, WORK);
}

#[test]
fn proposals_avoid_the_events_of_others() {
    let (s, fake) = setup();
    // The hour nearest to 18:00 is taken.
    by_hand(&fake, WORK, "Reunión", &slot(MONDAY, 1020, 180));
    let p = s.propose_week(MONDAY, MONDAY, 0).unwrap();
    let a = p.placed.iter().find(|x| x.date == MONDAY).unwrap();
    assert!(!overlaps(
        a.start_min,
        a.start_min + a.duration_min,
        1020,
        1200
    ));
    // It takes no time of any theme.
    let minutes = s.get_week(MONDAY, MONDAY, "t").unwrap().minutes;
    assert!(minutes.iter().all(|m| m.minutes == 0));
}

#[test]
fn an_all_day_event_leaves_the_day_free() {
    let (s, fake) = setup();
    by_hand(&fake, WORK, "Cumple", &slot(MONDAY, 0, 1440));
    fake.lock().unwrap().events[0].all_day = true;
    let w = s.get_week(MONDAY, MONDAY, "t").unwrap();
    assert!(w.external[0].all_day);
    let p = s.propose_week(MONDAY, MONDAY, 0).unwrap();
    assert!(p.placed.iter().any(|x| x.date == MONDAY));
}

#[test]
fn study_comes_and_goes_with_its_rules() {
    let (s, fake) = connected(crate::learn::testing::ready());
    let b = s
        .learn_save_study(&StudyBlockInput {
            id: None,
            domain_id: Some("english".into()),
            date: MONDAY.into(),
            start_min: Some(1140),
            duration_min: 20,
        })
        .unwrap();
    sync(&s);
    move_event(&fake, &b.title, &slot(WEDNESDAY, 1200, 25));
    assert!(sync(&s).changed);
    let study = || s.get_week(MONDAY, MONDAY, "t").unwrap().study.blocks;
    assert_eq!(
        (
            study()[0].date.as_str(),
            study()[0].start_min,
            study()[0].duration_min
        ),
        (WEDNESDAY, Some(1200), 25)
    );
    // Longer than a session can be.
    move_event(&fake, &b.title, &slot(WEDNESDAY, 1200, 200));
    assert_eq!(sync(&s).notices[0].kind, SyncNoticeKind::Rejected);
    delete_event(&fake, &b.title);
    assert_eq!(sync(&s).notices[0].kind, SyncNoticeKind::StudyWaits);
    assert_eq!((study().len(), study()[0].start_min), (1, None));
}

#[test]
fn a_meal_moves_but_keeps_its_length_and_its_place() {
    use crate::food::testing::{plan, ready, MONDAY, TUESDAY};
    let (s, fake) = connected(ready());
    let m = plan(&s, MONDAY, 2, "lentil-stew", 1.0);
    let sync = || s.sync_calendar(MONDAY, true, "t").unwrap();
    sync();
    move_event(&fake, &m.name, &slot(TUESDAY, 1230, 90));
    assert!(sync().changed);
    let meal = || s.get_week(MONDAY, MONDAY, "t").unwrap().meals.remove(0);
    assert_eq!((meal().date.as_str(), meal().start_min), (TUESDAY, 1230));
    assert_eq!(
        event(&fake, &m.name).slot(),
        Some(slot(TUESDAY, 1230, m.duration_min))
    );
    delete_event(&fake, &m.name);
    assert_eq!(sync().notices[0].kind, SyncNoticeKind::Kept);
    assert_eq!(meal().id, m.id);
    // Not published again, until it changes.
    sync();
    assert!(fake.lock().unwrap().events.is_empty());
    s.move_meal(m.id, TUESDAY, 1260).unwrap();
    sync();
    assert_eq!(fake.lock().unwrap().events.len(), 1);
}

#[test]
fn a_calendar_chosen_again_never_takes_anything_off() {
    // The old one is gone and the user picks another, as the card says.
    let (s, fake) = setup();
    put(&s, "Leer", slot(MONDAY, 600, 60));
    place_session(&s);
    sync(&s);
    {
        let mut f = fake.lock().unwrap();
        f.calendars.remove(0);
        f.events.clear();
    }
    assert_eq!(sync(&s).paused, Some(CalendarPause::CalendarMissing));
    let other = CalendarSyncInput {
        read_ids: vec![],
        target_id: Some(WORK.into()),
        ..settings()
    };
    s.save_calendar_settings(other, "t").unwrap();
    let r = sync(&s);
    assert_eq!((r.paused, r.notices.len(), islands(&s).len()), (None, 0, 2));
    assert_eq!(fake.lock().unwrap().events.len(), 2);

    // Disconnected, its events deleted by hand, and connected again.
    s.disconnect_calendar(false, "t").unwrap();
    fake.lock().unwrap().events.clear();
    s.connect_calendar("t").unwrap();
    sync(&s);
    assert_eq!(islands(&s).len(), 2);
    assert_eq!(fake.lock().unwrap().events.len(), 2);
    // From here on a deletion is a deletion.
    delete_event(&fake, "Leer");
    assert_eq!(sync(&s).notices[0].kind, SyncNoticeKind::Removed);
}

#[test]
fn a_calendar_that_comes_back_empty_is_filled_again() {
    let (s, fake) = setup();
    put(&s, "Leer", slot(MONDAY, 600, 60));
    sync(&s);
    let own = fake.lock().unwrap().calendars.remove(0);
    fake.lock().unwrap().events.clear();
    sync(&s);
    fake.lock().unwrap().calendars.insert(0, own);
    assert_eq!(sync(&s).paused, None);
    assert_eq!(islands(&s).len(), 1);
}

#[test]
fn another_time_zone_moves_no_plan() {
    let (s, fake) = setup();
    let i = put(&s, "Leer", slot(MONDAY, 600, 60));
    sync(&s);
    fake.lock().unwrap().zone = "America/New_York";
    move_event(&fake, "Leer", &slot(MONDAY, 240, 60));
    let r = sync(&s);
    assert_eq!((r.changed, r.notices.len()), (false, 0));
    assert_eq!(islands(&s)[0].start_min, i.start_min);
    assert_eq!(event(&fake, "Leer").slot(), Some(slot(MONDAY, 600, 60)));
    // And it goes on as always.
    move_event(&fake, "Leer", &slot(MONDAY, 660, 60));
    sync(&s);
    assert_eq!(islands(&s)[0].start_min, 660);
}

#[test]
fn one_that_fails_does_not_hold_the_rest() {
    let (s, fake) = setup();
    fake.lock().unwrap().refused = Some("Leer".into());
    put(&s, "Leer", slot(MONDAY, 600, 60));
    put(&s, "Pintar", slot(MONDAY, 720, 60));
    assert!(sync(&s).error.is_some());
    assert_eq!(event(&fake, "Pintar").slot(), Some(slot(MONDAY, 720, 60)));
}

#[test]
fn an_event_alike_written_by_hand_is_never_taken() {
    let (s, fake) = setup();
    let i = put(&s, "Leer", slot(MONDAY, 600, 60));
    sync(&s);
    delete_event(&fake, "Leer");
    by_hand(&fake, OWN, "Leer", &slot(MONDAY, 600, 60));
    sync(&s);
    assert_eq!(islands(&s).len(), 1);
    s.delete_island(i.id).unwrap();
    sync(&s);
    assert_eq!(event(&fake, "Leer").event_id, "hand-Leer");
}

#[test]
fn disconnecting_removes_events_with_new_ids_and_says_when_it_cannot() {
    let (s, fake) = setup();
    put(&s, "Leer", slot(MONDAY, 600, 60));
    sync(&s);
    fake.lock().unwrap().events[0].event_id = "new".into();
    assert!(!s.disconnect_calendar(true, "t").unwrap().connected);
    assert!(fake.lock().unwrap().events.is_empty());
}

#[test]
fn study_proposals_avoid_the_events_of_others() {
    let (s, fake) = connected(crate::learn::testing::ready());
    s.learn_save_study(&StudyBlockInput {
        id: None,
        domain_id: Some("english".into()),
        date: MONDAY.into(),
        start_min: None,
        duration_min: 20,
    })
    .unwrap();
    let free = s
        .learn_study_proposal(MONDAY, MONDAY, 0, None)
        .unwrap()
        .placed;
    let first = free.first().unwrap();
    let at = slot(&first.date, first.start_min, first.duration_min);
    by_hand(&fake, WORK, "Reunión", &at);
    let end = at.start_min + at.duration_min;
    for p in s
        .learn_study_proposal(MONDAY, MONDAY, 0, None)
        .unwrap()
        .placed
    {
        let taken = overlaps(p.start_min, p.start_min + p.duration_min, at.start_min, end);
        assert!(p.date != at.date || !taken);
    }
}

#[test]
fn a_match_reaches_the_calendar_as_padel_and_nothing_else() {
    use body_os_domain::padel::{MatchOutcome, MatchResultInput, PadelMatchInput};
    let (s, fake) = setup();
    let input = PadelMatchInput {
        calendar_entry_id: None,
        date: MONDAY.into(),
        start_min: Some(600),
        duration_min: 90,
        opponents: Some("Rival secreto".into()),
        description: Some("algo privado".into()),
        result: Some(MatchResultInput {
            outcome: Some(MatchOutcome::Lost),
            sets: vec![],
        }),
    };
    s.save_padel_match(input, MONDAY, "t").unwrap();
    sync(&s);
    // An event is only its title and its slot: there is no other place for the rest.
    let titles: Vec<_> = fake
        .lock()
        .unwrap()
        .events
        .iter()
        .map(|e| e.title.clone())
        .collect();
    assert_eq!(titles, ["Pádel"]);
    let e = event(&fake, "Pádel");
    assert_eq!((e.start.min, e.end.min), (600, 690));
}
