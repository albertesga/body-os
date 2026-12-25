//! Deterministic card candidates from a learning source. Every text in a candidate is copied from
//! what the user wrote in the source (concepts, excerpts, timestamp labels and notes): nothing is
//! invented.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::knowledge::normalize;

/// Words of an excerpt used for its candidate title.
pub const EXCERPT_TITLE_WORDS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "CandidateOrigin")]
pub enum OriginKind {
    Concept,
    Excerpt,
    Timestamp,
    Manual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateDraft {
    pub origin_kind: OriginKind,
    /// Identifies the origin within the source; makes regeneration idempotent.
    pub origin_key: String,
    pub excerpt_id: Option<i64>,
    pub timestamp_id: Option<i64>,
    pub title: String,
    pub body: String,
}

pub struct ExcerptRef<'a> {
    pub id: i64,
    pub text: &'a str,
}

pub struct TimestampRef<'a> {
    pub id: i64,
    pub label: &'a str,
    pub notes: &'a str,
}

/// Title for an excerpt candidate: its first words, with "…" when cut.
pub fn excerpt_title(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= EXCERPT_TITLE_WORDS {
        words.join(" ")
    } else {
        format!("{}…", words[..EXCERPT_TITLE_WORDS].join(" "))
    }
}

/// One candidate per concept, active excerpt and active timestamp with a label.
pub fn candidates_from_source(
    concepts: &[String],
    excerpts: &[ExcerptRef],
    timestamps: &[TimestampRef],
) -> Vec<CandidateDraft> {
    let mut out = vec![];
    for c in concepts {
        let key = normalize(c);
        if key.is_empty() {
            continue;
        }
        out.push(CandidateDraft {
            origin_kind: OriginKind::Concept,
            origin_key: key,
            excerpt_id: None,
            timestamp_id: None,
            title: c.trim().to_string(),
            body: String::new(),
        });
    }
    for e in excerpts {
        if e.text.trim().is_empty() {
            continue;
        }
        out.push(CandidateDraft {
            origin_kind: OriginKind::Excerpt,
            origin_key: e.id.to_string(),
            excerpt_id: Some(e.id),
            timestamp_id: None,
            title: excerpt_title(e.text),
            body: e.text.to_string(),
        });
    }
    for t in timestamps {
        if t.label.trim().is_empty() {
            continue;
        }
        out.push(CandidateDraft {
            origin_kind: OriginKind::Timestamp,
            origin_key: t.id.to_string(),
            excerpt_id: None,
            timestamp_id: Some(t.id),
            title: t.label.trim().to_string(),
            body: t.notes.trim().to_string(),
        });
    }
    out
}

/// What the user can add when a source yields no candidates.
pub fn missing_inputs(is_video: bool) -> Vec<String> {
    let mut m = vec![
        "Añade conceptos principales en los datos de la fuente".to_string(),
        "Guarda citas literales".to_string(),
    ];
    if is_video {
        m.push("Añade marcas de tiempo con etiqueta".to_string());
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roman_documentary_yields_four_candidates() {
        let concepts = vec!["Pax Romana".to_string(), "cursus honorum".to_string()];
        let ex = [ExcerptRef {
            id: 3,
            text: "Augusto encontró una Roma de ladrillo y la dejó de mármol",
        }];
        let ts = [
            TimestampRef {
                id: 7,
                label: "Batalla de Actium",
                notes: "31 a.C.",
            },
            TimestampRef {
                id: 8,
                label: "  ",
                notes: "sin etiqueta",
            },
        ];
        let c = candidates_from_source(&concepts, &ex, &ts);
        assert_eq!(c.len(), 4);
        assert_eq!(c[0].origin_kind, OriginKind::Concept);
        assert_eq!(c[0].origin_key, "pax romana");
        assert_eq!(c[2].title, "Augusto encontró una Roma de ladrillo y la…");
        assert_eq!(c[2].excerpt_id, Some(3));
        assert_eq!(c[3].title, "Batalla de Actium");
        assert_eq!(c[3].body, "31 a.C.");
        assert_eq!(c[3].timestamp_id, Some(7));
    }

    #[test]
    fn never_invents_text() {
        let concepts = vec!["Senado".to_string()];
        let ex = [ExcerptRef {
            id: 1,
            text: "Uno dos tres cuatro cinco seis siete ocho nueve diez",
        }];
        let ts = [TimestampRef {
            id: 2,
            label: "Rubicón",
            notes: "Alea iacta est",
        }];
        let source_text =
            "Senado Uno dos tres cuatro cinco seis siete ocho nueve diez Rubicón Alea iacta est";
        for c in candidates_from_source(&concepts, &ex, &ts) {
            for part in [c.title.trim_end_matches('…'), c.body.as_str()] {
                assert!(source_text.contains(part), "«{part}» no está en la fuente");
            }
        }
    }

    #[test]
    fn empty_source_yields_nothing() {
        assert!(candidates_from_source(&[], &[], &[]).is_empty());
        assert_eq!(missing_inputs(true).len(), 3);
        assert_eq!(missing_inputs(false).len(), 2);
    }
}
