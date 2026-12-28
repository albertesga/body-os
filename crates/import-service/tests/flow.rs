use std::path::{Path, PathBuf};

use body_os_domain::assessment::result::{AttemptInput, Conditions, ResultInput, SideInput};
use body_os_domain::assessment::{AssessmentCatalog, MeasurementSource, Side};
use body_os_import::{ColumnMap, DataKind, Decimal, ImportError, Kind, Mapping};
use body_os_import_service::*;
use body_os_storage::Db;

const NOW: &str = "2026-12-10T12:00:00Z";

fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, body).unwrap();
    p
}

fn manual(db: &Db, metric: &str, on: &str, v: f64) -> u32 {
    let spec = AssessmentCatalog::bundled()
        .metric(metric)
        .unwrap()
        .spec(AssessmentCatalog::bundled().version);
    let input = ResultInput {
        metric_id: metric.into(),
        performed_at: format!("{on}T09:00:00Z"),
        performed_on: on.into(),
        measurement_source: if metric.starts_with("vo2") {
            MeasurementSource::Wearable
        } else {
            MeasurementSource::Field
        },
        sides: vec![SideInput {
            side: Side::None,
            attempts: vec![AttemptInput {
                value: Some(v),
                valid: true,
                ..Default::default()
            }],
        }],
        body_mass_kg: None,
        external_load_kg: None,
        grip_type: None,
        timing_method: None,
        conditions: Conditions::default(),
    };
    db.insert_measurement(&input.validate(&spec, NOW).unwrap(), None, NOW)
        .unwrap()
}

const CSV: &str = "Fecha,Peso (kg),FC en reposo,Pasos\n\
2026-03-01 08:00:00,80.5,52,3000\n\
2026-03-01 18:00:00,,,4000\n\
2026-03-02 08:00:00,80.1,51,\n";

fn confirm_all(ws: &Workspace, db: &Db, a: &ImportAnalysis) -> ImportResult {
    let kinds = a.kinds.iter().map(|k| k.kind).collect();
    ws.confirm(
        db,
        &a.token,
        ConfirmInput {
            kinds,
            include_probable: vec![],
        },
        NOW,
    )
    .unwrap()
}

#[test]
fn csv_flow_select_preview_duplicates_confirm_result() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open_in_memory().unwrap();
    let ws = Workspace::new();
    let p = write(dir.path(), "datos.csv", CSV);
    // Select + analyze: the mapping is guessed from the headers and shown.
    let a = ws.analyze_file(&p, 60, None).unwrap();
    assert_eq!(
        (a.adapter_id.as_str(), a.file_name.as_str()),
        ("csv", "datos.csv")
    );
    assert!(a.mapping_suggested && !a.needs_mapping);
    assert_eq!(a.mapping.as_ref().unwrap().columns.len(), 3);
    assert_eq!(a.columns.as_ref().unwrap().len(), 4);
    let rows = |k: DataKind| {
        a.kinds
            .iter()
            .find(|x| x.kind == k)
            .map(|x| (x.rows, x.records, x.daily))
    };
    assert_eq!(rows(DataKind::BodyMass), Some((2, 2, false)));
    assert_eq!(
        rows(DataKind::Steps),
        Some((1, 2, true)),
        "two readings, one daily row"
    );
    assert!(!a.preview.is_empty() && a.preview.len() <= 20);
    // Nothing is written before confirming.
    assert_eq!(db.count_imported_rows().unwrap(), 0);
    // Duplicates: everything is new.
    let d = ws.check_duplicates(&db, &a.token).unwrap();
    assert!(d
        .per_kind
        .iter()
        .all(|k| k.exact == 0 && k.conflicts == 0 && k.new > 0));
    // Confirm with consent.
    let r = confirm_all(&ws, &db, &a);
    assert!(r.batch_id.is_some());
    assert_eq!(
        r.per_kind
            .iter()
            .find(|k| k.kind == DataKind::BodyMass)
            .unwrap()
            .inserted,
        2
    );
    // Provenance and series.
    let b = &batch_metas(&db).unwrap()[0];
    assert_eq!(
        (b.file_name.as_str(), b.sha256.len(), b.live_rows as u64),
        ("datos.csv", 64, 5)
    );
    assert!(b.consent.contains(&DataKind::BodyMass));
    let s = imported_series(&db, DataKind::BodyMass, None).unwrap();
    assert_eq!(
        (s.unit.as_str(), s.points.len(), s.points[0].value),
        ("kg", 2, 80.1)
    );
    let st = imported_series(&db, DataKind::Steps, None).unwrap();
    assert!(st.daily && st.points[0].value == 7000.0 && st.points[0].records == Some(2.0));
}

