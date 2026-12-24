//! Documentaries and films of the bundled catalog. The WebView names them by their key: the
//! addresses are looked up here, and only the ones of the catalog can be opened.

use body_os_domain::ValidationError;
use body_os_learn::domain::documentary::{catalog, offered_on, page_of, Catalog, Documentary};
use body_os_learn::error::AppError as EngineError;
use serde::Deserialize;
use tauri::State;
use ts_rs::TS;

use crate::commands::AppState;
use crate::error::AppError;
use crate::tutorials::{open_in_browser, videos_off};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DocumentaryPage {
    /// Where it can be watched.
    Watch,
    /// Its page in FilmAffinity.
    Info,
}

fn bundled() -> Result<&'static Catalog, AppError> {
    catalog().map_err(|e| {
        eprintln!("[plan-os] documentaries: {e}");
        AppError::internal()
    })
}

fn documentary(key: &str) -> Result<&'static Documentary, AppError> {
    bundled()?
        .items
        .iter()
        .find(|d| d.key == key)
        .ok_or_else(|| ValidationError::new("key", "Este documental no está en la app.").into())
}

/// Video id of `https://www.youtube.com/watch?v=<id>`, the only form the catalog has.
pub(crate) fn youtube_id(d: &Documentary) -> Option<&str> {
    let id = d
        .watch
        .as_ref()?
        .url
        .strip_prefix("https://www.youtube.com/watch?v=")?;
    body_os_domain::exercise::is_youtube_id(id).then_some(id)
}

/// `true` for a video of the catalog: the local player page answers for it.
pub(crate) fn is_documentary_video(id: &str) -> bool {
    catalog().is_ok_and(|c| c.items.iter().filter_map(youtube_id).any(|x| x == id))
}

impl AppState {
    pub fn learn_documentaries(&self) -> Result<Catalog, AppError> {
        let today: String = self.learn(|c| {
            c.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))
                .map_err(EngineError::from)
        })?;
        Ok(offered_on(bundled()?, &today))
    }

    /// Address of the local page that plays a documentary.
    pub fn learn_documentary_player(&self, key: &str) -> Result<String, AppError> {
        let id = youtube_id(documentary(key)?).ok_or_else(|| {
            ValidationError::new("key", "Este documental no se puede ver dentro de la app.")
        })?;
        self.player_url(id)
    }

    /// Address a page of a documentary is opened with in the browser.
    pub fn learn_documentary_page(
        &self,
        key: &str,
        page: DocumentaryPage,
    ) -> Result<&'static str, AppError> {
        let d = documentary(key)?;
        let url = match page {
            DocumentaryPage::Watch if !self.app_preferences()?.online_videos => {
                return Err(videos_off())
            }
            DocumentaryPage::Watch => d.watch.as_ref().map(|w| w.url.as_str()),
            DocumentaryPage::Info => page_of(bundled()?, key),
        };
        url.ok_or_else(|| {
            ValidationError::new("key", "Este documental no tiene esa página.").into()
        })
    }
}

#[tauri::command(async)]
pub fn learn_list_documentaries(state: State<'_, AppState>) -> Result<Catalog, AppError> {
    state.learn_documentaries()
}

#[tauri::command(async)]
pub fn learn_get_documentary_player(
    state: State<'_, AppState>,
    key: String,
) -> Result<String, AppError> {
    state.learn_documentary_player(&key)
}

#[tauri::command(async)]
pub fn learn_open_documentary_page(
    state: State<'_, AppState>,
    key: String,
    page: DocumentaryPage,
) -> Result<(), AppError> {
    open_in_browser(state.learn_documentary_page(&key, page)?)
}

#[cfg(test)]
mod tests {
    use body_os_domain::preferences::AppPreferences;

    use super::super::testing::ready;
    use super::*;
    use crate::error::AppErrorKind;

    fn some(f: impl Fn(&Documentary) -> bool) -> &'static Documentary {
        catalog().unwrap().items.iter().find(|d| f(d)).unwrap()
    }

    #[test]
    fn only_the_keys_of_the_catalog_open_something() {
        let s = ready();
        let playable = some(|d| youtube_id(d).is_some());
        let id = youtube_id(playable).unwrap();
        assert!(is_documentary_video(id) && !is_documentary_video("AAAAAAAAAAA"));
        for key in ["nope", id, "https://example.com", ""] {
            for r in [
                s.learn_documentary_player(key),
                s.learn_documentary_page(key, DocumentaryPage::Watch)
                    .map(Into::into),
                s.learn_documentary_page(key, DocumentaryPage::Info)
                    .map(Into::into),
            ] {
                assert_eq!(r.unwrap_err().kind, AppErrorKind::Validation, "{key}");
            }
        }
        let url = s.learn_documentary_player(&playable.key).unwrap();
        assert!(url.starts_with("http://localhost:") && url.ends_with(id));
    }

    #[test]
    fn a_film_opens_its_page_and_is_not_played_here() {
        let s = ready();
        let film = some(|d| d.watch.is_none() && d.filmaffinity.is_some());
        assert!(s.learn_documentary_player(&film.key).is_err());
        assert!(s
            .learn_documentary_page(&film.key, DocumentaryPage::Watch)
            .is_err());
        let url = s
            .learn_documentary_page(&film.key, DocumentaryPage::Info)
            .unwrap();
        assert!(url.starts_with("https://www.filmaffinity.com/"));
    }

    #[test]
    fn with_the_videos_off_the_list_stays_and_nothing_is_watched() {
        let s = ready();
        s.save_app_preferences(
            AppPreferences {
                online_videos: false,
            },
            "2026-12-23T10:00:00Z",
        )
        .unwrap();
        assert!(!s.learn_documentaries().unwrap().items.is_empty());
        let d = some(|d| youtube_id(d).is_some());
        for r in [
            s.learn_documentary_player(&d.key),
            s.learn_documentary_page(&d.key, DocumentaryPage::Watch)
                .map(Into::into),
        ] {
            assert_eq!(r.unwrap_err().field.as_deref(), Some("online_videos"));
        }
    }
}
