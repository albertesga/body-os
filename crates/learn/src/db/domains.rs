//! Domains that joined the app after the first four. They are added when the connection is
//! prepared, and not in a migration, so that old copies and the data of Learn OS get them too.
//! Nothing of the user changes: they arrive unselected and never take the name of another domain.
use rusqlite::{params, Connection, OptionalExtension};

use crate::domain::profile::slugify;
use crate::error::AppResult;

struct Domain {
    /// Starts with `core-` to stay away from the ids of the user's domains, which come from their
    /// names, such as "Economics".
    id: &'static str,
    name: &'static str,
    sort_order: i64,
    /// Group of its profile options, with (key, label).
    group: &'static str,
    options: &'static [(&'static str, &'static str)],
}

const ADDED: &[Domain] = &[
    Domain {
        id: "core-economics",
        name: "Economía",
        sort_order: 5,
        group: "economics_topic",
        options: &[
            ("everyday", "Economía del día a día"),
            ("markets", "Mercados y empresas"),
            ("money", "Dinero y precios"),
            ("countries", "Países y comercio"),
            ("finance", "Ahorro y finanzas"),
            ("decisions", "Cómo decidimos"),
            ("history", "Economistas y crisis"),
        ],
    },
    Domain {
        id: "core-science",
        name: "Ciencia",
        sort_order: 6,
        group: "science_topic",
        options: &[
            ("method", "Cómo trabaja la ciencia"),
            ("physics", "Física"),
            ("chemistry", "Química"),
            ("life", "Vida y evolución"),
            ("body", "Cuerpo humano"),
            ("earth", "Tierra y clima"),
            ("space", "Universo"),
        ],
    },
    Domain {
        id: "core-philosophy",
        name: "Filosofía",
        sort_order: 7,
        group: "philosophy_topic",
        options: &[
            ("reasoning", "Razonar y discutir"),
            ("ancient", "Grecia clásica"),
            ("living", "Cómo vivir"),
            ("medieval", "Edad Media"),
            ("knowledge", "Qué podemos saber"),
            ("ethics", "Qué está bien"),
            ("politics", "Sociedad y poder"),
            ("mind", "Mente y lenguaje"),
        ],
    },
    Domain {
        id: "core-music-production",
        name: "Producción musical",
        sort_order: 8,
        group: "music_topic",
        options: &[
            ("start", "Primeros pasos en Live"),
            ("house", "House"),
            ("techno", "Techno"),
            ("melodic", "Melodic techno y progressive"),
            ("breaks", "Breakbeat y UK garage"),
            ("ambient", "Ambient"),
            ("acid", "Acid y electro"),
            ("vocals", "Voz y samples"),
            ("mixing", "Mezcla"),
            ("album", "Álbum y máster"),
        ],
    },
];

/// Adds the domains that are missing. Those already there stay as they are.
pub fn ensure(conn: &mut Connection) -> AppResult<()> {
    let tx = conn.transaction()?;
    for d in ADDED {
        let known: Option<i64> = tx
            .query_row("SELECT 1 FROM learning_domain WHERE id = ?1", [d.id], |r| {
                r.get(0)
            })
            .optional()?;
        if known.is_some() {
            continue;
        }
        let taken: Vec<String> = tx
            .prepare("SELECT name FROM learning_domain")?
            .query_map([], |r| r.get::<_, String>(0))?
            .map(|n| n.map(|n| slugify(&n)))
            .collect::<Result<_, _>>()?;
        let name = free_name(d.name, &taken);
        tx.execute(
            "INSERT INTO learning_domain (id, name, is_builtin, sort_order) VALUES (?1, ?2, 1, ?3)",
            params![d.id, name, d.sort_order],
        )?;
        tx.execute(
            "INSERT INTO user_domain_config (domain_id) VALUES (?1)",
            [d.id],
        )?;
        for (n, (key, label)) in (1_i64..).zip(d.options) {
            tx.execute(
                "INSERT INTO domain_option (domain_id, group_key, key, label, is_builtin, sort_order)
                 VALUES (?1, ?2, ?3, ?4, 1, ?5)",
                params![d.id, d.group, key, label, n],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// The name, or one that says it is the app's when the user already has a domain called the same.
fn free_name(name: &str, taken: &[String]) -> String {
    let free = |n: &String| !taken.contains(&slugify(n));
    std::iter::once(name.to_string())
        .chain(std::iter::once(format!("{name} (Plan OS)")))
        .chain((2..).map(|n| format!("{name} (Plan OS {n})")))
        .find(free)
        .unwrap_or_else(|| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::profile::create_custom_domain;
    use crate::db::{migrations, open, open_in_memory, DB_FILE_NAME};

    fn rows(conn: &Connection) -> Vec<(String, String, bool)> {
        conn.prepare(
            "SELECT d.id, d.name, c.is_selected FROM learning_domain d
             JOIN user_domain_config c ON c.domain_id = d.id ORDER BY d.sort_order, d.id",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    }

    /// A database as the previous version left it: migrated and without the new domains.
    fn before(conn: &mut Connection) {
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        migrations::migrations().to_latest(conn).unwrap();
        assert_eq!(rows(conn).len(), 4);
    }

    #[test]
    fn a_new_database_has_them_unselected() {
        let conn = open_in_memory().unwrap();
        let names: Vec<_> = rows(&conn)
            .into_iter()
            .map(|(_, n, on)| (n, on))
            .skip(4)
            .collect();
        let expected = ["Economía", "Ciencia", "Filosofía", "Producción musical"]
            .map(|n| (n.to_string(), false));
        assert_eq!(names, expected);
    }

    #[test]
    fn a_database_in_use_keeps_everything_and_gets_them_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(DB_FILE_NAME);
        let mut old = Connection::open(&path).unwrap();
        before(&mut old);
        old.execute(
            "UPDATE user_domain_config SET is_selected = 1, weekly_minutes = 60 WHERE domain_id = 'history'",
            [],
        )
        .unwrap();
        let was = rows(&old);
        drop(old);
        for _ in 0..2 {
            let conn = open(&path).unwrap();
            let now = rows(&conn);
            assert_eq!(now.len(), 8);
            assert_eq!(now[..4], was[..]);
        }
    }

    #[test]
    fn a_domain_of_the_user_with_the_same_name_is_left_alone() {
        let mut conn = Connection::open_in_memory().unwrap();
        before(&mut conn);
        // Without the accent it is still the same name for the user.
        let own = create_custom_domain(&mut conn, "economia").unwrap();
        create_custom_domain(&mut conn, "Economía (Plan OS)").unwrap();
        create_custom_domain(&mut conn, "Science").unwrap();
        ensure(&mut conn).unwrap();
        let all = rows(&conn);
        let name = |id: &str| all.iter().find(|r| r.0 == id).map(|r| r.1.as_str());
        assert_eq!(name(&own.id), Some("economia"));
        assert_eq!(name("core-economics"), Some("Economía (Plan OS 2)"));
        assert_eq!(name("science"), Some("Science"));
        assert_eq!(name("core-science"), Some("Ciencia"));
    }

    #[test]
    fn the_common_case_says_that_it_is_the_one_of_the_app() {
        let taken = vec!["economia".to_string()];
        assert_eq!(free_name("Economía", &taken), "Economía (Plan OS)");
        assert_eq!(free_name("Ciencia", &taken), "Ciencia");
    }
}
