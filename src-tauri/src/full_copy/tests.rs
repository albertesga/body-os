//! The three databases on disk, as the app opens them.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

use body_os_domain::calendar::EntryKind;
use body_os_domain::goals::{GoalAttemptInput, GoalCategory, GoalInput, GoalKind, GoalPriority};
use body_os_domain::profile::GoalId;
use body_os_food::db::fixtures::imported_copy;
use body_os_food::rusqlite::Connection;
use body_os_storage::{Db, MIGRATIONS};
use serde_json::Value;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::*;
use crate::food::testing::{answers, plan, train, MONDAY, TUESDAY};
use crate::learn::testing::answers as study;
use crate::plan::tests::state_with_profile;
use crate::workout::StartWorkout;

const NOW: &str = "2026-12-14T07:00:00Z";
const TITLE: &str = "INSERT INTO knowledge_source (kind, title) VALUES ('book', 'La Regenta')";

/// Folder of an installation. Everything of the app is inside `data`.
struct Home(tempfile::TempDir);

impl Home {
    /// Just installed, with a profile and the foods already read.
    fn new() -> Self {
        let home = Self(tempfile::tempdir().unwrap());
        std::fs::create_dir(home.data()).unwrap();
        let body = state_with_profile(GoalId::Strength, 5400);
        body.db()
            .unwrap()
            .copy_to(&home.file(CopyPart::Body))
            .unwrap();
        imported_copy()
            .execute("VACUUM INTO ?1", [text(&home.file(CopyPart::Food))])
            .unwrap();
        home
    }

    fn data(&self) -> PathBuf {
        self.0.path().join("data")
    }

    fn file(&self, part: CopyPart) -> PathBuf {
        startup::file(&self.data(), part)
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn open(&self) -> AppState {
        let s = open_state(&self.data()).unwrap();
        food(&s).wait();
        s
    }

    /// Names of the files of the data that start with `prefix`.
    fn names(&self, prefix: &str) -> Vec<String> {
        let mut all: Vec<_> = std::fs::read_dir(self.data())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.starts_with(prefix))
            .collect();
        all.sort();
        all
    }
}

fn text(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

fn food(s: &AppState) -> &crate::food::FoodStore {
    s.food.as_ref().unwrap()
}

fn learn(s: &AppState) -> &crate::learn::LearnStore {
    s.learn.as_ref().unwrap()
}

/// Something of each thing: a session, a goal with a photo, a meal and a book.
fn live(s: &AppState) {
    train(s, MONDAY, EntryKind::Cardio);
    s.complete_food_setup(answers()).unwrap();
    plan(s, MONDAY, 2, "lentil-stew", 1.0);
    s.learn_save_settings(&study(), true).unwrap();
    learn(s).with(|c| Ok(c.execute(TITLE, [])?)).unwrap();
}

/// Records an attempt with a photo and returns the name of its file.
fn photo(s: &AppState, home: &Home, n: u8) -> String {
    let goal = s
        .create_goal(
            GoalInput {
                kind: GoalKind::Skill,
                title: "L-sit".into(),
                category: GoalCategory::Other,
                priority: GoalPriority::Medium,
                due_date: None,
                skill_id: Some("l-sit".into()),
                stages: vec![],
                initial_reached: 0,
                target_ref: None,
                target_value_si: None,
                free: None,
                milestones: vec![],
            },
            MONDAY,
            60,
            NOW,
        )
        .unwrap();
    let attempt = s
        .record_goal_attempt(
            GoalAttemptInput {
                goal_id: goal.summary.goal.id,
                stage_id: Some(goal.stages[0].id),
                performed_at: "2026-12-14T06:00:00Z".into(),
                performed_on: MONDAY.into(),
                success: true,
                value_si: None,
                duration_s: None,
                notes: None,
            },
            MONDAY,
            60,
            NOW,
        )
        .unwrap();
    let file = home.at("foto.jpg");
    std::fs::write(&file, [&[0xFF, 0xD8, 0xFF][..], &[n; 500]].concat()).unwrap();
    s.import_media(attempt.attempt_id, &file, [n; 16], NOW)
        .unwrap();
    format!("{}.jpg", format!("{n:02x}").repeat(16))
}

/// Rows of every table, and what they say in the ones that are not the catalogs of the app.
fn rows(c: &Connection) -> BTreeMap<String, (i64, String)> {
    let tables: Vec<String> = c
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE '%_fts%'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    tables
        .into_iter()
        // It says that a copy was restored.
        .filter(|t| t != "data_event")
        .map(|t| {
            let n: i64 = c
                .query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0))
                .unwrap();
            let mut said = String::new();
            if n < 1000 {
                let mut q = c.prepare(&format!("SELECT * FROM {t}")).unwrap();
                let cols = q.column_count();
                let mut all = q
                    .query_map([], |r| {
                        (0..cols)
                            .map(|i| Ok(format!("{:?}", r.get_ref(i)?)))
                            .collect::<Result<Vec<_>, _>>()
                    })
                    .unwrap()
                    .map(|r| r.unwrap().join("|"))
                    .collect::<Vec<_>>();
                all.sort();
                said = all.join(";");
            }
            (t, (n, said))
        })
        .collect()
}

