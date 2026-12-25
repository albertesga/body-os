//! Checks a written answer against the accepted ones without any AI: case, accents, punctuation,
//! leading articles and parenthetical notes do not matter, any of the listed meanings is valid and
//! a slight typo is forgiven. Tolerances are product conventions, not evidence.
use serde::Serialize;
use ts_rs::TS;

use super::knowledge::normalize;

pub const GIVEN_MAX: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum Verdict {
    Correct,
    /// Accepted with a slight typo: the right form is shown.
    Typo,
    Wrong,
}

const ARTICLES: [&str; 11] = [
    "the", "a", "an", "to", "el", "la", "los", "las", "un", "una", "lo",
];

/// Text without parenthetical notes, e.g. "dejar (un hábito)" → "dejar ".
fn without_notes(s: &str) -> String {
    let mut depth = 0u32;
    s.chars()
        .filter(|c| match c {
            '(' | '[' => {
                depth += 1;
                false
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => depth == 0,
        })
        .collect()
}

/// Comparable form: lowercase, no accents, no punctuation, no leading article.
pub fn canonical(s: &str) -> String {
    let plain: String = normalize(&without_notes(s))
        .chars()
        .filter(|c| !matches!(c, '\'' | '’'))
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let mut words: Vec<&str> = plain.split_whitespace().collect();
    if words.len() > 1 && ARTICLES.contains(&words[0]) {
        words.remove(0);
    }
    words.join(" ")
}

/// Marks of a whole sentence: its commas do not separate meanings.
const SENTENCE_MARKS: [char; 7] = ['.', '…', '?', '¿', '!', '¡', ':'];
/// Slashes expanded inside one text; beyond that it is taken as it is.
const SLASHES_MAX: usize = 3;

/// "a / b" gives both; a slash inside a word ("es/está") gives the text with each of them.
fn alternatives(text: &str) -> Vec<String> {
    fn inside(text: &str, left: usize) -> Vec<String> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let at = words
            .iter()
            .position(|w| w.contains('/') && w.split('/').all(|x| !x.is_empty()));
        match at.filter(|_| left > 0) {
            None => vec![words.join(" ")],
            Some(i) => words[i]
                .split('/')
                .flat_map(|alt| {
                    let mut one = words.clone();
                    one[i] = alt;
                    inside(&one.join(" "), left - 1)
                })
                .collect(),
        }
    }
    if text.matches('/').count() > SLASHES_MAX {
        return vec![text.trim().to_string()];
    }
    text.split(" / ")
        .flat_map(|t| inside(t, SLASHES_MAX))
        .collect()
}

fn distinct(texts: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    texts
        .into_iter()
        .filter(|t| {
            let c = canonical(t);
            !c.is_empty() && seen.insert(c)
        })
        .collect()
}

/// Every wording of a term: the whole text and each one separated by " / ".
pub fn wordings(term: &str) -> Vec<String> {
    let mut out = vec![term.trim().to_string()];
    out.extend(alternatives(term));
    distinct(out)
}

/// Every meaning listed in a translation. Commas separate meanings only outside whole sentences:
/// "conseguir, recibir" has two, "¿Puedes repetirlo, por favor?" has one.
pub fn meanings(text: &str) -> Vec<String> {
    let clean = without_notes(text);
    let mut out = vec![clean.trim().to_string()];
    for alt in alternatives(&clean) {
        if !alt.contains(SENTENCE_MARKS) {
            out.extend(alt.split([',', ';', '·']).map(|x| x.trim().to_string()));
        }
        out.push(alt);
    }
    distinct(out)
}

/// Edits (insert, delete, replace, swap of neighbours) between two texts.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = best;
        }
    }
    d[a.len()][b.len()]
}

/// Edits forgiven in one word (convention). Short words, figures and Roman numerals must be exact:
/// "off" is not a slip for "of", nor "1493" for "1492".
fn tolerance(word: &str) -> usize {
    let exact =
        word.contains(|c: char| c.is_ascii_digit()) || word.chars().all(|c| "ivxlcdm".contains(c));
    match word.chars().count() {
        _ if exact => 0,
        0..=4 => 0,
        5..=8 => 1,
        _ => 2,
    }
}

/// Edits forgiven in the whole answer (convention).
const EDITS_MAX: usize = 2;

fn is_typo(valid: &str, given: &str) -> bool {
    if valid.replace(' ', "") == given.replace(' ', "") {
        return true;
    }
    let (v, g): (Vec<&str>, Vec<&str>) = (valid.split(' ').collect(), given.split(' ').collect());
    if v.len() != g.len() {
        return false;
    }
    let mut total = 0;
    v.iter().zip(&g).all(|(v, g)| {
        let d = distance(v, g);
        total += d;
        d <= tolerance(v) && total <= EDITS_MAX
    })
}

