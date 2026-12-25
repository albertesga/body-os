//! Watching a video of a source: the address it plays from, the session with its notes and
//! pauses, what is kept of it at the end and coming back to it some days later.

use std::fs::File;

use body_os_learn::db::video;
use body_os_learn::db::video_consolidation::{
    self as close, Answer, Consolidation, DueFollowUp, FollowUpQuestions, FollowUpResult,
    PendingVerification, ScheduleInput,
};
use body_os_learn::db::video_sessions::{
    self as repo, Activity, ActivityInput, ActivityResult, NoteInput, Prompt, PromptAction,
    Session, Setup, StartInput,
};
use body_os_learn::domain::focus::EventKind;
use body_os_learn::domain::video::VideoLocation;
use body_os_learn::domain::video_session::{Outcome, SelfCheck};
use body_os_learn::error::AppResult as EngineResult;
use body_os_learn::rusqlite::Connection;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use super::files::invalid;
use crate::commands::AppState;
use crate::error::AppError;
use crate::goals::read_chunk;
use crate::media::{ranged, MediaResponse, MEDIA_SCHEME};

/// Longest start in seconds, as the marks of a source.
const MAX_START: u32 = 999_999;

/// What the player loads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "from", rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum VideoAddress {
    /// The local page with the YouTube player.
    Youtube { url: String },
    /// A file of this computer.
    File { url: String },
}

/// What a video already watched asks for.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct VideosPending {
    /// Session left halfway, if any.
    pub open: Option<Session>,
    /// Videos to remember today, oldest first.
    pub follow_ups: Vec<DueFollowUp>,
    /// Notes the user wanted to check somewhere else.
    pub to_verify: Vec<PendingVerification>,
}

/// Runs `f` with the time of now, that the rules of the session need.
fn timed<T>(
    state: &AppState,
    f: impl FnOnce(&mut Connection, i64) -> EngineResult<T>,
) -> Result<T, AppError> {
    state.learn(|c| {
        let now = repo::now_secs(c)?;
        f(c, now)
    })
}

#[tauri::command(async)]
pub fn learn_get_video_address(
    state: State<'_, AppState>,
    source_id: i64,
    start_seconds: u32,
) -> Result<VideoAddress, AppError> {
    state.learn_video_address(source_id, start_seconds)
}

#[tauri::command(async)]
pub fn learn_get_video_setup(
    state: State<'_, AppState>,
    domain_id: String,
) -> Result<Setup, AppError> {
    state.learn(|c| repo::get_setup(c, &domain_id))
}

#[tauri::command(async)]
pub fn learn_get_videos_pending(state: State<'_, AppState>) -> Result<VideosPending, AppError> {
    timed(&state, |c, now| {
        Ok(VideosPending {
            open: repo::get_open_session(c, now)?,
            follow_ups: close::list_due_follow_ups(c)?,
            to_verify: close::list_pending_verification(c)?,
        })
    })
}

#[tauri::command(async)]
pub fn learn_start_video(
    state: State<'_, AppState>,
    input: StartInput,
) -> Result<Session, AppError> {
    timed(&state, |c, now| repo::start_session(c, &input, now))
}

#[tauri::command(async)]
pub fn learn_get_video_session(state: State<'_, AppState>, id: i64) -> Result<Session, AppError> {
    timed(&state, |c, now| repo::get_session(c, id, now))
}

/// Pause or resume, with the second the video is at.
#[tauri::command(async)]
pub fn learn_record_video_event(
    state: State<'_, AppState>,
    id: i64,
    kind: EventKind,
    position: Option<u32>,
) -> Result<Session, AppError> {
    timed(&state, |c, now| {
        repo::record_event(c, id, kind, position, now)
    })
}

/// Saves the second the video is at every so often, in case the app closes.
#[tauri::command(async)]
pub fn learn_touch_video(
    state: State<'_, AppState>,
    id: i64,
    position: u32,
) -> Result<(), AppError> {
    timed(&state, |c, now| repo::touch(c, id, position, now))
}

#[tauri::command(async)]
pub fn learn_set_video_pauses(
    state: State<'_, AppState>,
    id: i64,
    interval_minutes: Option<u32>,
    activity_keys: Option<Vec<String>>,
    position: u32,
) -> Result<Session, AppError> {
    timed(&state, |c, now| {
        repo::set_pause_mode(c, id, interval_minutes, activity_keys, position, now)
    })
}

/// What to do in the pause that is due at `position`, if there is one.
#[tauri::command(async)]
pub fn learn_get_video_pause(
    state: State<'_, AppState>,
    id: i64,
    position: u32,
) -> Result<Option<Prompt>, AppError> {
    state.learn(|c| repo::next_prompt(c, id, position))
}

