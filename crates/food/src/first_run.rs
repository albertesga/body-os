//! Primer arranque: importa los alimentos USDA incluidos (CC0) y los vincula al catálogo.
use crate::db::foods_repo::{self, ConflictPolicy, ImportSpec};
use crate::error::AppResult;
use crate::import::{self, bundled, ImportFormat};

/// Datasets que se importan solos en el primer arranque (CC0).
pub const FIRST_RUN: [&str; 2] = ["usda-foundation-2026-10", "usda-sr-legacy-2018-04"];

/// Importa `datasets` uno tras otro en el primer arranque (base sin trabajos de importación) o,
/// si un trabajo automático quedó interrumpido porque la app se cerró, reanuda los que no se
/// completaron (omitiendo duplicados). No reintenta otros fallos. Devuelve los trabajos creados.
pub fn first_run_import(conn: &rusqlite::Connection, datasets: &[&str]) -> AppResult<Vec<i64>> {
    let pending = pending_first_run(conn, datasets)?;
    let datasets: Vec<&str> = datasets
        .iter()
        .copied()
        .filter(|d| pending.contains(d))
        .collect();
    // Se registran todos antes de empezar: mientras quede alguno pendiente hay un trabajo en curso y
    // la interfaz sabe que los datos aún no están completos (también entre un dataset y el siguiente).
    let mut jobs = Vec::new();
    for id in datasets {
        let d = bundled::find(id)?;
        let job = foods_repo::create_job(
            conn,
            &ImportSpec {
                source_id: d.source_id.into(),
                format: ImportFormat::UsdaFdcJson.label().into(),
                file_name: d.file_name.into(),
                conflict_policy: ConflictPolicy::Skip,
                // Dominio público (CC0): no hay condiciones que aceptar.
                license_accepted: true,
            },
        )?;
        jobs.push((d, job));
    }
    let mut failure = None;
    for (d, job) in &jobs {
        let (d, job) = (*d, *job);
        let read = |sink: &mut import::Sink| {
            bundled::with_reader(d, |r| import::read(ImportFormat::UsdaFdcJson, r, sink))
        };
        if let Err(e) = foods_repo::run_import(conn, job, ConflictPolicy::Skip, read) {
            let _ = conn.execute(
                "UPDATE food_import_job SET status = 'failed', failure = ?1, finished_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?2 AND status = 'running'",
                rusqlite::params![e.to_string(), job],
            );
        }
        // Un fallo al vincular no debe dejar los demás trabajos sin ejecutar («en curso» para siempre).
        if let Err(e) = link_imported(conn, d.file_name) {
            failure.get_or_insert(e);
        }
    }
    match failure {
        Some(e) => Err(e),
        None => Ok(jobs.into_iter().map(|(_, job)| job).collect()),
    }
}

