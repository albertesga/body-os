//! EventKit. The event store lives in a thread of its own, and every call waits for it a limited
//! time, so a calendar that does not answer never holds the app.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::Duration;

use block2::RcBlock;
use body_os_domain::calendar_sync::{CalendarEvent, LocalTime, Slot};
use body_os_domain::civil_date::CivilDate;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{Bool, NSObjectProtocol};
use objc2::{msg_send, sel, AnyThread};
use objc2_event_kit::{
    EKAuthorizationStatus, EKCalendar, EKEntityType, EKEvent, EKEventAvailability, EKEventStatus,
    EKEventStore, EKEventStoreChangedNotification, EKParticipantStatus, EKSpan,
};
use objc2_foundation::{
    NSArray, NSCalendar, NSCalendarIdentifierGregorian, NSCalendarUnit, NSDate, NSDateComponents,
    NSError, NSNotification, NSNotificationCenter, NSString, NSTimeZone,
};

use crate::queue::Queue;
use crate::{Access, CalendarError, CalendarInfo, CalendarStore, EventIds, Result};

const ANSWER: Duration = Duration::from_secs(20);
/// The user may take a while to answer the question of the system.
const PERMISSION: Duration = Duration::from_secs(300);

pub struct EventKit {
    queue: Queue<Worker>,
    changed: Arc<AtomicBool>,
}

/// What only its thread touches.
struct Worker {
    store: Retained<EKEventStore>,
    calendar: Retained<NSCalendar>,
}

/// Neither a panic nor an exception of the system gets out of a job.
fn guard(job: &mut dyn FnMut()) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        autoreleasepool(|_| {
            if objc2::exception::catch(AssertUnwindSafe(job)).is_err() {
                eprintln!("[plan-os] calendar: exception of the system");
            }
        });
    }));
}

impl EventKit {
    /// `None` before macOS 14, which has no full access to ask for.
    pub fn start() -> Option<Self> {
        let changed = Arc::new(AtomicBool::new(false));
        let flag = changed.clone();
        let queue = Queue::start(ANSWER, move || Worker::new(flag), guard)?;
        Some(Self { queue, changed })
    }

    fn run<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Worker) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        self.queue.run(|w| {
            w.follow_zone();
            job(w)
        })
    }
}

impl CalendarStore for EventKit {
    fn access(&self) -> Access {
        // SAFETY: class method without arguments that can be invalid; any thread may call it.
        let status = unsafe { EKEventStore::authorizationStatusForEntityType(EKEntityType::Event) };
        match status {
            EKAuthorizationStatus::FullAccess => Access::Granted,
            EKAuthorizationStatus::NotDetermined => Access::NotAsked,
            _ => Access::Denied,
        }
    }

    fn request_access(&self) -> Result<Access> {
        if self.access() != Access::NotAsked {
            return Ok(self.access());
        }
        let (answer, wait) = channel::<()>();
        self.run(move |w| {
            let done = RcBlock::new(move |_granted: Bool, _error: *mut NSError| {
                let _ = answer.send(());
            });
            // SAFETY: the block takes the arguments of the completion handler and EventKit copies it.
            unsafe {
                w.store
                    .requestFullAccessToEventsWithCompletion(RcBlock::as_ptr(&done))
            };
            Ok(())
        })?;
        wait.recv_timeout(PERMISSION)
            .map_err(|_| CalendarError::NoAnswer)?;
        // A store made before the answer does not see the accounts until it is reset.
        self.run(|w| {
            // SAFETY: no object of the store is kept between jobs.
            unsafe { w.store.reset() };
            Ok(())
        })?;
        Ok(self.access())
    }

    fn calendars(&self) -> Result<Vec<CalendarInfo>> {
        self.run(|w| Ok(w.calendars()))
    }

    fn events(
        &self,
        calendar_ids: &[String],
        from: CivilDate,
        to: CivilDate,
    ) -> Result<Vec<CalendarEvent>> {
        let ids = calendar_ids.to_vec();
        self.run(move |w| w.events(&ids, from, to))
    }

    fn find(&self, calendar_id: &str, ids: &[EventIds]) -> Result<Vec<CalendarEvent>> {
        let (calendar, ids) = (calendar_id.to_string(), ids.to_vec());
        self.run(move |w| {
            w.calendar_with(&calendar)
                .ok_or(CalendarError::NoCalendar)?;
            Ok(ids
                .iter()
                .filter_map(|id| w.own_event_with(&calendar, id))
                .filter_map(|e| w.read(&e))
                .collect())
        })
    }

