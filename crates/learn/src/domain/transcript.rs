//! Deterministic transcript segmentation (no LLM, no network): SRT, WebVTT and plain text with
//! optional `[h:mm:ss]` marks and `Speaker:` prefixes. Nothing is completed, estimated or
//! translated: a line without a mark has no time, and gaps are only reported, never filled.
use crate::domain::source::{format_timestamp, MAX_TIMESTAMP_SECONDS};
use crate::error::Issue;

/// Largest accepted transcript file (bytes).
pub const MAX_TRANSCRIPT_BYTES: u64 = 2 * 1024 * 1024;
/// A silence longer than this between timed segments is reported as "Sin transcripción".
pub const GAP_THRESHOLD_SECONDS: u32 = 30;
const MAX_SPEAKER_CHARS: usize = 40;
const MAX_SPEAKER_WORDS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSegment {
    pub start: Option<u32>,
    pub end: Option<u32>,
    pub speaker: String,
    /// Explicit section (`# Title` in plain text); empty = the caller may use the video chapter.
    pub section: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Srt,
    Vtt,
    Text,
}

fn normalize(input: &str) -> String {
    input
        .strip_prefix('\u{feff}')
        .unwrap_or(input)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

pub fn detect_format(text: &str) -> Format {
    let t = normalize(text);
    if t.trim_start().starts_with("WEBVTT") {
        Format::Vtt
    } else if t.lines().any(|l| l.contains(" --> ")) {
        Format::Srt
    } else {
        Format::Text
    }
}

/// `h:mm:ss`, `mm:ss` or either with `,mmm` / `.mmm`; the fraction is dropped.
fn parse_clock(s: &str) -> Option<u32> {
    let s = s.trim();
    let main = s.split([',', '.']).next()?;
    let parts: Vec<&str> = main.split(':').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return None;
    }
    let mut nums = vec![];
    for p in &parts {
        if p.is_empty() || p.len() > 6 || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        nums.push(p.parse::<u64>().ok()?);
    }
    if nums[1..].iter().any(|&n| n >= 60) {
        return None;
    }
    let total = nums.iter().fold(0u64, |a, &n| a * 60 + n);
    u32::try_from(total)
        .ok()
        .filter(|&t| t <= MAX_TIMESTAMP_SECONDS)
}

