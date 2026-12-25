//! Food module: recipes, planned meals, shopping and nutrition. The rules live in
//! `body_os_food`, which keeps its own database next to the main one; here they become use
//! cases of the app. If that database cannot be opened, only this module stops working.

mod costs;
mod data;
mod dishes;
mod foods;
mod history;
mod log;
mod meals;
mod nutrition;
mod on_hand;
mod pantry;
mod prep;
mod proposals;
mod recipes;
mod setup;
mod shopping;
mod store;
mod targets;
mod tastes;
mod templates;
#[cfg(test)]
pub(crate) mod testing;

pub use costs::*;
pub use data::*;
pub use dishes::*;
pub use foods::*;
pub use history::*;
pub use log::*;
pub use meals::*;
pub use nutrition::*;
pub use on_hand::*;
pub use pantry::*;
pub use prep::*;
pub use proposals::*;
pub use recipes::*;
pub use setup::*;
pub use shopping::*;
pub(crate) use store::FoodStore;
pub use targets::*;
pub use tastes::*;
pub use templates::*;

use body_os_domain::civil_date::CivilDate;
use body_os_food::domain::composition::Basis;
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::commands::{now_utc, AppState};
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

/// The same inside a use case of the engine.
fn small(id: i64) -> EngineResult<u32> {
    u32::try_from(id).map_err(|_| EngineError::State("id".into()))
}

/// `HH:MM` of the engine as minutes of the day.
fn minutes_of(hhmm: &str) -> u32 {
    let part = |r: std::ops::Range<usize>| hhmm.get(r).and_then(|x| x.parse::<u32>().ok());
    part(0..2).unwrap_or(0) * 60 + part(3..5).unwrap_or(0)
}

fn hhmm_of(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The day of the user, close to the clock of the computer.
fn check_today(today: &str) -> Result<CivilDate, AppError> {
    Ok(CivilDate::parse_local_today(today, &now_utc())?)
}

/// What a food is measured in: its values are per 100 of this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "food/")]
pub enum FoodUnit {
    G,
    Ml,
}

impl From<Basis> for FoodUnit {
    fn from(b: Basis) -> Self {
        match b {
            Basis::Per100ml => Self::Ml,
            Basis::Per100g => Self::G,
        }
    }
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
