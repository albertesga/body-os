//! Copia completa de Comida, su restauración y el borrado de todo.
//!
//! Una copia es un ZIP con `manifest.json` (formato, versión del esquema y SHA-256) y `db.sqlite`,
//! una instantánea coherente (`VACUUM INTO`). Restaurar nunca mezcla: el fichero se comprueba
//! entero, se pone al día aparte de los datos vivos, se guarda lo que hay ahora y solo entonces la
//! base se reemplaza en un único paso de copia de SQLite.
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

use rusqlite::backup::{Backup, StepResult};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::{configure, migrate, migrate_to, repo, schema_version, user_version};
use crate::error::{AppError, AppResult};

pub const EXTENSION: &str = "foodbackup";
const FORMAT: &str = "plan-os.food-backup";
const FORMAT_VERSION: u32 = 1;
const MANIFEST: &str = "manifest.json";
const DB: &str = "db.sqlite";
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
/// Lo que puede ocupar la base descomprimida. Con todos los alimentos son unos 65 MB: esto solo
/// para un fichero que no es lo que dice.
const MAX_DB_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub format_version: u32,
    pub app_version: String,
    pub schema_version: i64,
    /// ISO 8601 en UTC.
    pub created_at: String,
    pub db_sha256: String,
    pub db_bytes: u64,
}

fn refused(message: impl Into<String>) -> AppError {
    AppError::validation("file", message)
}

fn not_a_copy() -> AppError {
    refused("El archivo no es una copia de Comida.")
}

fn damaged() -> AppError {
    refused("La copia está dañada o la ha cambiado otro programa.")
}

/// Un fallo del disco: el detalle va al registro, no a la pantalla.
fn disk(e: impl std::fmt::Display) -> AppError {
    AppError::State(format!("copia de Comida: {e}"))
}

/// Copia `r` en `w` y devuelve su SHA-256 y su tamaño.
fn copy_hashed(r: &mut impl Read, w: &mut impl Write) -> io::Result<(String, u64)> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        w.write_all(&buf[..n])?;
        total += n as u64;
    }
    Ok((hex(&hasher.finalize()), total))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Guarda una copia en `dest`: se escribe aparte y se le pone el nombre al terminar.
pub fn create(conn: &Connection, dest: &Path) -> AppResult<Manifest> {
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let work = body_os_adopt::work_dir().map_err(disk)?;
    let snapshot = work.path().join(DB);
    conn.execute("VACUUM INTO ?1", [snapshot.to_string_lossy().as_ref()])?;

    let tmp = tempfile::NamedTempFile::new_in(parent).map_err(disk)?;
    let mut zip = ZipWriter::new(tmp.reopen().map_err(disk)?);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file(DB, opts.large_file(true)).map_err(disk)?;
    let mut db = File::open(&snapshot).map_err(disk)?;
    let (db_sha256, db_bytes) = copy_hashed(&mut db, &mut zip).map_err(disk)?;
    let manifest = Manifest {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        app_version: env!("CARGO_PKG_VERSION").into(),
        // La copia de antes de actualizar lleva la base sin migrar.
        schema_version: user_version(conn)?,
        created_at: repo::now(conn)?,
        db_sha256,
        db_bytes,
    };
    zip.start_file(MANIFEST, opts).map_err(disk)?;
    zip.write_all(&serde_json::to_vec_pretty(&manifest)?)
        .map_err(disk)?;
    zip.finish().map_err(disk)?;
    tmp.persist(dest).map_err(|e| disk(e.error))?;
    Ok(manifest)
}

fn open_archive(path: &Path) -> AppResult<(ZipArchive<File>, Manifest)> {
    let file = File::open(path).map_err(|_| refused("No se ha podido leer el archivo."))?;
    let mut zip = ZipArchive::new(file).map_err(|_| not_a_copy())?;
    let mut text = Vec::new();
    zip.by_name(MANIFEST)
        .map_err(|_| not_a_copy())?
        .take(MAX_MANIFEST_BYTES)
        .read_to_end(&mut text)
        .map_err(|_| damaged())?;
    let m: Manifest = serde_json::from_slice(&text).map_err(|_| not_a_copy())?;
    if m.format != FORMAT {
        return Err(not_a_copy());
    }
    if m.format_version > FORMAT_VERSION || m.schema_version > schema_version() {
        return Err(refused(
            "La copia es de una versión más nueva de Plan OS. Actualiza la app para restaurarla.",
        ));
    }
    // Solo lo que escribe esta app: nada más se abre ni se extrae.
    if zip.len() != 2 || m.db_bytes > MAX_DB_BYTES {
        return Err(not_a_copy());
    }
    Ok((zip, m))
}

