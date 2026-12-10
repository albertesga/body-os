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
pub mod error;
pub mod exercise;
pub mod profile;

pub use error::ValidationError;
