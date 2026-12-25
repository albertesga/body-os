//! Food module: recipes, planned meals, shopping and nutrition. The rules live in
//! `body_os_food`, which keeps its own database next to the main one; here they become use
//! cases of the app. If that database cannot be opened, only this module stops working.

mod meals;
mod nutrition;
mod recipes;
mod setup;
mod shopping;
mod store;
#[cfg(test)]
pub(crate) mod testing;

pub use meals::*;
pub use nutrition::*;
pub use recipes::*;
pub use setup::*;
pub use shopping::*;
pub(crate) use store::FoodStore;

use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;

use crate::commands::AppState;
use crate::error::{AppError, AppErrorKind};

const OFF: &str = "Comida no está disponible en este equipo.";

/// `energyKcal` → `energy_kcal`: the names of the fields the WebView knows.
fn snake(field: &str) -> String {
    let mut out = String::with_capacity(field.len() + 4);
    for c in field.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

impl From<EngineError> for AppError {
    fn from(e: EngineError) -> Self {
        match e {
            EngineError::Validation { field, message } => Self {
                kind: AppErrorKind::Validation,
                field: Some(snake(&field)),
                message,
            },
            EngineError::FutureSchema { .. } => Self::unavailable(
                "Los datos de Comida son de una versión más nueva. Actualiza Plan OS para abrirlos; no se ha modificado nada.",
            ),
            other => {
                eprintln!("[plan-os] food: {other}");
                Self::internal()
            }
        }
    }
}

/// Identifier of the engine (`i64`) as the WebView uses it.
fn id32(id: i64) -> Result<u32, AppError> {
    u32::try_from(id).map_err(|_| AppError::internal())
}

/// `HH:MM` of the engine as minutes of the day.
fn minutes_of(hhmm: &str) -> u32 {
    let part = |r: std::ops::Range<usize>| hhmm.get(r).and_then(|x| x.parse::<u32>().ok());
    part(0..2).unwrap_or(0) * 60 + part(3..5).unwrap_or(0)
}

fn hhmm_of(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

impl AppState {
    fn food_store(&self) -> Result<&FoodStore, AppError> {
        self.food.as_ref().ok_or_else(|| AppError::unavailable(OFF))
    }

    /// Runs `f` on the food database.
    fn food<T>(&self, f: impl FnOnce(&mut Connection) -> EngineResult<T>) -> Result<T, AppError> {
        self.food_store()?.with(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_hours_cross_the_boundary() {
        assert_eq!(snake("energyKcal"), "energy_kcal");
        assert_eq!(snake("times.1"), "times.1");
        assert_eq!((minutes_of("08:30"), minutes_of("x")), (510, 0));
        assert_eq!(hhmm_of(1275), "21:15");
    }

    /// The detail of a database failure is never sent.
    #[test]
    fn engine_errors_keep_their_field_or_hide_their_detail() {
        let e: AppError = EngineError::validation("timeHhmm", "Hora no válida.").into();
        assert_eq!(e.kind, AppErrorKind::Validation);
        assert_eq!(e.field.as_deref(), Some("time_hhmm"));
        let e: AppError = EngineError::State("tabla secreta".into()).into();
        assert_eq!(e, AppError::internal());
        let e: AppError = EngineError::FutureSchema {
            found: 99,
            supported: 12,
        }
        .into();
        assert!(e.kind == AppErrorKind::Unavailable && e.message.contains("Actualiza Plan OS"));
    }
}