fn extract(zip: &mut ZipArchive<File>, m: &Manifest, w: &mut impl Write) -> AppResult<()> {
    let db = zip.by_name(DB).map_err(|_| not_a_copy())?;
    let (sha, bytes) =
        copy_hashed(&mut db.take(m.db_bytes.saturating_add(1)), w).map_err(|_| damaged())?;
    if bytes != m.db_bytes || sha != m.db_sha256 {
        return Err(damaged());
    }
    Ok(())
}

/// Comprueba el fichero entero sin tocar ningún dato.
pub fn inspect(path: &Path) -> AppResult<Manifest> {
    let (mut zip, m) = open_archive(path)?;
    extract(&mut zip, &m, &mut io::sink())?;
    Ok(m)
}

/// Abre la base de una copia, ya aparte de la viva, y la deja como la usa esta versión.
fn candidate(db: &Path) -> AppResult<Connection> {
    let mut c = Connection::open(db)?;
    body_os_adopt::check(
        &mut c,
        |c| {
            configure(c)?;
            Ok(migrate(c)?)
        },
        |c, version| Ok(migrate_to(c, version)?),
    )
    .map_err(|e| {
        eprintln!("[plan-os] food copy refused: {e}");
        refused("La base de datos de la copia está dañada o no es de Comida.")
    })?;
    let broken: bool = c.query_row(
        "SELECT EXISTS (SELECT 1 FROM pragma_foreign_key_check)",
        [],
        |r| r.get(0),
    )?;
    if broken {
        return Err(refused("A la base de datos de la copia le faltan partes."));
    }
    crate::setup::close_intolerances(&mut c)?;
    Ok(c)
}

/// Todas las páginas en un paso: o cambia entera o no cambia.
fn replace(from: &Connection, live: &mut Connection) -> AppResult<()> {
    match Backup::new(from, live)?.step(-1)? {
        StepResult::Done => {}
        other => return Err(disk(format!("{other:?}"))),
    }
    // Desde aquí la base ya ha cambiado: lo que falte no es motivo para decir que no. El modo de la
    // base viene dentro de ella, y lo que había no debería quedarse en su diario.
    let tidy = configure(live)
        .and_then(|()| Ok(live.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?));
    if let Err(e) = tidy {
        eprintln!("[plan-os] food journal not emptied: {e}");
    }
    Ok(())
}

/// Una copia comprobada y puesta al día, lejos de los datos vivos.
pub struct Ready {
    db: Connection,
    /// Se borra al soltarla, después de cerrar la base.
    _work: tempfile::TempDir,
}

impl Ready {
    /// Cambia la base viva por esta, entera.
    pub fn replace(&self, live: &mut Connection) -> AppResult<()> {
        replace(&self.db, live)
    }

    /// La escribe en un fichero nuevo, para cuando no hay base viva que cambiar.
    pub fn save_as(&self, path: &Path) -> AppResult<()> {
        self.db
            .execute("VACUUM INTO ?1", [path.to_string_lossy().as_ref()])?;
        Ok(())
    }
}

/// Comprueba la copia entera y deja su base lista, sin tocar ningún dato.
pub fn prepare(copy: &Path) -> AppResult<Ready> {
    let (mut zip, m) = open_archive(copy)?;
    let work = body_os_adopt::work_dir().map_err(disk)?;
    let db = work.path().join(DB);
    extract(&mut zip, &m, &mut File::create(&db).map_err(disk)?)?;
    Ok(Ready {
        db: candidate(&db)?,
        _work: work,
    })
}

/// Cambia la base viva por la de la copia. Antes guarda en `before` lo que hay.
pub fn restore(live: &mut Connection, copy: &Path, before: &Path) -> AppResult<()> {
    let ready = prepare(copy)?;
    create(live, before)?;
    ready.replace(live)
}

