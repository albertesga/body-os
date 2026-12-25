//! Copia de los datos de Food OS. El original se abre en solo lectura y nunca se modifica: se copia
//! a un fichero temporal, se comprueba, se migra y solo entonces ocupa el lugar de la base de aquí.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OpenFlags};

use super::{configure, migrate, schema_version, user_version};
use crate::error::{AppError, AppResult};

const DAMAGED: &str = "Los datos de Food OS están dañados. No se ha copiado nada.";
/// Tope de lo que se copia, diario incluido. Con todos sus alimentos importados, una base de Food OS
/// no llega a 100 MB: esto solo frena un fichero que no es lo que dice ser.
const MAX_SOURCE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Tiempo para saber si se ofrece la copia. Se pregunta al abrir pantallas: no puede hacer esperar.
const OFFER_LIMIT: Duration = Duration::from_secs(1);
/// Tiempo para copiar y comprobar.
const COPY_LIMIT: Duration = Duration::from_secs(120);

/// Corta lo que `c` ejecute a partir de `limit`: el fichero viene de fuera y no es de fiar.
fn stop_after(c: &mut Connection, limit: Duration) -> AppResult<()> {
    let end = Instant::now() + limit;
    c.progress_handler(10_000, Some(move || Instant::now() > end))?;
    Ok(())
}

/// Un fichero normal. Un enlace no vale: su diario está junto al fichero real, no junto al enlace, y
/// se copiaría la base sin los últimos cambios.
fn is_plain_file(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_file())
}

fn size(p: &Path) -> u64 {
    std::fs::symlink_metadata(p).map_or(0, |m| m.len())
}