#[test]
fn consent_is_granular_and_required() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open_in_memory().unwrap();
    let ws = Workspace::new();
    let a = ws
        .analyze_file(&write(dir.path(), "d.csv", CSV), 60, None)
        .unwrap();
    // Nothing marked.
    let e = ws.confirm(
        &db,
        &a.token,
        ConfirmInput {
            kinds: vec![],
            include_probable: vec![],
        },
        NOW,
    );
    assert!(matches!(e, Err(ServiceError::Validation(_))));
    // A kind the file does not have.
    let e = ws.confirm(
        &db,
        &a.token,
        ConfirmInput {
            kinds: vec![DataKind::Hrv],
            include_probable: vec![],
        },
        NOW,
    );
    assert!(matches!(e, Err(ServiceError::Validation(_))));
    // Only resting heart rate.
    let r = ws
        .confirm(
            &db,
            &a.token,
            ConfirmInput {
                kinds: vec![DataKind::RestingHeartRate],
                include_probable: vec![],
            },
            NOW,
        )
        .unwrap();
    assert!(r
        .per_kind
        .iter()
        .any(|k| k.kind == DataKind::BodyMass && k.not_consented == 2 && k.inserted == 0));
    assert_eq!(
        imported_series(&db, DataKind::BodyMass, None)
            .unwrap()
            .points
            .len(),
        0
    );
    assert_eq!(
        imported_series(&db, DataKind::RestingHeartRate, None)
            .unwrap()
            .points
            .len(),
        2
    );
    assert_eq!(
        batch_metas(&db).unwrap()[0].consent,
        vec![DataKind::RestingHeartRate]
    );
}

#[test]
fn importing_the_same_file_twice_adds_nothing_and_a_new_value_never_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open_in_memory().unwrap();
    let ws = Workspace::new();
    let p = write(dir.path(), "d.csv", CSV);
    let a = ws.analyze_file(&p, 60, None).unwrap();
    confirm_all(&ws, &db, &a);
    let before = db.count_imported_rows().unwrap();
    // Same file again.
    let a2 = ws.analyze_file(&p, 60, None).unwrap();
    let d = ws.check_duplicates(&db, &a2.token).unwrap();
    assert!(d.per_kind.iter().all(|k| k.new == 0 && k.exact > 0));
    let r = confirm_all(&ws, &db, &a2);
    assert_eq!(r.batch_id, None);
    assert_eq!(db.count_imported_rows().unwrap(), before);
    // Same date and source, another weight: a conflict, and the original stays.
    let sub = dir.path().join("otro");
    std::fs::create_dir(&sub).unwrap();
    let p2 = write(&sub, "d.csv", &CSV.replace("80.5", "99.9"));
    let a3 = ws.analyze_file(&p2, 60, None).unwrap();
    let d = ws.check_duplicates(&db, &a3.token).unwrap();
    assert_eq!(
        d.per_kind
            .iter()
            .find(|k| k.kind == DataKind::BodyMass)
            .unwrap()
            .conflicts,
        1
    );
    assert_eq!(d.conflict_examples[0].existing, 80.5);
    confirm_all(&ws, &db, &a3);
    let values: Vec<f64> = imported_series(&db, DataKind::BodyMass, None)
        .unwrap()
        .points
        .iter()
        .map(|p| p.value)
        .collect();
    assert_eq!(values, vec![80.1, 80.5]);
}