#[tauri::command(async)]
pub fn learn_resolve_video_pause(
    state: State<'_, AppState>,
    id: i64,
    position: u32,
    action: PromptAction,
) -> Result<Session, AppError> {
    timed(&state, |c, now| {
        repo::resolve_prompt(c, id, position, action, now)
    })
}

#[tauri::command(async)]
pub fn learn_add_video_note(
    state: State<'_, AppState>,
    id: i64,
    input: NoteInput,
) -> Result<Session, AppError> {
    timed(&state, |c, now| repo::add_note(c, id, &input, now))
}

#[tauri::command(async)]
pub fn learn_set_video_note_archived(
    state: State<'_, AppState>,
    note_id: i64,
    archived: bool,
) -> Result<Session, AppError> {
    timed(&state, |c, now| {
        repo::set_note_archived(c, note_id, archived, now)
    })
}

/// Saves what was remembered in a pause and only then returns the notes of that part.
#[tauri::command(async)]
pub fn learn_record_video_activity(
    state: State<'_, AppState>,
    input: ActivityInput,
) -> Result<ActivityResult, AppError> {
    state.learn(|c| repo::record_activity(c, &input))
}

#[tauri::command(async)]
pub fn learn_save_video_check(
    state: State<'_, AppState>,
    activity_id: i64,
    check: SelfCheck,
) -> Result<Activity, AppError> {
    state.learn(|c| repo::save_self_check(c, activity_id, &check))
}

#[tauri::command(async)]
pub fn learn_set_video_prediction(
    state: State<'_, AppState>,
    activity_id: i64,
    outcome: Outcome,
) -> Result<Activity, AppError> {
    state.learn(|c| repo::set_prediction_outcome(c, activity_id, outcome))
}

#[tauri::command(async)]
pub fn learn_finish_video(
    state: State<'_, AppState>,
    id: i64,
    reflection: String,
    position: Option<u32>,
) -> Result<Consolidation, AppError> {
    timed(&state, |c, now| {
        repo::finish_session(c, id, &reflection, position, now)?;
        close::get_consolidation(c, id, now)
    })
}

/// What is left of a finished video: ideas, questions, doubts, proposals and the next time.
#[tauri::command(async)]
pub fn learn_get_video_close(
    state: State<'_, AppState>,
    id: i64,
) -> Result<Consolidation, AppError> {
    timed(&state, |c, now| close::get_consolidation(c, id, now))
}

#[tauri::command(async)]
pub fn learn_confirm_video_ideas(
    state: State<'_, AppState>,
    id: i64,
    ideas: Vec<String>,
) -> Result<Consolidation, AppError> {
    timed(&state, |c, now| close::confirm_concepts(c, id, &ideas, now))
}

#[tauri::command(async)]
pub fn learn_propose_video_cards(
    state: State<'_, AppState>,
    id: i64,
) -> Result<Consolidation, AppError> {
    timed(&state, |c, now| close::generate_candidates(c, id, now))
}

#[tauri::command(async)]
pub fn learn_verify_video_note(state: State<'_, AppState>, note_id: i64) -> Result<(), AppError> {
    state.learn(|c| close::verify_note(c, note_id).map(|_| ()))
}

#[tauri::command(async)]
pub fn learn_schedule_video_follow_up(
    state: State<'_, AppState>,
    input: ScheduleInput,
) -> Result<Consolidation, AppError> {
    timed(&state, |c, now| close::schedule_follow_up(c, &input, now))
}

#[tauri::command(async)]
pub fn learn_get_video_follow_up(
    state: State<'_, AppState>,
    id: i64,
) -> Result<FollowUpQuestions, AppError> {
    timed(&state, |c, now| close::get_follow_up(c, id, now))
}

/// Saves what was remembered and only then returns the notes. No card changes.
#[tauri::command(async)]
pub fn learn_complete_video_follow_up(
    state: State<'_, AppState>,
    id: i64,
    answers: Vec<Answer>,
) -> Result<FollowUpResult, AppError> {
    timed(&state, |c, now| {
        close::complete_follow_up(c, id, &answers, now)
    })
}

/// The type a file is announced with, among the ones that can be chosen.
fn mime_of(path: &str) -> Option<&'static str> {
    let (_, extension) = path.rsplit_once('.')?;
    Some(match extension.to_ascii_lowercase().as_str() {
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        _ => return None,
    })
}

