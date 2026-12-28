//! The week and the calendar of the Mac (EventKit). What to do is decided by
//! `body_os_domain::calendar_sync`; here it is run with the rules of each module: an event moved
//! outside moves its island, study or meal as if the user had done it in the week.
//!
//! The app writes only in the calendar the user picked for it, and only on events it created.
//! Events of the rest are read each time and never stored, and no log carries a title.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use body_os_domain::calendar::EntryStatus;
use body_os_domain::calendar_sync::{
    event_of, external_days, linked_events, plan_sync, CalendarEvent, CalendarLink, ExternalEvent,
    ItemKind, Missing, PlanItem, Rewrite, Slot, SyncInput, SyncPlan, SyncStep, SyncWindow,
};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::week::{IslandInput, PlanIsland};
use body_os_domain::ValidationError;
use body_os_import_service::{IntegrationInfo, IntegrationMethod, IntegrationStatus, SyncState};
use body_os_mac_calendar::{Access, CalendarError, CalendarStore, EventIds, NoCalendar};
use body_os_storage::CalendarSyncRow;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::commands::{now_utc, AppState};
use crate::error::{AppError, AppErrorKind};
use crate::learn::{StudyBlockInput, StudyStatus};
use crate::week::MealsStatus;

/// Without news from the system, the calendar is read again after this long.
const FULL_EVERY: Duration = Duration::from_secs(300);
/// A step can call for another one (a change that is not accepted goes back): never for ever.
const MAX_PASSES: usize = 3;
/// Steps that may fail in a pass before it is left for later.
const MAX_FAILURES: usize = 3;

const NO_ACCESS: &str = "macOS no deja leer el calendario. Conéctalo otra vez.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CalendarAccess {
    /// Not a Mac, or older than macOS 14.
    Unsupported,
    NotAsked,
    Denied,
    Granted,
}

impl From<Access> for CalendarAccess {
    fn from(a: Access) -> Self {
        match a {
            Access::Unsupported => Self::Unsupported,
            Access::NotAsked => Self::NotAsked,
            Access::Denied => Self::Denied,
            Access::Granted => Self::Granted,
        }
    }
}

/// Why the sync waits for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CalendarPause {
    /// The app's calendar is not on this Mac or no longer admits changes.
    CalendarMissing,
    /// Too many events are gone at once.
    EventsMissing,
}