#[test]
fn staged_import_expires_with_cancel_and_after_confirm() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open_in_memory().unwrap();
    let ws = Workspace::new();
    let a = ws
        .analyze_file(&write(dir.path(), "d.csv", CSV), 60, None)
        .unwrap();
    assert!(matches!(
        ws.check_duplicates(&db, "nope"),
        Err(ServiceError::Stale(_))
    ));
    assert!(matches!(
        ws.confirm(
            &db,
            "nope",
            ConfirmInput {
                kinds: vec![DataKind::BodyMass],
                include_probable: vec![]
            },
            NOW
        ),
        Err(ServiceError::Stale(_))
    ));
    ws.cancel();
    assert!(matches!(
        ws.check_duplicates(&db, &a.token),
        Err(ServiceError::Stale(_))
    ));
    let a = ws
        .analyze_file(&write(dir.path(), "d.csv", CSV), 60, None)
        .unwrap();
    confirm_all(&ws, &db, &a);
    assert!(
        matches!(
            ws.check_duplicates(&db, &a.token),
            Err(ServiceError::Stale(_))
        ),
        "a token works once"
    );
}

#[test]
fn explicit_mapping_and_unmapped_files() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    // Nothing recognizable: the user must map the columns.
    let p = write(dir.path(), "raro.csv", "x,y\n2026-03-01 08:00:00,80\n");
    let a = ws.analyze_file(&p, 0, None).unwrap();
    assert!(a.needs_mapping && a.mapping.is_none() && a.kinds.is_empty());
    let db = Db::open_in_memory().unwrap();
    assert!(matches!(
        ws.check_duplicates(&db, &a.token),
        Err(ServiceError::Validation(_))
    ));
    let m = Mapping {
        timestamp_column: "x".into(),
        timezone_offset_min: 0,
        decimal: Decimal::Dot,
        source_name: "Mi báscula".into(),
        columns: vec![ColumnMap {
            column: "y".into(),
            kind: Kind::BodyMass,
            unit: "kg".into(),
            hrv_method: None,
        }],
    };
    let b = ws.remap(&a.token, m.clone(), 0).unwrap();
    assert!(!b.needs_mapping);
    assert_eq!(b.kinds[0].kind, DataKind::BodyMass);
    // A bad mapping is refused and the staged import survives.
    let mut bad = m;
    bad.columns[0].unit = "stone".into();
    assert!(matches!(
        ws.remap(&b.token, bad, 0),
        Err(ServiceError::Import(ImportError::InvalidMapping { .. }))
    ));
    assert!(ws.check_duplicates(&db, &b.token).is_ok());
}

#[test]
fn file_errors_are_typed_and_leave_the_last_error_on_the_adapter() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let p = write(dir.path(), "roto.gpx", "<gpx><trk></gpx>");
    assert!(matches!(
        ws.analyze_file(&p, 0, None),
        Err(ServiceError::Import(ImportError::CorruptFile))
    ));
    assert!(ws.last_errors().contains_key("gpx"));
    assert!(
        ws.analyze_file(dir.path(), 0, None).is_err(),
        "a folder is refused"
    );
    assert!(matches!(
        ws.analyze_file(&dir.path().join("no.csv"), 0, None),
        Err(ServiceError::Import(ImportError::Io))
    ));
    assert!(matches!(
        ws.analyze_file(&p, 5000, None),
        Err(ServiceError::Validation(_))
    ));
}

fn tcx(creator: &str, start: &str, secs: u32) -> String {
    format!(
        r#"<TrainingCenterDatabase><Activities><Activity Sport="Running"><Id>{start}</Id>
<Lap StartTime="{start}"><TotalTimeSeconds>{secs}</TotalTimeSeconds><DistanceMeters>5000</DistanceMeters></Lap>
<Creator><Name>{creator}</Name></Creator></Activity></Activities></TrainingCenterDatabase>"#
    )
}