impl AppState {
    pub fn learn_video_address(
        &self,
        source_id: i64,
        start_seconds: u32,
    ) -> Result<VideoAddress, AppError> {
        let player = self.learn(|c| video::get_player(c, source_id))?;
        let start = start_seconds.min(MAX_START);
        if player.video.location == VideoLocation::Local {
            if player.video.file_exists != Some(true) {
                return Err(invalid(format!(
                    "No se encuentra «{}». Vuelve a elegirlo.",
                    player.video.file_name.unwrap_or_default()
                )));
            }
            let token = self.media_token.as_deref().ok_or_else(AppError::internal)?;
            return Ok(VideoAddress::File {
                url: format!("{MEDIA_SCHEME}://localhost/{token}/video/{source_id}#t={start}"),
            });
        }
        let id = player
            .youtube_id
            .ok_or_else(|| invalid("Este vídeo solo se puede ver en el navegador."))?;
        Ok(VideoAddress::Youtube {
            url: self.own_player_url(&id, start)?,
        })
    }

    /// A chunk of the file of a source. The path comes from the database in every request.
    pub(crate) fn serve_source_video(&self, id: &str, range: Option<&str>) -> MediaResponse {
        let missing = || MediaResponse::status(404);
        // Plain digits: `+1` or ` 1` also parse as a number.
        let digits = !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit());
        let Some(id) = id.parse::<i64>().ok().filter(|_| digits) else {
            return missing();
        };
        let Ok(path) = self.learn(|c| video::local_video_path(c, id)) else {
            return missing();
        };
        let (Some(mime), Ok(mut file)) = (mime_of(&path), File::open(&path)) else {
            return missing();
        };
        match file.metadata() {
            Ok(m) if m.is_file() => ranged(mime, m.len(), range, |start, count| {
                read_chunk(&mut file, start, count)
            }),
            _ => missing(),
        }
    }
}

#[cfg(test)]
mod tests {
    use body_os_domain::preferences::AppPreferences;
    use serde_json::{json, Value};

    use super::super::sources::tests::{source, video_at};
    use super::super::testing::ready;
    use super::*;

    fn web(s: &AppState, url: &str) -> i64 {
        let input = source("video", "Charla", url, video_at(json!({"at": "web"})));
        s.learn_save_source(&input).unwrap().detail.source.id
    }

    const TALK: &str = "https://youtu.be/AAAAAAAAAAA?t=3";

    #[test]
    fn a_file_is_served_only_from_its_source_and_with_the_key() {
        let s = ready();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("clase.webm");
        std::fs::write(&file, b"0123456789").unwrap();
        let choice = s.learn_choose_video(&file).unwrap().choice;
        let input = source(
            "video",
            "Clase",
            "",
            video_at(json!({"at": "chosen", "choice": choice})),
        );
        let id = s.learn_save_source(&input).unwrap().detail.source.id;
        let VideoAddress::File { url } = s.learn_video_address(id, 12).unwrap() else {
            panic!("no es un archivo");
        };
        let path = url
            .strip_prefix("bodyos-media://localhost")
            .and_then(|p| p.strip_suffix("#t=12"))
            .unwrap();
        let r = s.serve_media("GET", path, Some("bytes=2-4"));
        assert_eq!((r.status, r.body.as_slice()), (206, b"234".as_slice()));
        let mime = r.headers.iter().find(|(n, _)| *n == "Content-Type");
        assert_eq!(mime.unwrap().1, "video/webm");

        let other = web(&s, TALK);
        let key = s.media_token.clone().unwrap();
        for bad in [
            format!("/video/{id}"),
            format!("/{}/video/{id}", "0".repeat(32)),
            format!("/{key}/video/{other}"),
            format!("/{key}/video/{}", id + 99),
            format!("/{key}/video/+{id}"),
            format!("/{key}/video/{id}/../{id}"),
            format!("/{key}/video/"),
        ] {
            assert_eq!(s.serve_media("GET", &bad, None).status, 404, "{bad}");
        }
        assert_eq!(s.serve_media("POST", path, None).status, 405);

        std::fs::remove_file(&file).unwrap();
        assert_eq!(s.serve_media("GET", path, None).status, 404);
        let e = s.learn_video_address(id, 0).unwrap_err();
        assert!(e.message.contains("clase.webm"), "{}", e.message);
        assert!(!e.message.contains(dir.path().to_str().unwrap()));
        // A folder with the name of the video is not a video.
        std::fs::create_dir(&file).unwrap();
        assert_eq!(s.serve_media("GET", path, None).status, 404);
    }

