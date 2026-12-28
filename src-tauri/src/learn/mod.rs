//! Learn module: path, guided sessions, practice, library and progress. The rules live in
//! `body_os_learn`, which keeps its own database next to the other two; here they become use
//! cases of the app. If that database cannot be opened, only this module stops working.
//!
//! What crosses to the WebView are the types of the engine, in `camelCase`; the ones that join
//! modules (the week, the state) are in `snake_case` as in the rest of the app.

mod capture;
mod data;
mod documentaries;
mod files;
mod focus;
mod goals;
mod library;
mod map;
mod methods;
mod organize;
mod path;
mod practice;
mod reports;
mod session;
mod setup;
mod sources;
mod store;
#[cfg(test)]
pub(crate) mod testing;
mod videos;
mod week;
mod workshop;

pub use capture::*;
pub use data::*;
pub use documentaries::*;
pub use focus::*;
pub use goals::*;
pub use library::*;
pub use map::*;
pub use methods::*;
pub use organize::*;
pub use path::*;
pub use practice::*;
pub use reports::*;
pub use session::*;
pub use setup::*;
pub use sources::*;
pub(crate) use store::LearnStore;
pub use videos::*;
pub use week::*;
pub use workshop::*;

use body_os_learn::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_learn::rusqlite::Connection;

use crate::commands::AppState;
use crate::error::{AppError, AppErrorKind};

const OFF: &str = "Aprender no está disponible en este equipo.";

impl From<EngineError> for AppError {
    fn from(e: EngineError) -> Self {
        match e {
            EngineError::Validation { message, issues } => Self {
                kind: AppErrorKind::Validation,
                field: issues.into_iter().next().map(|i| i.path),
                message,
            },
            EngineError::NotFound(m) | EngineError::Conflict(m) => Self::stale(m),
            other => {
                eprintln!("[plan-os] learn: {other}");
                Self::internal()
            }
        }
    }
}

/// Identifier of the engine (`i64`) as the types of the week use it.
fn id32(id: i64) -> Result<u32, AppError> {
    u32::try_from(id).map_err(|_| AppError::internal())
}

impl AppState {
    fn learn_store(&self) -> Result<&LearnStore, AppError> {
        self.learn
            .as_ref()
            .ok_or_else(|| AppError::unavailable(OFF))
    }

    /// Runs `f` on the learning database.
    pub(crate) fn learn<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> EngineResult<T>,
    ) -> Result<T, AppError> {
        self.learn_store()?.with(f)
    }
}

#[cfg(test)]
mod tests {
    use body_os_learn::error::Issue;

    use super::*;

    /// The detail of a database failure is never sent.
    #[test]
    fn engine_errors_keep_their_field_or_hide_their_detail() {
        let e: AppError =
            EngineError::issues(vec![Issue::new("title", "El título es obligatorio")]).into();
        assert_eq!(e.kind, AppErrorKind::Validation);
        assert_eq!(e.field.as_deref(), Some("title"));
        let e: AppError = EngineError::Conflict("Ha cambiado".into()).into();
        assert_eq!(
            (e.kind, e.message.as_str()),
            (AppErrorKind::Stale, "Ha cambiado")
        );
        let e: AppError = EngineError::Internal("tabla secreta".into()).into();
        assert_eq!(e, AppError::internal());
    }
}
