//! Pure rules for quick captures: validation, duplicate detection, merging and card suggestions.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::knowledge::{
    normalize, Checker, SourceKind, SHORT_TEXT_MAX, TEXT_MAX, TITLE_MAX,
};
use crate::domain::source::{parse_timestamp, validate_web_url};
use crate::error::Issue;

pub const EXAMPLES_MAX: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum CaptureKind {
    #[default]
    Text,
    Vocabulary,
    Idea,
    HistoricalEvent,
    Quote,
    RhetoricalTechnique,
    HumorObservation,
    Question,
    Url,
    BookReference,
    VideoReference,
    PersonalExperience,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum CaptureStatus {
    Pending,
    Postponed,
    Processed,
    Archived,
    Merged,
}

/// What the user types. Only `content` is required.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "learn/")]
pub struct CaptureInput {
    pub kind: CaptureKind,
    pub content: String,
    pub title: String,
    pub domain_id: Option<String>,
    pub source_id: Option<i64>,
    /// Free-text source ("a podcast", "my teacher") when no stored source is chosen.
    pub source_note: String,
    pub url: String,
    /// Video timestamp as typed (`h:mm:ss`, `mm:ss` or seconds).
    pub timestamp: Option<String>,
    pub notes: String,
    pub examples: Vec<String>,
}

/// Validates the input and returns the timestamp in seconds, if any.
pub fn validate_capture(c: &CaptureInput) -> Result<Option<u32>, Vec<Issue>> {
    let mut k = Checker::default();
    if c.content.trim().is_empty() {
        k.err("content", "Escribe qué quieres apuntar");
    }
    k.text("content", "Contenido", &c.content, TEXT_MAX);
    k.text("title", "Título", &c.title, TITLE_MAX);
    k.text("sourceNote", "Fuente", &c.source_note, SHORT_TEXT_MAX);
    k.text("notes", "Notas", &c.notes, TEXT_MAX);
    let url = c.url.trim();
    if !url.is_empty() && !validate_web_url(url) {
        k.err("url", "Solo se admiten enlaces web (http o https)");
    }
    k.text("url", "URL", url, 2_000);
    let mut secs = None;
    if let Some(t) = c
        .timestamp
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        if c.kind != CaptureKind::VideoReference {
            k.err(
                "timestamp",
                "La marca de tiempo solo se aplica a referencias de vídeo",
            );
        }
        secs = parse_timestamp(t);
        if secs.is_none() {
            k.err(
                "timestamp",
                "Marca de tiempo no válida (usa h:mm:ss, mm:ss o segundos)",
            );
        }
    }
    if c.examples.len() > EXAMPLES_MAX {
        k.err("examples", format!("Máximo {EXAMPLES_MAX} ejemplos"));
    }
    for (i, e) in c.examples.iter().enumerate() {
        if e.trim().is_empty() {
            k.err(format!("examples.{i}"), "Ejemplo vacío");
        }
        k.text(&format!("examples.{i}"), "Ejemplo", e, TEXT_MAX);
    }
    if k.issues.is_empty() {
        Ok(secs)
    } else {
        Err(k.issues)
    }
}

/// Lowercase scheme and host, no `www.`, no fragment and no trailing slash.
pub fn normalize_url(url: &str) -> String {
    let url = url.trim();
    let url = url.split('#').next().unwrap_or("");
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.trim_end_matches('/').to_lowercase();
    };
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let host = rest[..end].to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let tail = rest[end..].trim_end_matches('/');
    let tail = tail.replace("/?", "?");
    format!("{}://{host}{tail}", scheme.to_lowercase())
}

/// The fields duplicate detection looks at.
#[derive(Debug, Clone)]
pub struct DupKey<'a> {
    pub id: i64,
    pub title: &'a str,
    pub content: &'a str,
    pub url: &'a str,
}

/// Groups (of two or more ids, sorted) sharing a normalized URL, non-empty title or content.
pub fn duplicate_groups(items: &[DupKey]) -> Vec<Vec<i64>> {
    let mut parent: BTreeMap<i64, i64> = items.iter().map(|i| (i.id, i.id)).collect();
    fn find(p: &mut BTreeMap<i64, i64>, x: i64) -> i64 {
        let mut r = x;
        while p[&r] != r {
            r = p[&r];
        }
        let mut c = x;
        while p[&c] != r {
            let n = p[&c];
            p.insert(c, r);
            c = n;
        }
        r
    }
    let mut seen: BTreeMap<String, i64> = BTreeMap::new();
    for it in items {
        let mut keys = vec![format!("c:{}", normalize(it.content))];
        let t = normalize(it.title);
        if !t.is_empty() {
            keys.push(format!("t:{t}"));
        }
        if !it.url.trim().is_empty() {
            keys.push(format!("u:{}", normalize_url(it.url)));
        }
        for key in keys {
            if key.len() <= 2 {
                continue;
            }
            match seen.get(&key) {
                Some(&other) => {
                    let (a, b) = (find(&mut parent, it.id), find(&mut parent, other));
                    if a != b {
                        parent.insert(a.max(b), a.min(b));
                    }
                }
                None => {
                    seen.insert(key, it.id);
                }
            }
        }
    }
    let mut groups: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for it in items {
        let r = find(&mut parent, it.id);
        groups.entry(r).or_default().push(it.id);
    }
    groups
        .into_values()
        .filter(|g| g.len() > 1)
        .map(|mut g| {
            g.sort_unstable();
            g
        })
        .collect()
}

