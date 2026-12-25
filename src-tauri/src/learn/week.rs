//! Study in the week: sessions with an hour among the islands, the ones still without it and the
//! proposal that shares the study of the week among its free slots.

use body_os_domain::civil_date::CivilDate;
use body_os_domain::week::{free_start, DAY_MIN, PROPOSE_FROM};
use body_os_domain::ValidationError;
use body_os_learn::db::study_week::{self as repo, Block, BlockInput, BlockStatus, WeekNeeds};
use body_os_learn::domain::study_week::share_week;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::id32;
use crate::commands::AppState;
use crate::error::AppError;

/// Shorter than this there is no session.
const SHORTEST_MIN: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum StudyStatus {
    Pending,
    Done,
    Skipped,
    /// Taken off the week; setting it to pending brings it back.
    Removed,
}

impl From<BlockStatus> for StudyStatus {
    fn from(s: BlockStatus) -> Self {
        match s {
            BlockStatus::Pending => Self::Pending,
            BlockStatus::Done => Self::Done,
            BlockStatus::Skipped => Self::Skipped,
            BlockStatus::Removed => Self::Removed,
        }
    }
}

impl From<StudyStatus> for BlockStatus {
    fn from(s: StudyStatus) -> Self {
        match s {
            StudyStatus::Pending => Self::Pending,
            StudyStatus::Done => Self::Done,
            StudyStatus::Skipped => Self::Skipped,
            StudyStatus::Removed => Self::Removed,
        }
    }
}

/// A planned study session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct StudyBlock {
    pub id: u32,
    /// `null` for the entries of Learn OS that had none.
    pub domain_id: Option<String>,
    pub title: String,
    pub date: String,
    /// Minutes from local midnight; `null` while it waits for an hour.
    pub start_min: Option<u32>,
    pub duration_min: u32,
    pub status: StudyStatus,
}

impl StudyBlock {
    /// Its slot, if it takes time of the day.
    pub(crate) fn slot(&self) -> Option<(u32, u32)> {
        let start = self.start_min?;
        matches!(self.status, StudyStatus::Pending | StudyStatus::Done)
            .then_some((start, start + self.duration_min))
    }
}