    #[test]
    fn a_youtube_video_plays_in_the_local_page_while_videos_are_on() {
        let s = ready();
        let id = web(&s, TALK);
        let VideoAddress::Youtube { url } = s.learn_video_address(id, 750).unwrap() else {
            panic!("no es de YouTube");
        };
        assert!(url.starts_with("http://localhost:"));
        assert!(url.ends_with("/AAAAAAAAAAA?start=750"));
        let elsewhere = web(&s, "https://vimeo.com/123");
        assert!(s.learn_video_address(elsewhere, 0).is_err());
        s.save_app_preferences(
            AppPreferences {
                online_videos: false,
            },
            "2026-12-23T10:00:00Z",
        )
        .unwrap();
        let e = s.learn_video_address(id, 0).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("online_videos"));
    }

    fn start(s: &AppState, source_id: i64, every: Option<u32>) -> Session {
        let keys = if every.is_some() {
            json!(["pause_recall"])
        } else {
            json!([])
        };
        let input: StartInput = serde_json::from_value(json!({
            "sourceId": source_id, "domainId": "history", "objective": "",
            "pauseIntervalMinutes": every, "activityKeys": keys
        }))
        .unwrap();
        timed(s, |c, now| repo::start_session(c, &input, now)).unwrap()
    }

    fn note(s: &AppState, id: i64, kind: &str, at: &str, body: &str) -> Session {
        let input = serde_json::from_value(json!({"kind": kind, "at": at, "body": body})).unwrap();
        timed(s, |c, now| repo::add_note(c, id, &input, now)).unwrap()
    }

    fn reviews(s: &AppState) -> i64 {
        s.learn(|c| Ok(c.query_row("SELECT count(*) FROM review_log", [], |r| r.get(0))?))
            .unwrap()
    }

    #[test]
    fn a_pause_shows_the_notes_after_the_answer() {
        let s = ready();
        let id = start(&s, web(&s, TALK), Some(10)).id;
        note(&s, id, "note", "5:00", "La reforma agraria");
        let due = |at| s.learn(|c| repo::next_prompt(c, id, at)).unwrap();
        assert!(due(599).is_none());
        let pause = due(600).unwrap();
        assert!(pause.activity.retrieval_first);
        let sent = serde_json::to_string(&pause).unwrap();
        assert!(!sent.contains("agraria"), "la pausa no enseña las notas");
        let mut response = serde_json::Map::new();
        for f in &pause.activity.fields {
            response.insert(f.key.clone(), json!("Repartieron tierras"));
        }
        let done = s
            .learn(|c| {
                repo::record_activity(
                    c,
                    &serde_json::from_value(json!({
                        "sessionId": id, "typeKey": pause.activity.key, "seconds": 600,
                        "windowStart": pause.window_start, "response": Value::Object(response),
                        "fromPrompt": true
                    }))
                    .unwrap(),
                )
            })
            .unwrap();
        assert_eq!(done.reveal.unwrap().notes[0].body, "La reforma agraria");
        assert!(due(601).is_none());
    }

    #[test]
    fn a_video_left_halfway_goes_on_and_ends_with_its_ideas() {
        let s = ready();
        let video = web(&s, TALK);
        let id = start(&s, video, None).id;
        note(&s, id, "question", "1:00", "¿Por qué cayó?");
        note(&s, id, "concept", "2:00", "Crisis de deuda");
        timed(&s, |c, now| repo::touch(c, id, 321, now)).unwrap();
        let open = timed(&s, repo::get_open_session).unwrap().unwrap();
        assert_eq!((open.id, open.position_seconds), (id, 321));
        assert_eq!(open.notes.len(), 2);

        let ideas = ["Crisis de deuda".to_string(), "Reformas".to_string()];
        let closed = timed(&s, |c, now| {
            repo::finish_session(c, id, "Me ha gustado", Some(400), now)?;
            close::confirm_concepts(c, id, &ideas, now)?;
            close::confirm_concepts(c, id, &ideas, now)
        })
        .unwrap();
        assert_eq!(closed.main_concepts, ideas);
        assert_eq!(reviews(&s), 0, "ver no cuenta como recordar");
    }

    #[test]
    fn coming_back_asks_first_and_scores_no_card() {
        let s = ready();
        let id = start(&s, web(&s, TALK), None).id;
        let q = note(&s, id, "question", "1:00", "¿Por qué cayó?").notes[0].id;
        let (days, today) = (
            ScheduleInput {
                session_id: id,
                in_days: Some(3),
                date: None,
            },
            "INSERT INTO video_follow_up (session_id, due_on) VALUES (?1, date('now', 'localtime'))",
        );
        timed(&s, |c, now| {
            repo::finish_session(c, id, "", None, now)?;
            close::schedule_follow_up(c, &days, now)
        })
        .unwrap();
        let due = || s.learn(|c| close::list_due_follow_ups(c)).unwrap();
        assert!(due().is_empty(), "hoy no toca");
        s.learn(|c| Ok(c.execute(today, [id])?)).unwrap();
        let next = due()[0].id;
        let done = timed(&s, |c, now| {
            let asked = close::get_follow_up(c, next, now)?;
            assert_eq!(asked.questions[0].id, q);
            let answer = Answer {
                note_id: q,
                answer: "Por la deuda".into(),
            };
            close::complete_follow_up(c, next, &[answer], now)
        })
        .unwrap();
        assert!(!done.notes.is_empty());
        assert!(due().is_empty());
        assert_eq!(reviews(&s), 0);
    }
}
