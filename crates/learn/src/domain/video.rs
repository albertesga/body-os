//! Pure rules for video sources and the video player: YouTube ids and embed URLs, local video
//! paths, chapters and the viewing-clock position. No I/O.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::source::{format_timestamp, host_and_path, parse_timestamp, validate_web_url};
use crate::error::Issue;

/// Extensions accepted for a local video (compared in lowercase).
pub const LOCAL_VIDEO_EXTENSIONS: [&str; 4] = ["mp4", "m4v", "mov", "webm"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum VideoKind {
    Youtube,
    Documentary,
    Lecture,
    Talk,
    Interview,
    Other,
}

impl VideoKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Youtube => "youtube",
            Self::Documentary => "documentary",
            Self::Lecture => "lecture",
            Self::Talk => "talk",
            Self::Interview => "interview",
            Self::Other => "other",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "youtube" => Self::Youtube,
            "documentary" => Self::Documentary,
            "lecture" => Self::Lecture,
            "talk" => Self::Talk,
            "interview" => Self::Interview,
            "other" => Self::Other,
            _ => return None,
        })
    }
    /// `knowledge_source.media_kind` has no "interview"; it is stored as "other" there.
    pub fn media_kind_column(self) -> &'static str {
        match self {
            Self::Interview => "other",
            k => k.as_str(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum VideoLocation {
    Web,
    Local,
}

impl VideoLocation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Local => "local",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "web" => Some(Self::Web),
            "local" => Some(Self::Local),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum MarkerKind {
    Mark,
    Chapter,
}

impl MarkerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mark => "mark",
            Self::Chapter => "chapter",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "mark" => Some(Self::Mark),
            "chapter" => Some(Self::Chapter),
            _ => None,
        }
    }
}

/// Video-specific data of a source. `url` (web) lives in the LearningSource; `local_path` here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoSourceInput {
    pub video_kind: VideoKind,
    pub location: VideoLocation,
    #[serde(default)]
    pub local_path: String,
    /// `h:mm:ss`, `mm:ss` or seconds; empty = unknown.
    #[serde(default)]
    pub duration: String,
    #[serde(default)]
    pub language: String,
}

/// Position of a chapter marker, for `chapter_at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub id: i64,
    pub seconds: u32,
    pub title: String,
}

/// YouTube video id from the supported URL forms; `None` for anything else (never guessed).
pub fn youtube_id(url: &str) -> Option<String> {
    if !validate_web_url(url) {
        return None;
    }
    let (host, path) = host_and_path(url)?;
    let candidate = match host.as_str() {
        "youtube.com" | "youtube-nocookie.com" => {
            if let Some(rest) = path.strip_prefix("/watch") {
                let query = rest.trim_start_matches('/').strip_prefix('?')?;
                let query = query.split('#').next().unwrap_or("");
                query
                    .split('&')
                    .find_map(|kv| kv.strip_prefix("v="))?
                    .to_string()
            } else {
                let rest = ["/shorts/", "/live/", "/embed/"]
                    .iter()
                    .find_map(|p| path.strip_prefix(p))?;
                rest.split(['/', '?', '#']).next()?.to_string()
            }
        }
        "youtu.be" => path
            .strip_prefix('/')?
            .split(['/', '?', '#'])
            .next()?
            .to_string(),
        _ => return None,
    };
    let valid = candidate.len() == 11
        && candidate
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    valid.then_some(candidate)
}

/// Privacy-enhanced official embed URL starting at `start_seconds`.
pub fn embed_url(id: &str, start_seconds: u32) -> String {
    format!("https://www.youtube-nocookie.com/embed/{id}?start={start_seconds}&rel=0")
}

/// The chapter in force at `seconds`: the last one starting at or before it.
pub fn chapter_at(chapters: &[Chapter], seconds: u32) -> Option<&Chapter> {
    chapters
        .iter()
        .filter(|c| c.seconds <= seconds)
        .max_by_key(|c| (c.seconds, c.id))
}

fn extension(path: &str) -> Option<String> {
    let name = path.rsplit(['/', '\\']).next()?;
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty()).then(|| ext.to_ascii_lowercase())
}

