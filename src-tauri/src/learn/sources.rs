//! Sources: books, articles, videos and podcasts with their quotes, marks and transcripts, and
//! the cards that come from them.

use std::path::Path;

use body_os_learn::db::extraction::{self, Candidate, ManualCandidateInput};
use body_os_learn::db::sources::{
    self as repo, LinkInput, SourceDetail, SourceFilter, SourcePart, SourceSummary,
};
use body_os_learn::db::transcripts::{self, Transcript, TranscriptInput};
use body_os_learn::db::video::{self, VideoPlayer};
use body_os_learn::db::video_consolidation::{self, HistoryRow};
use body_os_learn::domain::knowledge::SourceKind;
use body_os_learn::domain::source::{
    AttachmentInput, AttachmentOrigin, ExcerptInput, LearningSourceInput,
};
use body_os_learn::domain::transcript::MAX_TRANSCRIPT_BYTES;
use body_os_learn::domain::video::{
    MarkerKind, VideoKind, VideoLocation, VideoSourceInput, LOCAL_VIDEO_EXTENSIONS,
};
use body_os_learn::error::AppResult as EngineResult;
use body_os_learn::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};
use ts_rs::TS;

use super::files::{ask_open, chosen, name_of, read_text, ChosenFile};
use crate::commands::AppState;
use crate::error::AppError;
use crate::tutorials::{open_in_browser, videos_off};