type Everything = (
    String,
    BTreeMap<String, (i64, String)>,
    BTreeMap<String, (i64, String)>,
);

fn everything(s: &AppState) -> Everything {
    (
        s.db().unwrap().dump_tables_except(&[]).unwrap(),
        food(s).with(|c| Ok(rows(c))).unwrap(),
        learn(s).with(|c| Ok(rows(c))).unwrap(),
    )
}

fn restore(s: &AppState, file: &Path) -> Result<RestoredCopy, AppError> {
    let c = s.check_full_copy(file.to_path_buf(), Source::File)?;
    s.restore_full_copy(c.choice, "RESTAURAR")
}

fn app_copies(s: &AppState) -> Vec<AppCopy> {
    s.full_copies().unwrap().copies
}

/// Another ZIP with the files of `from` after `change`, and a manifest that agrees with them
/// unless it is `change` that touches it.
fn rewrite(from: &Path, to: &Path, change: impl Fn(&str, Vec<u8>) -> Option<Vec<u8>>) {
    let mut zip = ZipArchive::new(File::open(from).unwrap()).unwrap();
    let mut files = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().to_string();
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes).unwrap();
        files.push((name, bytes));
    }
    pack(
        to,
        files.into_iter().filter_map(|(n, b)| {
            let b = change(&n, b)?;
            Some((n, b))
        }),
    );
}

