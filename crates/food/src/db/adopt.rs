//! Copia de los datos de Food OS. El original se abre en solo lectura y nunca se modifica: se copia
//! a un fichero temporal, se comprueba, se migra y solo entonces ocupa el lugar de la base de aquí.
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use super::{open, schema_version, user_version};
use crate::error::{AppError, AppResult};

const DAMAGED: &str = "Los datos de Food OS están dañados. No se ha copiado nada.";

fn open_source(source: &Path) -> AppResult<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    // Sin diario, Food OS está cerrado y el fichero está completo: abrirlo como inmutable evita que
    // SQLite deje sus ficheros auxiliares en la carpeta de la otra app.
    let c = if with_suffix(source, "-wal").exists() {
        Connection::open_with_flags(source, flags)?
    } else {
        Connection::open_with_flags(immutable_uri(source)?, flags | OpenFlags::SQLITE_OPEN_URI)?
    };
    // Food OS puede estar abierto y escribiendo.
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(c)
}

/// Dirección `file:` de SQLite (https://www.sqlite.org/uri.html) de un fichero que no cambia.
fn immutable_uri(path: &Path) -> AppResult<String> {
    let path = path
        .to_str()
        .ok_or_else(|| AppError::State("ruta no válida".into()))?
        .replace('%', "%25")
        .replace('?', "%3f")
        .replace('#', "%23");
    let path = if cfg!(windows) {
        format!("/{}", path.replace('\\', "/"))
    } else {
        path
    };
    Ok(format!("file://{path}?immutable=1"))
}

/// `true` si `source` es una base de Food OS con el alta terminada. No falla: si no se puede leer
/// se ofrece igual, y es la copia la que explica por qué no puede.
pub fn is_offered(source: &Path) -> bool {
    if !source.is_file() {
        return false;
    }
    let done = || -> AppResult<bool> {
        Ok(open_source(source)?.query_row(
            "SELECT completed_at IS NOT NULL FROM onboarding_state WHERE id = 1",
            [],
            |r| r.get(0),
        )?)
    };
    done().unwrap_or(true)
}

/// Fichero temporal de una copia hacia `dest`.
fn staging(dest: &Path) -> PathBuf {
    with_suffix(dest, "-adopting")
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    s.into()
}

/// Borra una base y sus ficheros auxiliares, si existen.
fn remove_db(path: &Path) -> std::io::Result<()> {
    for p in [
        path.to_path_buf(),
        with_suffix(path, "-wal"),
        with_suffix(path, "-shm"),
        with_suffix(path, "-journal"),
    ] {
        match std::fs::remove_file(&p) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// Quita lo que dejara una copia interrumpida. Se llama al abrir la app.
pub fn clean_staging(dest: &Path) {
    let _ = remove_db(&staging(dest));
}

/// Copia `source` junto a `dest`, la comprueba y la migra. `dest` no cambia hasta `install`.
pub fn stage(source: &Path, dest: &Path) -> AppResult<Staged> {
    let damaged = |_| AppError::validation("source", DAMAGED);
    let io =
        |_: std::io::Error| AppError::validation("source", "No se ha podido preparar la copia.");
    let tmp = staging(dest);
    remove_db(&tmp).map_err(io)?;
    let staged = Staged {
        tmp: tmp.clone(),
        dest: dest.to_path_buf(),
    };
    {
        let src = open_source(source).map_err(damaged)?;
        let found = user_version(&src).map_err(damaged)?;
        if found > schema_version() {
            return Err(AppError::FutureSchema {
                found,
                supported: schema_version(),
            });
        }
        if found < 1 {
            return Err(AppError::validation("source", DAMAGED));
        }
        let path = tmp
            .to_str()
            .ok_or_else(|| io(std::io::ErrorKind::InvalidInput.into()))?;
        src.execute("VACUUM INTO ?1", [path])
            .map_err(|e| damaged(e.into()))?;
    }
    let done: bool = {
        let c = Connection::open(&tmp).map_err(|e| damaged(e.into()))?;
        let check: String = c
            .query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))
            .map_err(|e| damaged(e.into()))?;
        if check != "ok" {
            return Err(AppError::validation("source", DAMAGED));
        }
        drop(c);
        // Aplica las migraciones que falten y deja el fichero sin diario al cerrar.
        let c = open(&tmp)?;
        c.query_row(
            "SELECT completed_at IS NOT NULL FROM onboarding_state WHERE id = 1",
            [],
            |r| r.get(0),
        )?
    };
    if !done {
        return Err(AppError::validation(
            "source",
            "En Food OS no terminaste la configuración inicial: no hay datos que traer.",
        ));
    }
    Ok(staged)
}

/// Copia lista. Si se suelta sin instalar, desaparece.
pub struct Staged {
    tmp: PathBuf,
    dest: PathBuf,
}

