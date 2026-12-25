//! Pure rules of the after-video consolidation: concept merging and the card type suggested for
//! each origin. Nothing here generates text: proposals only carry what the user wrote.
use crate::domain::knowledge::normalize;

/// Merges confirmed concepts into the source's main concepts, keeping the existing spelling and
/// order and skipping empty or repeated ones (compared without case, accents or extra spaces).
pub fn merge_concepts(existing: &[String], confirmed: &[String]) -> Vec<String> {
    let mut seen: std::collections::BTreeSet<String> =
        existing.iter().map(|c| normalize(c)).collect();
    let mut out: Vec<String> = existing.to_vec();
    for c in confirmed {
        let t = c.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() {
            continue;
        }
        if seen.insert(normalize(&t)) {
            out.push(t);
        }
    }
    out
}

/// Where a proposal comes from; decides the suggested card type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Vocabulary,
    Expression,
    Person,
    Event,
    Concept,
    /// A note or a question, in the words of the user.
    Written,
    Mark,
}

/// Suggested `(domain, card type key)` — a convention. The repository replaces the key with `note`
/// when the user's catalog has no such type.
pub fn suggested_type(domain_id: &str, origin: Origin) -> &'static str {
    match (domain_id, origin) {
        ("english", Origin::Vocabulary) => "word",
        ("english", Origin::Expression) => "expression",
        ("history", Origin::Person) => "person",
        ("history", Origin::Event) => "event",
        ("history", Origin::Concept) => "concept",
        _ => "note",
    }
}

/// Which items of which activity field become proposals, and of what kind.
pub fn item_origin(activity_key: &str, field: &str) -> Option<Origin> {
    Some(match (activity_key, field) {
        ("en_vocabulary", "words") => Origin::Vocabulary,
        ("en_expressions", "expressions") => Origin::Expression,
        ("hi_people_events", "people") => Origin::Person,
        ("hi_people_events", "events") | ("hi_timeline", "events") => Origin::Event,
        _ => return None,
    })
}

/// Follow-up presets (convention, not derived from the spacing literature).
pub const FOLLOW_UP_DAYS: [u32; 3] = [1, 3, 7];

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn merging_does_not_duplicate() {
        let m = merge_concepts(
            &v(&["Pax Romana"]),
            &v(&["pax  romana", "Principado", " ", "PRINCIPADO"]),
        );
        assert_eq!(m, v(&["Pax Romana", "Principado"]));
    }

    #[test]
    fn merging_ignores_accents() {
        assert_eq!(
            merge_concepts(&v(&["República"]), &v(&["republica"])),
            v(&["República"])
        );
    }

    #[test]
    fn suggested_types_follow_the_table() {
        assert_eq!(suggested_type("english", Origin::Vocabulary), "word");
        assert_eq!(suggested_type("english", Origin::Expression), "expression");
        assert_eq!(suggested_type("history", Origin::Person), "person");
        assert_eq!(suggested_type("history", Origin::Event), "event");
        assert_eq!(suggested_type("history", Origin::Concept), "concept");
        assert_eq!(suggested_type("rhetoric", Origin::Written), "note");
        assert_eq!(suggested_type("english", Origin::Mark), "note");
        assert_eq!(suggested_type("custom", Origin::Concept), "note");
    }

    #[test]
    fn only_list_fields_of_known_activities_make_proposals() {
        assert_eq!(
            item_origin("en_vocabulary", "words"),
            Some(Origin::Vocabulary)
        );
        assert_eq!(item_origin("hi_timeline", "events"), Some(Origin::Event));
        assert_eq!(
            item_origin("hi_people_events", "people"),
            Some(Origin::Person)
        );
        assert_eq!(item_origin("rh_claims", "claims"), None);
        assert_eq!(item_origin("en_pronunciation_obs", "words"), None);
    }
}
