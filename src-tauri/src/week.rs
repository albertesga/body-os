//! Commands of the week planner: themes, time islands, the proposal for sessions without
//! an hour and the copy to the next week. Rules live in `body_os_domain::week`; moving a
//! linked island follows the calendar's own rules (`AppState::check_move`). Planned meals and
//! study sessions are read from their modules next to the islands; without them the week still
//! works.

use body_os_domain::calendar::{EntryKind, EntryStatus};
use body_os_domain::calendar_sync::{external_busy, ExternalEvent};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::week::{
    copies_for_next_week, is_placeable, minutes_by_theme, overlaps, propose_week as propose,
    session_minutes, validate_island, validate_theme, validate_time, BusyTime, IslandInput,
    PlanIsland, PlanTheme, ProposalContext, ProposedSession, ThemeInput, ThemeKey, ThemeMinutes,
    UnplacedSession, ValidIsland, WeekProposal, DAY_MIN, MAX_ISLANDS_PER_DAY,
};
use body_os_domain::ValidationError;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::calendar::MAX_ENTRIES_PER_DAY;
use crate::commands::{now_utc, AppState};
use crate::error::AppError;
use crate::food::PlannedMeal;
use crate::learn::StudyBlock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MealsStatus {
    /// Comida is not set up: there is nothing to show.
    Off,
    Ready,
    /// They could not be read: the week is shown without them, and says so.
    Failed,
}

