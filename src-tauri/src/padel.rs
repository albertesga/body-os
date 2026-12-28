//! Commands of padel matches: the list, one of them, saving and deleting. Rules live in
//! `body_os_domain::padel`. A match is an entry of the calendar, so Plan, the week, Today and the
//! calendar of the Mac show it as any other; opponents, description and result stay here.

use body_os_domain::calendar::EntryStatus;
use body_os_domain::civil_date::CivilDate;
use body_os_domain::padel::{is_padel, status_after, validate_match, PadelMatch, PadelMatchInput};
use body_os_domain::week::ThemeKey;
use body_os_domain::ValidationError;
use tauri::State;

use crate::commands::{now_utc, AppState};
use crate::error::AppError;

fn no_match() -> AppError {
    ValidationError::new("calendar_entry_id", "Ese partido ya no existe.").into()
}

impl AppState {
    /// The match of an entry, if it was saved as one.
    fn saved_match(&self, entry_id: u32) -> Result<Option<PadelMatch>, AppError> {
        // The day only decides its section.
        let any_day = CivilDate::from_ymd(2000, 1, 1).ok_or_else(AppError::internal)?;
        let m = self.db()?.padel_match(entry_id, any_day)?;
        Ok(m.filter(|m| m.saved))
    }

    pub(crate) fn is_saved_match(&self, entry_id: u32) -> Result<bool, AppError> {
        Ok(self.saved_match(entry_id)?.is_some())
    }

    pub(crate) fn has_match_result(&self, entry_id: u32) -> Result<bool, AppError> {
        Ok(self
            .saved_match(entry_id)?
            .is_some_and(|m| m.result.is_some()))
    }

    pub fn list_padel_matches(&self, today: &str) -> Result<Vec<PadelMatch>, AppError> {
        let today = CivilDate::parse_field(today, "today")?;
        Ok(self.db()?.padel_matches(today)?)
    }

    pub fn get_padel_match(&self, entry_id: u32, today: &str) -> Result<PadelMatch, AppError> {
        let today = CivilDate::parse_field(today, "today")?;
        let entry = self.db()?.calendar_entry(entry_id)?.ok_or_else(no_match)?;
        if !is_padel(entry.kind, &entry.title) {
            return Err(
                ValidationError::new("calendar_entry_id", "Esa actividad no es pádel.").into(),
            );
        }
        self.db()?
            .padel_match(entry_id, today)?
            .ok_or_else(no_match)
    }

    pub fn save_padel_match(
        &self,
        input: PadelMatchInput,
        today: &str,
        now: &str,
    ) -> Result<PadelMatch, AppError> {
        let day = CivilDate::parse_field(today, "today")?;
        let id = input.calendar_entry_id;
        let mut valid = validate_match(input, day)?;
        let db = self.db()?;
        // A new match on a day that already has padel waiting is that padel.
        let before = match id {
            Some(id) => Some(self.get_padel_match(id, today)?),
            None => db
                .padel_to_fill(valid.date, valid.start_min)?
                .map(|e| self.get_padel_match(e, today))
                .transpose()?,
        };
        if id.is_none() && valid.description.is_none() {
            valid.description = before.as_ref().and_then(|b| b.description.clone());
        }
        let date = valid.date.to_string();
        let moved = before.as_ref().is_none_or(|b| b.date != date);
        if moved {
            self.check_day_capacity(valid.date)?;
        }
        if valid.start_min.is_some()
            && (moved || before.as_ref().is_some_and(|b| b.start_min.is_none()))
        {
            self.check_island_room(valid.date, 1)?;
        }
        let status = before.as_ref().map_or(EntryStatus::Pending, |b| b.status);
        let had_result = before.as_ref().is_some_and(|b| b.result.is_some());
        let theme = db
            .plan_themes()?
            .into_iter()
            .find(|t| t.key == Some(ThemeKey::Body))
            .ok_or_else(AppError::internal)?;
        let id = db.save_padel_match(
            before.map(|b| b.calendar_entry_id),
            &valid,
            status_after(status, had_result, &valid, day),
            theme.id,
            now,
        )?;
        self.get_padel_match(id, today)
    }

