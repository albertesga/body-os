//! Domains that joined the app after the first four. They are added when the connection is
//! prepared, and not in a migration, so that old copies and the data of Learn OS get them too.
//! Nothing of the user changes: they arrive unselected and never take the name of another domain.
use rusqlite::{params, Connection, OptionalExtension, Transaction};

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
            ("techno", "Techno"),
            ("melodic", "Electrónica emocional y melodic techno"),
            ("breaks", "Ritmos rotos y breakbeat"),
            ("ambient", "Piano cinematográfico y ambient"),
            ("organic", "Electrónica orgánica e IDM"),
            ("vocals", "Voz y samples"),
            ("mixing", "Mezcla"),
            ("album", "Álbum y máster"),
        ],
    },
];

/// Adds the domains that are missing. Those already there only get their options up to date.
pub fn ensure(conn: &mut Connection) -> AppResult<()> {
    let tx = conn.transaction()?;
    for d in ADDED {
        let known: Option<i64> = tx
            .query_row("SELECT 1 FROM learning_domain WHERE id = ?1", [d.id], |r| {
                r.get(0)
            })
            .optional()?;
        if known.is_some() {
            update_options(&tx, d)?;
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

/// Brings the options of the app up to date. A retired one stays while the profile or a card uses it,
/// and those of the user are never touched, even if one has the label of a new one.
fn update_options(tx: &Transaction, d: &Domain) -> AppResult<()> {
    let old: Vec<(i64, String)> = tx
        .prepare("SELECT id, key FROM domain_option WHERE domain_id = ?1 AND group_key = ?2 AND is_builtin = 1")?
        .query_map([d.id, d.group], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (id, key) in &old {
        if !d.options.iter().any(|(k, _)| k == key) {
            tx.execute(
                "DELETE FROM domain_option WHERE id = ?1
                 AND NOT EXISTS (SELECT 1 FROM user_domain_option WHERE option_id = ?1)
                 AND NOT EXISTS (SELECT 1 FROM knowledge_item WHERE subcategory_option_id = ?1)",
                [id],
            )?;
        }
    }
    for (n, (key, label)) in (1_i64..).zip(d.options) {
        match old.iter().find(|(_, k)| k == key) {
            Some((id, _)) => tx.execute(
                "UPDATE OR IGNORE domain_option SET label = ?2, sort_order = ?3 WHERE id = ?1",
                params![id, label, n],
            )?,
            None => tx.execute(
                "INSERT OR IGNORE INTO domain_option (domain_id, group_key, key, label, is_builtin, sort_order)
                 VALUES (?1, ?2, ?3, ?4, 1, ?5)",
                params![d.id, d.group, key, label, n],
            )?,
        };
    }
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
    fn the_options_are_brought_up_to_date_without_losing_the_chosen_ones() {
        const MUSIC: &str = "core-music-production";
        let mut conn = open_in_memory().unwrap();
        // As the first version of the syllabus left them, with a choice and an option of the user.
        conn.execute_batch(
            "DELETE FROM domain_option WHERE domain_id = 'core-music-production' AND key = 'organic';
             UPDATE domain_option SET label = 'Ambient'
              WHERE domain_id = 'core-music-production' AND key = 'ambient';
             INSERT INTO domain_option (domain_id, group_key, key, label, is_builtin, sort_order) VALUES
              ('core-music-production', 'music_topic', 'house', 'House', 1, 2),
              ('core-music-production', 'music_topic', 'acid', 'Acid y electro', 1, 7),
              ('core-music-production', 'music_topic', 'garage', 'UK garage', 1, 8),
              ('core-music-production', 'music_topic', 'dub', 'Dub', 0, 0),
              ('core-music-production', 'music_topic', 'mine', 'electrónica orgánica e IDM', 0, 0);
             INSERT INTO user_domain_option (domain_id, option_id, importance)
              SELECT domain_id, id, 5 FROM domain_option WHERE key IN ('house', 'ambient');
             INSERT INTO knowledge_item (domain_id, card_type_id, subcategory_option_id, title)
              SELECT 'core-music-production', (SELECT min(id) FROM knowledge_card_type), id, '2-step'
              FROM domain_option WHERE key = 'garage';",
        )
        .unwrap();
        let options = |c: &Connection| -> Vec<(String, String)> {
            c.prepare("SELECT key, label FROM domain_option WHERE domain_id = ?1 ORDER BY key")
                .unwrap()
                .query_map([MUSIC], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };
        for _ in 0..2 {
            ensure(&mut conn).unwrap();
            let now = options(&conn);
            let label = |k: &str| now.iter().find(|o| o.0 == k).map(|o| o.1.as_str());
            assert_eq!(label("house"), Some("House"));
            assert_eq!(label("acid"), None);
            assert_eq!(label("garage"), Some("UK garage"));
            assert_eq!(label("ambient"), Some("Piano cinematográfico y ambient"));
            assert_eq!(label("dub"), Some("Dub"));
            // The user already had one called the same.
            assert_eq!(label("mine"), Some("electrónica orgánica e IDM"));
            assert_eq!(label("organic"), None);
        }
        let chosen: i64 = conn
            .query_row("SELECT count(*) FROM user_domain_option", [], |r| r.get(0))
            .unwrap();
        assert_eq!(chosen, 2);
        conn.execute("DELETE FROM domain_option WHERE key = 'mine'", [])
            .unwrap();
        ensure(&mut conn).unwrap();
        assert!(options(&conn).iter().any(|o| o.0 == "organic"));
    }

    #[test]
    fn the_common_case_says_that_it_is_the_one_of_the_app() {
        let taken = vec!["economia".to_string()];
        assert_eq!(free_name("Economía", &taken), "Economía (Plan OS)");
        assert_eq!(free_name("Ciencia", &taken), "Ciencia");
    }
}
