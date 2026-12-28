//! Body OS domain: pure models and rules. No Tauri, no SQL.
//!
//! Anatomy (`anatomy`) is deliberately independent from the user profile and from
//! any future exercise or measurement module: other modules reference regions by id.
//!
//! IPC types derive `ts_rs::TS`; `cargo test` exports them to `src/ipc/bindings`
//! (see `.cargo/config.toml`).

#[macro_use]
mod vocab;

pub mod anatomy;
pub mod assessment;
pub mod calendar;
pub mod calendar_sync;
pub mod civil_date;
pub mod dashboard;
pub mod error;
pub mod exercise;
pub mod goals;
pub mod guides;
pub mod padel;
pub mod plan;
pub mod preferences;
pub mod profile;
pub mod recommend;
pub mod report;
pub mod units;
pub mod volume;
pub mod week;
pub mod workout;

pub use error::ValidationError;