fn pack(to: &Path, files: impl Iterator<Item = (String, Vec<u8>)>) {
    let mut out = ZipWriter::new(File::create(to).unwrap());
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (name, bytes) in files {
        out.start_file(name.as_str(), opts).unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.finish().unwrap();
}

fn in_manifest(bytes: &[u8], change: impl Fn(&mut Value)) -> Vec<u8> {
    let mut m: Value = serde_json::from_slice(bytes).unwrap();
    change(&mut m);
    serde_json::to_vec(&m).unwrap()
}

/// Replaces a file and says so in the manifest, as someone who builds a copy would.
fn forge(from: &Path, to: &Path, name: &str, bytes: &[u8]) {
    use sha2::{Digest, Sha256};
    let sha: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    rewrite(from, to, |n, b| {
        Some(if n == name {
            bytes.to_vec()
        } else if n == "manifest.json" {
            in_manifest(&b, |m| {
                for f in m["files"].as_array_mut().unwrap() {
                    if f["name"] == name {
                        f["sha256"] = sha.clone().into();
                        f["bytes"] = bytes.len().into();
                    }
                }
            })
        } else {
            b
        })
    });
}

/// The database of Cuerpo inside a copy, after some SQL.
fn body_with(home: &Home, copy: &Path, sql: &str) -> Vec<u8> {
    let mut zip = ZipArchive::new(File::open(copy).unwrap()).unwrap();
    let mut bytes = Vec::new();
    zip.by_name("body.sqlite")
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let p = home.at("changed.sqlite");
    std::fs::write(&p, bytes).unwrap();
    Connection::open(&p).unwrap().execute_batch(sql).unwrap();
    std::fs::read(p).unwrap()
}

#[test]
fn a_copy_takes_everything_to_a_new_installation() {
    let old = Home::new();
    let s = old.open();
    live(&s);
    let name = photo(&s, &old, 7);
    let info = s.full_copies().unwrap();
    assert_eq!((info.media.files, info.media.bytes), (1, 503));
    assert!(info.closed.is_empty() && info.copies.is_empty() && info.can_restore);
    let file = old.at("todo.planosbackup");
    let saved = s.save_full_copy(&file, true).unwrap();
    assert_eq!(saved.file, "todo.planosbackup");
    assert!(saved.missing.is_empty());

    let new = Home::new();
    let t = new.open();
    let c = t.check_full_copy(file.clone(), Source::File).unwrap();
    assert_eq!(c.parts, CopyPart::ALL);
    assert_eq!((c.media.files, c.media.bytes), (1, 503));
    let done = t.restore_full_copy(c.choice, "RESTAURAR").unwrap();
    assert!(!done.restarting);
    food(&t).wait();
    assert_eq!(everything(&t), everything(&s));
    let there = |h: &Home| std::fs::read(h.data().join("goal-media").join(&name)).unwrap();
    assert_eq!(there(&new), there(&old));
    // The photo is of the goal: it is still there the next time.
    drop(t);
    let t = new.open();
    t.clean_media_dir();
    assert_eq!(there(&new), there(&old));
    assert_eq!(everything(&t).0, everything(&s).0);
}

#[test]
fn photos_and_videos_can_be_left_out() {
    let old = Home::new();
    let s = old.open();
    let name = photo(&s, &old, 7);
    let file = old.at("sin.planosbackup");
    s.save_full_copy(&file, false).unwrap();
    let available = |s: &AppState| {
        let id = s.list_goals(MONDAY, 60, NOW).unwrap()[0].goal.id;
        let g = s.get_goal(id, MONDAY, 60, NOW).unwrap();
        g.attempts[0].media[0].available
    };
    let new = Home::new();
    let t = new.open();
    let c = t.check_full_copy(file.clone(), Source::File).unwrap();
    assert_eq!(c.media.files, 0);
    t.restore_full_copy(c.choice, "RESTAURAR").unwrap();
    // The attempt is there, and says that its photo is not.
    assert!(!available(&t));
    // Where the photo still is, it is not lost.
    restore(&s, &file).unwrap();
    assert!(available(&s));
    assert!(old.data().join("goal-media").join(name).is_file());
}

#[test]
fn going_back_undoes_what_changed_and_can_be_undone() {
    let home = Home::new();
    let s = home.open();
    live(&s);
    let then = everything(&s);
    let file = home.at("copia.planosbackup");
    s.save_full_copy(&file, true).unwrap();
    let entry = s
        .get_calendar(MONDAY, TUESDAY, MONDAY, NOW)
        .unwrap()
        .entries[0]
        .id;
    s.delete_calendar_entry(entry, true).unwrap();
    let mine = photo(&s, &home, 9);
    learn(&s)
        .with(|c| Ok(c.execute("UPDATE knowledge_source SET title = 'Otra'", [])?))
        .unwrap();
    let changed = everything(&s);
    assert_ne!(changed, then);

    let c = s.check_full_copy(file.clone(), Source::File).unwrap();
    for word in ["", "restaurar", "RESTAURAR TODO"] {
        let e = s.restore_full_copy(c.choice, word).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("word"));
    }
    assert_eq!(everything(&s), changed);
    s.restore_full_copy(c.choice, " RESTAURAR ").unwrap();
    assert_eq!(everything(&s), then);
    // One answer for each choice.
    assert!(s.restore_full_copy(c.choice, "RESTAURAR").is_err());

    // The copy the app made has what there was, with the photo that would be deleted.
    let copies = app_copies(&s);
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].reason, AppCopyReason::Restore);
    assert!(copies[0].bytes > 0);
    s.clean_media_dir();
    let photo = home.data().join("goal-media").join(mine);
    assert!(!photo.exists());
    for bad in ["../copia.planosbackup", "copia.planosbackup", ""] {
        assert!(s.open_full_copy(bad).is_err(), "{bad}");
    }
    let c = s.open_full_copy(&copies[0].name).unwrap();
    s.restore_full_copy(c.choice, "RESTAURAR").unwrap();
    assert_eq!(everything(&s), changed);
    assert!(photo.is_file());

    // The user deletes the one that is not needed, and nothing else of the folder.
    let last = app_copies(&s);
    assert_eq!(last.len(), 2);
    for bad in ["../copia.planosbackup", "copia.planosbackup", ""] {
        assert!(s.delete_full_copy(bad).is_err(), "{bad}");
    }
    assert!(file.is_file());
    let left = s.delete_full_copy(&copies[0].name).unwrap().copies;
    assert_eq!(left, last[..1]);
    assert!(s.open_full_copy(&copies[0].name).is_err());
}

#[test]
fn a_photo_that_is_not_whole_comes_back_with_the_copy() {
    let home = Home::new();
    let s = home.open();
    let photo_file = home.data().join("goal-media").join(photo(&s, &home, 7));
    let file = home.at("copia.planosbackup");
    s.save_full_copy(&file, true).unwrap();
    let whole = std::fs::read(&photo_file).unwrap();
    std::fs::write(&photo_file, &whole[..100]).unwrap();
    restore(&s, &file).unwrap();
    assert_eq!(std::fs::read(&photo_file).unwrap(), whole);
}

