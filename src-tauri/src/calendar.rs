//! Calendar commands: weekly pattern, dated entries (strength sessions, sports,
//! cardio, mobility, tests, days off), rescheduling and the two-session minimum.
//! Dates are local civil dates chosen by the UI; rules live in
//! `body_os_domain::calendar`.

use body_os_domain::calendar::{
    check_movable, needs_confirmation, next_session, validate_activity, validate_duration,
    validate_note, validate_pattern, week_summary, CalendarEntry, EntryChange, EntryKind,
    EntryStatus, NewCalendarEntry, PatternSlot, WeekSummary,
};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::ValidationError;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::commands::{now_utc, AppState};
use crate::error::AppError;

/// Longest range one `get_calendar` call may ask for (a month view plus margins).
const MAX_RANGE_DAYS: i64 = 62;
/// Most entries one day can hold (sessions, sport, cardio, mobility, tests).
pub(crate) const MAX_ENTRIES_PER_DAY: u32 = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct CalendarView {
    pub entries: Vec<CalendarEntry>,
    /// One per ISO week touched by the range.
    pub weeks: Vec<WeekSummary>,
    /// Next pending strength session from today (may be outside the range).
    pub next_session: Option<CalendarEntry>,
    pub pattern: Vec<PatternSlot>,
    /// Entries of the range with a workout record.
    pub workouts: Vec<EntryWorkout>,
    /// Entries of the range with an island in the week planner.
    pub hours: Vec<EntryHour>,
}

/// Local hour the week planner gives to an entry, in minutes from midnight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct EntryHour {
    pub entry_id: u32,
    pub start_min: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct EntryWorkout {
    pub entry_id: u32,
    /// Completed workout to open from the calendar.
    pub workout_id: Option<u32>,
    /// Only a cancelled workout: partial record, the entry stays pending.
    pub partial: bool,
}

