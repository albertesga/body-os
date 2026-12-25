//! Motor de Comida: dominio nutricional, recetas, planificador, compra y registros de Food OS,
//! con su propia base SQLite. Sin Tauri y sin red. Procede de `albertesga/food-os` (commit
//! 2aeb696); por eso sus comentarios y pruebas están en español y sus tipos se serializan en
//! `camelCase`. La app no los expone tal cual: `src-tauri/src/food` los traduce a sus contratos.
pub mod db;
pub mod domain;
pub mod error;
pub mod first_run;
pub mod handlers;
pub mod import;
pub mod setup;
pub mod videos;

/// La app comparte la conexión y sus errores.
pub use rusqlite;