#[test]
fn what_is_saved_while_a_copy_is_restored_is_not_lost() {
    let home = Home::new();
    let s = home.open();
    let file = home.at("copia.planosbackup");
    s.save_full_copy(&file, true).unwrap();
    let (stop, saved) = (AtomicBool::new(false), AtomicUsize::new(0));
    let c = s.check_full_copy(file.clone(), Source::File).unwrap();
    let done = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !stop.load(Relaxed) {
                learn(&s).with(|c| Ok(c.execute(TITLE, [])?)).unwrap();
                saved.fetch_add(1, Relaxed);
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        });
        while saved.load(Relaxed) == 0 {
            std::thread::yield_now();
        }
        let done = s.restore_full_copy(c.choice, "RESTAURAR");
        stop.store(true, Relaxed);
        done
    });
    let e = done.unwrap_err();
    assert!(e.message.contains("Algo ha cambiado"), "{e:?}");
    let books = || {
        let count = "SELECT count(*) FROM knowledge_source WHERE title = 'La Regenta'";
        learn(&s)
            .with(|c| Ok(c.query_row(count, [], |r| r.get::<_, u32>(0))? as usize))
            .unwrap()
    };
    assert_eq!(books(), saved.load(Relaxed));
    assert!(app_copies(&s).is_empty());
    // Quiet again, it goes on with the same choice.
    s.restore_full_copy(c.choice, "RESTAURAR").unwrap();
    assert_eq!(books(), 0);
}