/// Everything a source has.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SourceSheet {
    pub detail: SourceDetail,
    /// Only for videos.
    pub player: Option<VideoPlayer>,
    pub transcripts: Vec<Transcript>,
    /// Cards that could come from it. None exists until the user looks at it and saves it.
    pub proposals: Vec<Candidate>,
    /// Times it was watched, newest first.
    pub sessions: Vec<HistoryRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "at", rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum VideoPlace {
    /// At the address of the source.
    Web,
    /// The file it already had.
    SameFile,
    /// The file just chosen in the dialog.
    Chosen { choice: u32 },
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct VideoDetails {
    pub kind: VideoKind,
    pub place: VideoPlace,
    /// `h:mm:ss`, `mm:ss` or minutes; empty when it is not known.
    pub duration: String,
    pub language: String,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SaveSourceInput {
    /// `null` creates a source.
    pub id: Option<i64>,
    pub content: LearningSourceInput,
    /// Only for videos.
    pub video: Option<VideoDetails>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct MarkInput {
    pub source_id: i64,
    pub kind: MarkerKind,
    /// `h:mm:ss`, `mm:ss` or seconds.
    pub at: String,
    pub label: String,
    pub notes: String,
}

pub(super) fn sheet(c: &mut Connection, id: i64) -> EngineResult<SourceSheet> {
    let detail = repo::get_detail(c, id)?;
    let is_video = detail.source.input.base.kind == SourceKind::Video;
    Ok(SourceSheet {
        player: is_video.then(|| video::get_player(c, id)).transpose()?,
        transcripts: if is_video {
            transcripts::get_transcripts(c, id)?
        } else {
            Vec::new()
        },
        proposals: extraction::list_candidates(c, id)?,
        sessions: video_consolidation::list_sessions(c, Some(id))?,
        detail,
    })
}

#[tauri::command(async)]
pub fn learn_list_sources(
    state: State<'_, AppState>,
    filter: SourceFilter,
) -> Result<Vec<SourceSummary>, AppError> {
    state.learn(|c| repo::list_sources(c, &filter))
}

#[tauri::command(async)]
pub fn learn_get_source(state: State<'_, AppState>, id: i64) -> Result<SourceSheet, AppError> {
    state.learn(|c| sheet(c, id))
}

#[tauri::command(async)]
pub fn learn_save_source(
    state: State<'_, AppState>,
    input: SaveSourceInput,
) -> Result<SourceSheet, AppError> {
    state.learn_save_source(&input)
}

#[tauri::command(async)]
pub fn learn_set_source_archived(
    state: State<'_, AppState>,
    id: i64,
    archived: bool,
) -> Result<SourceSheet, AppError> {
    state.learn(|c| {
        repo::set_archived(c, id, archived)?;
        sheet(c, id)
    })
}

#[tauri::command(async)]
pub fn learn_add_source_quote(
    state: State<'_, AppState>,
    source_id: i64,
    input: ExcerptInput,
) -> Result<SourceSheet, AppError> {
    state.learn(|c| {
        repo::add_excerpt(c, source_id, &input)?;
        sheet(c, source_id)
    })
}

#[tauri::command(async)]
pub fn learn_add_source_mark(
    state: State<'_, AppState>,
    input: MarkInput,
) -> Result<SourceSheet, AppError> {
    state.learn(|c| {
        video::add_marker(
            c,
            input.source_id,
            input.kind,
            &input.at,
            &input.label,
            &input.notes,
        )?;
        sheet(c, input.source_id)
    })
}

/// Notes, an outline or another text of the user about the source.
#[tauri::command(async)]
pub fn learn_add_source_text(
    state: State<'_, AppState>,
    source_id: i64,
    input: AttachmentInput,
) -> Result<SourceSheet, AppError> {
    state.learn(|c| {
        repo::add_attachment(c, source_id, &input)?;
        sheet(c, source_id)
    })
}

#[tauri::command(async)]
pub fn learn_set_source_part_archived(
    state: State<'_, AppState>,
    part: SourcePart,
    id: i64,
    archived: bool,
) -> Result<SourceSheet, AppError> {
    state.learn(|c| {
        let source = repo::set_part_archived(c, part, id, archived)?.source.id;
        sheet(c, source)
    })
}

/// A transcript the user pasted.
#[tauri::command(async)]
pub fn learn_add_transcript(
    state: State<'_, AppState>,
    source_id: i64,
    input: TranscriptInput,
) -> Result<SourceSheet, AppError> {
    state.learn(|c| {
        transcripts::add_transcript(c, source_id, &input)?;
        sheet(c, source_id)
    })
}

/// A transcript of a file the user chooses. `null` when they cancel.
#[tauri::command]
pub async fn learn_pick_transcript(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    source_id: i64,
    origin: AttachmentOrigin,
) -> Result<Option<SourceSheet>, AppError> {
    let picked = ask_open(
        &window,
        "Elegir transcripción",
        "Transcripción (SRT, VTT o texto)",
        &["srt", "vtt", "txt"],
    )?;
    let Some(path) = picked else {
        return Ok(None);
    };
    off_main(app, move |state| {
        state
            .learn_transcript_file(source_id, origin, &path)
            .map(Some)
    })
    .await
}

/// Turns pieces of a transcript into a quote with its minutes and proposes a card with it.
#[tauri::command(async)]
pub fn learn_quote_transcript(
    state: State<'_, AppState>,
    source_id: i64,
    attachment_id: i64,
    ordinals: Vec<i64>,
) -> Result<SourceSheet, AppError> {
    state.learn(|c| {
        transcripts::create_excerpt_from_segments(c, attachment_id, &ordinals)?;
        sheet(c, source_id)
    })
}

/// Proposes cards with the ideas, quotes and marks of the source. The ones already seen stay.
#[tauri::command(async)]
pub fn learn_propose_cards(
    state: State<'_, AppState>,
    source_id: i64,
) -> Result<SourceSheet, AppError> {
    state.learn(|c| {
        extraction::generate(c, source_id)?;
        sheet(c, source_id)
    })
}

#[tauri::command(async)]
pub fn learn_add_proposal(
    state: State<'_, AppState>,
    input: ManualCandidateInput,
) -> Result<SourceSheet, AppError> {
    state.learn(|c| {
        extraction::add_manual(c, &input)?;
        sheet(c, input.source_id)
    })
}

#[tauri::command(async)]
pub fn learn_set_proposal_rejected(
    state: State<'_, AppState>,
    id: i64,
    rejected: bool,
) -> Result<Candidate, AppError> {
    state.learn(|c| extraction::set_rejected(c, id, rejected))
}

/// Adds the source to a card that already exists.
#[tauri::command(async)]
pub fn learn_link_source(
    state: State<'_, AppState>,
    input: LinkInput,
) -> Result<SourceSheet, AppError> {
    state.learn(|c| {
        repo::link_to_item(c, &input)?;
        sheet(c, input.source_id)
    })
}

/// Opens the link of a source in the browser. Returns what to do when the site cannot start at
/// the minute of the mark.
#[tauri::command(async)]
pub fn learn_open_source(
    state: State<'_, AppState>,
    id: i64,
    mark_id: Option<i64>,
) -> Result<Option<String>, AppError> {
    let (url, hint) = state.learn_source_link(id, mark_id)?;
    open_in_browser(&url)?;
    Ok(hint)
}

/// The dialog to choose a video of this computer. The file is neither copied nor read.
#[tauri::command]
pub async fn learn_pick_video(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<ChosenFile>, AppError> {
    let picked = ask_open(
        &window,
        "Elegir vídeo",
        "Vídeo (MP4, M4V, MOV o WebM)",
        &LOCAL_VIDEO_EXTENSIONS,
    )?;
    picked.map(|p| state.learn_choose_video(&p)).transpose()
}

/// Runs a use case that can take a moment without stopping the window.
pub(super) async fn off_main<T: Send + 'static>(
    app: tauri::AppHandle,
    f: impl FnOnce(&AppState) -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(move || f(&app.state::<AppState>()))
        .await
        .map_err(|_| AppError::internal())?
}

impl AppState {
    pub fn learn_save_source(&self, input: &SaveSourceInput) -> Result<SourceSheet, AppError> {
        let video = match &input.video {
            Some(v) if input.content.base.kind == SourceKind::Video => {
                Some(self.learn_video_input(input.id, v)?)
            }
            _ => None,
        };
        self.learn(|c| {
            let id = match (input.id, &video) {
                (Some(id), Some(v)) => {
                    video::update_video_source(c, id, &input.content, v)?
                        .source
                        .id
                }
                (None, Some(v)) => video::create_video_source(c, &input.content, v)?.source.id,
                (Some(id), None) => repo::update_source(c, id, &input.content)?.source.id,
                (None, None) => repo::create_source(c, &input.content)?.source.id,
            };
            sheet(c, id)
        })
    }

    fn learn_video_input(
        &self,
        id: Option<i64>,
        v: &VideoDetails,
    ) -> Result<VideoSourceInput, AppError> {
        let path = match (&v.place, id) {
            (VideoPlace::Web, _) => None,
            (VideoPlace::Chosen { choice }, _) => {
                let store = self.learn_store()?;
                let path = chosen(&store.choices().video, *choice)?.clone();
                Some(path.to_string_lossy().into_owned())
            }
            (VideoPlace::SameFile, Some(id)) => {
                let saved = self.learn(|c| video::saved_local_path(c, id))?;
                Some(saved.ok_or_else(|| AppError::stale("Vuelve a elegir el archivo."))?)
            }
            (VideoPlace::SameFile, None) => {
                return Err(AppError::stale("Vuelve a elegir el archivo."))
            }
        };
        Ok(VideoSourceInput {
            video_kind: v.kind,
            location: if path.is_some() {
                VideoLocation::Local
            } else {
                VideoLocation::Web
            },
            local_path: path.unwrap_or_default(),
            duration: v.duration.clone(),
            language: v.language.clone(),
        })
    }

    pub(super) fn learn_choose_video(&self, path: &Path) -> Result<ChosenFile, AppError> {
        // A name that is not text could not be saved nor found again.
        let text = path
            .to_str()
            .ok_or_else(|| super::files::invalid("El nombre del archivo no se puede usar."))?;
        body_os_learn::domain::video::validate_local_video_path(text)
            .map_err(super::files::invalid)?;
        let mut choices = self.learn_store()?.choices();
        let choice = choices.next();
        choices.video = Some((choice, path.to_path_buf()));
        Ok(ChosenFile {
            choice,
            name: name_of(path),
        })
    }

    fn learn_transcript_file(
        &self,
        source_id: i64,
        origin: AttachmentOrigin,
        path: &Path,
    ) -> Result<SourceSheet, AppError> {
        let body = read_text(path, MAX_TRANSCRIPT_BYTES)?;
        let input = TranscriptInput {
            title: name_of(path),
            body,
            origin,
            origin_url: String::new(),
        };
        self.learn(|c| {
            transcripts::add_transcript(c, source_id, &input)?;
            sheet(c, source_id)
        })
    }

    fn learn_source_link(
        &self,
        id: i64,
        mark_id: Option<i64>,
    ) -> Result<(String, Option<String>), AppError> {
        let (kind, target) = self.learn(|c| {
            let kind = repo::get_source(c, id)?.input.base.kind;
            Ok((kind, repo::open_target(c, id, mark_id)?))
        })?;
        if kind == SourceKind::Video && !self.app_preferences()?.online_videos {
            return Err(videos_off());
        }
        Ok((target.url, target.seek_hint))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use body_os_domain::preferences::AppPreferences;
    use serde_json::{json, Value};

    use super::super::library::{CardOrigin, SaveCardInput};
    use super::super::testing::ready;
    use super::*;
    use crate::error::AppErrorKind;

    pub(crate) fn source(kind: &str, title: &str, url: &str, video: Value) -> SaveSourceInput {
        serde_json::from_value(json!({
            "id": null,
            "content": {
                "kind": kind, "title": title, "author": "", "url": url, "publisher": "",
                "publishedOn": "", "reliabilityNotes": "", "mediaKind": "", "summary": "",
                "mainConcepts": [], "personalNotes": ""
            },
            "video": video
        }))
        .unwrap()
    }

    pub(crate) fn video_at(place: Value) -> Value {
        json!({ "kind": "talk", "place": place, "duration": "", "language": "" })
    }

    fn quote(s: &AppState, id: i64, text: &str, page: &str) -> SourceSheet {
        let q: ExcerptInput =
            serde_json::from_value(json!({"text": text, "chapter": "", "page": page, "notes": ""}))
                .unwrap();
        s.learn(|c| {
            repo::add_excerpt(c, id, &q)?;
            extraction::generate(c, id)?;
            sheet(c, id)
        })
        .unwrap()
    }

    #[test]
    fn a_reviewed_proposal_keeps_the_page_it_comes_from() {
        let s = ready();
        let mut book = source("book", "Retórica", "", Value::Null);
        book.content.main_concepts = vec!["Ethos".into(), "Pathos".into()];
        let id = s.learn_save_source(&book).unwrap().detail.source.id;
        let sheet = quote(&s, id, "Se persuade por el carácter", "40");
        assert_eq!(sheet.proposals.len(), 3);
        assert!(sheet.player.is_none());
        assert!(sheet.detail.linked_items.is_empty(), "nada sin revisar");

        let p = sheet
            .proposals
            .iter()
            .find(|p| p.excerpt_id.is_some())
            .unwrap();
        let origin = CardOrigin::Proposal { id: p.id };
        assert!(s.learn_prepare_card(origin, None, None).is_err());
        let content = s
            .learn_prepare_card(origin, Some("rhetoric"), None)
            .unwrap();
        let made = s
            .learn_save_card(&SaveCardInput {
                id: None,
                expected_version: None,
                content,
                origin: Some(origin),
            })
            .unwrap();
        let cites = &made.card.citations;
        assert_eq!((cites.len(), cites[0].page.as_str()), (1, "40"));
        assert_eq!(cites[0].source.title, "Retórica");

        // The rejected ones stay so, and asking again brings nothing already seen.
        let other = sheet
            .proposals
            .iter()
            .find(|p| p.excerpt_id.is_none())
            .unwrap();
        s.learn(|c| extraction::set_rejected(c, other.id, true))
            .unwrap();
        let again = s
            .learn(|c| {
                extraction::generate(c, id)?;
                super::sheet(c, id)
            })
            .unwrap();
        assert_eq!(again.proposals.len(), 3);
        assert_eq!(again.detail.linked_items.len(), 1);
    }

    #[test]
    fn a_transcript_file_is_split_with_its_minutes() {
        let s = ready();
        let input = source(
            "video",
            "Una charla",
            "https://www.youtube.com/watch?v=AAAAAAAAAAA",
            video_at(json!({"at": "web"})),
        );
        let id = s.learn_save_source(&input).unwrap().detail.source.id;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("charla.srt");
        std::fs::write(
            &file,
            "1\n00:00:01,000 --> 00:00:04,000\nHola a todos.\n\n2\n00:01:05,000 --> 00:01:09,000\nEmpezamos.\n",
        )
        .unwrap();
        let sheet = s
            .learn_transcript_file(id, AttachmentOrigin::UserProvided, &file)
            .unwrap();
        let t = &sheet.transcripts[0];
        assert_eq!(t.title, "charla.srt");
        assert_eq!(
            t.segments
                .iter()
                .map(|x| (x.start_seconds, x.text.as_str()))
                .collect::<Vec<_>>(),
            [(Some(1), "Hola a todos."), (Some(65), "Empezamos.")]
        );
        std::fs::write(
            &file,
            "a".repeat(usize::try_from(MAX_TRANSCRIPT_BYTES).unwrap() + 1),
        )
        .unwrap();
        assert!(s
            .learn_transcript_file(id, AttachmentOrigin::UserProvided, &file)
            .is_err());
        let after = s.learn(|c| super::sheet(c, id)).unwrap();
        assert_eq!(after.transcripts.len(), 1, "no guarda nada del grande");
    }

    #[test]
    fn a_link_opens_only_if_it_is_of_the_web_and_videos_are_allowed() {
        let s = ready();
        for url in ["javascript:alert(1)", "file:///etc/passwd", "ftp://a.b/c"] {
            let e = s
                .learn_save_source(&source("article", "Malo", url, Value::Null))
                .unwrap_err();
            assert_eq!(e.kind, AppErrorKind::Validation, "{url}");
        }
        let id = |i| s.learn_save_source(&i).unwrap().detail.source.id;
        let article = id(source(
            "article",
            "Bueno",
            "https://example.com/a",
            Value::Null,
        ));
        let video = id(source(
            "video",
            "Charla",
            "https://www.youtube.com/watch?v=AAAAAAAAAAA",
            video_at(json!({"at": "web"})),
        ));
        let bare = id(source("book", "Sin enlace", "", Value::Null));
        assert_eq!(
            s.learn_source_link(article, None).unwrap().0,
            "https://example.com/a"
        );
        assert!(s.learn_source_link(video, None).is_ok());
        assert!(s.learn_source_link(bare, None).is_err());
        s.save_app_preferences(
            AppPreferences {
                online_videos: false,
            },
            "2026-12-23T10:00:00Z",
        )
        .unwrap();
        assert!(s.learn_source_link(article, None).is_ok());
        let e = s.learn_source_link(video, None).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("online_videos"));
    }

    /// The path of the file never reaches the interface, and the interface cannot name one.
    #[test]
    fn a_video_of_this_computer_is_named_by_its_choice() {
        let s = ready();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("clase.mp4");
        std::fs::write(&file, b"video").unwrap();
        assert!(s.learn_choose_video(&dir.path().join("notas.txt")).is_err());

        let first = s.learn_choose_video(&file).unwrap();
        assert_eq!(first.name, "clase.mp4");
        let chosen = |choice: u32| {
            source(
                "video",
                "Clase",
                "",
                video_at(json!({"at": "chosen", "choice": choice})),
            )
        };
        assert!(s.learn_save_source(&chosen(first.choice + 7)).is_err());
        let made = s.learn_save_source(&chosen(first.choice)).unwrap();
        let sent = serde_json::to_string(&made).unwrap();
        assert!(sent.contains("clase.mp4"));
        assert!(!sent.contains(dir.path().to_str().unwrap()), "{sent}");

        // Editing it does not need choosing the file again.
        let mut edit = chosen(0);
        edit.id = Some(made.detail.source.id);
        edit.content.base.title = "Clase 1".into();
        edit.video.as_mut().unwrap().place = VideoPlace::SameFile;
        let edited = s.learn_save_source(&edit).unwrap();
        let player = edited.player.unwrap();
        assert_eq!(player.video.file_name.as_deref(), Some("clase.mp4"));
        assert_eq!(player.video.file_exists, Some(true));
        std::fs::remove_file(&file).unwrap();
        let gone = s.learn(|c| sheet(c, made.detail.source.id)).unwrap();
        assert_eq!(gone.player.unwrap().video.file_exists, Some(false));
    }
}