    fn create(&self, calendar_id: &str, title: &str, slot: &Slot) -> Result<EventIds> {
        let (calendar, title, slot) = (calendar_id.to_string(), title.to_string(), slot.clone());
        let own = calendar.clone();
        let job = move |w: &Worker| {
            w.follow_zone();
            let calendar = w
                .calendar_with(&calendar)
                .ok_or(CalendarError::NoCalendar)?;
            // SAFETY: the store and the calendar are of this thread.
            let event = unsafe {
                let e = EKEvent::eventWithEventStore(&w.store);
                e.setCalendar(Some(&calendar));
                e
            };
            w.write(&event, &title, &slot).inspect_err(|_| {
                // Saved but without an id: the app could never recognise it.
                // SAFETY: the event is of this store; removing one that is not saved only fails.
                let _ = unsafe {
                    w.store
                        .removeEvent_span_commit_error(&event, EKSpan::ThisEvent, true)
                };
            })
        };
        self.queue.run_or_undo(job, move |w, ids: EventIds| {
            let _ = w.remove(&own, &ids.event_id);
        })
    }

    fn update(
        &self,
        calendar_id: &str,
        event_id: &str,
        title: &str,
        slot: &Slot,
    ) -> Result<EventIds> {
        let (calendar, id) = (calendar_id.to_string(), event_id.to_string());
        let (title, slot) = (title.to_string(), slot.clone());
        self.run(move |w| w.write(&*w.own_event(&calendar, &id)?, &title, &slot))
    }

    fn delete(&self, calendar_id: &str, event_id: &str) -> Result<()> {
        let (calendar, id) = (calendar_id.to_string(), event_id.to_string());
        self.run(move |w| w.remove(&calendar, &id))
    }

    fn zone(&self) -> Result<String> {
        self.run(|w| Ok(w.calendar.timeZone().name().to_string()))
    }

    fn take_changed(&self) -> bool {
        self.changed.swap(false, Ordering::SeqCst)
    }

    fn refresh(&self) {
        let _ = self.run(|w| {
            // SAFETY: no arguments.
            unsafe { w.store.refreshSourcesIfNecessary() };
            Ok(())
        });
    }
}

/// Only the code: the text could carry the title of an event.
fn system(e: Retained<NSError>) -> CalendarError {
    CalendarError::System(e.code())
}

