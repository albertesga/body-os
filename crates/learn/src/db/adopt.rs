//! Copy of the data of Learn OS, which is only read. See `body_os_adopt`.
use std::path::Path;

use body_os_adopt::Origin;
pub use body_os_adopt::{clean_staging, Error, Staged};

use super::{migrations, prepare};

const LEARN_OS: Origin = Origin {
    app: "Learn OS",
    module: "Aprender",
    supported: migrations::latest_version() as i64,
    finished: "SELECT onboarding_completed_at IS NOT NULL FROM user_profile WHERE id = 1",
    migrate: |c| Ok(prepare(c)?),
    at: |c, version| Ok(migrations::to_version(c, version)?),
    // Plan OS has no screen to go on with a session configured by hand, and an open one does not
    // let another start: it ends here, with its time.
    adapt: |c| Ok(crate::db::lesson::close_open(c)?),
};

/// `true` if `source` is a database of Learn OS with its setup finished, or one that cannot be
/// read: the copy explains why.
pub fn is_offered(source: &Path) -> bool {
    LEARN_OS.is_offered(source)
}

/// Copies `source` next to `dest`, checks it and migrates it. `dest` does not change until
/// `install`.
pub fn stage(source: &Path, dest: &Path) -> Result<Staged, Error> {
    LEARN_OS.stage(source, dest)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use rusqlite::{params, Connection};

    use super::*;
    use crate::db::lesson::add_module;
    use crate::db::{open, schema_version, starter_pack};

    struct Setup {
        dir: tempfile::TempDir,
    }

    impl Setup {
        /// A Learn OS database with its setup finished and the first topic of history studied.
        fn new() -> Self {
            let s = Self {
                dir: tempfile::Builder::new()
                    .prefix("learn os #1%20")
                    .tempdir()
                    .unwrap(),
            };
            let mut c = open(&s.source()).unwrap();
            c.execute_batch(
                "INSERT OR IGNORE INTO user_profile (id) VALUES (1);
                 UPDATE user_profile SET onboarding_completed_at = '2026-12-10T00:00:00.000Z';
                 INSERT OR REPLACE INTO user_domain_config (domain_id, is_selected, weekly_minutes, preferred_format, priority_rank)
                 VALUES ('history', 1, 75, 'focus', 1);",
            )
            .unwrap();
            let key = starter_pack::get_path(&c)
                .unwrap()
                .domains
                .iter()
                .find(|d| d.domain_id == "history")
                .unwrap()
                .modules[0]
                .key
                .clone();
            assert!(add_module(&mut c, "history", &key).unwrap().created > 0);
            for (id, rating) in [(1, 3), (2, 1)] {
                let input = serde_json::from_value(serde_json::json!({
                    "promptId": id, "rating": rating, "origin": "review"
                }))
                .unwrap();
                crate::db::review::record_review(&mut c, &input).unwrap();
            }
            s
        }
        fn source(&self) -> PathBuf {
            self.dir.path().join("learn-os.db")
        }
        fn dest(&self) -> PathBuf {
            self.dir.path().join("learn.sqlite3")
        }
        fn files(&self) -> Vec<String> {
            let mut v: Vec<String> = std::fs::read_dir(self.dir.path())
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            v.sort();
            v
        }
        fn message(&self) -> String {
            match self.stage() {
                Err(Error::Refused(m)) => m,
                x => panic!("must be refused: {x:?}"),
            }
        }
        fn stage(&self) -> Result<Staged, Error> {
            stage(&self.source(), &self.dest())
        }
    }

    /// Everything the user made: cards, answers and the dates of the next reviews.
    fn learned(path: &Path) -> Vec<String> {
        let c = Connection::open(path).unwrap();
        [
            "SELECT id || title || type_fields_json || created_at FROM knowledge_item",
            "SELECT id || prompt_id || rating || reviewed_at FROM review_log",
            "SELECT prompt_id || due_at FROM review_schedule",
            "SELECT domain_id || weekly_minutes || ifnull(priority_rank, 0) FROM user_domain_config",
        ]
        .iter()
        .flat_map(|sql| {
            c.prepare(sql)
                .unwrap()
                .query_map([], |r| r.get::<_, String>(0))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        })
        .collect()
    }

    #[test]
    fn the_copy_has_everything_and_the_original_does_not_change() {
        let s = Setup::new();
        let before = std::fs::read(s.source()).unwrap();
        drop(open(&s.dest()).unwrap());
        assert!(is_offered(&s.source()));
        s.stage().unwrap().install().unwrap();
        let had = learned(&s.source());
        assert!(had.len() > 10);
        assert_eq!(learned(&s.dest()), had);
        // It opens as any other and the search works.
        let c = open(&s.dest()).unwrap();
        let found: i64 = c
            .query_row("SELECT count(*) FROM knowledge_fts", [], |r| r.get(0))
            .unwrap();
        assert!(found > 0);
        assert_eq!(std::fs::read(s.source()).unwrap(), before);
        assert!(!s.files().iter().any(|f| f.contains("adopting")));
    }

    #[test]
    fn a_session_left_open_there_does_not_stop_studying_here() {
        use crate::db::lesson::{start, LessonInput};
        let s = Setup::new();
        let mut c = Connection::open(s.source()).unwrap();
        let own = serde_json::from_value(serde_json::json!({
            "domainId": "history", "origin": "domain", "topicId": null, "itemId": null,
            "objective": "Mi sesión", "plannedMinutes": 30, "stages": [{"stage": "retrieval", "minutes": 30}],
        }))
        .unwrap();
        crate::db::focus::start_session(&mut c, &own).unwrap();
        drop(c);
        s.stage().unwrap().install().unwrap();
        let mut c = open(&s.dest()).unwrap();
        let input: LessonInput = serde_json::from_value(serde_json::json!({
            "domainId": "history", "moduleKey": null, "minutes": 5, "seed": 1, "audio": false, "utcOffsetMinutes": 0,
        }))
        .unwrap();
        assert!(!start(&mut c, &input).unwrap().steps.is_empty());
        // It is kept, with its time.
        let kept: i64 = c
            .query_row(
                "SELECT count(*) FROM focus_session WHERE objective = 'Mi sesión' AND status = 'completed'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(kept, 1);
    }

    #[test]
    fn a_newer_version_is_refused() {
        let s = Setup::new();
        Connection::open(s.source())
            .unwrap()
            .pragma_update(None, "user_version", LEARN_OS.supported + 1)
            .unwrap();
        assert!(matches!(s.stage(), Err(Error::Newer { .. })));
        assert_eq!(s.files(), ["learn-os.db"]);
    }

    #[test]
    fn an_older_version_is_migrated_in_the_copy() {
        let s = Setup::new();
        // As version 30 left it: without the tables of the starter pack.
        let c = Connection::open(s.source()).unwrap();
        c.execute_batch(
            "DROP TABLE starter_pack_item; DROP TABLE starter_pack_import; PRAGMA user_version = 30;",
        )
        .unwrap();
        drop(c);
        s.stage().unwrap().install().unwrap();
        let version = |p: &Path| schema_version(&Connection::open(p).unwrap()).unwrap();
        assert_eq!(version(&s.dest()), LEARN_OS.supported);
        assert_eq!(version(&s.source()), 30);
    }

    #[test]
    fn damaged_or_foreign_data_leave_nothing_half_done() {
        for sql in [
            "DROP TABLE review_schedule",
            "CREATE TRIGGER x AFTER INSERT ON review_log BEGIN DELETE FROM capture_item; END",
            "CREATE VIEW x AS SELECT 1",
        ] {
            let s = Setup::new();
            let c = Connection::open(s.source()).unwrap();
            c.execute_batch(sql).unwrap();
            drop(c);
            assert_eq!(s.message(), LEARN_OS.damaged(), "{sql}");
            assert_eq!(s.files(), ["learn-os.db"]);
        }
        let s = Setup::new();
        std::fs::write(s.source(), b"no es sqlite").unwrap();
        assert!(is_offered(&s.source()), "the copy explains the problem");
        assert_eq!(s.message(), LEARN_OS.damaged());
    }

    #[test]
    fn an_interrupted_copy_disappears_and_an_unfinished_setup_is_not_offered() {
        let s = Setup::new();
        std::fs::write(body_os_adopt::staging(&s.dest()), b"a medias").unwrap();
        clean_staging(&s.dest());
        assert_eq!(s.files(), ["learn-os.db"]);
        let c = open(&s.source()).unwrap();
        c.execute(
            "UPDATE user_profile SET onboarding_completed_at = NULL",
            params![],
        )
        .unwrap();
        drop(c);
        assert!(!is_offered(&s.source()));
        assert!(s.message().contains("no terminaste"));
    }
}