/// `true` si todos los datasets están importados.
pub fn is_complete(conn: &rusqlite::Connection, datasets: &[&str]) -> AppResult<bool> {
    for id in datasets {
        if !job_state(conn, bundled::find(id)?.file_name)?.0 {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Deja los fallos de estos datasets como interrumpidos, para que `first_run_import` los reintente.
/// Aquí no hay pantalla de importación desde la que el usuario pueda hacerlo.
pub fn retry_failed(conn: &rusqlite::Connection, datasets: &[&str]) -> AppResult<()> {
    for id in datasets {
        let file = bundled::find(id)?.file_name;
        if !job_state(conn, file)?.0 {
            conn.execute(
                "UPDATE food_import_job SET failure = ?2 WHERE file_name = ?1 AND status = 'failed'",
                rusqlite::params![file, foods_repo::INTERRUPTED],
            )?;
        }
    }
    Ok(())
}

/// Aplica el mapeo curado a lo importado de `file`, incluido lo que dejó un trabajo interrumpido.
fn link_imported(conn: &rusqlite::Connection, file: &str) -> AppResult<()> {
    let jobs: Vec<i64> = conn
        .prepare("SELECT id FROM food_import_job WHERE file_name = ?1")?
        .query_map([file], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    crate::db::catalog_links::apply(conn, Some(&jobs))?;
    Ok(())
}

/// Último estado de los trabajos de un fichero incluido: (completado alguna vez, último fallo).
fn job_state(conn: &rusqlite::Connection, file: &str) -> AppResult<(bool, Option<Option<String>>)> {
    let done: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM food_import_job WHERE file_name = ?1 AND status = 'completed')",
        [file],
        |r| r.get(0),
    )?;
    let last: Option<Option<String>> = conn
        .query_row(
            "SELECT failure FROM food_import_job WHERE file_name = ?1 AND status = 'failed' ORDER BY id DESC LIMIT 1",
            [file],
            |r| r.get(0),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            e => Err(e),
        })?;
    Ok((done, last))
}

/// Datasets de `datasets` que tocan importar ahora (ver `first_run_import`).
fn pending_first_run<'a>(
    conn: &rusqlite::Connection,
    datasets: &[&'a str],
) -> AppResult<Vec<&'a str>> {
    let jobs: i64 = conn.query_row("SELECT COUNT(*) FROM food_import_job", [], |r| r.get(0))?;
    if jobs == 0 {
        return Ok(datasets.to_vec());
    }
    let mut states = Vec::new();
    for id in datasets {
        states.push((*id, job_state(conn, bundled::find(id)?.file_name)?));
    }
    let interrupted =
        |f: &Option<Option<String>>| matches!(f, Some(Some(m)) if m == foods_repo::INTERRUPTED);
    if !states
        .iter()
        .any(|(_, (done, last))| !done && interrupted(last))
    {
        return Ok(vec![]);
    }
    Ok(states
        .into_iter()
        // Sin completar y sin un fallo real (que no se reintenta solo).
        .filter(|(_, (done, last))| !done && (last.is_none() || interrupted(last)))
        .map(|(id, _)| id)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::foods_repo::SearchQuery;
    use crate::db::open_in_memory;

    #[test]
    fn primer_arranque_importa_una_sola_vez() {
        let c = open_in_memory();
        let jobs = first_run_import(&c, &["usda-foundation-2026-10"]).unwrap();
        assert_eq!(jobs.len(), 1);
        let job = foods_repo::get_job(&c, jobs[0]).unwrap();
        assert_eq!(job.status, "completed", "{job:?}");
        assert!(job.imported > 300, "{job:?}");
        let page = foods_repo::search(
            &c,
            &SearchQuery {
                text: Some("broccoli".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!page.items.is_empty());
        // Arranques posteriores: no se repite.
        assert!(pending_first_run(&c, &FIRST_RUN).unwrap().is_empty());
        assert!(first_run_import(&c, &["usda-foundation-2026-10"])
            .unwrap()
            .is_empty());
        assert_eq!(
            FIRST_RUN
                .iter()
                .map(|id| bundled::find(id).is_ok())
                .filter(|x| *x)
                .count(),
            2
        );
    }

    #[test]
    fn primer_arranque_interrumpido_se_reanuda() {
        let c = open_in_memory();
        let jobs = first_run_import(&c, &["usda-foundation-2026-10"]).unwrap();
        // Simula un cierre a mitad: el trabajo seguía en curso y SR Legacy ni empezó.
        c.execute(
            "UPDATE food_import_job SET status = 'running' WHERE id = ?1",
            [jobs[0]],
        )
        .unwrap();
        foods_repo::fail_stale_jobs(&c).unwrap();
        let before: i64 = c
            .query_row("SELECT COUNT(*) FROM food", [], |r| r.get(0))
            .unwrap();
        let again = first_run_import(&c, &["usda-foundation-2026-10"]).unwrap();
        assert_eq!(again.len(), 1);
        let job = foods_repo::get_job(&c, again[0]).unwrap();
        assert_eq!(job.status, "completed", "{job:?}");
        assert_eq!(job.imported, 0, "omite duplicados: {job:?}");
        let after: i64 = c
            .query_row("SELECT COUNT(*) FROM food", [], |r| r.get(0))
            .unwrap();
        assert_eq!(before, after);
        // Ya completado: no se vuelve a lanzar.
        assert!(first_run_import(&c, &["usda-foundation-2026-10"])
            .unwrap()
            .is_empty());
    }

    #[test]
    fn el_primer_arranque_vincula_el_catalogo_por_fdc_id() {
        let c = open_in_memory();
        first_run_import(&c, &["usda-foundation-2026-10"]).unwrap();
        // FDC 2646170 «Chicken, breast, boneless, skinless, raw» → «Pechuga de pollo».
        let concept: Option<String> = c
            .query_row(
                "SELECT concept_id FROM food WHERE source_id = 'usda-fdc-foundation' AND source_food_id = '2646170'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(concept.as_deref(), Some("chicken-breast"));
        // Búsqueda en español por el nombre del concepto.
        let page = foods_repo::search(
            &c,
            &SearchQuery {
                text: Some("pechuga pollo".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(page
            .items
            .iter()
            .any(|i| i.id == "usda-fdc-foundation:2646170"));
        // Favorito del onboarding (concepto) → aparece en «Favoritos».
        c.execute(
            "INSERT INTO food_preference (food_id, level, updated_at) VALUES ('chicken-breast', 'love', '2026-12-10T00:00:00Z')",
            [],
        )
        .unwrap();
        let favs = foods_repo::search(
            &c,
            &SearchQuery {
                favorites_only: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(favs
            .items
            .iter()
            .any(|i| i.id == "usda-fdc-foundation:2646170"));
        // Un vínculo deshecho por el usuario no se rehace solo.
        foods_repo::link_concept(&c, "usda-fdc-foundation:2646170", None).unwrap();
        crate::db::catalog_links::apply(&c, Some(&[])).unwrap();
        assert!(first_run_import(&c, &["usda-foundation-2026-10"])
            .unwrap()
            .is_empty());
        let after: Option<String> = c
            .query_row(
                "SELECT concept_id FROM food WHERE id = 'usda-fdc-foundation:2646170'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(after, None);
    }

    #[test]
    fn un_fallo_real_no_se_reintenta() {
        let c = open_in_memory();
        let jobs = first_run_import(&c, &["usda-foundation-2026-10"]).unwrap();
        c.execute(
            "UPDATE food_import_job SET status = 'failed', failure = 'fichero dañado' WHERE id = ?1",
            [jobs[0]],
        )
        .unwrap();
        let set = ["usda-foundation-2026-10"];
        assert!(first_run_import(&c, &set).unwrap().is_empty());
        assert!(!is_complete(&c, &set).unwrap());
        // Salvo que se pida: así lo hace la app en cada arranque.
        retry_failed(&c, &set).unwrap();
        assert_eq!(first_run_import(&c, &set).unwrap().len(), 1);
        assert!(is_complete(&c, &set).unwrap());
        assert!(!is_complete(&c, &FIRST_RUN).unwrap());
    }
}
