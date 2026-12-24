//! Learn module engine: cards, spaced repetition, guided sessions, documentaries, sources and
//! analytics of Learn OS, with its own SQLite database. No Tauri and no network. It comes from
//! `albertesga/learn-os` (commit abf2f0d); its types are serialized in `camelCase` and the ones the
//! WebView uses are exported to `src/ipc/bindings/learn/`.
pub mod db;
pub mod domain;
pub mod error;

/// The app shares the connection and its errors.
pub use rusqlite;
