//! Copia de los datos de Food OS: lo que cambia de esta base respecto a la copia común de
//! `body_os_adopt`, que abre el original en solo lectura y nunca lo modifica.
use std::path::Path;

pub use body_os_adopt::{clean_staging, Staged};
use body_os_adopt::{Error, Origin};

use super::{configure, migrate, schema_version};
use crate::error::{AppError, AppResult};

const FOOD_OS: Origin = Origin {
    app: "Food OS",
    module: "Comida",
    supported: schema_version(),
    finished: "SELECT completed_at IS NOT NULL FROM onboarding_state WHERE id = 1",
    migrate: |c| {
        configure(c)?;
        Ok(migrate(c)?)
    },
    adapt: |c| Ok(crate::setup::close_intolerances(c)?),
};

impl From<Error> for AppError {
    fn from(e: Error) -> Self {
        match e {
            Error::Refused(message) => Self::validation("source", message),
            Error::Newer { found, supported } => Self::FutureSchema { found, supported },
        }
    }
}

/// `true` si `source` es una base de Food OS con el alta terminada. No falla: si no se puede leer
/// se ofrece igual, y es la copia la que explica por qué no puede.
pub fn is_offered(source: &Path) -> bool {
    FOOD_OS.is_offered(source)
}

/// Copia `source` junto a `dest`, la comprueba y la migra. `dest` no cambia hasta `install`.
pub fn stage(source: &Path, dest: &Path) -> AppResult<Staged> {
    Ok(FOOD_OS.stage(source, dest)?)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Instant;

    use body_os_adopt::{staging, OFFER_LIMIT};
    use rusqlite::Connection;

    use super::*;
    use crate::db::{open, preferences_repo, repo, user_version};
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
        e.expect_err("debe fallar").to_string()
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
        assert_eq!(message(stage(&s.source(), &s.dest())), FOOD_OS.damaged());
        // Ni siquiera es una base de datos.
        std::fs::write(s.source(), b"no es sqlite").unwrap();
        assert!(is_offered(&s.source()), "la copia explica el fallo");
        assert_eq!(message(stage(&s.source(), &s.dest())), FOOD_OS.damaged());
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
            assert_eq!(message(stage(&s.source(), &s.dest())), FOOD_OS.damaged(), "{sql}");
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
        assert_eq!(message(stage(&s.source(), &s.dest())), FOOD_OS.damaged());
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