/// Deja la base como recién creada. Con `before`, guarda antes una copia.
pub fn reset(live: &mut Connection, before: Option<&Path>) -> AppResult<()> {
    let mut fresh = Connection::open_in_memory()?;
    migrate(&mut fresh)?;
    if let Some(p) = before {
        create(live, p)?;
    }
    replace(&fresh, live)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open;

    fn message(r: AppResult<impl std::fmt::Debug>) -> String {
        r.unwrap_err().to_string()
    }

    #[test]
    fn ida_y_vuelta_con_copia_de_lo_que_habia() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join(n);
        let mut c = open(&at("food.sqlite3")).unwrap();
        let count = |c: &Connection| -> i64 {
            c.query_row("SELECT COUNT(*) FROM connector_state", [], |r| r.get(0))
                .unwrap()
        };
        let base = count(&c);
        let m = create(&c, &at("a.foodbackup")).unwrap();
        assert_eq!(inspect(&at("a.foodbackup")).unwrap(), m);
        c.execute(
            "INSERT INTO connector_state (connector_id, enabled, updated_at) VALUES ('x', 1, '2026-12-14')",
            [],
        )
        .unwrap();
        restore(&mut c, &at("a.foodbackup"), &at("b.foodbackup")).unwrap();
        assert_eq!(count(&c), base);
        // Lo que había sigue en la copia previa.
        restore(&mut c, &at("b.foodbackup"), &at("c.foodbackup")).unwrap();
        assert_eq!(count(&c), base + 1);
        reset(&mut c, None).unwrap();
        assert_eq!(count(&c), base);
        let on: bool = c
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert!(on);
        drop(c);
        // El fichero queda bien para la próxima vez.
        assert_eq!(count(&open(&at("food.sqlite3")).unwrap()), base);
    }

    /// Escribe un ZIP con esta base y un manifiesto a medida.
    fn pack(path: &Path, db: &[u8], change: impl FnOnce(&mut Manifest)) {
        let mut m = Manifest {
            format: FORMAT.into(),
            format_version: FORMAT_VERSION,
            app_version: "0".into(),
            schema_version: schema_version(),
            created_at: "2026-12-14T00:00:00Z".into(),
            db_sha256: hex(&Sha256::digest(db)),
            db_bytes: db.len() as u64,
        };
        change(&mut m);
        let mut z = ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in [(DB, db), (MANIFEST, &serde_json::to_vec(&m).unwrap()[..])] {
            z.start_file(name, SimpleFileOptions::default()).unwrap();
            z.write_all(bytes).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn una_copia_que_no_sirve_dice_por_que_y_no_cambia_nada() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join(n);
        let mut c = open(&at("food.sqlite3")).unwrap();
        c.execute(
            "INSERT INTO connector_state (connector_id, enabled, updated_at) VALUES ('mio', 1, '2026-12-14')",
            [],
        )
        .unwrap();
        let good = {
            let p = at("limpia.sqlite3");
            c.execute("VACUUM INTO ?1", [p.to_str().unwrap()]).unwrap();
            std::fs::read(p).unwrap()
        };
        let p = at("x.foodbackup");
        let mut refuse = |expected: &str| {
            let e = message(restore(&mut c, &p, &at("antes.foodbackup")));
            assert!(e.contains(expected), "{expected}: {e}");
            assert!(!at("antes.foodbackup").exists());
            let mine: bool = c
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM connector_state WHERE connector_id = 'mio')",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert!(mine);
        };
        std::fs::write(&p, "no es un zip").unwrap();
        refuse("no es una copia de Comida");
        pack(&p, &good, |m| m.format = "learn-os.backup".into());
        refuse("no es una copia de Comida");
        pack(&p, &good, |m| m.schema_version += 1);
        refuse("versión más nueva");
        pack(&p, &good, |m| m.db_sha256 = "00".into());
        refuse("dañada");
        pack(&p, b"esto no es sqlite, ni de lejos", |_| {});
        refuse("no es de Comida");
        // Un disparador de otro actuaría dentro de esta app.
        let evil = {
            let q = at("mala.sqlite3");
            std::fs::write(&q, &good).unwrap();
            Connection::open(&q)
                .unwrap()
                .execute_batch(
                    "CREATE TRIGGER t AFTER INSERT ON connector_state BEGIN DELETE FROM connector_state; END;",
                )
                .unwrap();
            std::fs::read(q).unwrap()
        };
        pack(&p, &evil, |_| {});
        refuse("no es de Comida");
        pack(&p, &good, |_| {});
        assert!(inspect(&p).is_ok());
    }
}
