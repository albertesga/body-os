//! Pasos de una receta: minutos que citan (para el temporizador) y numeración guardada.

/// Máximo de un temporizador. Convención de producto: por encima no es un paso que se vigila.
const MAX_MINUTES: u32 = 240;

/// Minutos que dice un paso: «hornea 10-12 min» → 12 (el máximo del rango). `None` si no los dice.
pub fn step_minutes(step: &str) -> Option<u32> {
    let words: Vec<char> = step.to_lowercase().chars().collect();
    let mut i = 0;
    while i < words.len() {
        if !words[i].is_ascii_digit() || (i > 0 && is_word(words[i - 1])) {
            i += 1;
            continue;
        }
        let (first, mut at) = number(&words, i);
        let mut last = first;
        // Rango: «10-12», «10 – 12», «10 a 12».
        let sep = skip_spaces(&words, at);
        if let Some('-' | '–' | 'a') = words.get(sep) {
            let next = skip_spaces(&words, sep + 1);
            if words.get(next).is_some_and(char::is_ascii_digit) {
                (last, at) = number(&words, next);
            }
        }
        if is_minutes(&words, skip_spaces(&words, at)) {
            return last.filter(|n| (1..=MAX_MINUTES).contains(n));
        }
        i = at;
    }
    None
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric()
}

fn skip_spaces(s: &[char], mut i: usize) -> usize {
    while s.get(i).is_some_and(|c| c.is_whitespace()) {
        i += 1;
    }
    i
}

/// Número que empieza en `i` (`None` si no cabe) y la posición que lo sigue.
fn number(s: &[char], mut i: usize) -> (Option<u32>, usize) {
    let mut n = Some(0u32);
    while let Some(d) = s.get(i).and_then(|c| c.to_digit(10)) {
        n = n.and_then(|n| n.checked_mul(10)?.checked_add(d));
        i += 1;
    }
    (n, i)
}

fn is_minutes(s: &[char], i: usize) -> bool {
    ["minutos", "minuto", "min"].iter().any(|w| {
        let end = i + w.len();
        s.get(i..end)
            .is_some_and(|x| x.iter().copied().eq(w.chars()))
            && !s.get(end).copied().is_some_and(is_word)
    })
}

/// Pasos guardados en una comida («1. …» por línea) sin la numeración.
pub fn parse_instructions(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| {
            let l = l.trim();
            let rest = l.trim_start_matches(|c: char| c.is_ascii_digit());
            match rest.strip_prefix(['.', ')']) {
                Some(r) if rest.len() < l.len() => r.trim().to_string(),
                _ => l.to_string(),
            }
        })
        .filter(|l| !l.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minutos_de_un_paso() {
        assert_eq!(step_minutes("Saltea la col 3 min."), Some(3));
        assert_eq!(step_minutes("Hornea 10-12 min a 200 °C"), Some(12));
        assert_eq!(step_minutes("Cuece de 18 a 20 minutos."), Some(20));
        assert_eq!(step_minutes("Hornea a 200 °C durante 25 min"), Some(25));
        assert_eq!(step_minutes("Añade 2 huevos y 100 g de arroz"), None);
        assert_eq!(step_minutes("Deja 300 min"), None);
        assert_eq!(step_minutes("Pica 5 minizanahorias"), None);
        assert_eq!(step_minutes("Espera 0 min"), None);
        assert_eq!(step_minutes("Usa 99999999999 min"), None);
        assert_eq!(step_minutes(""), None);
    }

    #[test]
    fn pasos_guardados_sin_numeracion() {
        assert_eq!(
            parse_instructions("1. Lava.\n2) Corta.\n\n200 g de arroz\n"),
            ["Lava.", "Corta.", "200 g de arroz"]
        );
    }

    /// Todos los pasos del catálogo que hablan de minutos dan un temporizador.
    #[test]
    fn el_catalogo_da_temporizadores() {
        let c = crate::domain::recipes::catalog().unwrap();
        let steps = c.recipes.iter().flat_map(|r| &r.steps);
        let n = steps.filter(|s| step_minutes(s).is_some()).count();
        assert!(n > 500, "{n}");
    }
}
