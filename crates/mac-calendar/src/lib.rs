//! The calendar of the Mac, behind a trait: EventKit on macOS and nothing on other systems. It
//! only reads and writes what it is told; what to do is decided in `body_os_domain::calendar_sync`.

use body_os_domain::calendar_sync::{CalendarEvent, Slot};
use body_os_domain::civil_date::CivilDate;

#[cfg(target_os = "macos")]
mod eventkit;
#[cfg(any(target_os = "macos", test))]
mod queue;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Not a Mac, or older than macOS 14.
    Unsupported,
    NotAsked,
    /// Refused, restricted, or allowed only to write.
    Denied,
    Granted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarInfo {
    pub id: String,
    pub title: String,
    /// Account it belongs to, as macOS names it.
    pub account: String,
    pub writable: bool,
}

/// Ids of an event after writing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventIds {
    pub event_id: String,
    pub external_id: Option<String>,
}

/// Never carries titles nor any other content.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CalendarError {
    #[error("no calendar on this system")]
    Unsupported,
    #[error("the calendar did not answer")]
    NoAnswer,
    #[error("the calendar is gone")]
    NoCalendar,
    #[error("the event is gone")]
    NoEvent,
    #[error("calendar error {0}")]
    System(isize),
}

pub type Result<T> = std::result::Result<T, CalendarError>;

pub trait CalendarStore: Send + Sync {
    fn access(&self) -> Access;
    /// Asks the user, if they were not asked before, and waits for the answer.
    fn request_access(&self) -> Result<Access>;
    fn calendars(&self) -> Result<Vec<CalendarInfo>>;
    /// Events of those calendars that touch `from <= day < to`, by start. Fails with `NoCalendar`
    /// if none of them is there.
    fn events(
        &self,
        calendar_ids: &[String],
        from: CivilDate,
        to: CivilDate,
    ) -> Result<Vec<CalendarEvent>>;
    /// The events of a calendar with any of those ids, wherever they are now.
    fn find(&self, calendar_id: &str, ids: &[EventIds]) -> Result<Vec<CalendarEvent>>;
    fn create(&self, calendar_id: &str, title: &str, slot: &Slot) -> Result<EventIds>;
    /// Fails with `NoEvent` if the event is not in that calendar.
    fn update(
        &self,
        calendar_id: &str,
        event_id: &str,
        title: &str,
        slot: &Slot,
    ) -> Result<EventIds>;
    /// Same check as `update`.
    fn delete(&self, calendar_id: &str, event_id: &str) -> Result<()>;
    /// Time zone the times are read and written in.
    fn zone(&self) -> Result<String>;
    /// Whether the system said that something changed since the last time this was asked.
    fn take_changed(&self) -> bool;
    /// Asks the system to bring what is new from its accounts. It decides when.
    fn refresh(&self);
}

/// The calendar of this computer.
pub fn system_store() -> Box<dyn CalendarStore> {
    #[cfg(target_os = "macos")]
    if let Some(store) = eventkit::EventKit::start() {
        return Box::new(store);
    }
    Box::new(NoCalendar)
}

/// For the systems without one.
pub struct NoCalendar;

impl CalendarStore for NoCalendar {
    fn access(&self) -> Access {
        Access::Unsupported
    }
    fn request_access(&self) -> Result<Access> {
        Ok(Access::Unsupported)
    }
    fn calendars(&self) -> Result<Vec<CalendarInfo>> {
        Err(CalendarError::Unsupported)
    }
    fn events(&self, _: &[String], _: CivilDate, _: CivilDate) -> Result<Vec<CalendarEvent>> {
        Err(CalendarError::Unsupported)
    }
    fn find(&self, _: &str, _: &[EventIds]) -> Result<Vec<CalendarEvent>> {
        Err(CalendarError::Unsupported)
    }
    fn create(&self, _: &str, _: &str, _: &Slot) -> Result<EventIds> {
        Err(CalendarError::Unsupported)
    }
    fn update(&self, _: &str, _: &str, _: &str, _: &Slot) -> Result<EventIds> {
        Err(CalendarError::Unsupported)
    }
    fn delete(&self, _: &str, _: &str) -> Result<()> {
        Err(CalendarError::Unsupported)
    }
    fn zone(&self) -> Result<String> {
        Err(CalendarError::Unsupported)
    }
    fn take_changed(&self) -> bool {
        false
    }
    fn refresh(&self) {}
}

#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn other_systems_have_no_calendar() {
        let s = system_store();
        assert_eq!(s.access(), Access::Unsupported);
        assert_eq!(s.request_access(), Ok(Access::Unsupported));
        assert_eq!(s.calendars(), Err(CalendarError::Unsupported));
    }
}