/// `accepted` holds every valid wording. `others` are answers of the user's other cards: matching
/// one of them is never "a typo".
pub fn check(accepted: &[String], given: &str, others: &[String]) -> Verdict {
    let g = canonical(given);
    if g.is_empty() {
        return Verdict::Wrong;
    }
    let valid: Vec<String> = accepted
        .iter()
        .map(|a| canonical(a))
        .filter(|v| !v.is_empty())
        .collect();
    if valid.contains(&g) {
        return Verdict::Correct;
    }
    // Several of the accepted meanings at once.
    let parts: Vec<String> = given
        .split([',', ';', '/'])
        .map(canonical)
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() > 1 && parts.iter().all(|p| valid.contains(p)) {
        return Verdict::Correct;
    }
    if others.iter().any(|o| canonical(o) == g) {
        return Verdict::Wrong;
    }
    if valid.iter().any(|v| is_typo(v, &g)) {
        Verdict::Typo
    } else {
        Verdict::Wrong
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answer of a card with this translation.
    fn ok(meaning: &str, given: &str) -> Verdict {
        check(&meanings(meaning), given, &[])
    }

    fn exact(text: &str, given: &str) -> Verdict {
        check(&[text.to_string()], given, &[])
    }

    #[test]
    fn case_accents_articles_and_notes_do_not_matter() {
        assert_eq!(ok("rendirse, dejar (un hábito)", "Dejar"), Verdict::Correct);
        assert_eq!(ok("to make ends meet", "make ends meet"), Verdict::Correct);
        assert_eq!(ok("Relación", "la relacion"), Verdict::Correct);
        assert_eq!(ok("What do you do?", "what do you do"), Verdict::Correct);
        assert_eq!(ok("Don't mention it", "dont mention it"), Verdict::Correct);
    }

    #[test]
    fn any_listed_meaning_is_valid() {
        for m in [
            "enterarse",
            "averiguar",
            "enterarse, averiguar",
            "averiguar, enterarse",
        ] {
            assert_eq!(ok("enterarse, averiguar", m), Verdict::Correct, "{m}");
        }
        assert_eq!(
            ok("enterarse, averiguar", "enterarse, comer"),
            Verdict::Wrong
        );
        assert_eq!(ok("encender / apagar", "apagar"), Verdict::Correct);
        assert_eq!(ok("La gente es/está", "la gente está"), Verdict::Correct);
        assert_eq!(ok("hacer (crear, producir)", "hacer"), Verdict::Correct);
        assert_eq!(ok("hacer (crear, producir)", "producir"), Verdict::Wrong);
    }

    #[test]
    fn half_a_sentence_is_not_an_answer() {
        let s = "¿Puedes repetirlo, por favor?";
        assert_eq!(ok(s, "por favor"), Verdict::Wrong);
        assert_eq!(ok(s, "puedes repetirlo por favor"), Verdict::Correct);
        assert_eq!(ok("Me gustaría … / Quería …", "quería"), Verdict::Correct);
        // A dictation or a term with commas has one wording only.
        assert_eq!(exact("Yes, I do.", "yes"), Verdict::Wrong);
        assert_eq!(wordings("Sorry to interrupt, but…").len(), 1);
        assert_eq!(wordings("say / tell"), ["say / tell", "say", "tell"]);
    }

    #[test]
    fn slight_typos_are_accepted_and_reported() {
        assert_eq!(exact("to get along with", "get alnog with"), Verdict::Typo);
        assert_eq!(exact("make ends meet", "makeends meet"), Verdict::Typo);
        assert_eq!(ok("averiguar", "averigaur"), Verdict::Typo);
        assert_eq!(ok("dejar", "dehar"), Verdict::Typo);
        assert_eq!(ok("dejar", "bajar"), Verdict::Wrong);
    }

    #[test]
    fn another_particle_figure_or_century_is_not_a_typo() {
        assert_eq!(exact("run out of", "run out off"), Verdict::Wrong);
        assert_eq!(exact("look after", "look at"), Verdict::Wrong);
        assert_eq!(exact("then", "than"), Verdict::Wrong);
        assert_eq!(exact("Paz de 1648", "paz de 1649"), Verdict::Wrong);
        assert_eq!(exact("Luis XVIII", "Luis XVII"), Verdict::Wrong);
    }

    #[test]
    fn another_card_is_never_a_typo() {
        let others = vec!["look after".to_string()];
        assert_eq!(
            check(&["look afterr".into()], "look after", &others),
            Verdict::Wrong
        );
    }

    #[test]
    fn empty_is_wrong() {
        assert_eq!(ok("algo", "  "), Verdict::Wrong);
        assert_eq!(ok("", "algo"), Verdict::Wrong);
    }

    #[test]
    fn many_slashes_do_not_multiply() {
        assert!(wordings(&"a/b ".repeat(200)).len() <= 2);
    }
}