fn open_source(source: &Path, limit: Duration) -> AppResult<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    // Sin diario, Food OS está cerrado y el fichero está completo: abrirlo como inmutable evita que
    // SQLite deje sus ficheros auxiliares en la carpeta de la otra app. Con diario hace falta el
    // índice compartido (`-shm`) y SQLite puede crearlo; la base y el diario no cambian.
    let mut c = if with_suffix(source, "-wal").exists() {
        Connection::open_with_flags(source, flags)?
    } else {
        Connection::open_with_flags(immutable_uri(source)?, flags | OpenFlags::SQLITE_OPEN_URI)?
    };
    // Food OS puede estar abierto y escribiendo.
    c.busy_timeout(limit.min(Duration::from_secs(5)))?;
    c.pragma_update(None, "trusted_schema", false)?;
    stop_after(&mut c, limit)?;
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
    if !is_plain_file(source) {
        return false;
    }
    let done = || -> AppResult<bool> {
        Ok(open_source(source, OFFER_LIMIT)?.query_row(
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

/// Lo que hay en una base: las columnas de cada tabla y el texto de cada disparador y vista.
/// Lo que crea SQLite por su cuenta no cuenta.
struct Schema {
    columns: BTreeSet<(String, String, String, bool, i64)>,
    code: BTreeSet<(String, String, String)>,
}

fn schema(c: &Connection) -> AppResult<Schema> {
    let columns = c
        .prepare(
            "SELECT m.name, x.name, upper(x.type), x.\"notnull\", x.pk
             FROM sqlite_schema m JOIN pragma_table_info(m.name) x
             WHERE m.type = 'table' AND m.name NOT LIKE 'sqlite\\_%' ESCAPE '\\'",
        )?
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    let code = c
        .prepare("SELECT type, name, sql FROM sqlite_schema WHERE type IN ('trigger', 'view')")?
        // Compilada en Windows, la otra app pudo guardar los mismos textos con otro fin de línea.
        .query_map([], |r| {
            let sql: String = r.get(2)?;
            Ok((r.get(0)?, r.get(1)?, sql.replace("\r\n", "\n")))
        })?
        .collect::<Result<_, _>>()?;
    Ok(Schema { columns, code })
}

/// La de una base recién creada.
fn own_schema() -> AppResult<Schema> {
    let mut c = Connection::open_in_memory()?;
    migrate(&mut c)?;
    schema(&c)
}

/// Copia `source` junto a `dest`, la comprueba y la migra. `dest` no cambia hasta `install`.
pub fn stage(source: &Path, dest: &Path) -> AppResult<Staged> {
    let damaged = |_| AppError::validation("source", DAMAGED);
    let io =
        |_: std::io::Error| AppError::validation("source", "No se ha podido preparar la copia.");
    if !is_plain_file(source) {
        return Err(AppError::validation(
            "source",
            "No se han encontrado los datos de Food OS.",
        ));
    }
    if size(source) + size(&with_suffix(source, "-wal")) > MAX_SOURCE_BYTES {
        return Err(AppError::validation(
            "source",
            "Los datos de Food OS ocupan demasiado para copiarlos.",
        ));
    }
    let tmp = staging(dest);
    remove_db(&tmp).map_err(io)?;
    let staged = Staged {
        tmp: tmp.clone(),
        dest: dest.to_path_buf(),
    };
    {
        let src = open_source(source, COPY_LIMIT).map_err(damaged)?;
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
    let own = own_schema()?;
    let done = || -> AppResult<bool> {
        let bad = || AppError::validation("source", DAMAGED);
        let mut c = Connection::open(&tmp)?;
        c.pragma_update(None, "trusted_schema", false)?;
        stop_after(&mut c, COPY_LIMIT)?;
        let check: String = c.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))?;
        // Un disparador o una vista que no son de Food OS actuarían dentro de esta app.
        if check != "ok" || !schema(&c)?.code.is_subset(&own.code) {
            return Err(bad());
        }
        // Aplica las migraciones que falten y deja el fichero sin diario al cerrar.
        configure(&c)?;
        migrate(&mut c)?;
        let found = schema(&c)?;
        if found.code != own.code || !own.columns.is_subset(&found.columns) {
            return Err(bad());
        }
        crate::setup::close_intolerances(&mut c)?;
        Ok(c.query_row(
            "SELECT completed_at IS NOT NULL FROM onboarding_state WHERE id = 1",
            [],
            |r| r.get(0),
        )?)
    }()
    .map_err(|e| {
        eprintln!("[food] copia de Food OS: {e}");
        damaged(e)
    })?;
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
    use crate::db::{open, preferences_repo, repo};
    use crate::domain::foods::{Allergen, Intolerance, Severity};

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

    /// En Food OS solo avisaban; aquí no se proponen.
    #[test]
    fn las_intolerancias_que_solo_avisaban_se_cierran() {
        let s = Setup::new();
        {
            let mut c = open(&s.source()).unwrap();
            let soft = |allergen, food_id: Option<&str>, label: Option<&str>| Intolerance {
                allergen,
                food_id: food_id.map(Into::into),
                label: label.map(Into::into),
                severity: Severity::Mild,
                strict: false,
            };
            let mut r = repo::get_restrictions(&c).unwrap();
            r.allergies.allergens = vec![Allergen::Fish];
            r.intolerances = vec![
                soft(Some(Allergen::Milk), None, None),
                soft(None, Some("onion"), None),
                soft(None, None, Some("fructosa")),
            ];
            let tx = c.transaction().unwrap();
            repo::save_restrictions(&tx, &r).unwrap();
            // Confirmado sin alergia a la leche: hay que volver a mirarlo.
            tx.execute_batch(
                "INSERT INTO food_restriction_review VALUES ('onion', 'plant', '[]', '2026-12-10T00:00:00Z');",
            )
            .unwrap();
            tx.commit().unwrap();
        }
        stage(&s.source(), &s.dest()).unwrap().install().unwrap();
        let c = open(&s.dest()).unwrap();
        let r = repo::get_restrictions(&c).unwrap();
        assert_eq!(r.allergies.allergens, [Allergen::Fish, Allergen::Milk]);
        assert_eq!(r.intolerances.len(), 2);
        let ctx = preferences_repo::load_context(&c).unwrap();
        assert!(
            !preferences_repo::verdict(&c, &ctx, "onion")
                .unwrap()
                .allowed,
            "la intolerancia a un alimento bloquea"
        );
        // Lo que las preguntas del alta no enseñan se dice con palabras.
        let other = crate::setup::other_restrictions(&c).unwrap();
        assert_eq!(other[0], "Intolerancia a cebolla");
        assert!(other[1].contains("fructosa") && other[1].contains("no se puede comprobar"));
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

    /// Food OS cerró mal y dejó su diario; la base se alcanza por un enlace.
    #[cfg(unix)]
    #[test]
    fn un_enlace_no_se_copia() {
        let s = Setup::new();
        let link = s.dir.path().join("enlace.sqlite3");
        std::os::unix::fs::symlink(s.source(), &link).unwrap();
        assert!(!is_offered(&link));
        assert!(message(stage(&link, &s.dest())).contains("No se han encontrado"));
    }

    #[test]
    fn una_base_con_otras_tablas_o_con_codigo_ajeno_se_rechaza() {
        for sql in [
            // Tiene la versión y el alta, pero no lo demás.
            "DROP TABLE recipe_preference",
            "ALTER TABLE food_preference RENAME COLUMN level TO nivel",
            "CREATE TRIGGER x AFTER INSERT ON recipe_preference BEGIN DELETE FROM food_preference; END",
            "CREATE VIEW x AS SELECT 1",
            "DROP TRIGGER daily_nutrition_target_no_delete",
        ] {
            let s = Setup::new();
            Connection::open(s.source())
                .unwrap()
                .execute_batch(sql)
                .unwrap();
            assert_eq!(message(stage(&s.source(), &s.dest())), DAMAGED, "{sql}");
            assert_eq!(s.files(), ["food-os.sqlite3"]);
        }
    }

    /// `onboarding_state` es una vista que no termina nunca.
    #[test]
    fn una_consulta_sin_fin_se_corta() {
        let s = Setup::new();
        std::fs::remove_file(s.source()).unwrap();
        Connection::open(s.source())
            .unwrap()
            .execute_batch(
                "CREATE VIEW onboarding_state AS
                   WITH RECURSIVE n(id) AS (SELECT 2 UNION ALL SELECT id + 1 FROM n)
                   SELECT id, 'x' AS completed_at FROM n;
                 PRAGMA user_version = 12;",
            )
            .unwrap();
        let start = Instant::now();
        assert!(is_offered(&s.source()), "la copia explica el fallo");
        assert!(start.elapsed() < OFFER_LIMIT * 5);
        assert_eq!(message(stage(&s.source(), &s.dest())), DAMAGED);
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