/// A stored capture as the merge needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeSide {
    pub content: String,
    pub title: String,
    pub notes: String,
    pub examples: Vec<String>,
    pub source_id: Option<i64>,
    pub source_note: String,
    pub url: String,
    pub timestamp_seconds: Option<u32>,
}

/// The target keeps its content; others' content is appended to its notes, examples are joined
/// (no repeats) and the source/URL is taken from the first other capture when the target has none.
pub fn merge(target: &MergeSide, others: &[MergeSide]) -> MergeSide {
    let mut out = target.clone();
    let mut seen: BTreeSet<String> = out.examples.iter().map(|e| normalize(e)).collect();
    for o in others {
        let mut block = String::from("— Fusionado: ");
        if !o.title.trim().is_empty() {
            block.push_str(o.title.trim());
            block.push_str(": ");
        }
        block.push_str(o.content.trim());
        if !o.notes.trim().is_empty() {
            block.push('\n');
            block.push_str(o.notes.trim());
        }
        if !out.notes.trim().is_empty() {
            out.notes.push_str("\n\n");
        }
        out.notes.push_str(&block);
        for e in &o.examples {
            if seen.insert(normalize(e)) {
                out.examples.push(e.clone());
            }
        }
        if out.source_id.is_none() && out.source_note.trim().is_empty() {
            out.source_id = o.source_id;
            out.source_note = o.source_note.clone();
        }
        if out.url.trim().is_empty() {
            out.url = o.url.clone();
            out.timestamp_seconds = out.timestamp_seconds.or(o.timestamp_seconds);
        }
    }
    out
}

/// Suggested card type for a capture: `(domain, key)`; `None` domain = generic types. Product
/// convention, the user can change it in the editor.
pub fn suggested_card_type(kind: CaptureKind) -> (Option<&'static str>, &'static str) {
    match kind {
        CaptureKind::Vocabulary => (Some("english"), "word"),
        CaptureKind::HistoricalEvent => (Some("history"), "event"),
        CaptureKind::RhetoricalTechnique => (Some("rhetoric"), "technique"),
        CaptureKind::HumorObservation => (Some("humor"), "observation"),
        CaptureKind::Idea => (None, "idea"),
        CaptureKind::PersonalExperience => (None, "observation"),
        _ => (None, "note"),
    }
}

/// Domain implied by the capture kind, offered as default when the capture has none.
pub fn suggested_domain(kind: CaptureKind) -> Option<&'static str> {
    suggested_card_type(kind).0
}

/// Source kind used when a source is created from a capture.
pub fn source_kind_for(kind: CaptureKind) -> SourceKind {
    match kind {
        CaptureKind::VideoReference => SourceKind::Video,
        CaptureKind::BookReference => SourceKind::Book,
        CaptureKind::Url => SourceKind::Website,
        CaptureKind::PersonalExperience => SourceKind::Personal,
        _ => SourceKind::Other,
    }
}

