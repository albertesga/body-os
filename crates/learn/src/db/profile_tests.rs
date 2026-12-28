use super::*;
use crate::db::{self, migrations, DB_FILE_NAME};
use crate::domain::profile::{STEP_DOMAINS, STEP_PROFILE, STEP_SUMMARY};

fn fresh() -> Connection {
    db::open_in_memory().unwrap()
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

/// A complete, valid profile built from the seeded defaults.
fn filled(conn: &Connection) -> ProfileData {
    let mut d = load(conn).unwrap().data;
    d.profile.nickname = "Tito".into();
    d.profile.preferred_time_slots = vec!["morning".into(), "night".into()];
    for c in &mut d.domain_configs {
        match c.domain_id.as_str() {
            "english" => {
                c.is_selected = true;
                c.priority_rank = Some(1);
                c.weekly_minutes = 90;
                c.desired_outcome = "Conversar con fluidez".into();
            }
            "history" => {
                c.is_selected = true;
                c.priority_rank = Some(2);
                c.weekly_minutes = 60;
            }
            _ => {}
        }
    }
    d
}

fn input(data: ProfileData, step: u8, complete: bool) -> SaveProfileInput {
    SaveProfileInput {
        data,
        completed_step: step,
        complete,
    }
}

#[test]
fn seeds_builtin_domains_options_and_defaults() {
    let conn = fresh();
    let catalog = load_catalog(&conn).unwrap();
    let ids: Vec<_> = catalog.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "english",
            "history",
            "rhetoric",
            "humor",
            "core-economics",
            "core-science",
            "core-philosophy",
            "core-music-production"
        ]
    );
    let n = |id: &str| catalog.iter().find(|d| d.id == id).unwrap().options.len();
    let labels = |id: &str| -> Vec<String> {
        catalog
            .iter()
            .find(|d| d.id == id)
            .unwrap()
            .options
            .iter()
            .map(|o| o.label.clone())
            .collect()
    };
    assert!(labels("english").contains(&"Pronunciación".to_string()));
    assert!(labels("history").contains(&"Historia de España".to_string()));
    assert!(labels("rhetoric").contains(&"Falacias lógicas".to_string()));
    assert!(labels("humor").contains(&"Timing cómico".to_string()));
    assert_eq!(
        (n("english"), n("history"), n("rhetoric"), n("humor")),
        (9, 14, 10, 10)
    );
    let p = load(&conn).unwrap();
    assert_eq!(p.onboarding_step, 0);
    assert_eq!(p.data.sessions.len(), 3);
    assert_eq!(p.data.availability.len(), 7);
    assert_eq!(p.data.domain_configs.len(), 8);
}

#[test]
fn reopening_does_not_duplicate_seeds() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DB_FILE_NAME);
    drop(db::open(&path).unwrap());
    let conn = db::open(&path).unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM learning_domain"), 8);
    assert_eq!(count(&conn, "SELECT count(*) FROM session_preference"), 3);
}

#[test]
fn migrating_a_version_1_database_keeps_existing_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DB_FILE_NAME);
    {
        let mut conn = Connection::open(&path).unwrap();
        let v1 = rusqlite_migration::Migrations::new(vec![rusqlite_migration::M::up(
            include_str!("../../migrations/0001_app_meta.sql"),
        )]);
        v1.to_latest(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO app_meta (key, value) VALUES ('probe', 'v1')",
            [],
        )
        .unwrap();
    }
    let conn = db::open(&path).unwrap();
    assert_eq!(
        db::schema_version(&conn).unwrap() as usize,
        migrations::latest_version()
    );
    assert_eq!(
        count(&conn, "SELECT count(*) FROM app_meta WHERE key = 'probe'"),
        1
    );
}

#[test]
fn snapshots_are_immutable() {
    let mut conn = fresh();
    let d = filled(&conn);
    save(&mut conn, &input(d, STEP_PROFILE, false)).unwrap();
    assert!(conn
        .execute("UPDATE profile_snapshot SET payload_json = '{}'", [])
        .is_err());
    assert!(conn.execute("DELETE FROM profile_snapshot", []).is_err());
    assert_eq!(count(&conn, "SELECT count(*) FROM profile_snapshot"), 1);
}

#[test]
fn full_profile_round_trips_and_persists_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DB_FILE_NAME);
    let expected = {
        let mut conn = db::open(&path).unwrap();
        let mut d = filled(&conn);
        let listening = load_catalog(&conn).unwrap()[0]
            .options
            .iter()
            .find(|o| o.key == "listening")
            .unwrap()
            .id;
        d.domain_configs[0].selected_options = vec![SelectedOption {
            option_id: listening,
            importance: Some(5),
        }];
        d.goals = vec![
            LevelGoal {
                domain_id: "english".into(),
                skill_key: None,
                framework: Some("cefr".into()),
                current_level: Some("B1".into()),
                target_level: Some("C1".into()),
            },
            LevelGoal {
                domain_id: "english".into(),
                skill_key: Some("listening".into()),
                framework: Some("cefr".into()),
                current_level: Some("B2".into()),
                target_level: None,
            },
            LevelGoal {
                domain_id: "english".into(),
                skill_key: Some("speaking".into()),
                framework: Some("cefr".into()),
                current_level: Some("B1".into()),
                target_level: None,
            },
        ];
        d.sessions[0].default_minutes = 45;
        d.sessions[1].sources = vec!["youtube".into(), "lectures".into()];
        d.sessions[2].preferred_days = vec![5, 6];
        d.budget.weekly_minutes = 150;
        let res = save(&mut conn, &input(d.clone(), STEP_SUMMARY, true)).unwrap();
        assert_eq!(res.profile.data, d);
        d
    };
    let conn = db::open(&path).unwrap();
    let p = load(&conn).unwrap();
    assert_eq!(p.data, expected);
    assert_eq!(p.onboarding_step, STEP_SUMMARY);
    assert!(p.onboarding_completed_at.is_some());
}