#[test]
fn a_copy_that_is_not_good_changes_nothing_and_says_why() {
    let home = Home::new();
    let s = home.open();
    live(&s);
    photo(&s, &home, 7);
    let good = home.at("buena.planosbackup");
    s.save_full_copy(&good, true).unwrap();
    learn(&s).with(|c| Ok(c.execute(TITLE, [])?)).unwrap();
    let now = everything(&s);
    let bad = home.at("mala.planosbackup");
    let refused = |expected: &str| {
        let e = restore(&s, &bad).unwrap_err();
        assert!(e.message.contains(expected), "{expected}: {}", e.message);
        assert_eq!(everything(&s), now, "{expected}");
        assert!(app_copies(&s).is_empty(), "{expected}");
        let left = std::fs::read_dir(home.data().join("goal-media")).unwrap();
        assert_eq!(left.count(), 1, "{expected}");
    };
    // A bit of the part of Aprender, or of the photo.
    for part in ["aprender.learnosbackup", "media/"] {
        rewrite(&good, &bad, |n, mut b| {
            if n.starts_with(part) {
                let middle = b.len() / 2;
                b[middle] ^= 1;
            }
            Some(b)
        });
        refused("dañada");
    }
    // The part itself is not one, although the list agrees.
    forge(
        &good,
        &bad,
        "aprender.learnosbackup",
        b"esto no es una copia",
    );
    refused("no es una copia de seguridad de Aprender");
    forge(&good, &bad, "comida.foodbackup", b"esto no es una copia");
    refused("no es una copia de Comida");
    for sql in [
        "CREATE TABLE other (x)",
        "CREATE VIEW v AS SELECT 1",
        "CREATE TRIGGER t AFTER INSERT ON calendar_entry BEGIN DELETE FROM calendar_entry; END",
    ] {
        forge(&good, &bad, "body.sqlite", &body_with(&home, &good, sql));
        refused("no son de Plan OS");
    }
    // Many photos with the same bytes: a small file that takes the whole disk.
    rewrite(&good, &bad, |n, b| (n != "manifest.json").then_some(b));
    let (mut names, mut list) = (Vec::new(), Vec::new());
    ZipArchive::new(File::open(&good).unwrap())
        .unwrap()
        .by_name("manifest.json")
        .unwrap()
        .read_to_end(&mut list)
        .unwrap();
    let list = in_manifest(&list, |m| {
        let files = m["files"].as_array_mut().unwrap();
        let one = files.last().unwrap().clone();
        assert!(one["name"].as_str().unwrap().starts_with("media/"));
        for n in 0..50 {
            let mut other = one.clone();
            other["name"] = format!("media/{n:032x}.jpg").into();
            files.push(other);
        }
    });
    names.extend((0..50).map(|n| format!("media/{n:032x}.jpg")));
    let real = format!("media/{}.jpg", "07".repeat(16));
    let both = File::options().read(true).write(true).open(&bad).unwrap();
    let mut zip = ZipWriter::new_append(both).unwrap();
    for name in &names {
        zip.shallow_copy_file(real.as_str(), name.as_str()).unwrap();
    }
    zip.start_file("manifest.json", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(&list).unwrap();
    zip.finish().unwrap();
    refused("no es una copia de Plan OS");
    // From a newer version: of the file and of one of its parts.
    rewrite(&good, &bad, |n, b| {
        Some(if n == "manifest.json" {
            in_manifest(&b, |m| m["format_version"] = 2.into())
        } else {
            b
        })
    });
    refused("versión más nueva");
    let newer = format!("PRAGMA user_version = {}", MIGRATIONS.len() + 1);
    forge(&good, &bad, "body.sqlite", &body_with(&home, &good, &newer));
    refused("versión más nueva");
    // Not a copy: another ZIP, another list, a file that is missing or that nobody said.
    std::fs::write(&bad, "no es un zip").unwrap();
    refused("no es una copia de Plan OS");
    pack(&bad, [("hola.txt".to_string(), vec![1])].into_iter());
    refused("no es una copia de Plan OS");
    rewrite(&good, &bad, |n, b| {
        Some(if n == "manifest.json" {
            in_manifest(&b, |m| m["format"] = "otra".into())
        } else {
            b
        })
    });
    refused("no es una copia de Plan OS");
    rewrite(&good, &bad, |n, b| {
        Some(if n == "manifest.json" {
            in_manifest(&b, |m| m["created_at"] = "ayer".into())
        } else {
            b
        })
    });
    refused("no es una copia de Plan OS");
    rewrite(&good, &bad, |n, b| (n != "comida.foodbackup").then_some(b));
    refused("no es una copia de Plan OS");
    for name in ["../fuera.txt", "media/../../fuera.jpg", "otra.sqlite"] {
        let mut zip = ZipArchive::new(File::open(&good).unwrap()).unwrap();
        let mut list = Vec::new();
        zip.by_name("manifest.json")
            .unwrap()
            .read_to_end(&mut list)
            .unwrap();
        let list = in_manifest(&list, |m| m["files"][0]["name"] = name.into());
        let files = [
            (name.to_string(), vec![1]),
            ("manifest.json".to_string(), list),
        ];
        pack(&bad, files.into_iter());
        refused("no es una copia de Plan OS");
    }
    std::fs::remove_file(&bad).unwrap();
    refused("No se ha podido leer");
    std::fs::create_dir(&bad).unwrap();
    refused("No se ha podido leer");
    // The good one changed after it was chosen.
    let c = s.check_full_copy(good.clone(), Source::File).unwrap();
    std::fs::write(&good, "otra cosa").unwrap();
    assert!(s.restore_full_copy(c.choice, "RESTAURAR").is_err());
    assert_eq!(everything(&s), now);
}

#[test]
fn an_open_workout_is_finished_first() {
    let home = Home::new();
    let s = home.open();
    let file = home.at("copia.planosbackup");
    s.save_full_copy(&file, true).unwrap();
    s.start_workout(StartWorkout::Free, MONDAY, NOW).unwrap();
    let e = restore(&s, &file).unwrap_err();
    assert!(e.message.contains("entrenamiento a medias"), "{e:?}");
    assert!(s.get_active_workout().unwrap().is_some() && app_copies(&s).is_empty());
    s.cancel_workout(NOW).unwrap();
    restore(&s, &file).unwrap();
}

#[test]
fn if_one_cannot_be_replaced_none_is() {
    let home = Home::new();
    let s = home.open();
    live(&s);
    let file = home.at("copia.planosbackup");
    s.save_full_copy(&file, true).unwrap();
    train(&s, MONDAY, EntryKind::Sport);
    plan(&s, MONDAY, 1, "lentil-stew", 1.0);
    photo(&s, &home, 7);
    let now = everything(&s);
    // Aprender, the last one, is being written from another window.
    learn(&s)
        .with(|c| Ok(c.busy_timeout(std::time::Duration::from_millis(10))?))
        .unwrap();
    let other = Connection::open(home.file(CopyPart::Learn)).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let e = restore(&s, &file).unwrap_err();
    assert!(e.message.contains("Todo sigue como estaba"), "{e:?}");
    food(&s).wait();
    assert_eq!(everything(&s), now);
    // Whatever happened, what there was is also in a copy.
    assert_eq!(app_copies(&s).len(), 1);
    other.execute_batch("ROLLBACK").unwrap();
    restore(&s, &file).unwrap();
    assert_ne!(everything(&s), now);
}

/// A database of Cuerpo as the previous version left it.
fn earlier_body(home: &Home) {
    let path = home.file(CopyPart::Body);
    std::fs::remove_file(&path).unwrap();
    let c = Connection::open(&path).unwrap();
    let last = MIGRATIONS.len() - 1;
    for sql in &MIGRATIONS[..last] {
        c.execute_batch(sql).unwrap();
    }
    c.pragma_update(None, "user_version", last as i64).unwrap();
    c.execute(
        "INSERT INTO calendar_entry (date, kind, title, status, from_pattern, moved_manually, created_at, updated_at)
         VALUES ('2026-12-14', 'sport', 'Pádel', 'pending', 0, 0, 't', 't')",
        [],
    )
    .unwrap();
}

#[test]
fn before_an_update_the_data_are_copied_as_they_were() {
    let home = Home::new();
    drop(home.open());
    let s = home.open();
    assert!(
        app_copies(&s).is_empty(),
        "nothing to update, nothing to copy"
    );
    drop(s);
    earlier_body(&home);
    let s = home.open();
    let version = |s: &AppState| s.db().unwrap().schema_version().unwrap();
    assert_eq!(version(&s), CURRENT_SCHEMA_VERSION);
    let titles = |s: &AppState| -> Vec<String> {
        let c = s.get_calendar(MONDAY, TUESDAY, MONDAY, NOW).unwrap();
        c.entries.into_iter().map(|e| e.title).collect()
    };
    assert_eq!(titles(&s), ["Pádel"]);
    let copies = app_copies(&s);
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].reason, AppCopyReason::Update);
    // Inside, the database is the one of the previous version, and it can be gone back to.
    let file = home.data().join("backups").join(&copies[0].name);
    let old = body_with(&home, &file, "");
    std::fs::write(home.at("old"), old).unwrap();
    assert_eq!(
        body_os_adopt::stored_version(&home.at("old")).unwrap(),
        Some(MIGRATIONS.len() as i64 - 1)
    );
    train(&s, MONDAY, EntryKind::Cardio);
    let c = s.open_full_copy(&copies[0].name).unwrap();
    assert_eq!(c.parts, CopyPart::ALL);
    s.restore_full_copy(c.choice, "RESTAURAR").unwrap();
    assert_eq!(titles(&s), ["Pádel"]);
    assert_eq!(version(&s), CURRENT_SCHEMA_VERSION);
}

