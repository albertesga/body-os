//! Documentaries, lectures and talks that go with the topics of the starter path. Bundled content:
//! links and descriptions only, never the video itself.
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::source::validate_web_url;
use super::starter_pack::{parse_pack, BUNDLED};

pub const CATALOG_FORMAT: &str = "learn-os.documentaries";
pub const CATALOG_VERSION: u32 = 1;
const BUNDLED_CATALOG: &str = include_str!("../../starter-pack/documentaries.json");

/// The guiding questions become the objective of the session, which has this limit.
const MAX_QUESTIONS_CHARS: usize = 450;
/// Shoah, the longest one, lasts nine hours and a half.
const MAX_MINUTES: u32 = 600;
const FILMAFFINITY: &str = "https://www.filmaffinity.com/es/film";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum DocumentaryKind {
    Documentary,
    Lecture,
    Talk,
    Lesson,
}

/// Where it can be watched for free, on the site of whoever made or broadcasts it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "learn/")]
pub struct Watch {
    /// Channel or institution that publishes it.
    pub channel: String,
    pub url: String,
    /// `es`, `ca` or `en`.
    pub language: String,
    /// Last day (`YYYY-MM-DD`) it is announced to be available.
    #[serde(default)]
    pub until: Option<String>,
}

/// Its page in FilmAffinity. Rating and votes are missing while it has too few votes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "learn/")]
pub struct FilmAffinity {
    pub url: String,
    #[serde(default)]
    pub rating: Option<f64>,
    #[serde(default)]
    pub votes: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "learn/")]
pub struct Documentary {
    pub key: String,
    pub domain_id: String,
    pub kind: DocumentaryKind,
    pub title: String,
    /// Director, creator or speaker.
    #[serde(default)]
    pub by: Option<String>,
    #[serde(default)]
    pub year: Option<u32>,
    /// Of the whole film, or of each episode of a series.
    #[serde(default)]
    pub minutes: Option<u32>,
    #[serde(default)]
    pub episodes: Option<u32>,
    #[serde(default)]
    pub watch: Option<Watch>,
    #[serde(default)]
    pub filmaffinity: Option<FilmAffinity>,
    /// What it tells, in one sentence.
    pub about: String,
    /// What to look for while watching.
    pub questions: Vec<String>,
    /// Modules of the path it goes with; the first one is practised afterwards.
    pub modules: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "learn/")]
pub struct Catalog {
    pub format: String,
    pub version: u32,
    /// Day (`YYYY-MM-DD`) when links, ratings and votes were read for the last time.
    pub checked_on: String,
    pub items: Vec<Documentary>,
}

/// The bundled catalog, parsed once. A broken file is caught by the tests.
pub fn catalog() -> Result<&'static Catalog, String> {
    static CATALOG: OnceLock<Result<Catalog, String>> = OnceLock::new();
    CATALOG
        .get_or_init(|| parse(BUNDLED_CATALOG))
        .as_ref()
        .map_err(Clone::clone)
}

pub fn parse(text: &str) -> Result<Catalog, String> {
    let c: Catalog = serde_json::from_str(text).map_err(|e| format!("Catálogo no válido: {e}"))?;
    if c.format != CATALOG_FORMAT || c.version != CATALOG_VERSION {
        return Err("Formato o versión del catálogo no soportados".into());
    }
    Ok(c)
}

/// What can be offered on a day: a video whose time is over leaves its page, and without one, goes.
pub fn offered_on(c: &Catalog, today: &str) -> Catalog {
    let mut c = c.clone();
    for d in &mut c.items {
        d.watch = d
            .watch
            .take()
            .filter(|w| w.until.as_deref().is_none_or(|u| u >= today));
    }
    c.items
        .retain(|d| d.watch.is_some() || d.filmaffinity.is_some());
    c
}

