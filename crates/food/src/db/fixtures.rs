//! Base de datos de prueba con los alimentos del primer arranque. Solo para tests.
use std::sync::OnceLock;

use rusqlite::Connection;

use super::open_in_memory;
use crate::first_run::first_run_import;

/// BD con Foundation + SR Legacy importadas (las bases del primer arranque).
pub fn imported() -> &'static std::sync::Mutex<Connection> {
    static DB: OnceLock<std::sync::Mutex<Connection>> = OnceLock::new();
    DB.get_or_init(|| {
        let c = open_in_memory();
        first_run_import(&c, &crate::first_run::FIRST_RUN).unwrap();
        std::sync::Mutex::new(c)
    })
}

/// Copia independiente de `imported()`, para pruebas que escriben.
pub fn imported_copy() -> Connection {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("foodos-test-{}-{n}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    imported()
        .lock()
        .unwrap()
        .execute("VACUUM INTO ?1", [path.to_str().unwrap()])
        .unwrap();
    let c = Connection::open(&path).unwrap();
    // Con el diario en memoria se puede borrar ya el fichero: vive hasta cerrar la conexión.
    c.execute_batch(
        "PRAGMA journal_mode = MEMORY; PRAGMA foreign_keys = ON; PRAGMA recursive_triggers = ON;",
    )
    .unwrap();
    let _ = std::fs::remove_file(&path);
    c
}