#[test]
fn the_same_run_from_two_sources_is_a_probable_duplicate_skipped_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open_in_memory().unwrap();
    let ws = Workspace::new();
    let a = ws
        .analyze_file(
            &write(
                dir.path(),
                "a.tcx",
                &tcx("Garmin", "2026-03-01T06:00:00Z", 1800),
            ),
            0,
            None,
        )
        .unwrap();
    confirm_all(&ws, &db, &a);
    // Another source: 40 s later, 1 % longer.
    let b = ws
        .analyze_file(
            &write(
                dir.path(),
                "b.tcx",
                &tcx("Strava", "2026-03-01T06:00:40Z", 1818),
            ),
            0,
            None,
        )
        .unwrap();
    let d = ws.check_duplicates(&db, &b.token).unwrap();
    assert_eq!(d.probable.len(), 1);
    assert_eq!(
        (
            d.probable[0].index,
            d.probable[0].other_source_name.as_str()
        ),
        (0, "Garmin")
    );
    // Default: skipped.
    let r = ws
        .confirm(
            &db,
            &b.token,
            ConfirmInput {
                kinds: vec![DataKind::Activity],
                include_probable: vec![],
            },
            NOW,
        )
        .unwrap();
    assert_eq!(r.batch_id, None);
    assert_eq!(r.per_kind[0].probable_skipped, 1);
    assert_eq!(imported_activities(&db, None).unwrap().len(), 1);
    // The user can include it. An index that is not a probable duplicate is refused.
    let b = ws
        .analyze_file(
            &write(
                dir.path(),
                "b.tcx",
                &tcx("Strava", "2026-03-01T06:00:40Z", 1818),
            ),
            0,
            None,
        )
        .unwrap();
    assert!(ws
        .confirm(
            &db,
            &b.token,
            ConfirmInput {
                kinds: vec![DataKind::Activity],
                include_probable: vec![7]
            },
            NOW
        )
        .is_err());
    let r = ws
        .confirm(
            &db,
            &b.token,
            ConfirmInput {
                kinds: vec![DataKind::Activity],
                include_probable: vec![0],
            },
            NOW,
        )
        .unwrap();
    assert!(r.batch_id.is_some());
    assert_eq!(imported_activities(&db, None).unwrap().len(), 2);
    // A different run (hours later) is not a duplicate.
    let c = ws
        .analyze_file(
            &write(
                dir.path(),
                "c.tcx",
                &tcx("Polar", "2026-03-01T18:00:00Z", 1800),
            ),
            0,
            None,
        )
        .unwrap();
    assert!(ws
        .check_duplicates(&db, &c.token)
        .unwrap()
        .probable
        .is_empty());
}

#[test]
fn importing_never_touches_manual_data() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open_in_memory().unwrap();
    manual(&db, "body-mass", "2026-03-01", 80.0);
    let skip = [
        "import_batch",
        "imported_sample",
        "imported_daily",
        "imported_activity",
    ];
    let before = db.dump_tables_except(&skip).unwrap();
    let ws = Workspace::new();
    let a = ws
        .analyze_file(&write(dir.path(), "d.csv", CSV), 60, None)
        .unwrap();
    confirm_all(&ws, &db, &a);
    let b = ws
        .analyze_file(
            &write(
                dir.path(),
                "a.tcx",
                &tcx("Garmin", "2026-03-01T06:00:00Z", 1800),
            ),
            0,
            None,
        )
        .unwrap();
    confirm_all(&ws, &db, &b);
    let first = batch_metas(&db).unwrap();
    assert!(db
        .delete_import_batch(first.last().unwrap().id, NOW)
        .unwrap());
    assert_eq!(db.dump_tables_except(&skip).unwrap(), before);
    assert!(
        before.contains("assessment_measurement:Integer"),
        "the manual measurement is in the snapshot"
    );
}

#[test]
fn comparison_pairs_by_date_and_keeps_each_origin() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open_in_memory().unwrap();
    manual(&db, "body-mass", "2026-03-01", 80.2);
    manual(&db, "body-mass", "2026-03-20", 79.0); // nothing imported near it
    let ws = Workspace::new();
    let a = ws
        .analyze_file(&write(dir.path(), "d.csv", CSV), 60, None)
        .unwrap();
    confirm_all(&ws, &db, &a);
    let c = get_comparison(&db, ComparisonMetric::BodyMass).unwrap();
    assert_eq!(c.pairs.len(), 1);
    let p = &c.pairs[0];
    assert_eq!(
        (
            p.manual_day.as_str(),
            p.manual_value,
            p.imported_value,
            p.days_apart
        ),
        ("2026-03-01", 80.2, 80.5, 0)
    );
    assert!((p.difference - 0.3).abs() < 1e-9);
    assert_eq!(p.imported_source, "d");
    assert_eq!(c.manual_only.len(), 1);
    assert_eq!(c.manual_only[0].day, "2026-03-20");
    assert_eq!(
        c.imported_only.len(),
        1,
        "the import of the 2nd of March pairs with nothing"
    );
}