/// Card title from a capture: its title or the first line of the content (max 120 characters).
pub fn card_title(title: &str, content: &str) -> String {
    let t = title.trim();
    let base = if t.is_empty() {
        content.trim().lines().next().unwrap_or("").trim()
    } else {
        t
    };
    let mut out: String = base.chars().take(120).collect();
    if base.chars().count() > 120 {
        out.push('…');
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum Missing {
    Domain,
    Source,
    Title,
}

pub fn missing_fields(
    title: &str,
    domain_id: Option<&str>,
    source_id: Option<i64>,
    source_note: &str,
    url: &str,
) -> Vec<Missing> {
    let mut m = vec![];
    if domain_id.is_none() {
        m.push(Missing::Domain);
    }
    if source_id.is_none() && source_note.trim().is_empty() && url.trim().is_empty() {
        m.push(Missing::Source);
    }
    if title.trim().is_empty() {
        m.push(Missing::Title);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(content: &str) -> MergeSide {
        MergeSide {
            content: content.into(),
            title: String::new(),
            notes: String::new(),
            examples: vec![],
            source_id: None,
            source_note: String::new(),
            url: String::new(),
            timestamp_seconds: None,
        }
    }

    #[test]
    fn only_content_is_required() {
        let c = CaptureInput {
            content: "serendipity".into(),
            ..Default::default()
        };
        assert_eq!(validate_capture(&c), Ok(None));
        let empty = CaptureInput {
            content: "   ".into(),
            ..Default::default()
        };
        assert!(validate_capture(&empty)
            .unwrap_err()
            .iter()
            .any(|i| i.path == "content"));
    }

    #[test]
    fn video_capture_with_timestamp() {
        let c = CaptureInput {
            kind: CaptureKind::VideoReference,
            content: "nota".into(),
            url: "https://www.youtube.com/watch?v=abc".into(),
            timestamp: Some("12:30".into()),
            ..Default::default()
        };
        assert_eq!(validate_capture(&c), Ok(Some(750)));
    }

    #[test]
    fn rejects_bad_url_and_misplaced_timestamp() {
        let c = CaptureInput {
            content: "x".into(),
            url: "ftp://x".into(),
            timestamp: Some("1:00".into()),
            ..Default::default()
        };
        let issues = validate_capture(&c).unwrap_err();
        assert!(issues.iter().any(|i| i.path == "url"));
        assert!(issues.iter().any(|i| i.path == "timestamp"));
    }

    #[test]
    fn urls_normalize() {
        assert_eq!(
            normalize_url("https://youtu.be/abc/"),
            "https://youtu.be/abc"
        );
        assert_eq!(
            normalize_url("HTTPS://WWW.Example.com/A#x"),
            "https://example.com/A"
        );
        assert_eq!(
            normalize_url("https://youtu.be/abc"),
            normalize_url("https://youtu.be/abc/")
        );
    }

    #[test]
    fn detects_duplicates_by_url_title_or_content() {
        let items = [
            DupKey {
                id: 1,
                title: "",
                content: "uno",
                url: "https://youtu.be/abc",
            },
            DupKey {
                id: 2,
                title: "",
                content: "dos",
                url: "https://youtu.be/abc/",
            },
            DupKey {
                id: 3,
                title: "Pax Romana",
                content: "tres",
                url: "",
            },
            DupKey {
                id: 4,
                title: "pax  romana",
                content: "cuatro",
                url: "",
            },
            DupKey {
                id: 5,
                title: "",
                content: "Serendípity",
                url: "",
            },
            DupKey {
                id: 6,
                title: "",
                content: "serendipity ",
                url: "",
            },
            DupKey {
                id: 7,
                title: "",
                content: "única",
                url: "",
            },
        ];
        assert_eq!(
            duplicate_groups(&items),
            vec![vec![1, 2], vec![3, 4], vec![5, 6]]
        );
    }

    #[test]
    fn duplicates_chain_transitively() {
        let items = [
            DupKey {
                id: 1,
                title: "A",
                content: "x",
                url: "",
            },
            DupKey {
                id: 2,
                title: "A",
                content: "y",
                url: "",
            },
            DupKey {
                id: 3,
                title: "B",
                content: "y",
                url: "",
            },
        ];
        assert_eq!(duplicate_groups(&items), vec![vec![1, 2, 3]]);
    }

    #[test]
    fn merge_keeps_target_and_appends_others() {
        let mut a = side("break the ice");
        a.examples = vec!["He broke the ice.".into()];
        let mut b = side("romper el hielo");
        b.title = "Idiom".into();
        b.examples = vec!["he broke the ice.".into(), "Let's break the ice.".into()];
        b.source_id = Some(9);
        b.url = "https://youtu.be/x".into();
        b.timestamp_seconds = Some(10);
        let m = merge(&a, &[b]);
        assert_eq!(m.content, "break the ice");
        assert_eq!(m.notes, "— Fusionado: Idiom: romper el hielo");
        assert_eq!(
            m.examples,
            vec!["He broke the ice.", "Let's break the ice."]
        );
        assert_eq!(m.source_id, Some(9));
        assert_eq!(m.timestamp_seconds, Some(10));
    }

    #[test]
    fn merge_keeps_target_source() {
        let mut a = side("a");
        a.source_id = Some(1);
        let mut b = side("b");
        b.source_id = Some(2);
        assert_eq!(merge(&a, &[b]).source_id, Some(1));
    }

    #[test]
    fn suggestions_and_titles() {
        assert_eq!(
            suggested_card_type(CaptureKind::Vocabulary),
            (Some("english"), "word")
        );
        assert_eq!(suggested_card_type(CaptureKind::Quote), (None, "note"));
        assert_eq!(card_title("", "serendipity\nsegunda línea"), "serendipity");
        assert_eq!(card_title("  Título ", "x"), "Título");
        assert_eq!(card_title("", &"a".repeat(130)).chars().count(), 121);
    }

    #[test]
    fn missing_fields_listed() {
        assert_eq!(
            missing_fields("", None, None, "", ""),
            vec![Missing::Domain, Missing::Source, Missing::Title]
        );
        assert!(missing_fields("t", Some("english"), None, "", "https://x.org").is_empty());
    }
}