/// Study of the week.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct WeekStudy {
    /// Same meaning as for the meals, with Aprender.
    pub status: MealsStatus,
    /// By day and hour; the ones without an hour go last in their day.
    pub blocks: Vec<StudyBlock>,
    /// Longest session that can be planned, in minutes.
    pub session_max_min: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct WeekPlan {
    /// Monday, `YYYY-MM-DD`.
    pub week_start: String,
    /// All of them: archived themes still name and colour their old islands.
    pub themes: Vec<PlanTheme>,
    pub islands: Vec<PlanIsland>,
    pub unplaced: Vec<UnplacedSession>,
    pub minutes: Vec<ThemeMinutes>,
    /// Planned meals, by day and hour.
    pub meals: Vec<PlannedMeal>,
    pub meals_status: MealsStatus,
    pub study: WeekStudy,
    /// Events of the calendars of the Mac that the user chose to see.
    pub external: Vec<ExternalEvent>,
    pub external_status: MealsStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct IslandChangeResult {
    pub applied: bool,
    /// The change leaves a week below two strength sessions: repeat it with
    /// `confirmed: true` to apply it anyway.
    pub needs_confirmation: bool,
    pub message: Option<String>,
    /// The island as saved, `null` if nothing was applied.
    pub island: Option<PlanIsland>,
}

const TAKEN: &str =
    "La semana ha cambiado y uno de esos huecos ya está ocupado. Pide otra propuesta.";
const CHANGED: &str = "Una de esas sesiones ha cambiado. Pide otra propuesta.";

impl AppState {
    /// Islands of a week, with the current name of pending strength sessions.
    fn week_islands(&self, start: CivilDate) -> Result<Vec<PlanIsland>, AppError> {
        self.islands_between(start, start.add_days(7))
    }

    /// The same for `from <= date < to`.
    pub(crate) fn islands_between(
        &self,
        from: CivilDate,
        to: CivilDate,
    ) -> Result<Vec<PlanIsland>, AppError> {
        let mut islands = self.db()?.plan_islands(from, to)?;
        for i in &mut islands {
            self.refresh_title(i)?;
        }
        Ok(islands)
    }

    fn refresh_title(&self, island: &mut PlanIsland) -> Result<(), AppError> {
        let Some(s) = &island.session else {
            return Ok(());
        };
        if s.kind == EntryKind::Strength && s.status == EntryStatus::Pending {
            let routine = self.entry_or_err(s.calendar_entry_id)?.routine_id;
            if let Some(name) = routine.and_then(|id| self.routine_name(id)) {
                island.title = name;
            }
        }
        Ok(())
    }

    pub(crate) fn island_or_err(&self, id: u32) -> Result<PlanIsland, AppError> {
        let mut island = self
            .db()?
            .plan_island(id)?
            .ok_or_else(|| ValidationError::new("id", "La isla no existe."))?;
        self.refresh_title(&mut island)?;
        Ok(island)
    }

    /// Pending sessions of the week without an island, days off aside.
    fn unplaced_sessions(
        &self,
        start: CivilDate,
        islands: &[PlanIsland],
    ) -> Result<Vec<UnplacedSession>, AppError> {
        let db = self.db()?;
        let mut out = Vec::new();
        for e in db.calendar_entries(start, start.add_days(7))? {
            let has_island = islands.iter().any(|i| {
                i.session
                    .as_ref()
                    .is_some_and(|s| s.calendar_entry_id == e.id)
            });
            if has_island || !is_placeable(&e) {
                continue;
            }
            out.push(UnplacedSession {
                calendar_entry_id: e.id,
                kind: e.kind,
                title: e
                    .routine_id
                    .and_then(|id| self.routine_name(id))
                    .unwrap_or(e.title),
                duration_min: session_minutes(e.planned_duration_s),
                movable: !db.calendar_entry_workouts(e.id)?.1,
                date: e.date,
            });
        }
        Ok(out)
    }

    /// Meals of the week. A problem with the food data never stops the week.
    fn week_meals(&self, start: CivilDate) -> (Vec<PlannedMeal>, MealsStatus) {
        if self.food.is_none() {
            return (vec![], MealsStatus::Off);
        }
        let read = self.food_ready().and_then(|ready| {
            if ready {
                self.planned_meals(start, start.add_days(6)).map(Some)
            } else {
                Ok(None)
            }
        });
        match read {
            Ok(Some(meals)) => (meals, MealsStatus::Ready),
            Ok(None) => (vec![], MealsStatus::Off),
            Err(_) => (vec![], MealsStatus::Failed),
        }
    }

    /// Study of the week. As with the meals, a problem with its data never stops the week.
    fn week_study(&self, start: CivilDate) -> WeekStudy {
        let mut out = WeekStudy {
            status: MealsStatus::Off,
            blocks: vec![],
            session_max_min: 0,
        };
        if self.learn.is_none() {
            return out;
        }
        let read = self.learn_ready().and_then(|ready| {
            if !ready {
                return Ok(None);
            }
            Ok(Some((
                self.study_blocks(start, start.add_days(6))?,
                self.study_session_max()?,
            )))
        });
        match read {
            Ok(Some((blocks, max))) => {
                out.status = MealsStatus::Ready;
                out.blocks = blocks;
                out.session_max_min = max;
            }
            Ok(None) => {}
            Err(_) => out.status = MealsStatus::Failed,
        }
        out
    }

    /// Time the meals, the study and the events of other calendars take, for what looks for a free slot.
    fn module_times(&self, start: CivilDate) -> Vec<BusyTime> {
        let meals = self.week_meals(start).0;
        let meals = meals.iter().filter(|m| m.takes_time()).map(|m| BusyTime {
            date: m.date.clone(),
            start_min: m.start_min,
            end_min: m.end_min(),
        });
        let study = self.week_study(start).blocks;
        let study = study.iter().filter_map(|b| {
            b.slot().map(|(start_min, end_min)| BusyTime {
                date: b.date.clone(),
                start_min,
                end_min,
            })
        });
        meals
            .chain(study)
            .chain(external_busy(&self.week_external(start).0))
            .collect()
    }

    /// Everything that already has an hour that week.
    pub(crate) fn busy_times(&self, start: CivilDate) -> Result<Vec<BusyTime>, AppError> {
        let mut out = self.module_times(start);
        out.extend(self.week_islands(start)?.iter().map(|i| BusyTime {
            date: i.date.clone(),
            start_min: i.start_min,
            end_min: i.end_min(),
        }));
        Ok(out)
    }

    fn week_plan(&self, start: CivilDate) -> Result<WeekPlan, AppError> {
        let islands = self.week_islands(start)?;
        let themes = self.db()?.plan_themes()?;
        let (meals, meals_status) = self.week_meals(start);
        let study = self.week_study(start);
        let (external, external_status) = self.week_external(start);
        let mut minutes = minutes_by_theme(&islands);
        let eating: u32 = meals
            .iter()
            .filter(|m| m.takes_time())
            .map(|m| m.duration_min)
            .sum();
        let studying: u32 = study
            .blocks
            .iter()
            .filter_map(StudyBlock::slot)
            .map(|(from, to)| to - from)
            .sum();
        for (key, more) in [(ThemeKey::Food, eating), (ThemeKey::Learn, studying)] {
            let Some(theme) = themes.iter().find(|t| t.key == Some(key)) else {
                continue;
            };
            match minutes.iter_mut().find(|m| m.theme_id == theme.id) {
                Some(m) => m.minutes += more,
                None if more > 0 => minutes.push(ThemeMinutes {
                    theme_id: theme.id,
                    minutes: more,
                }),
                None => {}
            }
        }
        minutes.sort_by_key(|m| m.theme_id);
        Ok(WeekPlan {
            week_start: start.to_string(),
            themes,
            unplaced: self.unplaced_sessions(start, &islands)?,
            minutes,
            islands,
            meals,
            meals_status,
            study,
            external,
            external_status,
        })
    }

    pub fn get_week(&self, date: &str, today: &str, now: &str) -> Result<WeekPlan, AppError> {
        let start = CivilDate::parse_field(date, "date")?.week_start();
        self.db()?
            .extend_pattern(CivilDate::parse_field(today, "today")?, now)?;
        self.week_plan(start)
    }

    pub(crate) fn check_island_room(&self, date: CivilDate, adding: u32) -> Result<(), AppError> {
        let have = self.db()?.plan_islands(date, date.add_days(1))?.len() as u32;
        if have + adding > MAX_ISLANDS_PER_DAY {
            return Err(ValidationError::new(
                "date",
                format!("Un día admite como máximo {MAX_ISLANDS_PER_DAY} islas."),
            )
            .into());
        }
        Ok(())
    }

    pub fn save_island(
        &self,
        input: IslandInput,
        confirmed: bool,
        now: &str,
    ) -> Result<IslandChangeResult, AppError> {
        let id = input.id;
        let valid = validate_island(input)?;
        let db = self.db()?;
        let before = id.map(|id| self.island_or_err(id)).transpose()?;

        let link = |i: &PlanIsland| i.session.as_ref().map(|s| s.calendar_entry_id);
        if let Some(b) = &before {
            if link(b) != valid.calendar_entry_id {
                return Err(ValidationError::new(
                    "calendar_entry_id",
                    "El entreno de una isla no se puede cambiar.",
                )
                .into());
            }
        }
        // An archived theme is valid: the UI does not offer it, but undoing the removal of an
        // old island creates it again with its theme.
        if !db.plan_themes()?.iter().any(|t| t.id == valid.theme_id) {
            return Err(ValidationError::new("theme_id", "El tema no existe.").into());
        }
        let day = valid.date.to_string();
        if before.as_ref().is_none_or(|b| b.date != day) {
            self.check_island_room(valid.date, 1)?;
        }

        if let Some(entry_id) = valid.calendar_entry_id {
            let entry = self.entry_or_err(entry_id)?;
            let moves = match &before {
                None => {
                    if db.island_of_entry(entry_id)?.is_some() {
                        return Err(ValidationError::new(
                            "calendar_entry_id",
                            "Ese entreno ya está en la semana.",
                        )
                        .into());
                    }
                    // Completed ones too, on their own day: it undoes removing their island.
                    if entry.kind == EntryKind::Rest {
                        return Err(ValidationError::new(
                            "calendar_entry_id",
                            "Un día libre no lleva hora.",
                        )
                        .into());
                    }
                    entry.date != day
                }
                Some(b) => {
                    (b.date.as_str(), b.start_min, b.duration_min)
                        != (day.as_str(), valid.start_min, valid.duration_min)
                }
            };
            if moves {
                if let Some(q) = self.check_move(&entry, valid.date, confirmed)? {
                    return Ok(IslandChangeResult {
                        applied: false,
                        needs_confirmation: true,
                        message: q.message,
                        island: None,
                    });
                }
            }
        }

        let id = match id {
            Some(id) => {
                db.update_plan_island(id, &valid, now)?;
                id
            }
            None => db
                .insert_plan_islands(&[valid], now)?
                .first()
                .copied()
                .ok_or_else(AppError::internal)?,
        };
        Ok(IslandChangeResult {
            applied: true,
            needs_confirmation: false,
            message: None,
            island: Some(self.island_or_err(id)?),
        })
    }

    pub fn delete_island(&self, id: u32) -> Result<(), AppError> {
        if !self.db()?.delete_plan_island(id)? {
            return Err(ValidationError::new("id", "La isla no existe.").into());
        }
        Ok(())
    }

    /// Read-only: nothing changes until `apply_week_proposal`.
    pub fn propose_week(
        &self,
        date: &str,
        today: &str,
        now_min: u32,
    ) -> Result<WeekProposal, AppError> {
        let start = CivilDate::parse_field(date, "date")?.week_start();
        let today = CivilDate::parse_field(today, "today")?;
        if now_min >= DAY_MIN {
            return Err(ValidationError::new("now_min", "La hora actual no es válida.").into());
        }
        let islands = self.week_islands(start)?;
        let entries = self.db()?.calendar_entries(start, start.add_days(7))?;
        let sessions = self.unplaced_sessions(start, &islands)?;
        Ok(propose(
            &ProposalContext {
                week_start: start,
                today,
                now_min,
                islands: &islands,
                busy: &self.module_times(start),
                entries: &entries,
                max_entries_per_day: MAX_ENTRIES_PER_DAY,
            },
            &sessions,
        ))
    }

    /// Saves an accepted proposal, all of it or nothing. Every slot is checked again: the
    /// session is still pending and without an hour, stays in its week and hits no island.
    pub fn apply_week_proposal(
        &self,
        placed: Vec<ProposedSession>,
        now: &str,
    ) -> Result<WeekPlan, AppError> {
        let db = self.db()?;
        let first = placed
            .first()
            .ok_or_else(|| ValidationError::new("placed", "No hay nada que colocar."))?;
        let start = CivilDate::parse_field(&first.date, "date")?.week_start();
        let theme_id = db
            .plan_themes()?
            .into_iter()
            .find(|t| t.key == Some(ThemeKey::Body))
            .map(|t| t.id)
            .ok_or_else(AppError::internal)?;
        let islands = self.week_islands(start)?;
        let unplaced = self.unplaced_sessions(start, &islands)?;
        let busy = self.module_times(start);
        let mut valid: Vec<ValidIsland> = Vec::new();
        // Days that get a session from another one, to count them together.
        let mut arriving: Vec<CivilDate> = Vec::new();
        for p in &placed {
            let date = CivilDate::parse_field(&p.date, "date")?;
            validate_time(p.start_min, p.duration_min)?;
            let session = unplaced
                .iter()
                .find(|u| u.calendar_entry_id == p.calendar_entry_id)
                .filter(|_| date.week_start() == start)
                .ok_or_else(|| AppError::stale(CHANGED))?;
            let end = p.start_min + p.duration_min;
            let taken =
                islands.iter().any(|i| {
                    i.date == p.date && overlaps(i.start_min, i.end_min(), p.start_min, end)
                }) || busy.iter().any(|m| {
                    m.date == p.date && overlaps(m.start_min, m.end_min, p.start_min, end)
                }) || valid.iter().any(|v| {
                    v.date == date
                        && overlaps(v.start_min, v.start_min + v.duration_min, p.start_min, end)
                });
            if taken {
                return Err(AppError::stale(TAKEN));
            }
            if valid
                .iter()
                .any(|v| v.calendar_entry_id == Some(p.calendar_entry_id))
            {
                return Err(AppError::stale(CHANGED));
            }
            if session.date != p.date {
                // Same week, so the two-session minimum cannot change.
                self.check_move(&self.entry_or_err(p.calendar_entry_id)?, date, true)?;
                arriving.push(date);
                let here = arriving.iter().filter(|d| **d == date).count() as u32;
                if db.entries_on(date)? + here > MAX_ENTRIES_PER_DAY {
                    return Err(AppError::stale(CHANGED));
                }
            }
            valid.push(ValidIsland {
                date,
                start_min: p.start_min,
                duration_min: p.duration_min,
                theme_id,
                title: None,
                note: None,
                done: false,
                calendar_entry_id: Some(p.calendar_entry_id),
            });
        }
        self.check_rooms(&valid)?;
        db.insert_plan_islands(&valid, now)?;
        self.week_plan(start)
    }

    fn check_rooms(&self, islands: &[ValidIsland]) -> Result<(), AppError> {
        for i in islands {
            let adding = islands.iter().filter(|x| x.date == i.date).count() as u32;
            self.check_island_room(i.date, adding)?;
        }
        Ok(())
    }

    /// Copies the user's own islands to the next week as pending. Returns how many.
    pub fn copy_week(&self, date: &str, now: &str) -> Result<u32, AppError> {
        let start = CivilDate::parse_field(date, "date")?.week_start();
        // The next week must end on a date the app can read back.
        CivilDate::parse_field(&start.add_days(13).to_string(), "date")?;
        let db = self.db()?;
        let copies = copies_for_next_week(
            &self.week_islands(start)?,
            &self.week_islands(start.add_days(7))?,
            &db.plan_themes()?,
        );
        self.check_rooms(&copies)?;
        Ok(db.insert_plan_islands(&copies, now)?.len() as u32)
    }

    pub fn save_theme(&self, input: ThemeInput, now: &str) -> Result<PlanTheme, AppError> {
        let db = self.db()?;
        let valid = validate_theme(input, &db.plan_themes()?)?;
        let id = db.save_plan_theme(&valid, now)?;
        self.theme_or_err(id)
    }

    fn theme_or_err(&self, id: u32) -> Result<PlanTheme, AppError> {
        self.db()?
            .plan_themes()?
            .into_iter()
            .find(|t| t.id == id)
            .ok_or_else(|| ValidationError::new("id", "El tema no existe.").into())
    }

    pub fn set_theme_archived(
        &self,
        id: u32,
        archived: bool,
        now: &str,
    ) -> Result<PlanTheme, AppError> {
        self.theme_or_err(id)?;
        let db = self.db()?;
        let others_active = db.plan_themes()?.iter().any(|t| t.id != id && !t.archived);
        if archived && !others_active {
            return Err(ValidationError::new("id", "Tiene que quedar al menos un tema.").into());
        }
        db.set_plan_theme_archived(id, archived, now)?;
        self.theme_or_err(id)
    }
}

// Not in the main thread: it waits for Aprender while it is working.
#[tauri::command(async)]
pub fn get_week(
    state: State<'_, AppState>,
    date: String,
    today: String,
) -> Result<WeekPlan, AppError> {
    let now = now_utc();
    CivilDate::parse_local_today(&today, &now)?;
    state.get_week(&date, &today, &now)
}

#[tauri::command]
pub fn save_island(
    state: State<'_, AppState>,
    island: IslandInput,
    confirmed: bool,
) -> Result<IslandChangeResult, AppError> {
    state.save_island(island, confirmed, &now_utc())
}

#[tauri::command]
pub fn delete_island(state: State<'_, AppState>, id: u32) -> Result<(), AppError> {
    state.delete_island(id)
}

// Not in the main thread: it waits for Aprender while it is working.
#[tauri::command(async)]
pub fn propose_week(
    state: State<'_, AppState>,
    date: String,
    today: String,
    now_min: u32,
) -> Result<WeekProposal, AppError> {
    CivilDate::parse_local_today(&today, &now_utc())?;
    state.propose_week(&date, &today, now_min)
}

// Not in the main thread: it waits for Aprender while it is working.
#[tauri::command(async)]
pub fn apply_week_proposal(
    state: State<'_, AppState>,
    placed: Vec<ProposedSession>,
) -> Result<WeekPlan, AppError> {
    state.apply_week_proposal(placed, &now_utc())
}

#[tauri::command]
pub fn copy_week(state: State<'_, AppState>, date: String) -> Result<u32, AppError> {
    state.copy_week(&date, &now_utc())
}

#[tauri::command]
pub fn save_theme(state: State<'_, AppState>, theme: ThemeInput) -> Result<PlanTheme, AppError> {
    state.save_theme(theme, &now_utc())
}

#[tauri::command]
pub fn set_theme_archived(
    state: State<'_, AppState>,
    id: u32,
    archived: bool,
) -> Result<PlanTheme, AppError> {
    state.set_theme_archived(id, archived, &now_utc())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::EntryAction;
    use crate::error::AppErrorKind;
    use crate::plan::tests::state_with_profile;
    use body_os_domain::profile::GoalId;
    use body_os_domain::week::ThemeColor;

    const MONDAY: &str = "2026-12-07";

    /// Workout A on Monday and Workout B on Thursday.
    fn setup() -> AppState {
        let s = state_with_profile(GoalId::Strength, 5400);
        s.apply_training_plan(MONDAY, "t").unwrap();
        s
    }

    fn week(s: &AppState) -> WeekPlan {
        s.get_week("2026-12-09", MONDAY, "t").unwrap()
    }

    fn own(date: &str, start_min: u32, title: &str) -> IslandInput {
        IslandInput {
            id: None,
            date: date.into(),
            start_min,
            duration_min: 60,
            theme_id: 3,
            title: Some(title.into()),
            note: None,
            done: false,
            calendar_entry_id: None,
        }
    }

    fn place(u: &UnplacedSession, date: &str, start_min: u32) -> IslandInput {
        IslandInput {
            duration_min: u.duration_min,
            theme_id: 1,
            title: None,
            calendar_entry_id: Some(u.calendar_entry_id),
            ..own(date, start_min, "")
        }
    }

    fn edit(i: &PlanIsland) -> IslandInput {
        IslandInput {
            id: Some(i.id),
            date: i.date.clone(),
            start_min: i.start_min,
            duration_min: i.duration_min,
            theme_id: i.theme_id,
            title: Some(i.title.clone()),
            note: i.note.clone(),
            done: i.done,
            calendar_entry_id: i.session.as_ref().map(|x| x.calendar_entry_id),
        }
    }

    fn save(s: &AppState, i: IslandInput) -> PlanIsland {
        s.save_island(i, false, "t").unwrap().island.unwrap()
    }

    fn entry_date(s: &AppState, id: u32) -> String {
        s.entry_or_err(id).unwrap().date
    }

    #[test]
    fn create_edit_and_delete_an_island() {
        let s = setup();
        let i = save(&s, own("2026-12-08", 1110, "Inglés"));
        let mut e = edit(&i);
        e.start_min = 990;
        e.date = "2026-12-10".into();
        e.done = true;
        e.note = Some("Unidad 3".into());
        save(&s, e);
        let w = week(&s);
        assert_eq!(w.week_start, MONDAY);
        assert_eq!(
            (
                w.islands[0].date.as_str(),
                w.islands[0].start_min,
                w.islands[0].done
            ),
            ("2026-12-10", 990, true)
        );
        assert_eq!((w.minutes[0].theme_id, w.minutes[0].minutes), (3, 60));
        let mut late = edit(&w.islands[0]);
        late.start_min = 1410;
        let err = s.save_island(late, false, "t").unwrap_err();
        assert_eq!(err.field.as_deref(), Some("duration_min"));
        assert_eq!(week(&s).islands[0].start_min, 990);
        s.delete_island(i.id).unwrap();
        assert!(week(&s).islands.is_empty());
        assert!(s.delete_island(i.id).is_err());
        assert!(s
            .save_island(edit(&i), false, "t")
            .unwrap_err()
            .field
            .is_some());
    }

    #[test]
    fn placing_a_session_gives_it_an_hour_without_copying_it() {
        let s = setup();
        let u = week(&s).unplaced;
        assert_eq!(u.len(), 2);
        let i = save(&s, place(&u[0], &u[0].date, 1080));
        assert_eq!(i.title, u[0].title);
        let w = week(&s);
        assert_eq!((w.islands.len(), w.unplaced.len()), (1, 1));
        let day = s.get_calendar(MONDAY, "2026-12-08", MONDAY, "t").unwrap();
        assert_eq!(day.entries.len(), 1);
        assert_eq!(day.hours[0].entry_id, u[0].calendar_entry_id);
        assert_eq!((day.hours.len(), day.hours[0].start_min), (1, 1080));
        // Twice is refused; removing the island gives the session back.
        let twice = s
            .save_island(place(&u[0], &u[0].date, 600), false, "t")
            .unwrap_err();
        assert_eq!(twice.field.as_deref(), Some("calendar_entry_id"));
        s.delete_island(i.id).unwrap();
        assert_eq!(week(&s).unplaced.len(), 2);
    }

    #[test]
    fn moving_a_linked_island_follows_the_calendar_rules() {
        let s = setup();
        let u = week(&s).unplaced;
        let b = u[1].calendar_entry_id;
        let i = save(&s, place(&u[1], &u[1].date, 1080));
        // Same week: both move.
        let mut e = edit(&i);
        e.date = "2026-12-11".into();
        let i = save(&s, e);
        assert_eq!(entry_date(&s, b), "2026-12-11");
        // Another week: asks first and changes nothing.
        let mut e = edit(&i);
        e.date = "2026-12-15".into();
        let r = s.save_island(e.clone(), false, "t").unwrap();
        assert!(r.needs_confirmation && !r.applied && r.message.is_some());
        assert_eq!(entry_date(&s, b), "2026-12-11");
        assert_eq!(week(&s).islands[0].date, "2026-12-11");
        assert!(s.save_island(e, true, "t").unwrap().applied);
        assert_eq!(entry_date(&s, b), "2026-12-15");
        // From Plan: the island follows at the same hour.
        s.update_calendar_entry(
            b,
            EntryAction::Move {
                date: "2026-12-12".into(),
            },
            true,
            "t",
        )
        .unwrap();
        let i = &week(&s).islands[0];
        assert_eq!((i.date.as_str(), i.start_min), ("2026-12-12", 1080));
    }

    #[test]
    fn completed_and_recorded_sessions_stay_put() {
        let s = setup();
        let u = week(&s).unplaced;
        let done = save(&s, place(&u[0], &u[0].date, 1080));
        s.update_calendar_entry(u[0].calendar_entry_id, EntryAction::Complete, false, "t")
            .unwrap();
        let shown = &week(&s).islands[0];
        assert!(shown.done);
        let mut e = edit(shown);
        e.start_min = 600;
        assert!(s.save_island(e, true, "t").is_err());
        // Its note can still change.
        let mut e = edit(shown);
        e.note = Some("Bien".into());
        assert_eq!(save(&s, e).id, done.id);
        // Removing its island and putting it back works, but only on its day.
        s.delete_island(done.id).unwrap();
        assert!(s
            .save_island(place(&u[0], "2026-12-09", 1080), true, "t")
            .is_err());
        save(&s, place(&u[0], &u[0].date, 1080));

        let open = save(&s, place(&u[1], &u[1].date, 1080));
        s.start_workout(
            crate::workout::StartWorkout::CalendarEntry {
                entry_id: u[1].calendar_entry_id,
            },
            MONDAY,
            "2026-12-07T10:00:00Z",
        )
        .unwrap();
        let mut e = edit(&open);
        e.date = "2026-12-11".into();
        let from_week = s.save_island(e, true, "t").unwrap_err();
        let from_plan = s
            .update_calendar_entry(
                u[1].calendar_entry_id,
                EntryAction::Move {
                    date: "2026-12-11".into(),
                },
                true,
                "t",
            )
            .unwrap_err();
        assert_eq!(from_week.message, from_plan.message);
    }

    #[test]
    fn the_link_of_an_island_cannot_change() {
        let s = setup();
        let u = week(&s).unplaced;
        let i = save(&s, own("2026-12-08", 600, "Leer"));
        let mut e = edit(&i);
        e.calendar_entry_id = Some(u[0].calendar_entry_id);
        assert!(s.save_island(e, false, "t").is_err());
        let mut rest = place(&u[0], "2026-12-08", 600);
        rest.calendar_entry_id = Some(
            s.add_calendar_entry(
                body_os_domain::calendar::NewCalendarEntry {
                    date: "2026-12-08".into(),
                    kind: EntryKind::Rest,
                    routine_id: None,
                    title: None,
                    planned_duration_s: None,
                    note: None,
                },
                "t",
            )
            .unwrap()
            .id,
        );
        assert!(s.save_island(rest, false, "t").is_err());
        let mut p = place(&u[0], &u[0].date, 600);
        p.calendar_entry_id = Some(9999);
        assert!(s.save_island(p, false, "t").is_err());
    }

    #[test]
    fn proposal_saves_nothing_until_accepted() {
        let s = setup();
        save(&s, own(MONDAY, 1080, "Leer"));
        let p = s.propose_week(MONDAY, MONDAY, 480).unwrap();
        assert_eq!((p.placed.len(), p.no_room.len()), (2, 0));
        assert!(p.placed.iter().all(|x| !x.changes_day));
        assert_eq!(week(&s).unplaced.len(), 2);
        let w = s.apply_week_proposal(p.placed.clone(), "t").unwrap();
        assert_eq!((w.islands.len(), w.unplaced.len()), (3, 0));
        // Accepting it twice is out of date, not a duplicate.
        let err = s.apply_week_proposal(p.placed, "t").unwrap_err();
        assert_eq!(err.kind, AppErrorKind::Stale);
        assert!(s.apply_week_proposal(vec![], "t").is_err());
        assert!(s.propose_week(MONDAY, MONDAY, 1440).is_err());
    }

    #[test]
    fn a_slot_taken_meanwhile_rejects_the_whole_proposal() {
        let s = setup();
        let p = s.propose_week(MONDAY, MONDAY, 480).unwrap().placed;
        save(&s, own(&p[1].date, p[1].start_min + 15, "Leer"));
        let err = s.apply_week_proposal(p.clone(), "t").unwrap_err();
        assert_eq!(err.kind, AppErrorKind::Stale);
        assert_eq!(week(&s).unplaced.len(), 2);
        // Another week is not what was proposed.
        let mut far = p[0].clone();
        far.date = "2026-12-15".into();
        assert!(s.apply_week_proposal(vec![far], "t").is_err());
    }

    #[test]
    fn meals_are_read_next_to_the_islands_and_keep_their_time() {
        use crate::food::testing::{plan, ready, MONDAY, TUESDAY};
        let s = ready();
        let lunch = plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        let dinner = plan(&s, TUESDAY, 2, "salmon-teriyaki-plate", 1.0);
        s.apply_training_plan(MONDAY, "t").unwrap();
        let w = s.get_week(TUESDAY, MONDAY, "t").unwrap();
        assert_eq!(w.meals_status, MealsStatus::Ready);
        assert_eq!(
            w.meals.iter().map(|m| m.id).collect::<Vec<_>>(),
            [lunch.id, dinner.id]
        );
        assert!(w.islands.is_empty(), "a meal is not an island");
        let food = w
            .themes
            .iter()
            .find(|t| t.key == Some(ThemeKey::Food))
            .unwrap();
        assert_eq!(w.minutes.len(), 1);
        assert_eq!((w.minutes[0].theme_id, w.minutes[0].minutes), (food.id, 60));

        // The proposal goes around them, and accepting it on top of one is refused.
        let session = &w.unplaced[0];
        let at = |start: u32| s.move_meal(lunch.id, &session.date, start).unwrap();
        let free = s.propose_week(MONDAY, MONDAY, 0).unwrap().placed[0].clone();
        at(free.start_min + 15);
        let around = s.propose_week(MONDAY, MONDAY, 0).unwrap().placed[0].clone();
        assert_ne!(around.start_min, free.start_min);
        let err = s.apply_week_proposal(vec![free.clone()], "t").unwrap_err();
        assert_eq!(err.kind, AppErrorKind::Stale);
        // An island of the same theme adds up: 75 min cooking and two meals.
        let mut cooking = own("2026-12-20", 660, "Cocinar");
        (cooking.theme_id, cooking.duration_min) = (food.id, 75);
        let cooking = s.save_island(cooking, false, "t").unwrap().island.unwrap();
        let minutes = |s: &AppState| s.get_week(MONDAY, MONDAY, "t").unwrap().minutes[0].minutes;
        assert_eq!(minutes(&s), 135);
        s.delete_island(cooking.id).unwrap();
        // Skipped, it takes no time.
        s.update_meal(lunch.id, None, Some(true)).unwrap();
        assert_eq!(
            s.get_week(MONDAY, MONDAY, "t").unwrap().minutes[0].minutes,
            30
        );
        s.apply_week_proposal(vec![free], "t").unwrap();
        // Copying the week is about islands: meals are created by their own button.
        s.copy_week(MONDAY, "t").unwrap();
        let next = s.get_week("2026-12-21", MONDAY, "t").unwrap();
        assert!(next.meals.is_empty());
    }

    #[test]
    fn copying_twice_does_not_duplicate() {
        let s = setup();
        save(&s, own("2026-12-08", 600, "Leer"));
        let u = week(&s).unplaced;
        save(&s, place(&u[0], &u[0].date, 1080));
        assert_eq!(s.copy_week(MONDAY, "t").unwrap(), 1);
        assert_eq!(s.copy_week(MONDAY, "t").unwrap(), 0);
        let next = s.get_week("2026-12-14", MONDAY, "t").unwrap();
        assert_eq!(next.islands.len(), 1);
        assert_eq!(next.islands[0].date, "2026-12-15");
    }

    #[test]
    fn themes_are_archived_without_touching_their_islands() {
        let s = setup();
        let t = s
            .save_theme(
                ThemeInput {
                    id: None,
                    name: "Lectura".into(),
                    color: ThemeColor::Violet,
                    weekly_goal_min: Some(90),
                },
                "t",
            )
            .unwrap();
        let mut i = own("2026-12-08", 600, "Novela");
        i.theme_id = t.id;
        let i = save(&s, i);
        assert!(s.set_theme_archived(t.id, true, "t").unwrap().archived);
        assert_eq!(week(&s).islands[0].theme_id, t.id);
        // Its island can still move, and come back after being removed.
        let mut e = edit(&i);
        e.start_min = 660;
        save(&s, e);
        let kept = week(&s).islands[0].clone();
        s.delete_island(kept.id).unwrap();
        let mut again = edit(&kept);
        again.id = None;
        assert_eq!(save(&s, again).theme_id, t.id);
        let mut unknown = own("2026-12-08", 800, "Otra");
        unknown.theme_id = 99;
        let err = s.save_island(unknown, false, "t").unwrap_err();
        assert_eq!(err.field.as_deref(), Some("theme_id"));
        for id in 1..=3 {
            s.set_theme_archived(id, true, "t").unwrap();
        }
        assert!(s.set_theme_archived(4, true, "t").is_err());
        assert!(s.set_theme_archived(99, true, "t").is_err());
    }

    #[test]
    fn finishing_the_workout_marks_its_island_as_done() {
        let s = setup();
        let u = week(&s).unplaced;
        save(&s, place(&u[0], &u[0].date, 1080));
        let workout = s
            .start_workout(
                crate::workout::StartWorkout::CalendarEntry {
                    entry_id: u[0].calendar_entry_id,
                },
                MONDAY,
                "2026-12-07T10:00:00Z",
            )
            .unwrap();
        let open = &week(&s).islands[0];
        assert!(!open.done && !open.session.as_ref().unwrap().movable);
        let set = workout.session.exercises[0].sets[0].id;
        s.complete_workout_set(
            set,
            serde_json::from_value(serde_json::json!({
                "load": 60, "unit": "kg", "reps": 8, "duration_s": null, "rir": 2, "rpe": null,
                "rest_s": null, "pain": null, "note": null, "is_warmup": false
            }))
            .unwrap(),
            "2026-12-07T10:05:00Z",
        )
        .unwrap();
        s.finish_workout(true, "2026-12-07T11:00:00Z").unwrap();
        let done = &week(&s).islands[0];
        assert!(done.done);
        let mut e = edit(done);
        e.date = "2026-12-08".into();
        assert!(s.save_island(e, true, "t").is_err());
    }

    #[test]
    fn a_batch_counts_every_session_that_reaches_a_day() {
        let s = setup();
        let sport = |date: &str, title: String| body_os_domain::calendar::NewCalendarEntry {
            date: date.into(),
            kind: EntryKind::Sport,
            routine_id: None,
            title: Some(title),
            planned_duration_s: None,
            note: None,
        };
        for i in 0..MAX_ENTRIES_PER_DAY - 1 {
            s.add_calendar_entry(sport("2026-12-12", format!("S{i}")), "t")
                .unwrap();
        }
        let slot = |u: &UnplacedSession, start_min| ProposedSession {
            calendar_entry_id: u.calendar_entry_id,
            title: u.title.clone(),
            date: "2026-12-12".into(),
            start_min,
            duration_min: 60,
            changes_day: true,
        };
        let u = week(&s).unplaced;
        let (a, b) = (slot(&u[0], 600), slot(&u[1], 700));
        assert!(s.apply_week_proposal(vec![a.clone(), b], "t").is_err());
        assert!(week(&s).islands.is_empty());
        assert!(s.apply_week_proposal(vec![a], "t").is_ok());
    }

    #[test]
    fn copying_stops_at_the_last_date_the_app_reads() {
        let s = setup();
        save(&s, own("2200-12-31", 600, "Leer"));
        let err = s.copy_week("2200-12-31", "t").unwrap_err();
        assert_eq!(err.field.as_deref(), Some("date"));
    }

    #[test]
    fn days_have_a_cap_of_islands() {
        let s = setup();
        let u = week(&s).unplaced;
        save(&s, place(&u[1], &u[1].date, 1080));
        for n in 0..MAX_ISLANDS_PER_DAY {
            save(&s, own("2026-12-08", n * 15, "Leer"));
        }
        let err = s
            .save_island(own("2026-12-08", 0, "Más"), false, "t")
            .unwrap_err();
        assert_eq!(err.field.as_deref(), Some("date"));
        // A session with an hour that arrives from Plan counts too.
        let to = EntryAction::Move {
            date: "2026-12-08".into(),
        };
        let err = s
            .update_calendar_entry(u[1].calendar_entry_id, to, true, "t")
            .unwrap_err();
        assert_eq!(err.field.as_deref(), Some("date"));
    }
}