/// A local video path must be absolute, of this computer, and have a supported video extension.
pub fn validate_local_video_path(path: &str) -> Result<(), String> {
    let p = path.trim();
    if p.is_empty() || p.chars().any(char::is_control) {
        return Err("Elige un archivo de vídeo".into());
    }
    // Two slashes are another computer on Windows, which sends it the user's credentials.
    if p.starts_with(['/', '\\']) && p[1..].starts_with(['/', '\\']) {
        return Err("Elige un archivo de este ordenador".into());
    }
    let absolute = p.starts_with('/')
        || matches!(p.as_bytes(), [d, b':', b'/' | b'\\', ..] if d.is_ascii_alphabetic());
    if !absolute {
        return Err("La ruta del vídeo debe ser absoluta".into());
    }
    match extension(p) {
        Some(e) if LOCAL_VIDEO_EXTENSIONS.contains(&e.as_str()) => Ok(()),
        _ => Err(format!(
            "Formato no admitido; usa {}",
            LOCAL_VIDEO_EXTENSIONS
                .iter()
                .map(|e| format!(".{e}"))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// Validates the video data and returns the duration in seconds (if any). `web_url` is the
/// LearningSource URL.
pub fn validate_video_source(
    v: &VideoSourceInput,
    web_url: &str,
) -> Result<Option<u32>, Vec<Issue>> {
    let mut issues = vec![];
    match v.location {
        VideoLocation::Web => {
            if web_url.trim().is_empty() {
                issues.push(Issue::new("url", "Indica el enlace del vídeo"));
            } else if !validate_web_url(web_url.trim()) {
                issues.push(Issue::new(
                    "url",
                    "Solo se admiten enlaces web (http o https)",
                ));
            }
            if !v.local_path.trim().is_empty() {
                issues.push(Issue::new(
                    "localPath",
                    "Un vídeo web no puede tener archivo local",
                ));
            }
        }
        VideoLocation::Local => {
            if !web_url.trim().is_empty() {
                issues.push(Issue::new(
                    "url",
                    "Un vídeo local no lleva enlace web; usa solo el archivo",
                ));
            }
            if let Err(m) = validate_local_video_path(&v.local_path) {
                issues.push(Issue::new("localPath", m));
            }
        }
    }
    let duration = if v.duration.trim().is_empty() {
        None
    } else {
        match parse_timestamp(&v.duration).filter(|&d| d > 0) {
            Some(d) => Some(d),
            None => {
                issues.push(Issue::new(
                    "duration",
                    "Duración no válida (usa h:mm:ss, mm:ss o segundos)",
                ));
                None
            }
        }
    };
    let lang = v.language.trim();
    if lang.len() > 20 || !lang.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-') {
        issues.push(Issue::new(
            "language",
            "Idioma no válido (por ejemplo, es o en-GB)",
        ));
    }
    if issues.is_empty() {
        Ok(duration)
    } else {
        Err(issues)
    }
}

/// Current position of the viewing clock: the anchor plus the time elapsed while running.
pub fn clock_position(anchor_seconds: u32, elapsed_running_seconds: u32) -> u32 {
    anchor_seconds.saturating_add(elapsed_running_seconds)
}

pub fn display_duration(seconds: u32) -> String {
    format_timestamp(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_ids_from_supported_forms() {
        let id = "abc123DEF45";
        for url in [
            "https://www.youtube.com/watch?v=abc123DEF45",
            "https://youtube.com/watch?feature=x&v=abc123DEF45&t=3s",
            "https://m.youtube.com/watch?v=abc123DEF45",
            "https://youtu.be/abc123DEF45?t=10",
            "https://www.youtube.com/shorts/abc123DEF45",
            "https://www.youtube.com/live/abc123DEF45?feature=share",
            "https://www.youtube.com/embed/abc123DEF45",
            "https://www.youtube-nocookie.com/embed/abc123DEF45",
        ] {
            assert_eq!(youtube_id(url).as_deref(), Some(id), "{url}");
        }
    }

    #[test]
    fn youtube_id_never_guessed() {
        for url in [
            "https://vimeo.com/123456789",
            "https://www.youtube.com/",
            "https://www.youtube.com/watch?v=short",
            "https://www.youtube.com/watch?v=abc123DEF45/../x",
            "https://notyoutube.com/watch?v=abc123DEF45",
            "https://evil.com/?u=youtube.com/watch?v=abc123DEF45",
            "file:///youtube.com/watch?v=abc123DEF45",
            "https://youtu.be/",
        ] {
            assert_eq!(youtube_id(url), None, "{url}");
        }
    }

    #[test]
    fn embed_url_is_the_official_nocookie_player() {
        assert_eq!(
            embed_url("abc123DEF45", 750),
            "https://www.youtube-nocookie.com/embed/abc123DEF45?start=750&rel=0"
        );
    }

    fn ch(id: i64, s: u32, t: &str) -> Chapter {
        Chapter {
            id,
            seconds: s,
            title: t.into(),
        }
    }

    #[test]
    fn current_chapter_is_the_last_one_started() {
        let cs = [
            ch(1, 0, "Intro"),
            ch(2, 240, "Causas"),
            ch(3, 660, "Consecuencias"),
        ];
        assert_eq!(
            chapter_at(&cs, 390).map(|c| c.title.as_str()),
            Some("Causas")
        );
        assert_eq!(chapter_at(&cs, 240).map(|c| c.id), Some(2));
        assert_eq!(chapter_at(&cs, 99_999).map(|c| c.id), Some(3));
    }

    #[test]
    fn no_chapter_before_the_first() {
        let cs = [ch(1, 120, "Intro")];
        assert_eq!(chapter_at(&cs, 60), None);
        assert_eq!(chapter_at(&[], 60), None);
    }

    #[test]
    fn local_path_rules() {
        assert!(validate_local_video_path("/Users/t/Clases/retorica.mp4").is_ok());
        assert!(validate_local_video_path("/a/b.MOV").is_ok());
        assert!(validate_local_video_path("C:\\v\\x.webm").is_ok());
        for shared in [
            "\\\\server\\v\\x.mp4",
            "//server/v/x.mp4",
            "\\/server/x.mp4",
        ] {
            assert!(validate_local_video_path(shared).is_err(), "{shared}");
        }
        let e = validate_local_video_path("/Users/t/doc.pdf").unwrap_err();
        assert!(e.contains(".mp4"));
        assert!(validate_local_video_path("relativo/x.mp4").is_err());
        assert!(validate_local_video_path("C:x.mp4").is_err());
        assert!(validate_local_video_path("").is_err());
        assert!(validate_local_video_path("/a/.mp4").is_err());
        assert!(validate_local_video_path("/a/b\u{0}.mp4").is_err());
    }

    fn v(location: VideoLocation, path: &str, dur: &str) -> VideoSourceInput {
        VideoSourceInput {
            video_kind: VideoKind::Interview,
            location,
            local_path: path.into(),
            duration: dur.into(),
            language: "es".into(),
        }
    }

    #[test]
    fn web_video_needs_a_web_url() {
        let ok = v(VideoLocation::Web, "", "1:05:00");
        assert_eq!(
            validate_video_source(&ok, "https://example.org/v"),
            Ok(Some(3900))
        );
        assert!(validate_video_source(&ok, "").is_err());
        assert!(validate_video_source(&ok, "file:///etc/passwd").is_err());
        assert!(
            validate_video_source(&v(VideoLocation::Web, "/a/b.mp4", ""), "https://e.org").is_err()
        );
    }

    #[test]
    fn local_video_has_path_and_no_url() {
        let ok = v(VideoLocation::Local, "/Users/t/retorica.mp4", "");
        assert_eq!(validate_video_source(&ok, ""), Ok(None));
        assert!(validate_video_source(&ok, "https://e.org").is_err());
        assert!(
            validate_video_source(&v(VideoLocation::Local, "/Users/t/doc.pdf", ""), "").is_err()
        );
    }

    #[test]
    fn duration_and_language_validation() {
        assert!(
            validate_video_source(&v(VideoLocation::Web, "", "12:75"), "https://e.org").is_err()
        );
        assert!(validate_video_source(&v(VideoLocation::Web, "", "0"), "https://e.org").is_err());
        let mut x = v(VideoLocation::Web, "", "");
        x.language = "es 1".into();
        assert!(validate_video_source(&x, "https://e.org").is_err());
        x.language = String::new();
        assert!(validate_video_source(&x, "https://e.org").is_ok());
    }

    #[test]
    fn interview_is_stored_as_other_in_the_source_column() {
        assert_eq!(VideoKind::Interview.media_kind_column(), "other");
        assert_eq!(VideoKind::Documentary.media_kind_column(), "documentary");
    }

    #[test]
    fn viewing_clock_adds_elapsed_time() {
        assert_eq!(clock_position(180, 30), 210);
    }
}