#[test]
fn comparison_window_and_vo2_rules() {
    let db = Db::open_in_memory().unwrap();
    manual(&db, "vo2max-wearable", "2026-03-01", 45.0);
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let json = r#"{"schema":"body-os-import/v1","source":{"name":"Watch"},"samples":[
      {"kind":"vo2max_estimate","start":"2026-03-05T08:00:00Z","value":47,"unit":"ml/kg/min"},
      {"kind":"vo2max_estimate","start":"2026-03-03T08:00:00Z","value":46,"unit":"ml/kg/min"}]}"#;
    let a = ws
        .analyze_file(&write(dir.path(), "v.json", json), 0, None)
        .unwrap();
    confirm_all(&ws, &db, &a);
    let c = get_comparison(&db, ComparisonMetric::Vo2maxEstimate).unwrap();
    assert_eq!(c.pairs.len(), 1);
    assert_eq!(
        (c.pairs[0].imported_value, c.pairs[0].days_apart),
        (46.0, 2),
        "the closest within 3 days"
    );
    assert_eq!(c.imported_only.len(), 1);
    assert!(c
        .notes
        .iter()
        .any(|n| n.contains("nunca con la de laboratorio")));
}

#[test]
fn integrations_are_honest_and_sync_is_off() {
    let db = Db::open_in_memory().unwrap();
    let ws = Workspace::new();
    let list = list_integrations(&db, &ws.last_errors()).unwrap();
    let get = |id: &str| list.iter().find(|i| i.id == id).unwrap();
    for id in ["csv", "json", "gpx", "tcx", "fit", "apple_health_export"] {
        assert_eq!(
            (get(id).status, get(id).method),
            (IntegrationStatus::Available, IntegrationMethod::File)
        );
    }
    let hk = get("healthkit_direct");
    assert_eq!(hk.status, IntegrationStatus::NotAvailable);
    assert!(hk.status_reason.as_deref().unwrap().contains("macOS"));
    for id in [
        "garmin_api",
        "polar_api",
        "withings_api",
        "whoop_api",
        "oura_api",
        "strava_api",
        "google_health_api",
    ] {
        assert_eq!(
            (get(id).status, get(id).method),
            (IntegrationStatus::NotAvailable, IntegrationMethod::Api)
        );
    }
    assert!(list.iter().all(|i| i.sync == SyncState::Off));
    assert!(list.iter().all(
        |i| i.status == IntegrationStatus::NotAvailable || i.method == IntegrationMethod::File
    ));
}

// ---- architecture and privacy guards ----

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn files_under(dir: &Path, ext: &[&str], out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            files_under(&p, ext, out);
        } else if p.extension().is_some_and(|x| ext.iter().any(|y| x == *y)) {
            out.push(p);
        }
    }
}

#[test]
fn dashboard_reports_and_recommendations_do_not_depend_on_imports() {
    for manifest in [
        "crates/domain/Cargo.toml",
        "crates/report-pdf/Cargo.toml",
        "crates/import/Cargo.toml",
    ] {
        let t = read(manifest);
        assert!(!t.contains("body-os-import-service"), "{manifest}");
    }
    for manifest in ["crates/domain/Cargo.toml", "crates/report-pdf/Cargo.toml"] {
        assert!(!read(manifest).contains("body-os-import"), "{manifest}");
    }
    for f in [
        "dashboard",
        "report",
        "recommend",
        "goals",
        "plan",
        "workout",
        "calendar",
        "assessment",
        "exercises",
        "commands",
    ] {
        // AppState only holds the staging slot; no rule or query of imports lives there.
        let s =
            read(&format!("src-tauri/src/{f}.rs")).replace("body_os_import_service::Workspace", "");
        assert!(
            !s.contains("body_os_import") && !s.contains("imported_"),
            "src-tauri/src/{f}.rs"
        );
    }
    let mut files = vec![];
    files_under(&root().join("src"), &["ts", "tsx"], &mut files);
    for f in files {
        let rel = f
            .strip_prefix(root())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let is_import_side = rel.starts_with("src/features/imports/")
            || rel.starts_with("src/ipc/")
            || rel == "src/app/App.tsx"
            || rel == "src/app/App.test.tsx"
            || rel == "src/test/importsFixtures.ts";
        if !is_import_side {
            let s = std::fs::read_to_string(&f).unwrap();
            // In Aprender `imported` says that a topic is already in the library.
            let is_learn = rel.starts_with("src/features/learn/")
                || rel == "src/test/learnFixtures.ts"
                || rel == "src/test/workshopFixtures.ts";
            assert!(
                !s.contains("features/imports")
                    && (is_learn || !s.to_lowercase().contains("imported")),
                "{rel}"
            );
        }
    }
    // The storage reads of imported data are only used by this crate and the commands.
    for f in ["dashboard", "report", "recommend"] {
        let s = std::fs::read_to_string(root().join(format!("crates/storage/src/{f}.rs"))).unwrap();
        assert!(!s.contains("imported_"), "crates/storage/src/{f}.rs");
    }
}