const LOGGED: &str = "Esta sesión tiene un registro de entrenamiento: no se puede mover, omitir, reabrir ni completar a mano.";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum EntryAction {
    Move { date: String },
    Complete,
    Skip,
    Reopen,
    Note { note: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct EntryChangeResult {
    pub applied: bool,
    /// The change leaves the week below two strength sessions: repeat it with
    /// `confirmed: true` to apply it anyway.
    pub needs_confirmation: bool,
    pub message: Option<String>,
}

const BELOW_MINIMUM: &str = "Esa semana se quedaría con menos de 2 sesiones de fuerza. ¿Quieres hacerlo igualmente o prefieres moverla a otro día?";

fn applied() -> EntryChangeResult {
    EntryChangeResult {
        applied: true,
        needs_confirmation: false,
        message: None,
    }
}

fn ask() -> EntryChangeResult {
    EntryChangeResult {
        applied: false,
        needs_confirmation: true,
        message: Some(BELOW_MINIMUM.into()),
    }
}

impl AppState {
    pub(crate) fn routine_name(&self, id: u32) -> Option<String> {
        let r = self.db().ok()?.routine(id).ok()??;
        (!r.archived).then_some(r.current.name)
    }

    pub(crate) fn entry_or_err(&self, id: u32) -> Result<CalendarEntry, AppError> {
        self.db()?
            .calendar_entry(id)?
            .ok_or_else(|| ValidationError::new("id", "La entrada no existe.").into())
    }

    fn check_day_capacity(&self, date: CivilDate) -> Result<(), AppError> {
        if self.db()?.entries_on(date)? >= MAX_ENTRIES_PER_DAY {
            return Err(ValidationError::new(
                "date",
                format!("Un día admite como máximo {MAX_ENTRIES_PER_DAY} actividades."),
            )
            .into());
        }
        Ok(())
    }

    /// Rules for taking an entry to another day, shared by Plan and the week planner.
    /// Returns the question to ask when the change needs confirmation.
    pub(crate) fn check_move(
        &self,
        entry: &CalendarEntry,
        to: CivilDate,
        confirmed: bool,
    ) -> Result<Option<EntryChangeResult>, AppError> {
        if self.db()?.calendar_entry_workouts(entry.id)?.1 {
            return Err(ValidationError::new("id", LOGGED).into());
        }
        check_movable(entry)?;
        if to.to_string() != entry.date {
            self.check_day_capacity(to)?;
            if self.db()?.island_of_entry(entry.id)?.is_some() {
                self.check_island_room(to, 1)?;
            }
        }
        let asks = !confirmed
            && needs_confirmation(
                &self.week_entries(&entry.date)?,
                entry,
                EntryChange::Move(to),
            );
        Ok(asks.then(ask))
    }

    /// Entries of the entry's ISO week, to apply the two-session rule.
    fn week_entries(&self, date: &str) -> Result<Vec<CalendarEntry>, AppError> {
        let start = CivilDate::parse_field(date, "date")?.week_start();
        Ok(self.db()?.calendar_entries(start, start.add_days(7))?)
    }

    pub fn get_calendar(
        &self,
        from: &str,
        to: &str,
        today: &str,
        now: &str,
    ) -> Result<CalendarView, AppError> {
        let from = CivilDate::parse_field(from, "from")?;
        let to = CivilDate::parse_field(to, "to")?;
        let today = CivilDate::parse_field(today, "today")?;
        if to <= from || from.days_until(to) > MAX_RANGE_DAYS {
            return Err(ValidationError::new("to", "Rango de fechas no válido.").into());
        }
        let db = self.db()?;
        db.extend_pattern(today, now)?;
        let (wk_from, wk_to) = (from.week_start(), to.add_days(-1).week_start().add_days(7));
        let mut all = db.calendar_entries(wk_from, wk_to)?;
        // Pending strength sessions show the routine's current name.
        for e in all.iter_mut().filter(|e| e.status == EntryStatus::Pending) {
            if let Some(name) = e.routine_id.and_then(|id| self.routine_name(id)) {
                e.title = name;
            }
        }
        let mut weeks = Vec::new();
        let mut w = wk_from;
        while w < wk_to {
            weeks.push(week_summary(w, &all));
            w = w.add_days(7);
        }
        let upcoming = db.calendar_entries(today, today.add_days(7 * 14))?;
        let next = next_session(&upcoming, today).cloned().map(|mut e| {
            if let Some(name) = e.routine_id.and_then(|id| self.routine_name(id)) {
                e.title = name;
            }
            e
        });
        let (fs, ts) = (from.to_string(), to.to_string());
        all.retain(|e| e.date >= fs && e.date < ts);
        let ids: Vec<u32> = all
            .iter()
            .filter(|e| e.kind == EntryKind::Strength)
            .map(|e| e.id)
            .collect();
        let partial = db.entries_with_partial_record(&ids)?;
        let mut workouts = Vec::new();
        for id in ids {
            let workout_id = db.entry_completed_workout(id)?;
            let is_partial = workout_id.is_none() && partial.contains(&id);
            if workout_id.is_some() || is_partial {
                workouts.push(EntryWorkout {
                    entry_id: id,
                    workout_id,
                    partial: is_partial,
                });
            }
        }
        let hours = db
            .plan_islands(from, to)?
            .into_iter()
            .filter_map(|i| {
                Some(EntryHour {
                    entry_id: i.session?.calendar_entry_id,
                    start_min: i.start_min,
                })
            })
            .collect();
        Ok(CalendarView {
            hours,
            entries: all,
            weeks,
            next_session: next,
            pattern: db.weekly_pattern()?,
            workouts,
        })
    }

    pub fn save_weekly_pattern(
        &self,
        slots: Vec<PatternSlot>,
        today: &str,
        now: &str,
    ) -> Result<Vec<PatternSlot>, AppError> {
        let today = CivilDate::parse_field(today, "today")?;
        let slots = validate_pattern(slots, &|id| self.routine_name(id))?;
        let db = self.db()?;
        db.save_weekly_pattern(&slots, today, now)?;
        Ok(db.weekly_pattern()?)
    }

    pub fn add_calendar_entry(
        &self,
        input: NewCalendarEntry,
        now: &str,
    ) -> Result<CalendarEntry, AppError> {
        let date = CivilDate::parse_field(&input.date, "date")?;
        self.check_day_capacity(date)?;
        let (routine_id, title) = validate_activity(
            input.kind,
            input.routine_id,
            input.title.as_deref(),
            &|id| self.routine_name(id),
        )?;
        let duration = validate_duration(input.planned_duration_s)?;
        let note = validate_note(input.note)?;
        let id = self.db()?.insert_calendar_entry(
            date,
            input.kind,
            routine_id,
            &title,
            duration,
            note.as_deref(),
            now,
        )?;
        self.entry_or_err(id)
    }

    pub fn update_calendar_entry(
        &self,
        id: u32,
        action: EntryAction,
        confirmed: bool,
        now: &str,
    ) -> Result<EntryChangeResult, AppError> {
        let entry = self.entry_or_err(id)?;
        let db = self.db()?;
        let (_, logged) = db.calendar_entry_workouts(id)?;
        if logged && !matches!(action, EntryAction::Note { .. }) {
            return Err(ValidationError::new("id", LOGGED).into());
        }
        match action {
            EntryAction::Move { date } => {
                let to = CivilDate::parse_field(&date, "date")?;
                if let Some(question) = self.check_move(&entry, to, confirmed)? {
                    return Ok(question);
                }
                db.move_calendar_entry(id, to, now)?;
            }
            EntryAction::Skip => {
                if entry.status == EntryStatus::Completed || entry.kind == EntryKind::Rest {
                    return Err(ValidationError::new(
                        "status",
                        "Solo se omite una actividad pendiente; reabre antes una completada.",
                    )
                    .into());
                }
                if !confirmed
                    && needs_confirmation(
                        &self.week_entries(&entry.date)?,
                        &entry,
                        EntryChange::Skip,
                    )
                {
                    return Ok(ask());
                }
                db.set_calendar_status(id, EntryStatus::Skipped, now)?;
            }
            EntryAction::Complete => {
                if entry.kind == EntryKind::Rest {
                    return Err(
                        ValidationError::new("status", "Un día libre no se completa.").into(),
                    );
                }
                db.set_calendar_status(id, EntryStatus::Completed, now)?;
            }
            EntryAction::Reopen => db.set_calendar_status(id, EntryStatus::Pending, now)?,
            EntryAction::Note { note } => {
                db.set_calendar_note(id, validate_note(note)?.as_deref(), now)?
            }
        }
        Ok(applied())
    }

    pub fn delete_calendar_entry(
        &self,
        id: u32,
        confirmed: bool,
    ) -> Result<EntryChangeResult, AppError> {
        let entry = self.entry_or_err(id)?;
        if self.db()?.calendar_entry_workouts(id)?.0 {
            return Err(ValidationError::new(
                "id",
                "Esta sesión tiene un registro y no se puede borrar.",
            )
            .into());
        }
        if entry.status == EntryStatus::Completed {
            return Err(ValidationError::new(
                "id",
                "Una sesión completada no se borra; puedes reabrirla.",
            )
            .into());
        }
        if !confirmed
            && needs_confirmation(
                &self.week_entries(&entry.date)?,
                &entry,
                EntryChange::Delete,
            )
        {
            return Ok(ask());
        }
        self.db()?.delete_calendar_entry(id)?;
        Ok(applied())
    }
}

#[tauri::command]
pub fn get_calendar(
    state: State<'_, AppState>,
    from: String,
    to: String,
    today: String,
) -> Result<CalendarView, AppError> {
    let now = now_utc();
    CivilDate::parse_local_today(&today, &now)?;
    state.get_calendar(&from, &to, &today, &now)
}

#[tauri::command]
pub fn save_weekly_pattern(
    state: State<'_, AppState>,
    slots: Vec<PatternSlot>,
    today: String,
) -> Result<Vec<PatternSlot>, AppError> {
    let now = now_utc();
    CivilDate::parse_local_today(&today, &now)?;
    state.save_weekly_pattern(slots, &today, &now)
}

#[tauri::command]
pub fn add_calendar_entry(
    state: State<'_, AppState>,
    entry: NewCalendarEntry,
) -> Result<CalendarEntry, AppError> {
    state.add_calendar_entry(entry, &now_utc())
}

#[tauri::command]
pub fn update_calendar_entry(
    state: State<'_, AppState>,
    id: u32,
    action: EntryAction,
    confirmed: bool,
) -> Result<EntryChangeResult, AppError> {
    state.update_calendar_entry(id, action, confirmed, &now_utc())
}

#[tauri::command]
pub fn delete_calendar_entry(
    state: State<'_, AppState>,
    id: u32,
    confirmed: bool,
) -> Result<EntryChangeResult, AppError> {
    state.delete_calendar_entry(id, confirmed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::tests::state_with_profile;
    use body_os_domain::profile::{GoalId, Weekday};

    fn setup() -> (AppState, u32, u32) {
        let s = state_with_profile(GoalId::Strength, 5400);
        let plan = s.apply_training_plan("2026-12-07", "t").unwrap();
        (s, plan.routines[0].routine.id, plan.routines[1].routine.id)
    }

    fn week(s: &AppState) -> CalendarView {
        s.get_calendar("2026-12-07", "2026-12-14", "2026-12-08", "t")
            .unwrap()
    }

    #[test]
    fn add_padel_and_other_activities() {
        let (s, _, _) = setup();
        let e = s
            .add_calendar_entry(
                NewCalendarEntry {
                    date: "2026-12-08".into(),
                    kind: EntryKind::Sport,
                    routine_id: None,
                    title: Some("Pádel".into()),
                    planned_duration_s: Some(5400),
                    note: None,
                },
                "t",
            )
            .unwrap();
        assert_eq!(
            (e.title.as_str(), e.planned_duration_s),
            ("Pádel", Some(5400))
        );
        assert!(week(&s).entries.iter().any(|x| x.id == e.id));
        assert!(s
            .add_calendar_entry(
                NewCalendarEntry {
                    date: "08/12/2026".into(),
                    kind: EntryKind::Cardio,
                    routine_id: None,
                    title: Some("Bici".into()),
                    planned_duration_s: None,
                    note: None
                },
                "t"
            )
            .is_err());
        assert!(s
            .add_calendar_entry(
                NewCalendarEntry {
                    date: "2026-12-08".into(),
                    kind: EntryKind::Strength,
                    routine_id: Some(999),
                    title: None,
                    planned_duration_s: None,
                    note: None
                },
                "t"
            )
            .is_err());
    }

    #[test]
    fn next_session_and_counter() {
        let (s, _, b) = setup();
        let v = week(&s);
        let next = v.next_session.unwrap();
        assert_eq!(
            (next.date.as_str(), next.routine_id),
            ("2026-12-10", Some(b))
        );
        assert_eq!(v.weeks[0].strength_planned, 2);
        let a_entry = v
            .entries
            .iter()
            .find(|e| e.date == "2026-12-07")
            .unwrap()
            .id;
        s.update_calendar_entry(a_entry, EntryAction::Complete, false, "t")
            .unwrap();
        let w = &week(&s).weeks[0];
        assert_eq!((w.strength_planned, w.strength_completed), (2, 1));
        assert!(s
            .get_calendar("2026-12-07", "2027-06-01", "2026-12-07", "t")
            .is_err());
    }

    #[test]
    fn move_skip_delete_ask_below_two() {
        let (s, _, _) = setup();
        let v = week(&s);
        let (a, b) = (v.entries[0].id, v.entries[1].id);
        // Same week: no question.
        let r = s
            .update_calendar_entry(
                b,
                EntryAction::Move {
                    date: "2026-12-11".into(),
                },
                false,
                "t",
            )
            .unwrap();
        assert!(r.applied);
        assert_eq!(
            s.db().unwrap().calendar_entry(b).unwrap().unwrap().date,
            "2026-12-11"
        );
        // Skip leaves 1/2: ask first, then apply when confirmed.
        let r = s
            .update_calendar_entry(a, EntryAction::Skip, false, "t")
            .unwrap();
        assert!(r.needs_confirmation && !r.applied);
        assert_eq!(
            s.db().unwrap().calendar_entry(a).unwrap().unwrap().status,
            EntryStatus::Pending
        );
        s.update_calendar_entry(a, EntryAction::Skip, true, "t")
            .unwrap();
        let w = &week(&s).weeks[0];
        assert!(w.below_minimum && w.strength_planned == 1);
        let r = s.delete_calendar_entry(b, false).unwrap();
        assert!(r.needs_confirmation);
        assert!(s.delete_calendar_entry(b, true).unwrap().applied);
    }

    #[test]
    fn completed_sessions_cannot_move() {
        let (s, _, _) = setup();
        let a = week(&s).entries[0].id;
        s.update_calendar_entry(a, EntryAction::Complete, false, "t")
            .unwrap();
        assert!(s
            .update_calendar_entry(
                a,
                EntryAction::Move {
                    date: "2026-12-09".into()
                },
                true,
                "t"
            )
            .is_err());
        assert!(s.delete_calendar_entry(a, true).is_err());
        assert!(s
            .update_calendar_entry(a, EntryAction::Skip, true, "t")
            .is_err());
    }

    #[test]
    fn rest_days_cannot_be_skipped_and_days_have_a_cap() {
        let (s, _, _) = setup();
        let entry = |kind: EntryKind, title: &str| NewCalendarEntry {
            date: "2026-12-12".into(),
            kind,
            routine_id: None,
            title: Some(title.into()),
            planned_duration_s: None,
            note: None,
        };
        let rest = s
            .add_calendar_entry(entry(EntryKind::Rest, "Descanso"), "t")
            .unwrap();
        assert!(s
            .update_calendar_entry(rest.id, EntryAction::Skip, true, "t")
            .is_err());
        for i in 1..10 {
            s.add_calendar_entry(entry(EntryKind::Mobility, &format!("Movilidad {i}")), "t")
                .unwrap();
        }
        let err = s
            .add_calendar_entry(entry(EntryKind::Cardio, "Bici"), "t")
            .unwrap_err();
        assert_eq!(err.field.as_deref(), Some("date"));
    }

    #[test]
    fn pattern_change_keeps_moved_sessions() {
        let (s, a, b) = setup();
        let bid = week(&s).entries[1].id;
        s.update_calendar_entry(
            bid,
            EntryAction::Move {
                date: "2026-12-12".into(),
            },
            false,
            "t",
        )
        .unwrap();
        let p = vec![
            PatternSlot {
                weekday: Weekday::Tuesday,
                kind: EntryKind::Strength,
                routine_id: Some(a),
                title: None,
                duration_s: None,
            },
            PatternSlot {
                weekday: Weekday::Thursday,
                kind: EntryKind::Strength,
                routine_id: Some(b),
                title: None,
                duration_s: None,
            },
            PatternSlot {
                weekday: Weekday::Wednesday,
                kind: EntryKind::Sport,
                routine_id: None,
                title: Some("Pádel".into()),
                duration_s: Some(5400),
            },
        ];
        s.save_weekly_pattern(p, "2026-12-08", "t").unwrap();
        let dates: Vec<(String, EntryKind)> = week(&s)
            .entries
            .iter()
            .map(|e| (e.date.clone(), e.kind))
            .collect();
        assert!(dates.contains(&("2026-12-12".into(), EntryKind::Strength)));
        assert!(dates.contains(&("2026-12-09".into(), EntryKind::Sport)));
        // Monday's A was in the past (today = Tuesday) and stays.
        assert!(dates.contains(&("2026-12-07".into(), EntryKind::Strength)));
        let bad = vec![PatternSlot {
            weekday: Weekday::Monday,
            kind: EntryKind::Sport,
            routine_id: None,
            title: None,
            duration_s: None,
        }];
        assert!(s.save_weekly_pattern(bad, "2026-12-08", "t").is_err());
    }
}
