//! EventKit. The event store lives in a thread of its own, and every call waits for it a limited
//! time, so a calendar that does not answer never holds the app.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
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
    NSError, NSNotification, NSNotificationCenter, NSString,
};

use crate::{Access, CalendarError, CalendarInfo, CalendarStore, EventIds, Result};

const ANSWER: Duration = Duration::from_secs(20);
/// The user may take a while to answer the question of the system.
const PERMISSION: Duration = Duration::from_secs(300);

type Job = Box<dyn FnOnce(&Worker) + Send>;

pub struct EventKit {
    jobs: Mutex<Sender<Job>>,
    changed: Arc<AtomicBool>,
}

/// What only its thread touches.
struct Worker {
    store: Retained<EKEventStore>,
    calendar: Retained<NSCalendar>,
}

impl EventKit {
    /// `None` before macOS 14, which has no full access to ask for.
    pub fn start() -> Option<Self> {
        let (jobs, inbox) = channel::<Job>();
        let (ready, started) = channel();
        let changed = Arc::new(AtomicBool::new(false));
        let flag = changed.clone();
        std::thread::Builder::new()
            .name("calendar".into())
            .spawn(move || {
                let worker = autoreleasepool(|_| Worker::new(flag));
                let _ = ready.send(worker.is_some());
                let Some(worker) = worker else { return };
                for job in inbox {
                    // A failed job drops its answer, which its caller takes as an error.
                    let _ = catch_unwind(AssertUnwindSafe(|| {
                        autoreleasepool(|_| job(&worker));
                    }));
                }
            })
            .ok()?;
        let ok = started.recv_timeout(ANSWER).unwrap_or(false);
        ok.then(|| Self {
            jobs: Mutex::new(jobs),
            changed,
        })
    }

    fn run<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Worker) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (answer, wait) = channel();
        self.jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .send(Box::new(move |w| {
                let _ = answer.send(job(w));
            }))
            .map_err(|_| CalendarError::NoAnswer)?;
        wait.recv_timeout(ANSWER)
            .map_err(|_| CalendarError::NoAnswer)?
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

    fn find(&self, calendar_id: &str, event_ids: &[String]) -> Result<Vec<CalendarEvent>> {
        let (calendar, ids) = (calendar_id.to_string(), event_ids.to_vec());
        self.run(move |w| {
            Ok(ids
                .iter()
                .filter_map(|id| w.own_event(&calendar, id).ok())
                .filter_map(|e| w.read(&e))
                .collect())
        })
    }

    fn create(&self, calendar_id: &str, title: &str, slot: &Slot) -> Result<EventIds> {
        let (calendar, title, slot) = (calendar_id.to_string(), title.to_string(), slot.clone());
        self.run(move |w| {
            let calendar = w
                .calendar_with(&calendar)
                .ok_or(CalendarError::NoCalendar)?;
            // SAFETY: the store and the calendar are of this thread.
            let event = unsafe {
                let e = EKEvent::eventWithEventStore(&w.store);
                e.setCalendar(Some(&calendar));
                e
            };
            w.write(&event, &title, &slot)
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
        self.run(move |w| {
            let event = w.own_event(&calendar, &id)?;
            // SAFETY: the event is of this store.
            unsafe {
                w.store
                    .removeEvent_span_commit_error(&event, EKSpan::ThisEvent, true)
            }
            .map_err(system)
        })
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
            return Ok(vec![]);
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

    /// Civil time to instant, in the time zone of the Mac. `min` may be 1440.
    fn instant(&self, date: CivilDate, min: u32) -> Result<Retained<NSDate>> {
        let date = date.add_days(i64::from(min / 1440));
        let min = min % 1440;
        let (y, m, d) = date.ymd();
        let c = NSDateComponents::new();
        c.setYear(y as isize);
        c.setMonth(m as isize);
        c.setDay(d as isize);
        c.setHour((min / 60) as isize);
        c.setMinute((min % 60) as isize);
        self.calendar
            .dateFromComponents(&c)
            .ok_or(CalendarError::NoEvent)
    }

    /// Instant to civil time. `up` counts a minute that has begun as a whole one.
    fn local(&self, at: &NSDate, up: bool) -> Option<LocalTime> {
        let c = self.calendar.components_fromDate(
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
}