/// Removes `<...>` tags (`<i>`, `<c.color>`, `<00:01:02.000>`); a `<v Name>` voice tag becomes the speaker.
fn strip_tags(line: &str) -> (String, Option<String>) {
    let mut out = String::new();
    let mut speaker = None;
    let mut rest = line;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        match rest[open..].find('>') {
            Some(close) => {
                let tag = &rest[open + 1..open + close];
                // `<v Name>` or `<v.class Name>`.
                let name = if let Some(v) = tag.strip_prefix("v ") {
                    Some(v.trim())
                } else {
                    tag.strip_prefix("v.")
                        .and_then(|v| v.split_once(' '))
                        .map(|(_, n)| n.trim())
                };
                if let Some(name) = name.filter(|n| !n.is_empty()) {
                    speaker.get_or_insert_with(|| name.to_string());
                }
                rest = &rest[open + close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    (out, speaker)
}

fn issue(line: usize, message: impl Into<String>) -> Issue {
    Issue::new(format!("line {line}"), message)
}

/// Cue-based formats (SRT and WebVTT): blocks separated by blank lines, each with a timing line.
fn parse_cues(text: &str, vtt: bool) -> Result<Vec<ParsedSegment>, Vec<Issue>> {
    let mut segments = vec![];
    let mut issues = vec![];
    // (line number, text) of the current block
    let mut block: Vec<(usize, &str)> = vec![];
    let lines: Vec<&str> = text.lines().collect();
    let flush = |block: &mut Vec<(usize, &str)>,
                 first_block: bool,
                 segments: &mut Vec<ParsedSegment>,
                 issues: &mut Vec<Issue>| {
        if block.is_empty() {
            return;
        }
        let head = block[0].1.trim();
        let skip = (vtt && first_block && head.starts_with("WEBVTT"))
            || (vtt
                && (head.starts_with("NOTE")
                    || head.starts_with("STYLE")
                    || head.starts_with("REGION")));
        let timing = block.iter().position(|(_, l)| l.contains("-->"));
        match (skip, timing) {
            (true, _) => {}
            (false, None) => issues.push(issue(block[0].0, "Bloque sin línea de tiempo (-->)")),
            (false, Some(ti)) => {
                let (ln, tl) = block[ti];
                let Some((a, b)) = tl.split_once("-->") else {
                    return;
                };
                // WebVTT cue settings follow the end time after a space.
                let b = b.split_whitespace().next().unwrap_or("");
                match (parse_clock(a), parse_clock(b)) {
                    (Some(start), Some(end)) if end >= start => {
                        let mut speaker = String::new();
                        let mut parts = vec![];
                        for (_, l) in &block[ti + 1..] {
                            let (clean, sp) = strip_tags(l);
                            if speaker.is_empty() {
                                if let Some(sp) = sp {
                                    speaker = sp;
                                }
                            }
                            let clean = clean.trim();
                            if !clean.is_empty() {
                                parts.push(clean.to_string());
                            }
                        }
                        if !parts.is_empty() {
                            segments.push(ParsedSegment {
                                start: Some(start),
                                end: Some(end),
                                speaker,
                                section: String::new(),
                                text: parts.join(" "),
                            });
                        }
                    }
                    (Some(_), Some(_)) => issues.push(issue(ln, "El fin es anterior al inicio")),
                    _ => issues.push(issue(ln, "Tiempo no válido en la línea de tiempo")),
                }
            }
        }
        block.clear();
    };
    let mut first_block = true;
    for (i, l) in lines.iter().enumerate() {
        if l.trim().is_empty() {
            flush(&mut block, first_block, &mut segments, &mut issues);
            first_block = false;
        } else {
            block.push((i + 1, l));
        }
    }
    flush(&mut block, first_block, &mut segments, &mut issues);
    if issues.is_empty() {
        Ok(segments)
    } else {
        Err(issues)
    }
}

/// `[0:05]`, `0:05` or `1:02:03` at the start of a line.
fn leading_mark(line: &str) -> Option<(u32, &str)> {
    let t = line.trim_start();
    let (bracketed, body) = match t.strip_prefix('[') {
        Some(b) => (true, b),
        None => (false, t),
    };
    let end = body
        .find(|c: char| !(c.is_ascii_digit() || c == ':'))
        .unwrap_or(body.len());
    let secs = parse_clock(&body[..end])?;
    let rest = &body[end..];
    let rest = if bracketed {
        rest.strip_prefix(']')?
    } else {
        rest
    };
    // An unbracketed mark must be followed by whitespace or end of line ("0:05 Hola").
    if !bracketed && !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some((secs, rest.trim_start()))
}

/// `Ana: Hola` → ("Ana", "Hola"). A speaker is a short capitalized name (up to four words).
fn leading_speaker(text: &str) -> Option<(&str, &str)> {
    let (name, rest) = text.split_once(": ")?;
    let name = name.trim();
    let words = name.split_whitespace().count();
    let first = name.chars().next()?;
    (name.chars().count() <= MAX_SPEAKER_CHARS
        && (1..=MAX_SPEAKER_WORDS).contains(&words)
        && first.is_alphabetic()
        && first.is_uppercase()
        && !name.contains(['[', ']', '<', '>']))
    .then_some((name, rest.trim_start()))
}

fn parse_plain(text: &str) -> Vec<ParsedSegment> {
    let mut out: Vec<ParsedSegment> = vec![];
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(title) = line.strip_prefix("# ") {
            section = title.trim().to_string();
            continue;
        }
        let (start, rest) = match leading_mark(line) {
            Some((s, r)) => (Some(s), r),
            None => (None, line),
        };
        let (speaker, body) = match leading_speaker(rest) {
            Some((n, b)) => (n.to_string(), b),
            None => (String::new(), rest),
        };
        if body.trim().is_empty() {
            continue;
        }
        out.push(ParsedSegment {
            start,
            end: None,
            speaker,
            section: section.clone(),
            text: body.trim().to_string(),
        });
    }
    // End = start of the next timed segment; lines without a mark are never given a time.
    let starts: Vec<Option<u32>> = out.iter().map(|s| s.start).collect();
    for (i, seg) in out.iter_mut().enumerate() {
        if let Some(st) = seg.start {
            seg.end = starts[i + 1..].iter().flatten().copied().find(|&n| n >= st);
        }
    }
    out
}

/// Parses a transcript. Errors carry the 1-based line (`line N`) as their path.
pub fn parse(input: &str) -> Result<Vec<ParsedSegment>, Vec<Issue>> {
    let text = normalize(input);
    if text.trim().is_empty() {
        return Err(vec![Issue::new("body", "La transcripción está vacía")]);
    }
    let segments = match detect_format(&text) {
        Format::Vtt => parse_cues(&text, true)?,
        Format::Srt => parse_cues(&text, false)?,
        Format::Text => parse_plain(&text),
    };
    if segments.is_empty() {
        return Err(vec![Issue::new(
            "body",
            "No se encontró ningún segmento de texto",
        )]);
    }
    Ok(segments)
}

/// A stretch without transcript between two timed segments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub from: u32,
    pub to: u32,
}

impl Gap {
    pub fn label(&self) -> String {
        format!(
            "Sin transcripción ({}–{})",
            format_timestamp(self.from),
            format_timestamp(self.to)
        )
    }
}

/// Gaps longer than `GAP_THRESHOLD_SECONDS` between consecutive timed segments. `ranges` are the
/// (start, end) of the timed segments in order; end falls back to start when unknown. Only
/// reported: no segment is ever created for a gap.
pub fn gaps(ranges: &[(u32, Option<u32>)]) -> Vec<Gap> {
    let mut out = vec![];
    let mut covered_to: Option<u32> = None;
    for &(start, end) in ranges {
        if let Some(prev_end) = covered_to {
            if start > prev_end && start - prev_end > GAP_THRESHOLD_SECONDS {
                out.push(Gap {
                    from: prev_end,
                    to: start,
                });
            }
        }
        let end = end.unwrap_or(start).max(start);
        covered_to = Some(covered_to.map_or(end, |c| c.max(end)));
    }
    out
}

/// True when `ordinals` are consecutive integers in increasing order (and not empty).
pub fn is_contiguous(ordinals: &[i64]) -> bool {
    !ordinals.is_empty() && ordinals.windows(2).all(|w| w[1] == w[0] + 1)
}

/// Index of the segment in force at `position`: the last timed one starting at or before it.
pub fn current_index(starts: &[Option<u32>], position: u32) -> Option<usize> {
    starts
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.filter(|&s| s <= position).map(|s| (i, s)))
        .max_by_key(|&(i, s)| (s, i))
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(r: &Result<Vec<ParsedSegment>, Vec<Issue>>, i: usize) -> &ParsedSegment {
        &r.as_ref().unwrap()[i]
    }

    #[test]
    fn srt_three_blocks() {
        let srt = "1\n00:00:01,000 --> 00:00:04,500\nHola a todos.\n\n2\n00:00:05,000 --> 00:00:08,000\n<i>Bienvenidos</i>\nal programa.\n\n3\n00:01:02,000 --> 00:01:05,000\nFin.\n";
        let r = parse(srt);
        assert_eq!(r.as_ref().unwrap().len(), 3);
        assert_eq!((seg(&r, 0).start, seg(&r, 0).end), (Some(1), Some(4)));
        assert_eq!(seg(&r, 1).text, "Bienvenidos al programa.");
        assert_eq!(seg(&r, 2).start, Some(62));
    }

    #[test]
    fn srt_with_windows_line_endings_and_bom() {
        let srt = "\u{feff}1\r\n00:00:01,000 --> 00:00:02,000\r\nHola\r\n\r\n";
        assert_eq!(parse(srt).unwrap().len(), 1);
    }

    #[test]
    fn webvtt_with_voices_notes_and_settings() {
        let vtt = "WEBVTT\n\nNOTE esto es un comentario\n\nintro\n00:01.000 --> 00:03.000 align:start\n<v Ana>Hola</v>\n\n00:04.000 --> 00:06.000\n<v Luis Pérez>¿Qué tal?\n";
        let r = parse(vtt);
        assert_eq!(r.as_ref().unwrap().len(), 2);
        assert_eq!(seg(&r, 0).speaker, "Ana");
        assert_eq!(seg(&r, 0).text, "Hola");
        assert_eq!((seg(&r, 0).start, seg(&r, 0).end), (Some(1), Some(3)));
        assert_eq!(seg(&r, 1).speaker, "Luis Pérez");
    }

    #[test]
    fn plain_text_with_marks_and_speakers() {
        let r = parse("[0:05] Ana: Hola\n[0:09] Luis: ¿Qué tal?");
        assert_eq!(r.as_ref().unwrap().len(), 2);
        let (a, b) = (seg(&r, 0), seg(&r, 1));
        assert_eq!(
            (a.start, a.end, a.speaker.as_str()),
            (Some(5), Some(9), "Ana")
        );
        assert_eq!(
            (b.start, b.end, b.speaker.as_str()),
            (Some(9), None, "Luis")
        );
        assert_eq!(a.text, "Hola");
    }

    #[test]
    fn marks_without_brackets_and_hours() {
        let r = parse("1:02:03 Texto largo\n0:05 Otro");
        assert_eq!(seg(&r, 0).start, Some(3723));
        assert_eq!(seg(&r, 1).start, Some(5));
        // "10:30pm" is text, not a mark.
        assert_eq!(seg(&parse("10:30pm fue la hora"), 0).start, None);
    }

    #[test]
    fn lines_without_a_mark_get_no_time() {
        let r = parse("[0:05] Primera\nSin marca\n[0:20] Tercera");
        assert_eq!(r.as_ref().unwrap().len(), 3);
        let s = seg(&r, 1);
        assert_eq!((s.start, s.end), (None, None));
        // The end of the first one is the next *timed* start, not a guess in between.
        assert_eq!(seg(&r, 0).end, Some(20));
    }

    #[test]
    fn headings_set_the_section() {
        let r = parse("# Causas\n[0:05] Una\nDos\n# Consecuencias\nTres");
        assert_eq!(seg(&r, 0).section, "Causas");
        assert_eq!(seg(&r, 1).section, "Causas");
        assert_eq!(seg(&r, 2).section, "Consecuencias");
    }

    #[test]
    fn sentence_colon_is_not_always_a_speaker() {
        // lowercase start, too many words, or no space after the colon → plain text.
        for line in [
            "nota: algo",
            "esta frase es demasiado larga para ser nombre: texto",
            "Hora:12",
        ] {
            let r = parse(line);
            assert_eq!(seg(&r, 0).speaker, "", "{line}");
        }
    }

    #[test]
    fn malformed_cues_report_the_line() {
        let bad = "1\n00:00:05,000 --> 00:00:02,000\nTexto\n\n2\n00:00:0x,000 --> 00:00:09,000\nOtro\n\nsuelto sin tiempo\n";
        let issues = parse(bad).unwrap_err();
        assert_eq!(issues.len(), 3);
        assert_eq!(issues[0].path, "line 2");
        assert!(issues[0].message.contains("anterior"));
        assert_eq!(issues[1].path, "line 6");
        assert_eq!(issues[2].path, "line 9");
    }

    #[test]
    fn empty_input_is_rejected() {
        assert!(parse("  \n\n").is_err());
        assert!(parse("# solo un título").is_err());
        assert!(parse("WEBVTT\n\n").is_err());
    }

    #[test]
    fn gaps_over_thirty_seconds_are_reported_not_filled() {
        let g = gaps(&[(0, Some(120)), (190, Some(200)), (215, None)]);
        assert_eq!(g, vec![Gap { from: 120, to: 190 }]);
        assert_eq!(g[0].label(), "Sin transcripción (2:00–3:10)");
        // Exactly 30 s is not a gap; overlapping segments leave none.
        assert!(gaps(&[(0, Some(10)), (40, Some(50))]).is_empty());
        assert!(gaps(&[(0, Some(100)), (50, Some(60)), (90, None)]).is_empty());
    }

    #[test]
    fn contiguity() {
        assert!(is_contiguous(&[3, 4, 5]));
        assert!(is_contiguous(&[7]));
        assert!(!is_contiguous(&[3, 5]));
        assert!(!is_contiguous(&[5, 4]));
        assert!(!is_contiguous(&[]));
    }

    #[test]
    fn current_segment_is_the_last_started() {
        let starts = [Some(5), Some(9), None, Some(30)];
        assert_eq!(current_index(&starts, 7), Some(0));
        assert_eq!(current_index(&starts, 9), Some(1));
        assert_eq!(current_index(&starts, 100), Some(3));
        assert_eq!(current_index(&starts, 2), None);
    }
}