#[test]
fn invalid_save_writes_nothing() {
    let mut conn = fresh();
    let mut d = filled(&conn);
    d.sessions[0].default_minutes = 30;
    let err = save(&mut conn, &input(d, STEP_PROFILE, false)).unwrap_err();
    assert_eq!(err.kind(), "validation");
    assert_eq!(count(&conn, "SELECT count(*) FROM profile_snapshot"), 0);
    assert_eq!(load(&conn).unwrap().data.profile.nickname, "");
}

#[test]
fn level_change_is_kept_in_history() {
    let mut conn = fresh();
    let mut d = filled(&conn);
    d.goals = vec![LevelGoal {
        domain_id: "english".into(),
        skill_key: None,
        framework: Some("cefr".into()),
        current_level: Some("B1".into()),
        target_level: Some("C1".into()),
    }];
    save(&mut conn, &input(d.clone(), STEP_SUMMARY, true)).unwrap();
    d.goals[0].current_level = Some("B2".into());
    save(&mut conn, &input(d, STEP_SUMMARY, true)).unwrap();
    assert_eq!(
        load(&conn).unwrap().data.goals[0].current_level.as_deref(),
        Some("B2")
    );
    let payloads: Vec<String> = conn
        .prepare("SELECT payload_json FROM profile_snapshot ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(payloads.len(), 2);
    let first: serde_json::Value = serde_json::from_str(&payloads[0]).unwrap();
    assert_eq!(first["data"]["goals"][0]["currentLevel"], "B1");
    assert_eq!(list_snapshots(&conn, 10).unwrap().len(), 2);
}

#[test]
fn onboarding_step_only_moves_forward() {
    let mut conn = fresh();
    let d = filled(&conn);
    save(&mut conn, &input(d.clone(), STEP_DOMAINS + 1, false)).unwrap();
    save(&mut conn, &input(d, STEP_DOMAINS, false)).unwrap();
    let p = load(&conn).unwrap();
    assert_eq!(p.onboarding_step, STEP_DOMAINS + 1);
    assert!(p.onboarding_completed_at.is_none());
}

#[test]
fn custom_domain_is_created_configurable_and_unique() {
    let mut conn = fresh();
    let dom = create_custom_domain(&mut conn, "  Jardinería ").unwrap();
    assert_eq!(
        (dom.id.as_str(), dom.name.as_str()),
        ("jardineria", "Jardinería")
    );
    for dup in ["INGLÉS", "ingles", "english", "English"] {
        let err = create_custom_domain(&mut conn, dup).unwrap_err();
        assert_eq!(err.kind(), "validation", "{dup}");
    }
    assert!(create_custom_domain(&mut conn, "Fi\u{202E}lo").is_err());
    assert!(create_custom_domain(&mut conn, "jardinería").is_err());
    assert!(create_custom_domain(&mut conn, "   ").is_err());

    let mut d = filled(&conn);
    let c = d
        .domain_configs
        .iter_mut()
        .find(|c| c.domain_id == "jardineria")
        .unwrap();
    c.is_selected = true;
    c.priority_rank = Some(3);
    c.weekly_minutes = 0;
    save(&mut conn, &input(d, STEP_SUMMARY, true)).unwrap();
    let p = load(&conn).unwrap();
    assert!(p
        .catalog
        .iter()
        .any(|d| d.id == "jardineria" && !d.is_builtin));
    let c = p
        .data
        .domain_configs
        .iter()
        .find(|c| c.domain_id == "jardineria")
        .unwrap();
    assert_eq!(c.priority_rank, Some(3));
}

#[test]
fn custom_option_is_added_selected_and_persisted() {
    let mut conn = fresh();
    let opt = add_domain_option(&mut conn, "history", "topic", "Imperio otomano").unwrap();
    assert_eq!(opt.key, "custom-imperio-otomano");
    assert!(add_domain_option(&mut conn, "history", "topic", "imperio OTOMANO").is_err());
    // A custom topic cannot duplicate a built-in option of the same domain.
    assert!(add_domain_option(&mut conn, "history", "topic", "Civilización romana").is_err());
    assert!(add_domain_option(&mut conn, "history", "no_such_group", "X").is_err());
    assert_eq!(
        add_domain_option(&mut conn, "nope", "topic", "X")
            .unwrap_err()
            .kind(),
        "notFound"
    );
    // Custom option in a built-in group works too.
    add_domain_option(&mut conn, "humor", "humor_style", "Humor absurdo").unwrap();

    let mut d = filled(&conn);
    d.domain_configs[1].selected_options = vec![SelectedOption {
        option_id: opt.id,
        importance: None,
    }];
    save(&mut conn, &input(d, STEP_SUMMARY, true)).unwrap();
    let p = load(&conn).unwrap();
    assert_eq!(
        p.data.domain_configs[1].selected_options[0].option_id,
        opt.id
    );
}