/// FilmAffinity page of a documentary of the catalog, by its key.
pub fn page_of<'a>(c: &'a Catalog, key: &str) -> Option<&'a str> {
    c.items
        .iter()
        .find(|d| d.key == key)
        .and_then(|d| d.filmaffinity.as_ref())
        .map(|f| f.url.as_str())
}

/// Module keys of every bundled pack, by domain.
pub fn bundled_modules() -> HashMap<String, HashSet<String>> {
    BUNDLED
        .iter()
        .filter_map(|(_, text)| parse_pack(text).ok())
        .map(|p| (p.domain_id, p.modules.into_iter().map(|m| m.key).collect()))
        .collect()
}

fn is_key(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_day(s: &str) -> bool {
    s.len() == 10
        && s.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

fn is_film_page(url: &str) -> bool {
    url.strip_prefix(FILMAFFINITY)
        .and_then(|rest| rest.strip_suffix(".html"))
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
}

/// Problems of a catalog, each with the key of its entry. Empty = valid.
pub fn validate(c: &Catalog, modules: &HashMap<String, HashSet<String>>) -> Vec<String> {
    let mut out = vec![];
    if !is_day(&c.checked_on) {
        out.push("falta el día de la comprobación de los enlaces".into());
    }
    let mut keys = HashSet::new();
    let mut urls: HashMap<&str, &str> = HashMap::new();
    for d in &c.items {
        let mut bad = |m: String| out.push(format!("«{}»: {m}", d.key));
        if !is_key(&d.key) || !keys.insert(d.key.as_str()) {
            bad("clave no válida o repetida".into());
        }
        for (name, text) in [("título", &d.title), ("descripción", &d.about)] {
            if text.trim().is_empty() || text.contains("TODO") {
                bad(format!("falta {name}"));
            }
        }
        if let Some(w) = &d.watch {
            if let Some(other) = urls.insert(w.url.as_str(), &d.key) {
                bad(format!("mismo enlace que «{other}»"));
            }
            if !w.url.starts_with("https://") || !validate_web_url(&w.url) {
                bad("el enlace no es https".into());
            }
            if w.channel.trim().is_empty() {
                bad("falta canal".into());
            }
            if !["es", "ca", "en"].contains(&w.language.as_str()) {
                bad(format!("idioma «{}» no admitido", w.language));
            }
            if w.until.as_deref().is_some_and(|u| !is_day(u)) {
                bad("el último día no es una fecha".into());
            }
            if d.minutes.is_none() {
                bad("falta la duración".into());
            }
        }
        if let Some(f) = &d.filmaffinity {
            if !is_film_page(&f.url) {
                bad("la ficha no es de FilmAffinity".into());
            }
            if f.rating.is_some() != f.votes.is_some()
                || f.rating.is_some_and(|r| !(1.0..=10.0).contains(&r))
                || f.votes == Some(0)
            {
                bad("nota o votos no válidos".into());
            }
        }
        if d.watch.is_none() && (d.filmaffinity.is_none() || d.by.is_none() || d.year.is_none()) {
            bad("sin enlace para verlo, necesita ficha, autoría y año".into());
        }
        if d.minutes.is_some_and(|m| !(1..=MAX_MINUTES).contains(&m)) || d.episodes == Some(0) {
            bad("duración no válida".into());
        }
        let chars: usize = d.questions.iter().map(|q| q.chars().count() + 1).sum();
        if !(2..=3).contains(&d.questions.len())
            || d.questions.iter().any(|q| !q.trim().ends_with('?'))
            || chars > MAX_QUESTIONS_CHARS
        {
            bad("necesita dos o tres preguntas breves".into());
        }
        let known = modules.get(&d.domain_id);
        if d.modules.is_empty() {
            bad("sin tema".into());
        }
        for m in &d.modules {
            if !known.is_some_and(|k| k.contains(m)) {
                bad(format!("el tema «{m}» no existe en «{}»", d.domain_id));
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "documentary_tests.rs"]
mod tests;