impl Worker {
    fn new(changed: Arc<AtomicBool>) -> Option<Self> {
        // SAFETY: plain initializers.
        let store = unsafe { EKEventStore::init(EKEventStore::alloc()) };
        if !store.respondsToSelector(sel!(requestFullAccessToEventsWithCompletion:)) {
            return None;
        }
        // SAFETY: the identifier is a constant of the system.
        let calendar =
            unsafe { NSCalendar::calendarWithIdentifier(NSCalendarIdentifierGregorian) }?;
        let seen = RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| {
            changed.store(true, Ordering::SeqCst);
        });
        // SAFETY: the block only sets a flag, from any thread, and is kept by the center as long
        // as the observer, which is never removed: it lives as long as the app.
        let observer = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(EKEventStoreChangedNotification),
                None,
                None,
                &seen,
            )
        };
        std::mem::forget(observer);
        Some(Self { store, calendar })
    }

    fn all(&self) -> Retained<NSArray<EKCalendar>> {
        // SAFETY: `Event` is a valid entity type.
        unsafe { self.store.calendarsForEntityType(EKEntityType::Event) }
    }

    fn calendar_with(&self, id: &str) -> Option<Retained<EKCalendar>> {
        // SAFETY: reading a property.
        self.all()
            .iter()
            .find(|c| unsafe { c.calendarIdentifier() }.to_string() == id)
    }

    fn calendars(&self) -> Vec<CalendarInfo> {
        self.all()
            .iter()
            .map(|c| {
                // SAFETY: reading properties. The titles are read as optional because EventKit
                // does not promise them.
                unsafe {
                    let title: Option<Retained<NSString>> = msg_send![&*c, title];
                    let account: Option<Retained<NSString>> =
                        c.source().and_then(|s| msg_send![&*s, title]);
                    CalendarInfo {
                        id: c.calendarIdentifier().to_string(),
                        title: title.map(|t| t.to_string()).unwrap_or_default(),
                        account: account.map(|t| t.to_string()).unwrap_or_default(),
                        writable: c.allowsContentModifications(),
                    }
                }
            })
            .collect()
    }

    fn events(&self, ids: &[String], from: CivilDate, to: CivilDate) -> Result<Vec<CalendarEvent>> {
        let calendars: Vec<_> = ids.iter().filter_map(|id| self.calendar_with(id)).collect();
        // An empty list would mean every calendar.
        if calendars.is_empty() {
            return Err(CalendarError::NoCalendar);
        }
        let from = self.instant(from, 0)?;
        let to = self.instant(to, 0)?;
        // SAFETY: the calendars are of this store and the predicate comes from it.
        let found = unsafe {
            let p = self
                .store
                .predicateForEventsWithStartDate_endDate_calendars(
                    &from,
                    &to,
                    Some(&NSArray::from_retained_slice(&calendars)),
                );
            self.store.eventsMatchingPredicate(&p)
        };
        let mut out: Vec<_> = found.iter().filter_map(|e| self.read(&e)).collect();
        out.sort_by(|a, b| (a.start, &a.event_id).cmp(&(b.start, &b.event_id)));
        Ok(out)
    }

    /// The event, only if it is in that calendar.
    fn own_event(&self, calendar_id: &str, event_id: &str) -> Result<Retained<EKEvent>> {
        // SAFETY: looking up by id and reading properties.
        unsafe {
            self.store
                .eventWithIdentifier(&NSString::from_str(event_id))
        }
        .filter(|e| {
            unsafe { e.calendar() }
                .is_some_and(|c| unsafe { c.calendarIdentifier() }.to_string() == calendar_id)
        })
        .ok_or(CalendarError::NoEvent)
    }

    /// The same, also when only the id of its server is still the one it had.
    fn own_event_with(&self, calendar_id: &str, ids: &EventIds) -> Option<Retained<EKEvent>> {
        if let Ok(e) = self.own_event(calendar_id, &ids.event_id) {
            return Some(e);
        }
        let external = NSString::from_str(ids.external_id.as_deref()?);
        // SAFETY: looking up by id and reading properties.
        unsafe { self.store.calendarItemsWithExternalIdentifier(&external) }
            .iter()
            .filter_map(|item| item.downcast::<EKEvent>().ok())
            .find(|e| {
                unsafe { e.calendar() }
                    .is_some_and(|c| unsafe { c.calendarIdentifier() }.to_string() == calendar_id)
            })
    }

    fn remove(&self, calendar_id: &str, event_id: &str) -> Result<()> {
        let event = self.own_event(calendar_id, event_id)?;
        // SAFETY: the event is of this store.
        unsafe {
            self.store
                .removeEvent_span_commit_error(&event, EKSpan::ThisEvent, true)
        }
        .map_err(system)
    }

    /// The time zone of the Mac as it is now: it can change while the app is open.
    fn follow_zone(&self) {
        NSTimeZone::resetSystemTimeZone();
        self.calendar.setTimeZone(&NSTimeZone::systemTimeZone());
    }

    fn read(&self, e: &EKEvent) -> Option<CalendarEvent> {
        // SAFETY: reading properties, as optional the ones EventKit may leave empty.
        unsafe {
            let title: Option<Retained<NSString>> = msg_send![e, title];
            let start: Option<Retained<NSDate>> = msg_send![e, startDate];
            let end: Option<Retained<NSDate>> = msg_send![e, endDate];
            let (start, end) = (start?, end?);
            let all_day = e.isAllDay();
            let from = self.local(&start, false)?;
            let to = if all_day {
                // It ends in the last second of its last day.
                let last = self.local(&end.dateByAddingTimeInterval(-1.0), false)?;
                LocalTime {
                    date: last.date.max(from.date).add_days(1),
                    min: 0,
                }
            } else {
                self.local(&end, true)?
            };
            let declined = e.attendees().is_some_and(|all| {
                all.iter().any(|p| {
                    p.isCurrentUser() && p.participantStatus() == EKParticipantStatus::Declined
                })
            });
            Some(CalendarEvent {
                event_id: e.eventIdentifier()?.to_string(),
                external_id: e.calendarItemExternalIdentifier().map(|i| i.to_string()),
                calendar_id: e.calendar()?.calendarIdentifier().to_string(),
                title: title.map(|t| t.to_string()).unwrap_or_default(),
                start: from,
                end: to,
                all_day,
                busy: e.availability() != EKEventAvailability::Free
                    && e.status() != EKEventStatus::Canceled
                    && !declined,
            })
        }
    }

    fn write(&self, e: &EKEvent, title: &str, slot: &Slot) -> Result<EventIds> {
        let day = CivilDate::parse(&slot.date).ok_or(CalendarError::NoEvent)?;
        let start = self.instant(day, slot.start_min)?;
        let end = self.instant(day, slot.start_min + slot.duration_min)?;
        // SAFETY: the event is of this store and the values are valid.
        unsafe {
            e.setTitle(Some(&NSString::from_str(title)));
            e.setAllDay(false);
            e.setStartDate(Some(&start));
            e.setEndDate(Some(&end));
            self.store
                .saveEvent_span_commit_error(e, EKSpan::ThisEvent, true)
                .map_err(system)?;
            Ok(EventIds {
                event_id: e
                    .eventIdentifier()
                    .ok_or(CalendarError::NoEvent)?
                    .to_string(),
                external_id: e.calendarItemExternalIdentifier().map(|i| i.to_string()),
            })
        }
    }

    fn instant(&self, date: CivilDate, min: u32) -> Result<Retained<NSDate>> {
        instant(&self.calendar, date, min)
    }

    fn local(&self, at: &NSDate, up: bool) -> Option<LocalTime> {
        local(&self.calendar, at, up)
    }
}