#[test]
fn the_last_three_copies_of_updates_stay() {
    let home = Home::new();
    let dir = home.data().join("backups");
    std::fs::create_dir(&dir).unwrap();
    for name in [
        "before-update-20260101T000000Z",
        "before-update-20260201T000000Z",
        "before-update-20260301T000000Z",
        "before-restore-20250101T000000Z",
    ] {
        std::fs::write(dir.join(format!("{name}.planosbackup")), "x").unwrap();
    }
    std::fs::write(dir.join("mía.planosbackup"), "x").unwrap();
    earlier_body(&home);
    let s = home.open();
    let left: Vec<String> = app_copies(&s).into_iter().map(|c| c.name).collect();
    assert_eq!(left.len(), 4);
    assert!(left[1].contains("20260301") && left[2].contains("20260201"));
    assert!(left[3].contains("before-restore-2025"));
    assert!(dir.join("mía.planosbackup").is_file());
}

/// Fills with something else the first page of a table: the file opens, and fails later.
fn corrupt(path: &Path, table: &str) -> Vec<u8> {
    let (root, size): (usize, usize) = Connection::open(path)
        .unwrap()
        .query_row(
            "SELECT rootpage, page_size FROM sqlite_schema, pragma_page_size WHERE name = ?1",
            [table],
            |r| Ok((r.get::<_, u32>(0)? as usize, r.get::<_, u32>(1)? as usize)),
        )
        .unwrap();
    let mut bytes = std::fs::read(path).unwrap();
    bytes[(root - 1) * size..root * size].fill(0xAB);
    std::fs::write(path, &bytes).unwrap();
    bytes
}

#[test]
fn a_damaged_database_does_not_push_the_good_copies_out() {
    let home = Home::new();
    let dir = home.data().join("backups");
    std::fs::create_dir(&dir).unwrap();
    let good = ["20260101", "20260201", "20260301"]
        .map(|day| format!("before-update-{day}T000000Z.planosbackup"));
    for name in &good {
        std::fs::write(dir.join(name), "x").unwrap();
    }
    // A copy that was half way when the computer was turned off.
    std::fs::write(dir.join(".plan-os-abc"), "x").unwrap();
    earlier_body(&home);
    let bytes = corrupt(&home.file(CopyPart::Body), "calendar_entry");
    for _ in 0..3 {
        let s = home.open();
        let info = s.full_copies().unwrap();
        let mut left: Vec<_> = info.copies.into_iter().map(|c| c.name).collect();
        left.reverse();
        assert_eq!(left, good);
        assert!(info.can_restore);
        assert_eq!(info.closed, [CopyPart::Body]);
    }
    assert!(!dir.join(".plan-os-abc").exists());
    assert_eq!(std::fs::read(home.file(CopyPart::Body)).unwrap(), bytes);
}

#[test]
fn the_copy_of_this_update_stays_with_a_clock_that_went_back() {
    let home = Home::new();
    let dir = home.data().join("backups");
    std::fs::create_dir(&dir).unwrap();
    for year in [2097, 2098, 2099] {
        let name = format!("before-update-{year}0101T000000Z.planosbackup");
        std::fs::write(dir.join(name), "x").unwrap();
    }
    earlier_body(&home);
    let copies = app_copies(&home.open());
    assert_eq!(copies.len(), 3);
    assert!(copies[0].name.contains("2099") && copies[1].name.contains("2098"));
    assert!(copies[2].bytes > 1);
}

