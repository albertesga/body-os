//! Safe XML events for GPX and TCX. DOCTYPE content and entities declared by the file are
//! never expanded: only the five predefined entities and numeric references are. External
//! resources are never opened (quick-xml has no such feature; this wrapper adds limits).

use std::io::BufRead;

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::error::ImportError;
use crate::limits::{MAX_TEXT, MAX_XML_DEPTH, MAX_XML_NODE};

pub enum Ev {
    Start {
        name: String,
        attrs: Vec<(String, String)>,
    },
    End,
    Text(String),
}

pub struct XmlEvents<R: BufRead> {
    reader: Reader<R>,
    buf: Vec<u8>,
    depth: usize,
    text: String,
    queue: std::collections::VecDeque<Ev>,
    /// Entities that the file defined or used and that were ignored.
    pub ignored_entities: u64,
}

impl<R: BufRead> XmlEvents<R> {
    pub fn new(src: R) -> Self {
        let mut reader = Reader::from_reader(src);
        reader.config_mut().trim_text(false);
        Self {
            reader,
            buf: Vec::new(),
            depth: 0,
            text: String::new(),
            queue: Default::default(),
            ignored_entities: 0,
        }
    }

    fn flush_text(&mut self) {
        if !self.text.trim().is_empty() {
            let t = std::mem::take(&mut self.text);
            self.queue.push_back(Ev::Text(t.trim().to_string()));
        } else {
            self.text.clear();
        }
    }

    fn add_text(&mut self, s: &str) {
        if self.text.len() < MAX_TEXT {
            let room = MAX_TEXT - self.text.len();
            let take: String = s.chars().take(room).collect();
            self.text.push_str(&take);
        }
    }

    pub fn next_event(&mut self) -> Result<Option<Ev>, ImportError> {
        loop {
            if let Some(e) = self.queue.pop_front() {
                return Ok(Some(e));
            }
            let mut buf = std::mem::take(&mut self.buf);
            buf.clear();
            let raw = self.read_raw(&mut buf);
            let too_big = buf.len() > MAX_XML_NODE;
            self.buf = buf;
            if too_big {
                return Err(ImportError::XmlLimits);
            }
            match raw? {
                Raw::Start(name, attrs) => {
                    self.flush_text();
                    self.depth += 1;
                    if self.depth > MAX_XML_DEPTH {
                        return Err(ImportError::XmlLimits);
                    }
                    self.queue.push_back(Ev::Start { name, attrs });
                }
                Raw::Empty(name, attrs) => {
                    self.flush_text();
                    if self.depth + 1 > MAX_XML_DEPTH {
                        return Err(ImportError::XmlLimits);
                    }
                    self.queue.push_back(Ev::Start { name, attrs });
                    self.queue.push_back(Ev::End);
                }
                Raw::End => {
                    self.flush_text();
                    self.depth = self.depth.saturating_sub(1);
                    self.queue.push_back(Ev::End);
                }
                Raw::Text(s) => self.add_text(&s),
                Raw::Ref(name) => match resolve_reference(&name) {
                    Some(s) => self.add_text(&s),
                    None => self.ignored_entities += 1,
                },
                // Never interpreted. Declared entities are only counted.
                Raw::EntityDecl => self.ignored_entities += 1,
                Raw::Skip => {}
                Raw::Eof => {
                    self.flush_text();
                    return Ok(self.queue.pop_front());
                }
            }
        }
    }

    fn read_raw(&mut self, buf: &mut Vec<u8>) -> Result<Raw, ImportError> {
        let ev = self
            .reader
            .read_event_into(buf)
            .map_err(|_| ImportError::CorruptFile)?;
        Ok(match ev {
            Event::Start(e) => {
                let (n, a) = start_parts(&e);
                Raw::Start(n, a)
            }
            Event::Empty(e) => {
                let (n, a) = start_parts(&e);
                Raw::Empty(n, a)
            }
            Event::End(_) => Raw::End,
            Event::Text(t) => Raw::Text(t.as_ref().to_string()),
            Event::CData(t) => Raw::Text(t.as_ref().to_string()),
            Event::GeneralRef(r) => Raw::Ref(r.as_ref().to_string()),
            Event::DocType(t) => {
                if t.as_ref().to_ascii_uppercase().contains("<!ENTITY") {
                    Raw::EntityDecl
                } else {
                    Raw::Skip
                }
            }
            Event::Eof => Raw::Eof,
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) => Raw::Skip,
        })
    }
}

enum Raw {
    Start(String, Vec<(String, String)>),
    Empty(String, Vec<(String, String)>),
    End,
    Text(String),
    Ref(String),
    EntityDecl,
    Skip,
    Eof,
}

fn start_parts(e: &quick_xml::events::BytesStart<'_>) -> (String, Vec<(String, String)>) {
    let name = e.local_name().as_ref().to_string();
    let mut attrs = Vec::new();
    for a in e.attributes().with_checks(false).flatten().take(32) {
        let k = a.key.local_name().as_ref().to_string();
        let v = unescape_safe(&a.value);
        attrs.push((k, v.chars().take(MAX_TEXT).collect()));
    }
    (name, attrs)
}

fn resolve_reference(name: &str) -> Option<String> {
    match name {
        "lt" => Some("<".into()),
        "gt" => Some(">".into()),
        "amp" => Some("&".into()),
        "apos" => Some("'".into()),
        "quot" => Some("\"".into()),
        n if n.starts_with('#') => {
            let code = if let Some(h) = n.strip_prefix("#x").or_else(|| n.strip_prefix("#X")) {
                u32::from_str_radix(h, 16).ok()?
            } else {
                n[1..].parse().ok()?
            };
            char::from_u32(code).map(|c| c.to_string())
        }
        _ => None,
    }
}

/// Attribute values: predefined entities and numeric references; anything else is dropped.
fn unescape_safe(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find(';') {
            Some(j) if j <= 10 => {
                if let Some(s) = resolve_reference(&after[..j]) {
                    out.push_str(&s);
                }
                rest = &after[j + 1..];
            }
            _ => {
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}