/// Civil time to instant, in the time zone of `calendar`. `min` may be 1440.
fn instant(calendar: &NSCalendar, date: CivilDate, min: u32) -> Result<Retained<NSDate>> {
    let date = date.add_days(i64::from(min / 1440));
    let min = min % 1440;
    let (y, m, d) = date.ymd();
    let c = NSDateComponents::new();
    c.setYear(y as isize);
    c.setMonth(m as isize);
    c.setDay(d as isize);
    c.setHour((min / 60) as isize);
    c.setMinute((min % 60) as isize);
    calendar
        .dateFromComponents(&c)
        .ok_or(CalendarError::NoEvent)
}

/// Instant to civil time. `up` counts a minute that has begun as a whole one.
fn local(calendar: &NSCalendar, at: &NSDate, up: bool) -> Option<LocalTime> {
    let c = calendar.components_fromDate(
        NSCalendarUnit::Year
            | NSCalendarUnit::Month
            | NSCalendarUnit::Day
            | NSCalendarUnit::Hour
            | NSCalendarUnit::Minute
            | NSCalendarUnit::Second,
        at,
    );
    let date = CivilDate::from_ymd(
        i32::try_from(c.year()).ok()?,
        u32::try_from(c.month()).ok()?,
        u32::try_from(c.day()).ok()?,
    )?;
    let min = u32::try_from(c.hour() * 60 + c.minute()).ok()? + u32::from(up && c.second() > 0);
    Some(LocalTime {
        date: date.add_days(i64::from(min / 1440)),
        min: min % 1440,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_hours_survive_the_change_of_clocks() {
        // SAFETY: the identifier is a constant of the system.
        let c = unsafe { NSCalendar::calendarWithIdentifier(NSCalendarIdentifierGregorian) };
        let c = c.unwrap();
        let madrid = NSTimeZone::timeZoneWithName(&NSString::from_str("Europe/Madrid"));
        c.setTimeZone(&madrid.unwrap());
        // The clocks go forward on 2027-03-28 and back on 2027-10-31.
        for day in ["2027-03-27", "2027-03-28", "2027-10-31", "2027-11-01"] {
            let date = CivilDate::parse(day).unwrap();
            for min in [0, 60, 600, 1080, 1439] {
                let at = instant(&c, date, min).unwrap();
                assert_eq!(local(&c, &at, false), Some(LocalTime { date, min }));
            }
        }
        let hours = |day: &str| {
            let date = CivilDate::parse(day).unwrap();
            let start = instant(&c, date, 0).unwrap();
            instant(&c, date, 1440)
                .unwrap()
                .timeIntervalSinceDate(&start)
                / 3600.0
        };
        assert_eq!((hours("2027-03-28"), hours("2027-10-31")), (23.0, 25.0));
    }
}
