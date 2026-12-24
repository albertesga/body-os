//! Speaking tasks of the starter path: a situation, a question to answer aloud and a model answer
//! to compare with afterwards. Bundled content: nothing here is stored or recorded.
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::Deserialize;

use super::starter_pack::{parse_pack, StarterCard, BUNDLED};

pub const TASKS_FORMAT: &str = "learn-os.speaking";
pub const TASKS_VERSION: u32 = 1;
const BUNDLED_TASKS: &str = include_str!("../../starter-pack/speaking.json");

/// Points to cover in every task (convention).
const POINTS: usize = 3;
/// Words of a model answer: about a minute of calm speech (convention).
const MODEL_WORDS: std::ops::RangeInclusive<usize> = 90..=150;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpeakingTask {
    pub key: String,
    /// Module of the path it goes with.
    pub module: String,
    /// What to answer, in English.
    pub prompt: String,
    /// Where the user is and with whom, in Spanish.
    pub situation: String,
    pub points: Vec<String>,
    /// A question to go on talking.
    pub follow_up: String,
    /// Uids of cards of the module worth using.
    pub useful: Vec<String>,
    pub model: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaskFile {
    pub format: String,
    pub version: u32,
    pub domain_id: String,
    pub tasks: Vec<SpeakingTask>,
}

pub fn parse(text: &str) -> Result<TaskFile, String> {
    let f: TaskFile = serde_json::from_str(text).map_err(|e| format!("Tareas no válidas: {e}"))?;
    if f.format != TASKS_FORMAT || f.version != TASKS_VERSION {
        return Err("Formato o versión de las tareas no soportados".into());
    }
    Ok(f)
}

/// The words to say of a card: the right form of a correction, or its title.
fn wording(c: &StarterCard) -> String {
    c.title
        .rsplit('→')
        .next()
        .unwrap_or(&c.title)
        .trim()
        .to_string()
}

fn module_cards(domain_id: &str) -> HashMap<String, Vec<StarterCard>> {
    BUNDLED
        .iter()
        .filter(|(id, _)| *id == domain_id)
        .filter_map(|(_, text)| parse_pack(text).ok())
        .flat_map(|p| p.modules)
        .map(|m| (m.key, m.cards))
        .collect()
}

/// The bundled tasks, with the text of their useful expressions instead of the uids. Parsed once; a
/// broken file is caught by the tests.
pub fn tasks(domain_id: &str) -> &'static [SpeakingTask] {
    static TASKS: OnceLock<Option<TaskFile>> = OnceLock::new();
    TASKS
        .get_or_init(|| {
            let mut f = parse(BUNDLED_TASKS).ok()?;
            let cards = module_cards(&f.domain_id);
            for t in &mut f.tasks {
                let of_module = cards.get(&t.module).map_or(&[][..], Vec::as_slice);
                t.useful = t
                    .useful
                    .iter()
                    .filter_map(|u| of_module.iter().find(|c| c.uid == *u))
                    .map(wording)
                    .collect();
            }
            Some(f)
        })
        .as_ref()
        .filter(|f| f.domain_id == domain_id)
        .map_or(&[], |f| &f.tasks)
}

/// Problems of a task file against the modules of its domain. Empty = valid.
pub fn problems(f: &TaskFile) -> Vec<String> {
    let cards = module_cards(&f.domain_id);
    let mut out = vec![];
    let (mut keys, mut prompts) = (HashSet::new(), HashSet::new());
    for t in &f.tasks {
        let at = format!("tarea «{}»", t.key);
        if !keys.insert(&t.key) || !prompts.insert(&t.prompt) {
            out.push(format!("{at}: clave o pregunta repetida"));
        }
        let texts = [&t.prompt, &t.situation, &t.follow_up];
        if texts.iter().any(|x| x.trim().is_empty())
            || t.points.len() != POINTS
            || t.points.iter().any(|x| x.trim().is_empty())
        {
            out.push(format!("{at}: falta texto o no tiene {POINTS} puntos"));
        }
        let words = t.model.split_whitespace().count();
        if !MODEL_WORDS.contains(&words) {
            out.push(format!("{at}: modelo de {words} palabras"));
        }
        let Some(of_module) = cards.get(&t.module) else {
            out.push(format!("{at}: el tema «{}» no existe", t.module));
            continue;
        };
        if !(2..=4).contains(&t.useful.len()) {
            out.push(format!("{at}: necesita de 2 a 4 expresiones"));
        }
        for u in &t.useful {
            if !of_module.iter().any(|c| c.uid == *u) {
                out.push(format!("{at}: «{u}» no es una tarjeta de su tema"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_tasks_are_valid_and_cover_the_programme() {
        let f = parse(BUNDLED_TASKS).unwrap();
        assert_eq!(problems(&f), Vec::<String>::new());
        assert_eq!(f.tasks.len(), 72);
        let pack = parse_pack(BUNDLED[0].1).unwrap();
        let programme: Vec<&str> = pack
            .modules
            .iter()
            .filter(|m| m.era.as_deref().is_some_and(|e| e.starts_with("B2 ·")))
            .map(|m| m.key.as_str())
            .collect();
        assert_eq!(programme.len(), 36);
        for key in programme {
            let n = f.tasks.iter().filter(|t| t.module == key).count();
            assert_eq!(n, 2, "{key}");
        }
    }

    #[test]
    fn useful_expressions_are_shown_as_they_are_said() {
        let all = tasks("english");
        assert_eq!(all.len(), 72);
        assert!(all.iter().all(|t| t.useful.len() >= 2));
        assert!(all
            .iter()
            .flat_map(|t| &t.useful)
            .all(|u| !u.contains('→') && !u.starts_with("en-")));
        assert!(tasks("history").is_empty());
    }

    /// The words of an expression, without the slots to fill in.
    fn said(expression: &str) -> Vec<String> {
        expression
            .to_lowercase()
            .replace("something", "")
            .replace("someone", "")
            .split(|c: char| !c.is_alphabetic() && c != '\'')
            .filter(|w| w.chars().count() > 3)
            .map(|w| w.chars().take(4).collect())
            .collect()
    }

    #[test]
    fn the_model_uses_at_least_two_of_the_expressions_it_suggests() {
        let f = parse(BUNDLED_TASKS).unwrap();
        let cards = module_cards("english");
        for t in &f.tasks {
            let model = t.model.to_lowercase();
            let used = t
                .useful
                .iter()
                .filter_map(|u| cards[&t.module].iter().find(|c| c.uid == *u))
                // A rule is used without naming it.
                .filter(|c| {
                    c.card_type == "grammar_rule" || {
                        let words = said(&wording(c));
                        let hits = words.iter().filter(|w| model.contains(*w)).count();
                        hits * 2 >= words.len()
                    }
                })
                .count();
            assert!(used >= 2, "{}: {used}", t.key);
        }
    }

    #[test]
    fn mistakes_in_a_file_are_reported() {
        let mut f = parse(BUNDLED_TASKS).unwrap();
        f.tasks.truncate(2);
        f.tasks[1].key = f.tasks[0].key.clone();
        f.tasks[1].useful = vec!["en-01-01".into()];
        f.tasks[0].model = "Too short.".into();
        f.tasks[0].module = "nope".into();
        let all = problems(&f).join("\n");
        for expected in [
            "repetida",
            "de 2 a 4",
            "no es una tarjeta",
            "2 palabras",
            "no existe",
        ] {
            assert!(all.contains(expected), "{expected}: {all}");
        }
        assert!(parse("{}").is_err());
    }
}