impl CalendarPause {
    fn as_id(self) -> &'static str {
        match self {
            Self::CalendarMissing => "calendar_missing",
            Self::EventsMissing => "events_missing",
        }
    }

    fn from_id(id: &str) -> Self {
        // Anything else also waits for the user.
        if id == Self::CalendarMissing.as_id() {
            Self::CalendarMissing
        } else {
            Self::EventsMissing
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct CalendarChoice {
    pub id: String,
    pub title: String,
    pub account: String,
    pub writable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct CalendarSyncState {
    pub access: CalendarAccess,
    pub connected: bool,
    /// Empty without permission.
    pub calendars: Vec<CalendarChoice>,
    /// Calendars seen in the week.
    pub read_ids: Vec<String>,
    /// The only one the app writes in.
    pub target_id: Option<String>,
    pub publish_study: bool,
    pub publish_meals: bool,
    pub paused: Option<CalendarPause>,
    pub last_sync_at: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct CalendarSyncInput {
    pub read_ids: Vec<String>,
    pub target_id: Option<String>,
    pub publish_study: bool,
    pub publish_meals: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SyncNoticeKind {
    /// Both sides changed: the plan stayed.
    Conflict,
    /// The change made in the calendar could not be applied and was undone there.
    Rejected,
    /// Its event was deleted: the island is gone, or the session waits for an hour.
    Removed,
    /// Its event was deleted: the study waits for an hour.
    StudyWaits,
    /// Its event was deleted and it stays in the plan.
    Kept,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SyncNotice {
    pub kind: SyncNoticeKind,
    pub title: String,
    pub reason: Option<String>,
    /// The island that was removed, to put it back.
    pub island: Option<PlanIsland>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SyncReport {
    /// Something of the week changed, in the plan or in the calendars: read it again.
    pub changed: bool,
    pub notices: Vec<SyncNotice>,
    pub paused: Option<CalendarPause>,
    /// It was connected and macOS no longer gives access, as after installing another build.
    pub access_lost: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PauseAnswer {
    /// Write the missing events again.
    PublishAgain,
    /// They were deleted on purpose: take them off the week.
    TakeOff,
}

#[derive(Default)]
pub(crate) struct Memory {
    /// Items and settings of the last complete sync.
    seen: Option<u64>,
    at: Option<Instant>,
}

pub(crate) struct CalendarSync {
    store: Box<dyn CalendarStore>,
    /// Held during a whole sync or change of settings: one at a time.
    memory: Mutex<Memory>,
    /// Last failure, apart so that reading it never waits for a sync.
    error: Mutex<Option<String>>,
}

impl Default for CalendarSync {
    fn default() -> Self {
        Self::new(Box::new(NoCalendar))
    }
}

impl CalendarSync {
    pub(crate) fn new(store: Box<dyn CalendarStore>) -> Self {
        Self {
            store,
            memory: Mutex::default(),
            error: Mutex::default(),
        }
    }

    pub(crate) fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn error(&self) -> MutexGuard<'_, Option<String>> {
        self.error.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl From<CalendarError> for AppError {
    fn from(e: CalendarError) -> Self {
        // The error carries no content, only what failed.
        eprintln!("[plan-os] calendar: {e}");
        Self::unavailable(match e {
            CalendarError::Unsupported => {
                "El calendario solo funciona en un Mac con macOS 14 o posterior."
            }
            CalendarError::NoAnswer => "El calendario del Mac no responde.",
            CalendarError::NoCalendar => "Ese calendario ya no está en el Mac.",
            CalendarError::NoEvent => "Ese evento ya no está en el calendario.",
            CalendarError::System(_) => "El calendario del Mac ha dado un error.",
        })
    }
}

fn notice(kind: SyncNoticeKind, title: &str, reason: Option<String>) -> SyncNotice {
    SyncNotice {
        kind,
        title: title.into(),
        reason,
        island: None,
    }
}

/// Whether an item is still where it was when the sync was planned.
fn at(slot: &Slot, date: &str, start_min: u32, duration_min: u32) -> bool {
    (slot.date.as_str(), slot.start_min, slot.duration_min) == (date, start_min, duration_min)
}

fn ids_of(links: &[CalendarLink]) -> Vec<EventIds> {
    links
        .iter()
        .filter(|l| !l.muted)
        .map(|l| EventIds {
            event_id: l.event_id.clone(),
            external_id: l.external_id.clone(),
        })
        .collect()
}

fn link_of(item: &PlanItem, ids: EventIds) -> CalendarLink {
    CalendarLink {
        kind: item.kind,
        item_id: item.id,
        event_id: ids.event_id,
        external_id: ids.external_id,
        title: item.title.clone(),
        slot: item.slot.clone(),
        muted: false,
    }
}

/// What came of taking a new time to the plan.
enum Moved {
    To(Slot),
    /// It changed in the plan meanwhile: the next pass decides.
    Later,
    No(String),
}

impl AppState {
    fn store(&self) -> &dyn CalendarStore {
        self.calendar.store.as_ref()
    }

    pub fn calendar_state(&self) -> Result<CalendarSyncState, AppError> {
        let row = self.db()?.calendar_sync()?;
        let access = self.store().access();
        let mut last_error = self.calendar.error().clone();
        let calendars = if access == Access::Granted {
            self.store().calendars().unwrap_or_else(|e| {
                last_error = Some(AppError::from(e).message);
                vec![]
            })
        } else {
            vec![]
        };
        Ok(CalendarSyncState {
            access: access.into(),
            connected: row.connected,
            calendars: calendars
                .into_iter()
                .map(|c| CalendarChoice {
                    id: c.id,
                    title: c.title,
                    account: c.account,
                    writable: c.writable,
                })
                .collect(),
            read_ids: row.read_calendar_ids,
            target_id: row.target_calendar_id,
            publish_study: row.publish_study,
            publish_meals: row.publish_meals,
            paused: row.paused_reason.as_deref().map(CalendarPause::from_id),
            last_sync_at: row.last_sync_at,
            last_error,
        })
    }

    /// Asks for the permission of macOS. The first time nothing is read nor written until the user
    /// chooses; later it goes on with what was chosen.
    pub fn connect_calendar(&self, now: &str) -> Result<CalendarSyncState, AppError> {
        if self.store().request_access()? == Access::Granted {
            let mut memory = self.calendar.memory();
            let mut row = self.db()?.calendar_sync()?;
            row.relinking |= !row.connected;
            row.connected = true;
            self.db()?.save_calendar_sync(&row, now)?;
            *memory = Memory::default();
        }
        self.calendar_state()
    }

    pub fn save_calendar_settings(
        &self,
        input: CalendarSyncInput,
        now: &str,
    ) -> Result<CalendarSyncState, AppError> {
        let mut memory = self.calendar.memory();
        let db = self.db()?;
        let before = db.calendar_sync()?;
        if !before.connected {
            return Err(ValidationError::new("connected", "Conecta antes el calendario.").into());
        }
        let calendars = self.store().calendars()?;
        if let Some(id) = &input.target_id {
            if !calendars.iter().any(|c| c.id == *id && c.writable) {
                return Err(ValidationError::new(
                    "target_id",
                    "Ese calendario no está o no admite cambios.",
                )
                .into());
            }
            if input.read_ids.contains(id) {
                return Err(ValidationError::new(
                    "target_id",
                    "El calendario donde escribe Plan OS no puede ser uno de los que se ven.",
                )
                .into());
            }
        }
        let moved = input.target_id != before.target_calendar_id;
        if moved {
            if let Some(old) = &before.target_calendar_id {
                // If the old one is gone its links stay: the account may have come back with
                // another id for the same calendar, with its events.
                if calendars.iter().any(|c| c.id == *old) {
                    self.erase_published(old)?;
                }
            }
        }
        db.save_calendar_sync(
            &CalendarSyncRow {
                connected: true,
                target_calendar_id: input.target_id,
                // The ones that are gone are forgotten.
                read_calendar_ids: input
                    .read_ids
                    .into_iter()
                    .filter(|id| calendars.iter().any(|c| c.id == *id))
                    .collect(),
                publish_study: input.publish_study,
                publish_meals: input.publish_meals,
                paused_reason: None,
                last_sync_at: before.last_sync_at,
                relinking: before.relinking || moved,
                zone: before.zone,
            },
            now,
        )?;
        *memory = Memory::default();
        drop(memory);
        self.calendar_state()
    }

    /// Stops. The plan stays as it is; the events, only if the user wants.
    pub fn disconnect_calendar(
        &self,
        remove_events: bool,
        now: &str,
    ) -> Result<CalendarSyncState, AppError> {
        let mut memory = self.calendar.memory();
        let db = self.db()?;
        let mut row = db.calendar_sync()?;
        if let (true, Some(target)) = (remove_events, &row.target_calendar_id) {
            // Without the calendar it fails: the user can still leave them there.
            self.erase_published(target)?;
        }
        row.connected = false;
        row.paused_reason = None;
        db.save_calendar_sync(&row, now)?;
        *memory = Memory::default();
        drop(memory);
        self.calendar_state()
    }

    /// Deletes every event the app wrote, and forgets them.
    fn erase_published(&self, target: &str) -> Result<(), AppError> {
        let db = self.db()?;
        let links = db.calendar_links()?;
        let events = self.store().find(target, &ids_of(&links))?;
        for link in links {
            if let Some(e) = event_of(&link, &events) {
                match self.store().delete(target, &e.event_id) {
                    Ok(()) | Err(CalendarError::NoEvent) => {}
                    Err(e) => return Err(e.into()),
                }
            }
            db.delete_calendar_link(link.kind, link.item_id)?;
        }
        Ok(())
    }

    /// Everything with an hour that is published, and the kinds that could not be read.
    fn publishable(
        &self,
        row: &CalendarSyncRow,
        w: SyncWindow,
    ) -> Result<(Vec<PlanItem>, Vec<ItemKind>), AppError> {
        let item = |kind, id, title, date, start_min, duration_min| PlanItem {
            kind,
            id,
            title,
            slot: Slot {
                date,
                start_min,
                duration_min,
            },
        };
        let mut unread = vec![];
        let mut items: Vec<PlanItem> = self
            .islands_between(w.start, w.end)?
            .into_iter()
            .filter(|i| {
                i.session
                    .as_ref()
                    .is_none_or(|s| s.status != EntryStatus::Skipped)
            })
            .map(|i| {
                // As the week shows it.
                let title = match i.title.strip_prefix("Workout ") {
                    Some(rest) if i.session.is_some() => format!("Sesión {rest}"),
                    _ => i.title,
                };
                item(
                    ItemKind::Island,
                    i.id,
                    title,
                    i.date,
                    i.start_min,
                    i.duration_min,
                )
            })
            .collect();
        let last = w.end.add_days(-1);
        if row.publish_study && self.learn.is_some() {
            let read = self.learn_ready().and_then(|ready| {
                if ready {
                    self.study_blocks(w.start, last)
                } else {
                    Ok(vec![])
                }
            });
            match read {
                Ok(blocks) => items.extend(blocks.into_iter().filter_map(|b| {
                    let (from, _) = b.slot()?;
                    Some(item(
                        ItemKind::Study,
                        b.id,
                        b.title,
                        b.date,
                        from,
                        b.duration_min,
                    ))
                })),
                Err(_) => unread.push(ItemKind::Study),
            }
        }
        if row.publish_meals && self.food.is_some() {
            let read = self.food_ready().and_then(|ready| {
                if ready {
                    // In two halves: Comida reads at most six weeks at a time.
                    let half = w.start.add_days(27);
                    self.planned_meals(w.start, half).and_then(|mut m| {
                        m.extend(self.planned_meals(half.add_days(1), last)?);
                        Ok(m)
                    })
                } else {
                    Ok(vec![])
                }
            });
            match read {
                Ok(meals) => items.extend(meals.into_iter().filter(|m| m.takes_time()).map(|m| {
                    item(
                        ItemKind::Meal,
                        m.id,
                        m.name,
                        m.date,
                        m.start_min,
                        m.duration_min,
                    )
                })),
                Err(_) => unread.push(ItemKind::Meal),
            }
        }
        // An event of the app stays in its day.
        items.retain(|i| i.slot.start_min + i.slot.duration_min <= 1440);
        Ok((items, unread))
    }

    /// Events of the app's calendar: those of the window and, wherever they went, the linked ones.
    fn own_events(
        &self,
        target: &str,
        w: SyncWindow,
        links: &[CalendarLink],
    ) -> Result<Vec<CalendarEvent>, CalendarError> {
        let mut events = self.store().events(&[target.to_string()], w.start, w.end)?;
        let away: Vec<_> = links
            .iter()
            .filter(|l| event_of(l, &events).is_none())
            .cloned()
            .collect();
        let away = ids_of(&away);
        if !away.is_empty() {
            events.extend(self.store().find(target, &away)?);
        }
        Ok(events)
    }

    /// Makes the plan and the calendar agree. Without `force` it does nothing while neither side
    /// has changed, so it can be called often.
    pub fn sync_calendar(
        &self,
        today: &str,
        force: bool,
        now: &str,
    ) -> Result<SyncReport, AppError> {
        let today = CivilDate::parse_field(today, "today")?;
        let mut memory = self.calendar.memory();
        self.sync_locked(&mut memory, today, force, false, now)
    }

    fn sync_locked(
        &self,
        memory: &mut Memory,
        today: CivilDate,
        force: bool,
        accept_lost: bool,
        now: &str,
    ) -> Result<SyncReport, AppError> {
        let db = self.db()?;
        let mut row = db.calendar_sync()?;
        let mut report = SyncReport::default();
        if !row.connected {
            return Ok(report);
        }
        if self.store().access() != Access::Granted {
            report.access_lost = true;
            report.error = Some(NO_ACCESS.into());
            *self.calendar.error() = report.error.clone();
            return Ok(report);
        }
        let window = SyncWindow::around(today);
        let news = self.store().take_changed();
        let look = |row: &CalendarSyncRow| -> Result<u64, AppError> {
            let (items, unread) = self.publishable(row, window)?;
            let mut h = DefaultHasher::new();
            let zone = self.store().zone().ok();
            (items, unread.len(), window.start.to_string(), zone).hash(&mut h);
            Ok(h.finish())
        };
        let recent = memory.at.is_some_and(|t| t.elapsed() < FULL_EVERY);
        // Taken before: what the user changes meanwhile is looked at the next time.
        let seen = look(&row)?;
        let same = self.calendar.error().is_none() && memory.seen == Some(seen);
        report.paused = row.paused_reason.as_deref().map(CalendarPause::from_id);
        if !force && !news && recent && same {
            return Ok(report);
        }
        if force {
            self.store().refresh();
        }
        // On the first one of the app there is nothing on screen that could be old.
        report.changed = news && memory.at.is_some();

        let done = self.reconcile(&mut row, window, accept_lost, now, &mut report);
        // What was done before a failure is always told.
        report.error = match done {
            Ok(()) => {
                row.last_sync_at = Some(now.into());
                None
            }
            Err(e) => Some(e.message),
        };
        *self.calendar.error() = report.error.clone();
        db.save_calendar_sync(&row, now)?;
        report.paused = row.paused_reason.as_deref().map(CalendarPause::from_id);
        memory.seen = Some(seen);
        memory.at = Some(Instant::now());
        Ok(report)
    }

    fn reconcile(
        &self,
        row: &mut CalendarSyncRow,
        window: SyncWindow,
        accept_lost: bool,
        now: &str,
        report: &mut SyncReport,
    ) -> Result<(), AppError> {
        let Some(target) = row.target_calendar_id.clone() else {
            return Ok(());
        };
        let there = |c: &body_os_mac_calendar::CalendarInfo| c.id == target && c.writable;
        let stopped = |p: CalendarPause| Some(p.as_id().to_string());
        if !self.store().calendars()?.iter().any(there) {
            row.paused_reason = stopped(CalendarPause::CalendarMissing);
            // It may come back before its events do.
            row.relinking = true;
            return Ok(());
        }
        // Back again: it goes on by itself. A mass loss waits for its answer.
        if row.paused_reason == stopped(CalendarPause::CalendarMissing) {
            row.paused_reason = None;
        }
        if row.paused_reason.is_some() {
            return Ok(());
        }
        let zone = self.store().zone()?;
        let missing = if row.relinking {
            Missing::PublishAgain
        } else if accept_lost {
            Missing::Deleted
        } else {
            Missing::Ask
        };
        let new_zone = row.zone.as_ref().is_some_and(|z| *z != zone);
        for _ in 0..MAX_PASSES {
            let links = self.db()?.calendar_links()?;
            let (items, unread) = self.publishable(row, window)?;
            let events = self.own_events(&target, window, &links)?;
            if self.store().zone()? != zone {
                return Err(AppError::unavailable(
                    "Ha cambiado la zona horaria. Lo intento otra vez enseguida.",
                ));
            }
            let plan = plan_sync(&SyncInput {
                window,
                items: &items,
                links: &links,
                events: &events,
                unread: &unread,
                missing,
                new_zone,
            });
            let steps = match plan {
                SyncPlan::Steps(s) => s,
                SyncPlan::Stop { .. } => {
                    row.paused_reason = stopped(CalendarPause::EventsMissing);
                    return Ok(());
                }
            };
            if steps.is_empty() {
                if let Some(kind) = unread.first() {
                    return Err(AppError::unavailable(match kind {
                        ItemKind::Meal => {
                            "No se han podido leer las comidas. Sus eventos se quedan como estaban."
                        }
                        _ => "No se ha podido leer el estudio. Sus eventos se quedan como estaban.",
                    }));
                }
                break;
            }
            // One that fails does not hold the rest, but a calendar that never answers does.
            let mut failed = vec![];
            for step in steps {
                if let Err(e) = self.run_step(&target, step, now, report) {
                    failed.push(e);
                }
                if failed.len() == MAX_FAILURES {
                    break;
                }
            }
            if let Some(e) = failed.into_iter().next() {
                return Err(e);
            }
        }
        row.relinking = false;
        row.zone = Some(zone);
        Ok(())
    }

    fn run_step(
        &self,
        target: &str,
        step: SyncStep,
        now: &str,
        report: &mut SyncReport,
    ) -> Result<(), AppError> {
        let db = self.db()?;
        // An event that vanishes in the middle is seen as deleted in the next pass.
        let write = |event_id: &str, item: &PlanItem| -> Result<(), AppError> {
            match self
                .store()
                .update(target, event_id, &item.title, &item.slot)
            {
                Ok(ids) => Ok(db.save_calendar_link(&link_of(item, ids), now)?),
                Err(CalendarError::NoEvent) => Ok(()),
                Err(e) => Err(e.into()),
            }
        };
        match step {
            SyncStep::Create(item) => self.publish(target, &item, now)?,
            SyncStep::Recreate(item) => {
                self.publish(target, &item, now)?;
                report
                    .notices
                    .push(notice(SyncNoticeKind::Conflict, &item.title, None));
            }
            SyncStep::Remember(link) => db.save_calendar_link(&link, now)?,
            SyncStep::Write {
                event_id,
                item,
                why,
            } => {
                write(&event_id, &item)?;
                match why {
                    Rewrite::PlanChanged => {}
                    Rewrite::Conflict => {
                        report
                            .notices
                            .push(notice(SyncNoticeKind::Conflict, &item.title, None))
                    }
                    Rewrite::DoesNotFit => report.notices.push(notice(
                        SyncNoticeKind::Rejected,
                        &item.title,
                        Some("Tiene que empezar y acabar el mismo día.".into()),
                    )),
                }
            }
            SyncStep::Bring { item, to, link } => match self.bring(&item, &to, now)? {
                Moved::To(slot) => {
                    report.changed = true;
                    if slot == to {
                        db.save_calendar_link(&CalendarLink { slot, ..link }, now)?;
                    } else {
                        // The module kept part of it, such as the length of a meal.
                        write(&link.event_id, &PlanItem { slot, ..item })?;
                    }
                }
                Moved::Later => {}
                Moved::No(reason) => {
                    write(&link.event_id, &item)?;
                    report.notices.push(notice(
                        SyncNoticeKind::Rejected,
                        &item.title,
                        Some(reason),
                    ));
                }
            },
            SyncStep::Lost { item, link } => self.lose(&item, link, now, report)?,
            SyncStep::Erase { link, event_id } => {
                if let Some(id) = event_id {
                    match self.store().delete(target, &id) {
                        Ok(()) | Err(CalendarError::NoEvent) => {}
                        Err(e) => return Err(e.into()),
                    }
                }
                db.delete_calendar_link(link.kind, link.item_id)?;
            }
        }
        Ok(())
    }

    /// Writes a new event. One the app could not remember would be there for ever: it is removed.
    fn publish(&self, target: &str, item: &PlanItem, now: &str) -> Result<(), AppError> {
        let ids = self.store().create(target, &item.title, &item.slot)?;
        let link = link_of(item, ids);
        if let Err(e) = self
            .db()
            .and_then(|db| Ok(db.save_calendar_link(&link, now)?))
        {
            let _ = self.store().delete(target, &link.event_id);
            return Err(e);
        }
        Ok(())
    }

    /// Moves an item as the user would in the week.
    fn bring(&self, item: &PlanItem, to: &Slot, now: &str) -> Result<Moved, AppError> {
        let moved = match item.kind {
            ItemKind::Island => self.island_or_err(item.id).and_then(|i| {
                if !at(&item.slot, &i.date, i.start_min, i.duration_min) {
                    return Ok(Moved::Later);
                }
                let r = self.save_island(
                    IslandInput {
                        id: Some(i.id),
                        date: to.date.clone(),
                        start_min: to.start_min,
                        duration_min: to.duration_min,
                        theme_id: i.theme_id,
                        title: i.session.is_none().then_some(i.title),
                        note: i.note,
                        done: i.done,
                        calendar_entry_id: i.session.map(|s| s.calendar_entry_id),
                    },
                    false,
                    now,
                )?;
                Ok(match r.island {
                    Some(i) => Moved::To(Slot {
                        date: i.date,
                        start_min: i.start_min,
                        duration_min: i.duration_min,
                    }),
                    // Nobody is there to confirm it.
                    None => Moved::No(r.message.unwrap_or_default()),
                })
            }),
            ItemKind::Study => self.study_or_err(item).and_then(|domain_id| {
                let b = self.learn_save_study(&StudyBlockInput {
                    id: Some(item.id),
                    domain_id,
                    date: to.date.clone(),
                    start_min: Some(to.start_min),
                    duration_min: to.duration_min,
                })?;
                Ok(Moved::To(Slot {
                    date: b.date,
                    start_min: b.start_min.unwrap_or(to.start_min),
                    duration_min: b.duration_min,
                }))
            }),
            ItemKind::Meal => self.move_meal(item.id, &to.date, to.start_min).map(|m| {
                Moved::To(Slot {
                    date: m.date,
                    start_min: m.start_min,
                    duration_min: m.duration_min,
                })
            }),
        };
        match moved {
            Err(e) if matches!(e.kind, AppErrorKind::Validation | AppErrorKind::Stale) => {
                Ok(Moved::No(e.message))
            }
            other => other,
        }
    }

    /// Domain of a study session, as it was read for this sync.
    fn study_or_err(&self, item: &PlanItem) -> Result<Option<String>, AppError> {
        let day = CivilDate::parse_field(&item.slot.date, "date")?;
        self.study_blocks(day, day)?
            .into_iter()
            .find(|b| b.id == item.id)
            .map(|b| b.domain_id)
            .ok_or_else(|| AppError::stale("La sesión ya no está en la semana."))
    }

    /// Its event was deleted in the calendar. Nothing of a module is ever deleted for that.
    fn lose(
        &self,
        item: &PlanItem,
        link: CalendarLink,
        now: &str,
        report: &mut SyncReport,
    ) -> Result<(), AppError> {
        let db = self.db()?;
        let keep = |report: &mut SyncReport| -> Result<(), AppError> {
            db.save_calendar_link(
                &CalendarLink {
                    muted: true,
                    title: item.title.clone(),
                    slot: item.slot.clone(),
                    ..link.clone()
                },
                now,
            )?;
            report
                .notices
                .push(notice(SyncNoticeKind::Kept, &item.title, None));
            Ok(())
        };
        match item.kind {
            ItemKind::Island => {
                let island = self.island_or_err(item.id)?;
                // Changed meanwhile: the next pass sees it.
                if !at(
                    &item.slot,
                    &island.date,
                    island.start_min,
                    island.duration_min,
                ) {
                    return Ok(());
                }
                // What was already trained stays where it happened.
                if island.session.as_ref().is_some_and(|s| !s.movable) {
                    return keep(report);
                }
                self.delete_island(item.id)?;
                report.notices.push(SyncNotice {
                    island: Some(island),
                    ..notice(SyncNoticeKind::Removed, &item.title, None)
                });
            }
            ItemKind::Study => {
                let day = CivilDate::parse_field(&item.slot.date, "date")?;
                let pending = self
                    .study_blocks(day, day)?
                    .into_iter()
                    .find(|b| b.id == item.id && b.status == StudyStatus::Pending);
                let Some(b) = pending else {
                    return keep(report);
                };
                if b.start_min != Some(item.slot.start_min) {
                    return Ok(());
                }
                self.learn_save_study(&StudyBlockInput {
                    id: Some(b.id),
                    domain_id: b.domain_id,
                    date: b.date,
                    start_min: None,
                    duration_min: b.duration_min,
                })?;
                report
                    .notices
                    .push(notice(SyncNoticeKind::StudyWaits, &item.title, None));
            }
            ItemKind::Meal => return keep(report),
        }
        db.delete_calendar_link(link.kind, link.item_id)?;
        report.changed = true;
        Ok(())
    }

    /// Answer to a mass loss of events.
    pub fn resolve_calendar_pause(
        &self,
        answer: PauseAnswer,
        today: &str,
        now: &str,
    ) -> Result<SyncReport, AppError> {
        let today = CivilDate::parse_field(today, "today")?;
        let mut memory = self.calendar.memory();
        let db = self.db()?;
        let mut row = db.calendar_sync()?;
        if row.paused_reason.as_deref() != Some(CalendarPause::EventsMissing.as_id()) {
            return Err(AppError::stale("La sincronización ya no está en pausa."));
        }
        row.relinking |= answer == PauseAnswer::PublishAgain;
        row.paused_reason = None;
        db.save_calendar_sync(&row, now)?;
        let accept = answer == PauseAnswer::TakeOff;
        let mut report = self.sync_locked(&mut memory, today, true, accept, now)?;
        report.changed = true;
        Ok(report)
    }

    /// Events of others that week. A problem with the calendar never stops the week.
    pub(crate) fn week_external(&self, start: CivilDate) -> (Vec<ExternalEvent>, MealsStatus) {
        let read = || -> Result<Option<Vec<ExternalEvent>>, AppError> {
            let db = self.db()?;
            let row = db.calendar_sync()?;
            let mut ids = row.read_calendar_ids;
            // What the user writes by hand in the app's calendar is also seen.
            ids.extend(row.target_calendar_id.clone());
            if !row.connected || ids.is_empty() {
                return Ok(None);
            }
            if self.store().access() != Access::Granted {
                return Err(AppError::unavailable(NO_ACCESS));
            }
            let names = self.store().calendars()?;
            let events = self.store().events(&ids, start, start.add_days(7))?;
            let own: Vec<_> = events
                .iter()
                .filter(|e| Some(&e.calendar_id) == row.target_calendar_id.as_ref())
                .cloned()
                .collect();
            let linked = linked_events(&db.calendar_links()?, &own);
            let mut out: Vec<_> = events
                .iter()
                .filter(|e| !linked.contains(&e.event_id))
                .flat_map(|e| {
                    let name = names.iter().find(|c| c.id == e.calendar_id);
                    let name = name.map_or("", |c| c.title.as_str());
                    external_days(e, name, start, start.add_days(6))
                })
                .collect();
            out.sort_by(|a, b| {
                (&a.date, !a.all_day, a.start_min).cmp(&(&b.date, !b.all_day, b.start_min))
            });
            Ok(Some(out))
        };
        match read() {
            Ok(Some(events)) => (events, MealsStatus::Ready),
            Ok(None) => (vec![], MealsStatus::Off),
            Err(_) => (vec![], MealsStatus::Failed),
        }
    }

    /// Its card among the sources.
    pub(crate) fn calendar_integration(&self) -> Result<IntegrationInfo, AppError> {
        let row = self.db()?.calendar_sync()?;
        let supported = self.store().access() != Access::Unsupported;
        Ok(IntegrationInfo {
            id: "mac_calendar".into(),
            name: "Calendario del Mac".into(),
            source: "Google Calendar, iCloud y las demás cuentas de la app Calendario".into(),
            data_types: vec!["Eventos de los calendarios que elijas".into()],
            status: if supported {
                IntegrationStatus::Available
            } else {
                IntegrationStatus::NotAvailable
            },
            status_reason: (!supported)
                .then(|| "Solo funciona en un Mac con macOS 14 o posterior.".into()),
            method: IntegrationMethod::System,
            last_import: row.last_sync_at,
            last_error: self.calendar.error().clone(),
            sync: if row.connected {
                SyncState::On
            } else {
                SyncState::Off
            },
            permissions: vec!["Calendario de macOS, solo si lo conectas".into()],
            config: vec![],
        })
    }
}

// All of them outside the main thread: the calendar may take a while to answer.
#[tauri::command(async)]
pub fn get_calendar_sync(state: State<'_, AppState>) -> Result<CalendarSyncState, AppError> {
    state.calendar_state()
}

#[tauri::command(async)]
pub fn connect_calendar(state: State<'_, AppState>) -> Result<CalendarSyncState, AppError> {
    state.connect_calendar(&now_utc())
}

#[tauri::command(async)]
pub fn save_calendar_sync(
    state: State<'_, AppState>,
    settings: CalendarSyncInput,
) -> Result<CalendarSyncState, AppError> {
    state.save_calendar_settings(settings, &now_utc())
}

#[tauri::command(async)]
pub fn sync_calendar(
    state: State<'_, AppState>,
    today: String,
    force: bool,
) -> Result<SyncReport, AppError> {
    let now = now_utc();
    CivilDate::parse_local_today(&today, &now)?;
    state.sync_calendar(&today, force, &now)
}

#[tauri::command(async)]
pub fn resolve_calendar_pause(
    state: State<'_, AppState>,
    answer: PauseAnswer,
    today: String,
) -> Result<SyncReport, AppError> {
    let now = now_utc();
    CivilDate::parse_local_today(&today, &now)?;
    state.resolve_calendar_pause(answer, &today, &now)
}

#[tauri::command(async)]
pub fn disconnect_calendar(
    state: State<'_, AppState>,
    remove_events: bool,
) -> Result<CalendarSyncState, AppError> {
    state.disconnect_calendar(remove_events, &now_utc())
}

#[cfg(test)]
#[path = "calendar_sync_tests.rs"]
mod tests;