    pub fn delete_padel_match(&self, entry_id: u32) -> Result<(), AppError> {
        if !self.db()?.delete_padel_match(entry_id)? {
            return Err(no_match());
        }
        Ok(())
    }
}

#[tauri::command]
pub fn list_padel_matches(
    state: State<'_, AppState>,
    today: String,
) -> Result<Vec<PadelMatch>, AppError> {
    CivilDate::parse_local_today(&today, &now_utc())?;
    state.list_padel_matches(&today)
}

#[tauri::command]
pub fn get_padel_match(
    state: State<'_, AppState>,
    entry_id: u32,
    today: String,
) -> Result<PadelMatch, AppError> {
    CivilDate::parse_local_today(&today, &now_utc())?;
    state.get_padel_match(entry_id, &today)
}

#[tauri::command]
pub fn save_padel_match(
    state: State<'_, AppState>,
    input: PadelMatchInput,
    today: String,
) -> Result<PadelMatch, AppError> {
    let now = now_utc();
    CivilDate::parse_local_today(&today, &now)?;
    state.save_padel_match(input, &today, &now)
}

#[tauri::command]
pub fn delete_padel_match(state: State<'_, AppState>, entry_id: u32) -> Result<(), AppError> {
    state.delete_padel_match(entry_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::EntryAction;
    use crate::plan::tests::state_with_profile;
    use body_os_domain::calendar::{EntryKind, NewCalendarEntry};
    use body_os_domain::padel::{MatchOutcome, MatchResultInput, MatchSection, SetScore};
    use body_os_domain::profile::GoalId;

    const TODAY: &str = "2026-12-08";

    fn state() -> AppState {
        state_with_profile(GoalId::Strength, 5400)
    }
    fn input(date: &str, start_min: Option<u32>) -> PadelMatchInput {
        PadelMatchInput {
            calendar_entry_id: None,
            date: date.into(),
            start_min,
            duration_min: 90,
            opponents: Some("Ana y Luis".into()),
            description: Some("Pista 3".into()),
            result: None,
        }
    }
    fn result() -> Option<MatchResultInput> {
        let set = |own, theirs| SetScore { own, theirs };
        Some(MatchResultInput {
            outcome: None,
            sets: vec![set(6, 4), set(3, 6), set(7, 5)],
        })
    }
    fn save(s: &AppState, i: PadelMatchInput) -> PadelMatch {
        s.save_padel_match(i, TODAY, "t").unwrap()
    }
    fn field(r: Result<impl std::fmt::Debug, AppError>) -> Option<String> {
        serde_json::to_value(r.unwrap_err()).unwrap()["field"]
            .as_str()
            .map(Into::into)
    }
    fn plain(s: &AppState, date: &str, title: &str, note: Option<&str>) -> u32 {
        s.add_calendar_entry(
            NewCalendarEntry {
                date: date.into(),
                kind: EntryKind::Sport,
                routine_id: None,
                title: Some(title.into()),
                planned_duration_s: Some(5400),
                note: note.map(Into::into),
            },
            "t",
        )
        .unwrap()
        .id
    }

    #[test]
    fn a_future_match_is_in_the_plan_and_the_week() {
        let s = state();
        let m = save(&s, input("2026-12-12", Some(600)));
        assert_eq!(m.section, MatchSection::Upcoming);
        let week = s.get_week("2026-12-12", TODAY, "t").unwrap();
        assert_eq!(week.islands.len(), 1);
        assert_eq!(
            (week.islands[0].title.as_str(), week.islands[0].start_min),
            ("Pádel", 600)
        );
        let plan = s
            .get_calendar("2026-12-07", "2026-12-14", TODAY, "t")
            .unwrap();
        assert_eq!(plan.entries[0].date, "2026-12-12");
        assert_eq!(plan.hours[0].start_min, 600);
        // Without an hour it waits for one in the week.
        let mut i = input("2026-12-12", None);
        i.calendar_entry_id = Some(m.calendar_entry_id);
        save(&s, i);
        let week = s.get_week("2026-12-12", TODAY, "t").unwrap();
        assert_eq!((week.islands.len(), week.unplaced.len()), (0, 1));
    }

    #[test]
    fn the_result_can_come_later_and_go_away() {
        let s = state();
        let id = save(&s, input("2026-12-07", Some(1140))).calendar_entry_id;
        let mut i = input("2026-12-07", Some(1140));
        i.calendar_entry_id = Some(id);
        i.result = result();
        let m = save(&s, i.clone());
        assert_eq!(m.section, MatchSection::Played);
        assert_eq!(m.result.unwrap().outcome, MatchOutcome::Won);
        assert_eq!(m.status, EntryStatus::Completed);
        // Neither Plan nor the week lose it by accident.
        for action in [EntryAction::Reopen, EntryAction::Skip] {
            assert_eq!(
                field(s.update_calendar_entry(id, action, true, "t")).as_deref(),
                Some("id")
            );
        }
        assert!(s.has_match_result(id).unwrap());
        // Already played, and still its day can be corrected.
        i.date = "2026-12-06".into();
        assert_eq!(save(&s, i.clone()).date, "2026-12-06");
        i.result = None;
        let m = save(&s, i);
        assert_eq!(
            (m.status, m.section),
            (EntryStatus::Pending, MatchSection::AwaitingResult)
        );
        s.update_calendar_entry(id, EntryAction::Skip, true, "t")
            .unwrap();
    }

    #[test]
    fn a_past_match_goes_in_at_once_and_can_be_deleted() {
        let s = state();
        let mut i = input("2026-12-01", None);
        i.result = result();
        let m = save(&s, i);
        assert_eq!(s.list_padel_matches(TODAY).unwrap(), vec![m.clone()]);
        s.delete_padel_match(m.calendar_entry_id).unwrap();
        assert!(s.list_padel_matches(TODAY).unwrap().is_empty());
        assert!(s.delete_padel_match(m.calendar_entry_id).is_err());
    }

    #[test]
    fn bad_input_changes_nothing() {
        let s = state();
        let mut i = input("2026-12-09", None);
        i.result = result();
        assert_eq!(
            field(s.save_padel_match(i, TODAY, "t")).as_deref(),
            Some("result")
        );
        let tennis = plain(&s, TODAY, "Tenis", None);
        let mut i = input(TODAY, None);
        i.calendar_entry_id = Some(tennis);
        assert!(s.save_padel_match(i.clone(), TODAY, "t").is_err());
        i.calendar_entry_id = Some(9999);
        assert!(s.save_padel_match(i, TODAY, "t").is_err());
        assert!(s.list_padel_matches(TODAY).unwrap().is_empty());
    }

    #[test]
    fn padel_already_done_takes_its_result() {
        let s = state();
        let id = plain(&s, TODAY, "Pádel", None);
        s.update_calendar_entry(id, EntryAction::Complete, true, "t")
            .unwrap();
        let mut i = input(TODAY, None);
        i.result = result();
        let m = save(&s, i);
        assert_eq!((m.calendar_entry_id, m.section), (id, MatchSection::Played));
    }

    #[test]
    fn plan_asks_before_deleting_a_saved_match() {
        let s = state();
        let id = save(&s, input("2026-12-12", None)).calendar_entry_id;
        let r = s.delete_calendar_entry(id, false).unwrap();
        assert!(r.needs_confirmation && !r.applied);
        assert_eq!(s.list_padel_matches(TODAY).unwrap().len(), 1);
        assert!(s.delete_calendar_entry(id, true).unwrap().applied);
        assert!(s.list_padel_matches(TODAY).unwrap().is_empty());
        // Padel that is not a match yet goes at once, as always.
        let id = plain(&s, "2026-12-12", "Pádel", None);
        assert!(s.delete_calendar_entry(id, false).unwrap().applied);
    }

    #[test]
    fn padel_already_in_the_plan_becomes_the_match() {
        let s = state();
        let id = plain(&s, "2026-12-10", "Pádel", Some("Llevar bolas"));
        assert!(!s.get_padel_match(id, TODAY).unwrap().saved);
        let mut i = input("2026-12-10", Some(1140));
        i.description = None;
        let m = save(&s, i.clone());
        assert_eq!(m.calendar_entry_id, id);
        assert_eq!(m.description.as_deref(), Some("Llevar bolas"));
        // A second one that day is another match.
        i.start_min = Some(600);
        assert_ne!(save(&s, i).calendar_entry_id, id);
        assert_eq!(s.list_padel_matches(TODAY).unwrap().len(), 2);
    }
}
