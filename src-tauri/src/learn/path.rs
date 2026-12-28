//! The path of topics of each domain and adding them to the library.

use body_os_learn::db::lesson::{add_all_modules, add_module, ModuleAdded};
use body_os_learn::db::starter_pack::{self as sp, ModuleStatus, StarterPath, TopicCard};
use body_os_learn::domain::documentary::{catalog, offered_on, Documentary};
use body_os_learn::error::AppError as EngineError;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::commands::AppState;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Topic {
    pub domain_id: String,
    pub domain_name: String,
    #[serde(flatten)]
    pub module: ModuleStatus,
    pub cards: Vec<TopicCard>,
    pub documentaries: Vec<Documentary>,
}

impl AppState {
    pub fn learn_topic(&self, domain_id: &str, module_key: &str) -> Result<Topic, AppError> {
        self.learn(|c| {
            let gone = || EngineError::NotFound("Este tema ya no existe.".into());
            let path = sp::get_path(c)?;
            let domain = path
                .domains
                .into_iter()
                .find(|d| d.domain_id == domain_id)
                .ok_or_else(gone)?;
            let module = domain
                .modules
                .into_iter()
                .find(|m| m.key == module_key)
                .ok_or_else(gone)?;
            let cards = sp::topic_cards(c, domain_id, module_key)?;
            let today: String = c.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?;
            let documentaries = offered_on(catalog().map_err(EngineError::Internal)?, &today)
                .items
                .into_iter()
                .filter(|d| d.modules.iter().any(|m| m == module_key))
                .collect();
            Ok(Topic {
                domain_id: domain.domain_id,
                domain_name: domain.name,
                module,
                cards,
                documentaries,
            })
        })
    }
}

#[tauri::command(async)]
pub fn learn_get_path(state: State<'_, AppState>) -> Result<StarterPath, AppError> {
    state.learn(|c| sp::get_path(c))
}

#[tauri::command(async)]
pub fn learn_get_topic(
    state: State<'_, AppState>,
    domain_id: String,
    module_key: String,
) -> Result<Topic, AppError> {
    state.learn_topic(&domain_id, &module_key)
}

#[tauri::command(async)]
pub fn learn_add_topic(
    state: State<'_, AppState>,
    domain_id: String,
    module_key: String,
) -> Result<ModuleAdded, AppError> {
    state.learn(|c| add_module(c, &domain_id, &module_key))
}

#[tauri::command(async)]
pub fn learn_add_all_topics(state: State<'_, AppState>) -> Result<ModuleAdded, AppError> {
    state.learn(add_all_modules)
}

#[cfg(test)]
mod tests {
    use body_os_learn::db::knowledge::{open_item, update_item};

    use body_os_learn::domain::study_settings::StudySettings;

    use super::super::testing::{answers, ready};
    use super::*;
    use crate::error::AppErrorKind;

    fn first(s: &AppState, domain: &str) -> String {
        let p = s.learn(|c| sp::get_path(c)).unwrap();
        let d = p.domains.iter().find(|d| d.domain_id == domain).unwrap();
        d.next.as_ref().unwrap().key.clone()
    }

    #[test]
    fn a_topic_is_added_once_and_an_edited_card_stays() {
        let s = ready();
        let key = first(&s, "history");
        let t = s.learn_topic("history", &key).unwrap();
        assert_eq!(t.cards.len(), t.module.card_count);
        assert!(t.cards.iter().all(|c| c.item_id.is_none() && !c.known));

        let added = s.learn(|c| add_module(c, "history", &key)).unwrap();
        assert_eq!(added.created, t.cards.len());
        let t = s.learn_topic("history", &key).unwrap();
        let id = t.cards[0].item_id.unwrap();
        s.learn(|c| {
            let card = open_item(c, id)?;
            let mut content = card.content;
            content.title = "Con mis palabras".into();
            update_item(c, id, card.current_version, &content)
        })
        .unwrap();
        let again = s.learn(|c| add_module(c, "history", &key)).unwrap();
        assert_eq!(again.created, 0);
        let t = s.learn_topic("history", &key).unwrap();
        assert_eq!(t.cards[0].title, "Con mis palabras");
        assert!(t.cards.iter().all(|c| !c.known), "añadir no es saber");
    }

    #[test]
    fn a_topic_brings_its_documentaries() {
        let s = ready();
        let (d, key) = catalog()
            .unwrap()
            .items
            .iter()
            .find_map(|d| Some((d, d.modules.first()?)))
            .unwrap();
        let t = s.learn_topic(&d.domain_id, key).unwrap();
        assert!(t.documentaries.iter().any(|x| x.key == d.key));
    }

    #[test]
    fn an_unknown_topic_is_out_of_date() {
        let s = ready();
        for (d, m) in [("history", "nada"), ("nada", "nada")] {
            assert_eq!(s.learn_topic(d, m).unwrap_err().kind, AppErrorKind::Stale);
        }
    }

    #[test]
    fn everything_can_be_added_and_none_counts_as_known() {
        let s = ready();
        let all = [
            "english",
            "history",
            "rhetoric",
            "humor",
            "core-economics",
            "core-science",
            "core-philosophy",
            "core-music-production",
        ];
        let settings = StudySettings {
            domains: all.map(String::from).to_vec(),
            ..answers()
        };
        s.learn_save_settings(&settings, false).unwrap();
        assert_eq!(s.learn(add_all_modules).unwrap().created, 2041);
        let p = s.learn(|c| sp::get_path(c)).unwrap();
        assert!(p
            .domains
            .iter()
            .flat_map(|d| &d.modules)
            .all(|m| m.imported && m.remembered == 0));
        assert_eq!(s.learn(add_all_modules).unwrap().created, 0);
    }
}