#[test]
fn capability_and_csp_grant_no_files_network_or_dialogs() {
    let cap = read("src-tauri/capabilities/main.json");
    let v: serde_json::Value = serde_json::from_str(&cap).unwrap();
    for p in v["permissions"].as_array().unwrap() {
        let p = p.as_str().unwrap();
        assert!(p.starts_with("allow-"), "only own-command permissions: {p}");
        for bad in [
            "fs:", "shell:", "http:", "dialog:", "opener:", "sql:", "process:",
        ] {
            assert!(!p.contains(bad), "{p}");
        }
    }
    // No page of the internet can call a command, the tutorial player included.
    assert!(v.get("remote").is_none());
    let conf: serde_json::Value = serde_json::from_str(&read("src-tauri/tauri.conf.json")).unwrap();
    let csp = &conf["app"]["security"]["csp"];
    for (directive, value) in [
        ("default-src", "'self'"),
        ("script-src", "'self'"),
        ("connect-src", "ipc: http://ipc.localhost"),
        ("img-src", "'self' data: bodyos-media:"),
        ("media-src", "bodyos-media:"),
        // The local page with the tutorial player; its port changes in every run.
        ("frame-src", "http://localhost:*"),
    ] {
        assert_eq!(csp[directive], value, "{directive}");
    }
    let deps = read("crates/import-service/Cargo.toml") + &read("crates/import/Cargo.toml");
    for bad in ["reqwest", "ureq", "hyper", "tokio", "tauri"] {
        assert!(!deps.contains(bad), "{bad}");
    }
}

#[test]
fn migration_stores_no_credentials() {
    let sql = (read("crates/storage/migrations/0010_imports.sql")
        + &read("crates/storage/migrations/0011_imported_sleep.sql"))
        .to_lowercase();
    // Comments aside, no column that could hold a secret.
    let code: String = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    for bad in [
        "token",
        "password",
        "secret",
        "api_key",
        "apikey",
        "credential",
    ] {
        assert!(!code.contains(bad), "{bad}");
    }
}

#[test]
fn a_file_recognized_by_content_warns_about_its_extension() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let a = ws
        .analyze_file(
            &write(
                dir.path(),
                "notas.txt",
                &tcx("Garmin", "2026-03-01T06:00:00Z", 1800),
            ),
            0,
            None,
        )
        .unwrap();
    assert_eq!(a.adapter_id, "tcx");
    assert!(a
        .notices
        .iter()
        .any(|n| n.contains("TCX") && n.contains("por su contenido") && n.contains(".txt")));
    let ok = ws
        .analyze_file(
            &write(
                dir.path(),
                "bien.tcx",
                &tcx("Garmin", "2026-03-01T06:00:00Z", 1800),
            ),
            0,
            None,
        )
        .unwrap();
    assert!(ok.notices.iter().all(|n| !n.contains("por su contenido")));
}

