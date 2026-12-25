//! Pure rules for learning sources: timestamps, web URLs, video deep links and source validation.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::knowledge::{
    is_web_url, normalize, validate_source, Checker, SourceInput, SourceKind, SHORT_TEXT_MAX,
    TEXT_MAX, TITLE_MAX,
};
use crate::error::Issue;

/// Longest accepted timestamp (about 277 hours); guards against typos.
pub const MAX_TIMESTAMP_SECONDS: u32 = 999_999;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum MediaKind {
    #[default]
    #[serde(rename = "")]
    None,
    Youtube,
    Documentary,
    Lecture,
    Talk,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum AttachmentKind {
    Transcript,
    Notes,
    Outline,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum AttachmentOrigin {
    UserProvided,
    LawfulSource,
    OfficialApi,
}

/// Editable data of a learning source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct LearningSourceInput {
    #[serde(flatten)]
    pub base: SourceInput,
    #[serde(default)]
    pub media_kind: MediaKind,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub main_concepts: Vec<String>,
    #[serde(default)]
    pub personal_notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct ExcerptInput {
    pub text: String,
    #[serde(default)]
    pub chapter: String,
    #[serde(default)]
    pub page: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct TimestampInput {
    /// `h:mm:ss`, `mm:ss` or plain seconds.
    pub at: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct AttachmentInput {
    pub kind: AttachmentKind,
    #[serde(default)]
    pub title: String,
    pub body: String,
    pub origin: AttachmentOrigin,
    #[serde(default)]
    pub origin_url: String,
}

/// Parses `1:02:03`, `12:30` or `45` into seconds. Minutes and seconds after the first component
/// must be below 60.
pub fn parse_timestamp(s: &str) -> Option<u32> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() > 3
        || parts
            .iter()
            .any(|p| p.is_empty() || p.len() > 6 || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let nums: Vec<u32> = parts
        .iter()
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    if nums.len() > 1 && nums[1..].iter().any(|&n| n >= 60) {
        return None;
    }
    let total = nums.iter().fold(0u64, |acc, &n| acc * 60 + u64::from(n));
    u32::try_from(total)
        .ok()
        .filter(|&t| t <= MAX_TIMESTAMP_SECONDS)
}

/// `45` → `0:45`, `750` → `12:30`, `3723` → `1:02:03`.
pub fn format_timestamp(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, (seconds % 3600) / 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Only `http`/`https` URLs with a host are accepted. One with a user before the host
/// (`https://bank.com@other.example`) looks like another site.
pub fn validate_web_url(url: &str) -> bool {
    if !is_web_url(url) || url.chars().any(char::is_control) {
        return false;
    }
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or("");
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty() && !host.starts_with(':') && !host.contains('@')
}

pub(crate) fn host_and_path(url: &str) -> Option<(String, &str)> {
    let rest = url.split_once("://")?.1;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..end].to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    let host = host.strip_prefix("m.").unwrap_or(&host).to_string();
    Some((host, &rest[end..]))
}

/// True for the YouTube URL forms whose start time can be set with `t=`.
pub fn is_youtube(url: &str) -> bool {
    match host_and_path(url) {
        Some((host, path)) if host == "youtube.com" => {
            path.starts_with("/watch") || path.starts_with("/shorts/") || path.starts_with("/live/")
        }
        Some((host, path)) if host == "youtu.be" => path.len() > 1,
        _ => false,
    }
}

/// URL that opens the video at `seconds`, or `None` when the platform has no supported deep link
/// (only YouTube is supported; other platforms are not guessed).
pub fn video_url_at(url: &str, seconds: u32) -> Option<String> {
    if !validate_web_url(url) || !is_youtube(url) {
        return None;
    }
    let (base, fragment) = match url.split_once('#') {
        Some((b, f)) => (b, Some(f)),
        None => (url, None),
    };
    let (path, query) = match base.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (base, None),
    };
    let mut params: Vec<String> = query
        .map(|q| {
            q.split('&')
                .filter(|kv| !kv.is_empty() && !kv.starts_with("t=") && !kv.starts_with("start="))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    params.push(format!("t={seconds}s"));
    let mut out = format!("{path}?{}", params.join("&"));
    if let Some(f) = fragment.filter(|f| !f.starts_with("t=")) {
        out.push('#');
        out.push_str(f);
    }
    Some(out)
}

pub fn validate_learning_source(s: &LearningSourceInput) -> Vec<Issue> {
    let mut c = Checker::default();
    validate_source(&mut c, "", &s.base);
    if !s.base.url.is_empty() && !validate_web_url(s.base.url.trim()) {
        c.err("url", "Solo se admiten enlaces web (http o https)");
    }
    if s.media_kind != MediaKind::None && s.base.kind != SourceKind::Video {
        c.err("mediaKind", "El subtipo solo se aplica a vídeos");
    }
    c.text("summary", "Resumen", &s.summary, TEXT_MAX);
    c.text(
        "personalNotes",
        "Notas personales",
        &s.personal_notes,
        TEXT_MAX,
    );
    c.list("mainConcepts", "Conceptos principales", &s.main_concepts);
    let mut seen = std::collections::BTreeSet::new();
    for (i, concept) in s.main_concepts.iter().enumerate() {
        let n = normalize(concept);
        if n.is_empty() {
            c.err(format!("mainConcepts.{i}"), "Concepto vacío");
        } else if !seen.insert(n) {
            c.err(format!("mainConcepts.{i}"), "Concepto repetido");
        }
    }
    // validate_source prefixes paths with "<path>." — strip the leading dot of the empty prefix.
    c.issues
        .into_iter()
        .map(|i| Issue::new(i.path.trim_start_matches('.'), i.message))
        .collect()
}

pub fn validate_excerpt(e: &ExcerptInput) -> Vec<Issue> {
    let mut c = Checker::default();
    if e.text.trim().is_empty() {
        c.err("text", "La cita no puede estar vacía");
    }
    c.text("text", "Cita", &e.text, TEXT_MAX);
    c.text("chapter", "Capítulo", &e.chapter, TITLE_MAX);
    c.text("page", "Página", &e.page, 50);
    c.text("notes", "Notas", &e.notes, TEXT_MAX);
    c.issues
}

/// Validates a timestamp and returns its seconds.
pub fn validate_timestamp(t: &TimestampInput) -> Result<u32, Vec<Issue>> {
    let mut c = Checker::default();
    let secs = parse_timestamp(&t.at);
    if secs.is_none() {
        c.err(
            "at",
            "Marca de tiempo no válida (usa h:mm:ss, mm:ss o segundos)",
        );
    }
    c.text("label", "Etiqueta", &t.label, SHORT_TEXT_MAX);
    c.text("notes", "Notas", &t.notes, TEXT_MAX);
    match secs {
        Some(s) if c.issues.is_empty() => Ok(s),
        _ => Err(c.issues),
    }
}

pub fn validate_attachment(a: &AttachmentInput) -> Vec<Issue> {
    let mut c = Checker::default();
    if a.body.trim().is_empty() {
        c.err("body", "El adjunto no puede estar vacío");
    }
    c.text("title", "Título", &a.title, TITLE_MAX);
    c.text("body", "Texto", &a.body, 2_000_000);
    let url = a.origin_url.trim();
    if a.origin == AttachmentOrigin::LawfulSource && url.is_empty() {
        c.err("originUrl", "Indica la URL de la fuente lícita");
    }
    if !url.is_empty() && !validate_web_url(url) {
        c.err("originUrl", "Solo se admiten enlaces web (http o https)");
    }
    c.issues
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(kind: SourceKind, url: &str) -> LearningSourceInput {
        LearningSourceInput {
            base: SourceInput {
                kind,
                title: "SPQR".into(),
                author: "Mary Beard".into(),
                url: url.into(),
                publisher: String::new(),
                published_on: String::new(),
                reliability_notes: String::new(),
            },
            media_kind: MediaKind::None,
            summary: String::new(),
            main_concepts: vec![],
            personal_notes: String::new(),
        }
    }

    #[test]
    fn parses_three_timestamp_forms() {
        assert_eq!(parse_timestamp("1:02:03"), Some(3723));
        assert_eq!(parse_timestamp("12:30"), Some(750));
        assert_eq!(parse_timestamp("45"), Some(45));
        assert_eq!(parse_timestamp(" 0:05 "), Some(5));
    }

    #[test]
    fn rejects_invalid_timestamps() {
        for bad in [
            "12:75", "", "1:2:3:4", "a:10", "-5", "10:", "1:60:00", "9999999",
        ] {
            assert_eq!(parse_timestamp(bad), None, "{bad}");
        }
    }

    #[test]
    fn formats_timestamps() {
        assert_eq!(format_timestamp(45), "0:45");
        assert_eq!(format_timestamp(750), "12:30");
        assert_eq!(format_timestamp(3723), "1:02:03");
    }

    #[test]
    fn web_urls_only() {
        assert!(validate_web_url("https://www.youtube.com/watch?v=abc"));
        assert!(validate_web_url("http://example.org"));
        assert!(!validate_web_url("file:///etc/passwd"));
        assert!(!validate_web_url("javascript:alert(1)"));
        assert!(!validate_web_url("https://"));
        assert!(!validate_web_url("https://bank.com@example.org/"));
        assert!(validate_web_url("https://example.org/@user?a=b@c"));
        assert!(!validate_web_url("https:///path"));
        assert!(!validate_web_url("https://a.com/\u{0}x"));
        assert!(!validate_web_url("https://a.com/\u{1b}x"));
    }

    #[test]
    fn youtube_deep_links() {
        assert_eq!(
            video_url_at("https://www.youtube.com/watch?v=abc", 750).as_deref(),
            Some("https://www.youtube.com/watch?v=abc&t=750s")
        );
        assert_eq!(
            video_url_at("https://youtu.be/abc?t=10", 45).as_deref(),
            Some("https://youtu.be/abc?t=45s")
        );
        assert_eq!(
            video_url_at("https://m.youtube.com/watch?v=abc&start=3&list=x", 5).as_deref(),
            Some("https://m.youtube.com/watch?v=abc&list=x&t=5s")
        );
        assert!(video_url_at("https://www.youtube.com/shorts/abc", 1).is_some());
    }

    #[test]
    fn other_platforms_have_no_deep_link() {
        assert_eq!(video_url_at("https://vimeo.com/123", 750), None);
        assert_eq!(video_url_at("https://www.youtube.com/", 750), None);
        assert_eq!(video_url_at("https://notyoutube.com/watch?v=a", 750), None);
        assert_eq!(video_url_at("file:///youtube.com/watch", 750), None);
    }

    #[test]
    fn book_with_concepts_is_valid() {
        let mut s = src(SourceKind::Book, "");
        s.summary = "Historia de Roma".into();
        s.main_concepts = vec!["res publica".into(), "cursus honorum".into()];
        assert!(validate_learning_source(&s).is_empty());
    }

    #[test]
    fn rejects_non_web_url_and_bad_media_kind() {
        let mut s = src(SourceKind::Book, "file:///etc/passwd");
        s.media_kind = MediaKind::Documentary;
        let issues = validate_learning_source(&s);
        assert!(issues.iter().any(|i| i.path == "url"));
        assert!(issues.iter().any(|i| i.path == "mediaKind"));
    }

    #[test]
    fn rejects_duplicate_concepts() {
        let mut s = src(SourceKind::Book, "");
        s.main_concepts = vec!["Pax Romana".into(), "pax  romana".into()];
        assert!(validate_learning_source(&s)
            .iter()
            .any(|i| i.path == "mainConcepts.1"));
    }

    #[test]
    fn video_documentary_is_valid() {
        let mut s = src(SourceKind::Video, "https://example.org/doc");
        s.media_kind = MediaKind::Documentary;
        assert!(validate_learning_source(&s).is_empty());
    }

    #[test]
    fn lawful_source_needs_url() {
        let a = AttachmentInput {
            kind: AttachmentKind::Transcript,
            title: String::new(),
            body: "texto".into(),
            origin: AttachmentOrigin::LawfulSource,
            origin_url: String::new(),
        };
        assert!(validate_attachment(&a)
            .iter()
            .any(|i| i.path == "originUrl"));
        let ok = AttachmentInput {
            origin: AttachmentOrigin::UserProvided,
            ..a
        };
        assert!(validate_attachment(&ok).is_empty());
    }

    #[test]
    fn timestamp_input_validation() {
        let t = TimestampInput {
            at: "12:75".into(),
            label: String::new(),
            notes: String::new(),
        };
        assert!(validate_timestamp(&t).is_err());
        let t = TimestampInput {
            at: "12:30".into(),
            ..t
        };
        assert_eq!(validate_timestamp(&t), Ok(750));
    }

    #[test]
    fn empty_excerpt_rejected() {
        let e = ExcerptInput {
            text: "  ".into(),
            chapter: "3".into(),
            page: "112".into(),
            notes: String::new(),
        };
        assert!(!validate_excerpt(&e).is_empty());
    }
}