pub(super) fn study_block(b: Block) -> Result<StudyBlock, AppError> {
    let start_min = b.start_time.as_deref().and_then(|t| {
        let (h, m) = t.split_once(':')?;
        Some(h.parse::<u32>().ok()? * 60 + m.parse::<u32>().ok()?)
    });
    Ok(StudyBlock {
        id: id32(b.id)?,
        domain_id: b.domain_id,
        title: b.title,
        date: b.date,
        start_min,
        duration_min: b.minutes,
        status: b.status.into(),
    })
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct StudyBlockInput {
    /// `null` creates it.
    pub id: Option<u32>,
    pub domain_id: Option<String>,
    pub date: String,
    pub start_min: Option<u32>,
    pub duration_min: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ProposedStudy {
    /// The session that was waiting for an hour, or `null` for a new one.
    pub id: Option<u32>,
    pub domain_id: Option<String>,
    pub title: String,
    pub date: String,
    pub start_min: u32,
    pub duration_min: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct StudyProposal {
    pub placed: Vec<ProposedStudy>,
    /// Days that should have study and have no free slot.
    pub full_days: Vec<String>,
}

/// Hour the slots are looked for around, from the part of the day the user studies in.
fn near(needs: &WeekNeeds) -> u32 {
    match needs.time_slot.as_deref() {
        Some("morning") => 8 * 60,
        Some("midday") => 13 * 60,
        Some("afternoon") => 17 * 60,
        Some("night") => 21 * 60,
        _ => 19 * 60,
    }
}

impl AppState {
    /// Study sessions from `start` to `end`, both included.
    pub(crate) fn study_blocks(
        &self,
        start: CivilDate,
        end: CivilDate,
    ) -> Result<Vec<StudyBlock>, AppError> {
        self.learn(|c| repo::blocks(c, &start.to_string(), &end.to_string()))?
            .into_iter()
            .map(study_block)
            .collect()
    }

    /// Longest session the user can plan.
    pub(crate) fn study_session_max(&self) -> Result<u32, AppError> {
        self.learn(|c| body_os_learn::db::calendar::session_max(c))
    }

    pub fn learn_save_study(&self, input: &StudyBlockInput) -> Result<StudyBlock, AppError> {
        CivilDate::parse_field(&input.date, "date")?;
        if input
            .start_min
            .is_some_and(|s| s >= DAY_MIN || s.saturating_add(input.duration_min) > DAY_MIN)
        {
            return Err(ValidationError::new(
                "start_min",
                "La sesión tiene que empezar y acabar el mismo día.",
            )
            .into());
        }
        let block = self.learn(|c| {
            repo::save_block(
                c,
                &BlockInput {
                    id: input.id.map(i64::from),
                    domain_id: input.domain_id.clone(),
                    date: input.date.clone(),
                    start_time: input
                        .start_min
                        .map(|s| format!("{:02}:{:02}", s / 60, s % 60)),
                    minutes: input.duration_min,
                },
            )
        })?;
        study_block(block)
    }

    pub fn learn_set_study_status(
        &self,
        id: u32,
        status: StudyStatus,
    ) -> Result<StudyBlock, AppError> {
        study_block(self.learn(|c| repo::set_status(c, id.into(), status.into()))?)
    }

    /// Read-only: accepting it saves each session.
    pub fn learn_study_proposal(
        &self,
        date: &str,
        today: &str,
        now_min: u32,
        offset: Option<i32>,
    ) -> Result<StudyProposal, AppError> {
        let start = CivilDate::parse_field(date, "date")?.week_start();
        let today = CivilDate::parse_field(today, "today")?.to_string();
        if now_min >= DAY_MIN {
            return Err(ValidationError::new("now_min", "La hora actual no es válida.").into());
        }
        let needs = self.learn(|c| repo::week_needs(c, &start.to_string(), offset))?;
        let mut busy = self.busy_times(start)?;
        let waiting = self
            .study_blocks(start, start.add_days(6))?
            .into_iter()
            .filter(|b| {
                b.start_min.is_none() && b.status == StudyStatus::Pending && b.date >= today
            })
            .map(|b| ProposedStudy {
                id: Some(b.id),
                domain_id: b.domain_id,
                title: b.title,
                date: b.date,
                start_min: 0,
                duration_min: b.duration_min,
            });
        let names = self.learn_state()?.domains;
        let missing = share_week(&needs.days, &needs.domains, SHORTEST_MIN, needs.session_max)
            .into_iter()
            .map(|s| ProposedStudy {
                id: None,
                title: names
                    .iter()
                    .find(|d| d.id == s.domain_id)
                    .map(|d| d.name.clone())
                    .unwrap_or_default(),
                domain_id: Some(s.domain_id),
                date: s.date,
                start_min: 0,
                duration_min: s.minutes,
            });
        let mut out = StudyProposal {
            placed: vec![],
            full_days: vec![],
        };
        for mut s in waiting.chain(missing) {
            let taken: Vec<_> = busy
                .iter()
                .filter(|b| b.date == s.date)
                .map(|b| (b.start_min, b.end_min))
                .collect();
            let from = if s.date == today {
                PROPOSE_FROM.max(now_min)
            } else {
                PROPOSE_FROM
            };
            match free_start(&taken, from, s.duration_min, near(&needs)) {
                Some(at) => {
                    s.start_min = at;
                    busy.push(body_os_domain::week::BusyTime {
                        date: s.date.clone(),
                        start_min: at,
                        end_min: at + s.duration_min,
                    });
                    out.placed.push(s);
                }
                None if out.full_days.contains(&s.date) => {}
                None => out.full_days.push(s.date),
            }
        }
        out.placed
            .sort_by(|a, b| (&a.date, a.start_min).cmp(&(&b.date, b.start_min)));
        out.full_days.sort();
        Ok(out)
    }
}

#[tauri::command(async)]
pub fn learn_propose_week(
    state: State<'_, AppState>,
    date: String,
    today: String,
    now_min: u32,
    utc_offset_minutes: Option<i32>,
) -> Result<StudyProposal, AppError> {
    state.learn_study_proposal(&date, &today, now_min, utc_offset_minutes)
}

#[tauri::command(async)]
pub fn learn_save_block(
    state: State<'_, AppState>,
    input: StudyBlockInput,
) -> Result<StudyBlock, AppError> {
    state.learn_save_study(&input)
}

#[tauri::command(async)]
pub fn learn_set_block_status(
    state: State<'_, AppState>,
    id: u32,
    status: StudyStatus,
) -> Result<StudyBlock, AppError> {
    state.learn_set_study_status(id, status)
}

#[cfg(test)]
mod tests {
    use body_os_domain::week::{overlaps, IslandInput, ThemeKey};
    use body_os_learn::db::calendar::today_string;

    use super::super::testing::{new_state, ready};
    use super::super::LearnStore;
    use super::*;
    use crate::error::AppErrorKind;
    use crate::plan::tests::state_with_profile;
    use crate::week::{MealsStatus, WeekPlan};
    use body_os_domain::profile::GoalId;

    /// Monday of the week after this one: all its days are still to come.
    fn next_monday(s: &AppState) -> CivilDate {
        let today = s.learn(|c| Ok(today_string(c, Some(0))?.0)).unwrap();
        CivilDate::parse_field(&today, "date")
            .unwrap()
            .week_start()
            .add_days(7)
    }

    fn at(date: CivilDate, domain: &str, start_min: Option<u32>, min: u32) -> StudyBlockInput {
        StudyBlockInput {
            id: None,
            domain_id: Some(domain.into()),
            date: date.to_string(),
            start_min,
            duration_min: min,
        }
    }

    fn week(s: &AppState, monday: CivilDate) -> WeekPlan {
        let d = monday.to_string();
        s.get_week(&d, &d, "t").unwrap()
    }

    fn learn_minutes(w: &WeekPlan) -> u32 {
        let theme = w
            .themes
            .iter()
            .find(|t| t.key == Some(ThemeKey::Learn))
            .unwrap();
        w.minutes
            .iter()
            .find(|m| m.theme_id == theme.id)
            .map_or(0, |m| m.minutes)
    }

    fn island(s: &AppState, date: CivilDate, start_min: u32, duration_min: u32) {
        let w = week(s, date.week_start());
        let theme = w
            .themes
            .iter()
            .find(|t| t.key == Some(ThemeKey::Learn))
            .unwrap();
        let input = IslandInput {
            id: None,
            date: date.to_string(),
            start_min,
            duration_min,
            theme_id: theme.id,
            title: Some("Leer".into()),
            note: None,
            done: false,
            calendar_entry_id: None,
        };
        assert!(s.save_island(input, false, "t").unwrap().applied);
    }

    fn propose(s: &AppState, monday: CivilDate) -> StudyProposal {
        let d = monday.to_string();
        s.learn_study_proposal(&d, &d, 0, Some(0)).unwrap()
    }

    #[test]
    fn study_is_read_next_to_the_islands_and_adds_its_time() {
        let s = ready();
        let monday = next_monday(&s);
        let tuesday = monday.add_days(1);
        let english = s
            .learn_save_study(&at(tuesday, "english", Some(1140), 15))
            .unwrap();
        assert_eq!(
            (english.title.as_str(), english.start_min),
            ("Inglés", Some(1140))
        );
        s.learn_save_study(&at(tuesday, "history", Some(480), 15))
            .unwrap();
        let waiting = s
            .learn_save_study(&at(tuesday, "history", None, 15))
            .unwrap();
        island(&s, monday, 600, 60);

        let w = week(&s, monday);
        assert_eq!(w.study.status, MealsStatus::Ready);
        let hours: Vec<_> = w.study.blocks.iter().map(|b| b.start_min).collect();
        assert_eq!(hours, [Some(480), Some(1140), None]);
        assert_eq!(w.islands.len(), 1, "a session is not an island");
        // 60 of the island and two sessions of 15: the one without an hour takes no time.
        assert_eq!(learn_minutes(&w), 90);

        s.learn_set_study_status(english.id, StudyStatus::Skipped)
            .unwrap();
        assert_eq!(learn_minutes(&week(&s, monday)), 75);
        s.learn_set_study_status(waiting.id, StudyStatus::Removed)
            .unwrap();
        assert_eq!(week(&s, monday).study.blocks.len(), 2);

        // Copying the week is about islands.
        s.copy_week(&monday.to_string(), "t").unwrap();
        let next = week(&s, monday.add_days(7));
        assert_eq!((next.islands.len(), next.study.blocks.len()), (1, 0));
    }

    #[test]
    fn a_done_session_stays_and_a_bad_hour_is_refused() {
        let s = ready();
        let monday = next_monday(&s);
        let b = s
            .learn_save_study(&at(monday, "english", Some(1140), 15))
            .unwrap();
        s.learn_set_study_status(b.id, StudyStatus::Done).unwrap();
        let moved = StudyBlockInput {
            id: Some(b.id),
            ..at(monday, "english", Some(600), 15)
        };
        assert!(s.learn_save_study(&moved).is_err());
        for (start, min) in [(1440, 15), (1430, 15), (600, u32::MAX)] {
            let e = s
                .learn_save_study(&at(monday, "english", Some(start), min))
                .unwrap_err();
            assert_eq!(e.field.as_deref(), Some("start_min"));
        }
        assert!(s
            .learn_save_study(&at(monday, "english", Some(600), 4))
            .is_err());
        assert!(s.learn_set_study_status(9999, StudyStatus::Done).is_err());
    }

    #[test]
    fn the_proposal_shares_the_week_among_free_slots() {
        let s = ready();
        let monday = next_monday(&s);
        // The evening of Monday is taken, and the whole Thursday.
        island(&s, monday, 1080, 240);
        let thursday = monday.add_days(3);
        island(&s, thursday, 0, 720);
        island(&s, thursday, 720, 720);
        // One session was already waiting for an hour.
        let waiting = s
            .learn_save_study(&at(monday.add_days(1), "history", None, 15))
            .unwrap();

        let p = propose(&s, monday);
        assert_eq!(p.full_days, [thursday.to_string()]);
        let days: Vec<_> = p.placed.iter().map(|x| x.date.clone()).collect();
        assert_eq!(days, [0, 1, 2, 4].map(|d| monday.add_days(d).to_string()));
        assert_eq!(p.placed[1].id, Some(waiting.id));
        assert!(p
            .placed
            .iter()
            .all(|x| x.duration_min == 15 && !x.title.is_empty()));
        let first = &p.placed[0];
        assert!(!overlaps(first.start_min, first.start_min + 15, 1080, 1320));
        assert_eq!(propose(&s, monday), p, "same data, same proposal");
        assert!(week(&s, monday).study.blocks.len() == 1, "nothing is saved");

        for x in &p.placed {
            s.learn_save_study(&StudyBlockInput {
                id: x.id,
                domain_id: x.domain_id.clone(),
                date: x.date.clone(),
                start_min: Some(x.start_min),
                duration_min: x.duration_min,
            })
            .unwrap();
        }
        assert_eq!(week(&s, monday).study.blocks.len(), 4);
        assert!(propose(&s, monday).placed.is_empty());
    }

    #[test]
    fn a_workout_is_not_proposed_on_top_of_study() {
        let s = ready();
        let monday = next_monday(&s);
        let d = monday.to_string();
        s.apply_training_plan(&d, "t").unwrap();
        let free = s.propose_week(&d, &d, 0).unwrap().placed[0].clone();
        let date = CivilDate::parse_field(&free.date, "date").unwrap();
        s.learn_save_study(&at(date, "english", Some(free.start_min + 10), 20))
            .unwrap();
        let around = s.propose_week(&d, &d, 0).unwrap().placed[0].clone();
        assert_ne!(around.start_min, free.start_min);
        let e = s.apply_week_proposal(vec![free], "t").unwrap_err();
        assert_eq!(e.kind, AppErrorKind::Stale);
    }

    #[test]
    fn without_aprender_the_week_still_works() {
        let s = new_state();
        let monday = next_monday(&s);
        assert_eq!(week(&s, monday).study.status, MealsStatus::Off);
        let s = state_with_profile(GoalId::Strength, 5400).with_learn(LearnStore::failed());
        island(&s, monday, 600, 60);
        let w = week(&s, monday);
        assert_eq!(w.study.status, MealsStatus::Failed);
        assert_eq!(w.islands.len(), 1);
        let s = state_with_profile(GoalId::Strength, 5400);
        assert_eq!(week(&s, monday).study.status, MealsStatus::Off);
    }
}