#[test]
fn daily_totals_of_two_sources_stay_separate() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open_in_memory().unwrap();
    let ws = Workspace::new();
    for (name, v) in [("iPhone", 4000), ("Watch", 3000)] {
        let json = format!(
            r#"{{"schema":"body-os-import/v1","source":{{"name":"{name}"}},"samples":[
              {{"kind":"steps","start":"2026-03-01T08:00:00Z","value":{v},"unit":"count"}}]}}"#
        );
        let a = ws
            .analyze_file(&write(dir.path(), &format!("{name}.json"), &json), 0, None)
            .unwrap();
        confirm_all(&ws, &db, &a);
    }
    let s = imported_series(&db, DataKind::Steps, None).unwrap();
    let mut got: Vec<(String, f64)> = s
        .points
        .iter()
        .map(|p| (p.source_name.clone(), p.value))
        .collect();
    got.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        got,
        vec![
            ("Watch".to_string(), 3000.0),
            ("iPhone".to_string(), 4000.0)
        ],
        "never summed"
    );
}

const APPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<HealthData locale="es_ES">
 <Record type="HKQuantityTypeIdentifierBodyMass" sourceName="Scale" unit="kg" startDate="2026-03-02 08:00:00 +0100" endDate="2026-03-02 08:00:00 +0100" value="80.2"/>
 <Record type="HKCategoryTypeIdentifierSleepAnalysis" sourceName="Watch" startDate="2026-03-01 23:00:00 +0100" endDate="2026-03-02 03:00:00 +0100" value="HKCategoryValueSleepAnalysisAsleepCore"/>
 <Record type="HKCategoryTypeIdentifierSleepAnalysis" sourceName="Watch" startDate="2026-03-02 03:00:00 +0100" endDate="2026-03-02 06:30:00 +0100" value="HKCategoryValueSleepAnalysisAsleepDeep"/>
 <Record type="HKQuantityTypeIdentifierDietaryWater" sourceName="Watch" unit="mL" startDate="2026-03-02 08:00:00 +0100" endDate="2026-03-02 08:00:00 +0100" value="250"/>
</HealthData>"#;

#[test]
fn apple_health_sleep_needs_its_own_consent_is_deduplicated_and_deleted_with_its_batch() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open_in_memory().unwrap();
    let ws = Workspace::new();
    let p = write(dir.path(), "export.xml", APPLE);
    let a = ws.analyze_file(&p, 60, None).unwrap();
    assert_eq!(a.adapter_id, "apple_health_export");
    assert!(a.kinds.iter().any(|k| k.kind == DataKind::Sleep));
    assert!(a.notices.iter().any(|n| n.contains("no importa")));

    // Without ticking sleep nothing of it is stored.
    let r = ws
        .confirm(
            &db,
            &a.token,
            ConfirmInput {
                kinds: vec![DataKind::BodyMass],
                include_probable: vec![],
            },
            NOW,
        )
        .unwrap();
    let sleep = r
        .per_kind
        .iter()
        .find(|k| k.kind == DataKind::Sleep)
        .unwrap();
    assert_eq!((sleep.inserted, sleep.not_consented), (0, 1));
    assert_eq!(db.imported_sleep(10).unwrap().len(), 0);

    // Now with sleep: one night, 7.5 h asleep, then the same file is all duplicates.
    let a = ws.analyze_file(&p, 60, None).unwrap();
    let r = confirm_all(&ws, &db, &a);
    let id = r.batch_id.expect("batch");
    let nights = imported_sleep(&db, None).unwrap();
    assert_eq!(nights.len(), 1);
    assert_eq!(nights[0].asleep_s, 7.5 * 3600.0);
    assert_eq!(nights[0].local_day, "2026-03-02");
    let a = ws.analyze_file(&p, 60, None).unwrap();
    let dup = ws.check_duplicates(&db, &a.token).unwrap();
    assert!(dup
        .per_kind
        .iter()
        .any(|k| k.kind == DataKind::Sleep && k.exact == 1));
    let r = confirm_all(&ws, &db, &a);
    assert_eq!(r.batch_id, None);

    // Deleting the batch removes the night and keeps the record.
    assert!(db.delete_import_batch(id, NOW).unwrap());
    assert!(imported_sleep(&db, None).unwrap().is_empty());
    let metas = batch_metas(&db).unwrap();
    assert!(metas[0].deleted_at.is_some());
    assert_eq!(metas[0].live_rows, 0.0);
}