#[test]
fn without_a_copy_the_data_are_not_updated() {
    let home = Home::new();
    earlier_body(&home);
    let before = std::fs::read(home.file(CopyPart::Body)).unwrap();
    // There is no way to write in the folder of the copies.
    std::fs::write(home.data().join("backups"), "").unwrap();
    let s = home.open();
    let e = s.get_user_profile().unwrap_err();
    assert!(e.message.contains("hay sitio en el disco"), "{e:?}");
    assert_eq!(std::fs::read(home.file(CopyPart::Body)).unwrap(), before);
    let info = s.full_copies().unwrap();
    assert!(!info.can_restore);
    assert_eq!(info.closed, [CopyPart::Body]);
    // The others had nothing to change.
    assert!(food(&s).closed().is_none() && learn(&s).closed().is_none());
    // With room again, it goes on.
    drop(s);
    std::fs::remove_file(home.data().join("backups")).unwrap();
    let s = home.open();
    assert!(s.get_user_profile().is_ok());
    assert_eq!(app_copies(&s).len(), 1);
}

#[test]
fn each_module_waits_for_its_own_copy() {
    let home = Home::new();
    drop(home.open());
    // One of the two comes from an earlier version, and there is no room.
    for (part, version, name) in [
        (CopyPart::Learn, 30, "Aprender"),
        (CopyPart::Food, 1, "Comida"),
    ] {
        let path = home.file(part);
        let set = |v: i64| {
            let c = Connection::open(&path).unwrap();
            let was = c
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .unwrap();
            c.pragma_update(None, "user_version", v).unwrap();
            was
        };
        let was: i64 = set(version);
        std::fs::write(home.data().join("backups"), "").unwrap();
        let s = home.open();
        assert_eq!(s.full_copies().unwrap().closed, [part]);
        let (why, message) = s.closed(part).unwrap();
        assert_eq!(why, Closed::NotCopied);
        assert!(message.contains(name) && message.contains("hay sitio"));
        assert_eq!(body_os_adopt::stored_version(&path).unwrap(), Some(version));
        assert!(s.get_user_profile().unwrap().is_some());
        drop(s);
        set(was);
        std::fs::remove_file(home.data().join("backups")).unwrap();
    }
}

#[test]
fn if_the_app_does_not_open_a_copy_brings_it_back() {
    let home = Home::new();
    let s = home.open();
    live(&s);
    let then = everything(&s);
    let (file, partial) = (home.at("copia.planosbackup"), home.at("sin.planosbackup"));
    s.save_full_copy(&file, true).unwrap();
    drop(s);
    let garbage = "esto no es una base de datos, ni de lejos";
    let body = home.file(CopyPart::Body);
    for aux in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(home.data().join(format!("body-os.sqlite3{aux}")));
    }
    std::fs::write(&body, garbage).unwrap();
    let s = home.open();
    assert!(s.get_user_profile().is_err());
    assert!(s.full_copies().unwrap().can_restore);
    // A copy made now has no Cuerpo, and it does not help.
    assert_eq!(
        s.save_full_copy(&partial, true).unwrap().missing,
        [CopyPart::Body]
    );
    let e = restore(&s, &partial).unwrap_err();
    assert!(e.message.contains("no lleva los datos de Cuerpo"), "{e:?}");
    assert_eq!(std::fs::read_to_string(&body).unwrap(), garbage);

    assert!(restore(&s, &file).unwrap().restarting);
    drop(s);
    let aside = home.names("body-os-damaged-");
    assert_eq!(aside.len(), 1);
    let aside = std::fs::read_to_string(home.data().join(&aside[0])).unwrap();
    assert_eq!(aside, garbage);
    let s = home.open();
    assert_eq!(everything(&s), then);
}

#[test]
fn data_of_a_newer_version_are_not_touched() {
    let home = Home::new();
    let s = home.open();
    let file = home.at("copia.planosbackup");
    s.save_full_copy(&file, true).unwrap();
    drop(s);
    let body = home.file(CopyPart::Body);
    let next = MIGRATIONS.len() as i64 + 1;
    Connection::open(&body)
        .unwrap()
        .pragma_update(None, "user_version", next)
        .unwrap();
    let s = home.open();
    let e = s.get_user_profile().unwrap_err();
    assert!(e.message.contains("Actualiza Plan OS"), "{e:?}");
    assert!(!s.full_copies().unwrap().can_restore);
    let e = restore(&s, &file).unwrap_err();
    assert!(e.message.contains("Actualiza Plan OS"), "{e:?}");
    assert!(home.names("body-os-damaged-").is_empty());
    assert_eq!(body_os_adopt::stored_version(&body).unwrap(), Some(next));
}