impl Staged {
    /// Pone la copia en lugar de la base de aquí. Quien llama ha cerrado antes sus conexiones.
    pub fn install(self) -> AppResult<()> {
        let io = |_| {
            AppError::validation(
                "source",
                "No se han podido guardar los datos copiados. Comida sigue como estaba.",
            )
        };
        // Un diario de la base anterior no puede quedar junto a la nueva.
        for suffix in ["-wal", "-shm", "-journal"] {
            match std::fs::remove_file(with_suffix(&self.dest, suffix)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(e)),
                _ => {}
            }
        }
        std::fs::rename(&self.tmp, &self.dest).map_err(io)
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = remove_db(&self.tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Setup {
        dir: tempfile::TempDir,
    }

    impl Setup {
        /// Base de Food OS con el alta terminada y una preferencia del usuario.
        fn new() -> Self {
            let s = Setup {
                // Como en macOS («Application Support»), con caracteres que la dirección escapa.
                dir: tempfile::Builder::new()
                    .prefix("food os #1%20")
                    .tempdir()
                    .unwrap(),
            };
            let c = open(&s.source()).unwrap();
            c.execute_batch(
                "UPDATE onboarding_state SET completed_at = '2026-12-10T00:00:00Z';
                 INSERT INTO food_preference VALUES ('salmon', 'love', '2026-12-10T00:00:00Z');",
            )
            .unwrap();
            s
        }
        fn source(&self) -> PathBuf {
            self.dir.path().join("food-os.sqlite3")
        }
        fn dest(&self) -> PathBuf {
            self.dir.path().join("food.sqlite3")
        }
        fn files(&self) -> Vec<String> {
            let mut v: Vec<String> = std::fs::read_dir(self.dir.path())
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            v.sort();
            v
        }
    }

    fn loves(path: &Path) -> i64 {
        open(path)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM food_preference", [], |r| r.get(0))
            .unwrap()
    }

    fn message(e: AppResult<Staged>) -> String {
        e.err().expect("debe fallar").to_string()
    }

    #[test]
    fn copia_los_datos_y_no_toca_el_original() {
        let s = Setup::new();
        let before = std::fs::read(s.source()).unwrap();
        drop(open(&s.dest()).unwrap());
        assert!(is_offered(&s.source()));
        stage(&s.source(), &s.dest()).unwrap().install().unwrap();
        assert_eq!(loves(&s.dest()), 1);
        assert_eq!(std::fs::read(s.source()).unwrap(), before);
        assert!(!s.files().iter().any(|f| f.contains("adopting")));
    }

    #[test]
    fn datos_con_food_os_abierto() {
        // Con otra conexión abierta, lo último está solo en el diario (-wal).
        let s = Setup::new();
        let live = open(&s.source()).unwrap();
        live.execute(
            "INSERT INTO food_preference VALUES ('lentils', 'like', '2026-12-11T00:00:00Z')",
            [],
        )
        .unwrap();
        stage(&s.source(), &s.dest()).unwrap().install().unwrap();
        assert_eq!(loves(&s.dest()), 2);
    }

    #[test]
    fn version_mas_nueva_se_rechaza() {
        let s = Setup::new();
        let c = open(&s.source()).unwrap();
        c.pragma_update(None, "user_version", schema_version() + 1)
            .unwrap();
        drop(c);
        let e = stage(&s.source(), &s.dest());
        assert!(matches!(e, Err(AppError::FutureSchema { .. })));
        assert_eq!(s.files(), ["food-os.sqlite3"]);
    }

    #[test]
    fn version_anterior_se_migra_en_la_copia() {
        let s = Setup::new();
        let c = open(&s.source()).unwrap();
        // Estado de la versión 11: sin la tabla de la 0012.
        c.execute_batch("DROP TABLE recipe_preference; PRAGMA user_version = 11;")
            .unwrap();
        drop(c);
        stage(&s.source(), &s.dest()).unwrap().install().unwrap();
        let copy = Connection::open(s.dest()).unwrap();
        assert_eq!(user_version(&copy).unwrap(), schema_version());
        let original = Connection::open(s.source()).unwrap();
        assert_eq!(user_version(&original).unwrap(), 11);
    }

    #[test]
    fn base_danada_no_deja_nada_a_medias() {
        let s = Setup::new();
        drop(open(&s.dest()).unwrap());
        let mut bytes = std::fs::read(s.source()).unwrap();
        let from = bytes.len() / 3;
        bytes[from..].fill(0xAA);
        std::fs::write(s.source(), &bytes).unwrap();
        assert_eq!(message(stage(&s.source(), &s.dest())), DAMAGED);
        // Ni siquiera es una base de datos.
        std::fs::write(s.source(), b"no es sqlite").unwrap();
        assert!(is_offered(&s.source()), "la copia explica el fallo");
        assert_eq!(message(stage(&s.source(), &s.dest())), DAMAGED);
        assert_eq!(s.files(), ["food-os.sqlite3", "food.sqlite3"]);
        assert_eq!(loves(&s.dest()), 0, "la base de aquí sigue igual");
    }

    #[test]
    fn sin_alta_terminada_no_se_ofrece() {
        let s = Setup::new();
        let c = open(&s.source()).unwrap();
        c.execute("UPDATE onboarding_state SET completed_at = NULL", [])
            .unwrap();
        drop(c);
        assert!(!is_offered(&s.source()));
        assert!(stage(&s.source(), &s.dest()).is_err());
        assert!(!is_offered(&s.dir.path().join("no-existe.sqlite3")));
    }

    #[test]
    fn copia_interrumpida_se_limpia_al_abrir() {
        let s = Setup::new();
        std::fs::write(staging(&s.dest()), b"a medias").unwrap();
        clean_staging(&s.dest());
        assert_eq!(s.files(), ["food-os.sqlite3"]);
        // Y soltar una copia sin instalar tampoco deja rastro.
        drop(stage(&s.source(), &s.dest()).unwrap());
        assert_eq!(s.files(), ["food-os.sqlite3"]);
    }
}
