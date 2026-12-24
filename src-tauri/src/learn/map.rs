//! How cards, topics and sources are connected. Only what the user said or the cards say.

use body_os_learn::db::graph::{self as repo, Graph, GraphFilter, LinkInput, LinkUpdate};
use tauri::State;

use crate::commands::AppState;
use crate::error::AppError;

#[tauri::command(async)]
pub fn learn_get_map(state: State<'_, AppState>, filter: GraphFilter) -> Result<Graph, AppError> {
    state.learn(|c| repo::get_graph(c, &filter))
}

#[tauri::command(async)]
pub fn learn_create_link(state: State<'_, AppState>, input: LinkInput) -> Result<i64, AppError> {
    state.learn(|c| repo::create_link(c, &input))
}

#[tauri::command(async)]
pub fn learn_update_link(
    state: State<'_, AppState>,
    id: i64,
    input: LinkUpdate,
) -> Result<(), AppError> {
    state.learn(|c| repo::update_link(c, id, &input))
}

#[tauri::command(async)]
pub fn learn_remove_link(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    state.learn(|c| repo::remove_link(c, id))
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::super::organize::tests::card;
    use super::super::testing::ready;
    use super::*;

    fn around(s: &AppState, id: i64) -> Vec<(String, bool)> {
        let f: GraphFilter = serde_json::from_value(json!({
            "center": {"kind": "card", "id": id}, "hops": 1
        }))
        .unwrap();
        let g = s.learn(|c| repo::get_graph(c, &f)).unwrap();
        g.edges
            .into_iter()
            .map(|e| (e.explanation, e.cross_domain))
            .collect()
    }

    fn link(from: i64, to: i64, relation: &str) -> LinkInput {
        let node = |id: i64| -> Value { json!({"kind": "card", "id": id}) };
        serde_json::from_value(json!({
            "from": node(from), "to": node(to), "relationType": relation,
            "explanation": "Convence por su carácter"
        }))
        .unwrap()
    }

    #[test]
    fn a_link_between_domains_is_seen_from_both_cards() {
        let s = ready();
        let speech = card(&s, "Discurso fúnebre de Pericles", "history", json!({}));
        let ethos = card(&s, "Ethos", "rhetoric", json!({}));
        let (a, b) = (speech.card.id, ethos.card.id);
        assert!(around(&s, a).is_empty(), "la app no inventa conexiones");
        let id = s
            .learn(|c| repo::create_link(c, &link(a, b, "example_of")))
            .unwrap();
        let expected = [("Convence por su carácter".to_string(), true)];
        assert_eq!(around(&s, a), expected);
        assert_eq!(around(&s, b), expected);
        let again = s.learn(|c| repo::create_link(c, &link(a, b, "example_of")));
        assert!(again.is_err(), "la misma conexión no se repite");
        s.learn(|c| repo::remove_link(c, id)).unwrap();
        assert!(around(&s, a).is_empty());
    }
}