#[test]
fn a_damaged_module_is_left_out_and_comes_back_with_a_copy() {
    let home = Home::new();
    let s = home.open();
    live(&s);
    let then = everything(&s);
    let file = home.at("copia.planosbackup");
    s.save_full_copy(&file, true).unwrap();
    drop(s);
    for name in home.names("food.sqlite3") {
        std::fs::remove_file(home.data().join(name)).unwrap();
    }
    std::fs::write(home.file(CopyPart::Food), "rota").unwrap();
    let s = home.open();
    assert_eq!(s.full_copies().unwrap().closed, [CopyPart::Food]);
    let other = home.at("otra.planosbackup");
    let saved = s.save_full_copy(&other, true).unwrap();
    assert_eq!(saved.missing, [CopyPart::Food]);
    let c = s.check_full_copy(other, Source::File).unwrap();
    assert_eq!(c.parts, [CopyPart::Body, CopyPart::Learn]);

    // If Aprender fails, the damaged file is where it was.
    learn(&s)
        .with(|c| Ok(c.busy_timeout(std::time::Duration::from_millis(10))?))
        .unwrap();
    let busy = Connection::open(home.file(CopyPart::Learn)).unwrap();
    busy.execute_batch("BEGIN IMMEDIATE").unwrap();
    let e = restore(&s, &file).unwrap_err();
    assert!(e.message.contains("Todo sigue como estaba"), "{e:?}");
    busy.execute_batch("ROLLBACK").unwrap();
    assert!(food(&s).closed().is_some() && home.names("food-damaged-").is_empty());
    let path = home.file(CopyPart::Food);
    assert_eq!(std::fs::read_to_string(path).unwrap(), "rota");

    // Comida opens again without closing the app.
    assert!(!restore(&s, &file).unwrap().restarting);
    food(&s).wait();
    assert_eq!(everything(&s), then);
    assert_eq!(home.names("food-damaged-").len(), 1);
}

#[test]
fn data_that_open_but_cannot_be_read_whole_are_replaced_too() {
    let home = Home::new();
    let s = home.open();
    live(&s);
    let then = everything(&s);
    let file = home.at("copia.planosbackup");
    s.save_full_copy(&file, true).unwrap();
    drop(s);
    let bytes = corrupt(&home.file(CopyPart::Body), "calendar_entry");
    let s = home.open();
    assert!(s.db.is_ok() && s.full_copies().unwrap().can_restore);
    let other = home.at("otra.planosbackup");
    let saved = s.save_full_copy(&other, true).unwrap();
    assert_eq!(saved.missing, [CopyPart::Body]);
    assert!(!restore(&s, &file).unwrap().restarting);
    food(&s).wait();
    assert_eq!(everything(&s), then);
    let aside = home.names("body-os-damaged-");
    assert_eq!(std::fs::read(home.data().join(&aside[0])).unwrap(), bytes);
}

#[test]
fn what_cannot_be_undone_is_not_called_the_same_as_before() {
    let home = Home::new();
    let s = home.open();
    live(&s);
    let file = home.at("copia.planosbackup");
    s.save_full_copy(&file, true).unwrap();
    drop(s);
    let bytes = corrupt(&home.file(CopyPart::Body), "calendar_entry");
    corrupt(&home.file(CopyPart::Learn), "knowledge_source");
    let s = home.open();
    learn(&s)
        .with(|c| Ok(c.busy_timeout(std::time::Duration::from_millis(10))?))
        .unwrap();
    let busy = Connection::open(home.file(CopyPart::Learn)).unwrap();
    busy.execute_batch("BEGIN IMMEDIATE").unwrap();
    // Cuerpo changes, Aprender does not, and what there was in Cuerpo is not in any copy.
    let e = restore(&s, &file).unwrap_err();
    assert!(
        e.message.contains("parte de los datos ha cambiado"),
        "{e:?}"
    );
    let aside = home.names("body-os-damaged-");
    assert_eq!(std::fs::read(home.data().join(&aside[0])).unwrap(), bytes);
}

#[test]
fn only_one_copy_at_a_time() {
    let home = Home::new();
    let s = home.open();
    let _one = s.full().unwrap().start().unwrap();
    let e = s
        .save_full_copy(&home.at("copia.planosbackup"), true)
        .unwrap_err();
    assert!(e.message.contains("Espera a que termine"));
    assert!(Db::open(&home.file(CopyPart::Body)).is_ok());
}
