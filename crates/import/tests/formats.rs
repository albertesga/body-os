use std::sync::atomic::AtomicBool;

use body_os_import::*;

static NO_CANCEL: AtomicBool = AtomicBool::new(false);

fn run(name: &str, bytes: &[u8], mapping: Option<&Mapping>) -> Result<Prepared, ImportError> {
    analyze(
        &bytes[..bytes.len().min(512)],
        name,
        std::io::Cursor::new(bytes),
        60,
        mapping,
        &NO_CANCEL,
    )
}

fn csv_mapping(unit: &str, decimal: Decimal) -> Mapping {
    Mapping {
        timestamp_column: "Date".into(),
        timezone_offset_min: 60,
        decimal,
        source_name: "Mi báscula".into(),
        columns: vec![ColumnMap {
            column: "Weight".into(),
            kind: Kind::BodyMass,
            unit: unit.into(),
            hrv_method: None,
        }],
    }
}

// ---- CSV ----

#[test]
fn csv_mapping_converts_and_keeps_original() {
    let data = "Date,Weight\n2026-03-01 08:00:00,176.4\n2026-03-02 08:00:00,176\n";
    let p = run(
        "w.csv",
        data.as_bytes(),
        Some(&csv_mapping("lb", Decimal::Dot)),
    )
    .unwrap();
    assert_eq!(p.adapter_id, "csv");
    assert_eq!(p.samples.len(), 2);
    let s = &p.samples[0];
    assert!((s.value_si - 80.01).abs() < 0.01);
    assert_eq!((s.raw_value.as_str(), s.raw_unit.as_str()), ("176.4", "lb"));
    assert_eq!(s.start_utc, "2026-03-01T07:00:00Z");
    assert_eq!(p.source_name, "Mi báscula");
}

#[test]
fn csv_comma_decimal_semicolon_and_bom() {
    let data = "\u{feff}Date;Weight\n2026-03-01;72,5\n";
    let p = run(
        "w.csv",
        data.as_bytes(),
        Some(&csv_mapping("kg", Decimal::Comma)),
    )
    .unwrap();
    assert_eq!(p.samples[0].value_si, 72.5);
}

#[test]
fn csv_invalid_rows_are_rejected_with_row_numbers_not_content() {
    let data = "Date,Weight\n2026-03-01,abc\nhoy,80\n2026-03-03,900\n2026-03-04,81\n";
    let p = run(
        "w.csv",
        data.as_bytes(),
        Some(&csv_mapping("kg", Decimal::Dot)),
    )
    .unwrap();
    assert_eq!(p.samples.len(), 1);
    let by = |r: RejectReason| p.rejects.iter().find(|x| x.reason == r).unwrap();
    assert_eq!(by(RejectReason::InvalidValue).first_at, vec![2]);
    assert_eq!(by(RejectReason::InvalidTimestamp).first_at, vec![3]);
    assert_eq!(by(RejectReason::OutOfRange).first_at, vec![4]);
}

#[test]
fn csv_without_mapping_suggests_one_and_stores_nothing() {
    let data = "Fecha,Peso (lb),Pasos\n2026-03-01,176,5000\n";
    let p = run("w.csv", data.as_bytes(), None).unwrap();
    assert!(p.needs_mapping && p.mapping_suggested);
    assert!(p.samples.is_empty() && p.daily.is_empty());
    let m = p.mapping.unwrap();
    assert_eq!(m.timestamp_column, "Fecha");
    assert_eq!(m.columns.len(), 2);
    assert_eq!(m.columns[0].unit, "lb");
    assert_eq!(p.columns.unwrap()[1].examples, vec!["176"]);
}

#[test]
fn csv_hrv_needs_a_method_and_bad_mappings_fail() {
    let data = "Date,HRV\n2026-03-01,45\n";
    let mut m = csv_mapping("ms", Decimal::Dot);
    m.columns = vec![ColumnMap {
        column: "HRV".into(),
        kind: Kind::Hrv,
        unit: "ms".into(),
        hrv_method: None,
    }];
    assert!(matches!(
        run("h.csv", data.as_bytes(), Some(&m)),
        Err(ImportError::InvalidMapping { .. })
    ));
    m.columns[0].hrv_method = Some(HrvMethod::Rmssd);
    let p = run("h.csv", data.as_bytes(), Some(&m)).unwrap();
    assert_eq!(p.samples[0].hrv_method, Some(HrvMethod::Rmssd));
    m.columns[0].column = "Nope".into();
    assert!(run("h.csv", data.as_bytes(), Some(&m)).is_err());
}

#[test]
fn csv_not_utf8_is_refused() {
    let mut data = b"Date,Weight\n2026-03-01,".to_vec();
    data.extend_from_slice(&[0xFF, 0xFE, b'\n']);
    let r = run("w.csv", &data, Some(&csv_mapping("kg", Decimal::Dot)));
    assert_eq!(r.unwrap_err(), ImportError::NotUtf8);
}

#[test]
fn csv_dense_values_fold_into_daily_aggregates_per_source() {
    let mut data = String::from("Date,Steps\n");
    for h in 0..24 {
        data.push_str(&format!("2026-03-01 {h:02}:00:00,100\n"));
    }
    let m = Mapping {
        columns: vec![ColumnMap {
            column: "Steps".into(),
            kind: Kind::Steps,
            unit: "count".into(),
            hrv_method: None,
        }],
        ..csv_mapping("kg", Decimal::Dot)
    };
    let p = run("s.csv", data.as_bytes(), Some(&m)).unwrap();
    assert!(p.samples.is_empty());
    assert_eq!(p.daily.len(), 1);
    assert_eq!((p.daily[0].sum, p.daily[0].n), (2400.0, 24));
    assert_eq!(p.folded[&Kind::Steps], 24);
}

// ---- JSON ----

#[test]
fn json_v1_samples_and_activities() {
    let doc = r#"{"schema":"body-os-import/v1","source":{"name":"Mi iPhone"},
      "samples":[{"kind":"resting_heart_rate","start":"2026-03-01T07:00:00+01:00","value":52,"unit":"bpm"},
                 {"kind":"hrv","start":"2026-03-01T07:00:00Z","value":48,"unit":"ms","hrv_method":"sdnn"},
                 {"kind":"hrv","start":"2026-03-01T07:00:00Z","value":48,"unit":"ms"},
                 {"kind":"nope","start":"2026-03-01T07:00:00Z","value":1,"unit":"x"},
                 {"kind":"body_mass","start":"2026-03-01T07:00:00","value":80,"unit":"kg"}],
      "activities":[{"sport":"Running","start":"2026-03-01T06:00:00Z","duration_s":1800,"distance_m":5000,"avg_hr":150}]}"#;
    let p = run("x.json", doc.as_bytes(), None).unwrap();
    assert_eq!(p.adapter_id, "json");
    assert_eq!(p.samples.len(), 2);
    assert_eq!(p.activities.len(), 1);
    assert_eq!(p.activities[0].sport, "running");
    assert_eq!(p.source_name, "Mi iPhone");
    let r = |x: RejectReason| p.rejects.iter().find(|r| r.reason == x).map(|r| r.count);
    assert_eq!(r(RejectReason::MissingField), Some(1));
    assert_eq!(r(RejectReason::UnknownKind), Some(1));
    // A timestamp without a zone is not accepted in v1.
    assert_eq!(r(RejectReason::InvalidTimestamp), Some(1));
}

#[test]
fn json_future_schema_and_garbage() {
    assert_eq!(
        run("x.json", br#"{"schema":"body-os-import/v9"}"#, None).unwrap_err(),
        ImportError::UnsupportedSchemaVersion
    );
    assert_eq!(
        run("x.json", br#"{"hello":1}"#, None).unwrap_err(),
        ImportError::UnsupportedFormat
    );
    assert_eq!(
        run("x.json", b"{not json", None).unwrap_err(),
        ImportError::CorruptFile
    );
}

#[test]
fn json_generic_array_is_mapped_like_a_csv() {
    let doc = br#"[{"Date":"2026-03-01","Weight":80.5},{"Date":"2026-03-02","Weight":"abc"}]"#;
    let p = run("x.json", doc, Some(&csv_mapping("kg", Decimal::Dot))).unwrap();
    assert_eq!(p.samples.len(), 1);
    assert_eq!(p.samples[0].value_si, 80.5);
    assert_eq!(p.rejects[0].reason, RejectReason::InvalidValue);
}

// ---- GPX / TCX ----

const GPX: &str = r#"<?xml version="1.0"?>
<gpx version="1.1" creator="Garmin Connect" xmlns="http://www.topografix.com/GPX/1/1" xmlns:gpxtpx="http://www.garmin.com/xmlschemas/TrackPointExtension/v1">
<metadata><time>2026-03-01T05:00:00Z</time></metadata>
<trk><name>Mañana</name><type>running</type><trkseg>
<trkpt lat="40.0000" lon="-3.0000"><ele>600</ele><time>2026-03-01T06:00:00Z</time><extensions><gpxtpx:TrackPointExtension><gpxtpx:hr>140</gpxtpx:hr></gpxtpx:TrackPointExtension></extensions></trkpt>
<trkpt lat="40.0090" lon="-3.0000"><ele>601</ele><time>2026-03-01T06:05:00Z</time><extensions><gpxtpx:TrackPointExtension><gpxtpx:hr>160</gpxtpx:hr></gpxtpx:TrackPointExtension></extensions></trkpt>
</trkseg></trk></gpx>"#;

#[test]
fn gpx_summary() {
    let p = run("run.gpx", GPX.as_bytes(), None).unwrap();
    assert_eq!(p.adapter_id, "gpx");
    let a = &p.activities[0];
    assert_eq!(a.sport, "running");
    assert_eq!(a.duration_s, 300.0);
    assert!(
        (a.distance_m.unwrap() - 1001.0).abs() < 5.0,
        "{:?}",
        a.distance_m
    );
    assert_eq!((a.avg_hr, a.max_hr), (Some(150.0), Some(160.0)));
    assert_eq!(a.source_name, "Garmin Connect");
    assert_eq!(a.start_utc, "2026-03-01T06:00:00Z");
    assert!(a
        .origin_note
        .as_deref()
        .unwrap()
        .contains("no el dato del dispositivo"));
}

#[test]
fn gpx_detected_by_content_even_with_wrong_extension() {
    let p = run("notes.txt", GPX.as_bytes(), None).unwrap();
    assert_eq!(p.adapter_id, "gpx");
}

#[test]
fn xml_external_entity_is_not_read() {
    let evil = r#"<?xml version="1.0"?>
<!DOCTYPE gpx [<!ENTITY x SYSTEM "file:///etc/passwd">]>
<gpx creator="&x;"><trk><type>&x;</type><trkseg>
<trkpt lat="1" lon="1"><time>2026-03-01T06:00:00Z</time></trkpt>
<trkpt lat="1.001" lon="1"><time>2026-03-01T06:01:00Z</time></trkpt></trkseg></trk></gpx>"#;
    let p = run("e.gpx", evil.as_bytes(), None).unwrap();
    let all = format!("{:?}{:?}", p.activities, p.source_name);
    assert!(!all.contains("root:"), "{all}");
    assert!(p
        .rejects
        .iter()
        .any(|r| r.reason == RejectReason::EntityIgnored));
}

#[test]
fn xml_entity_bomb_does_not_expand() {
    let mut doc = String::from("<?xml version=\"1.0\"?><!DOCTYPE gpx [<!ENTITY a \"aaaaaaaaaa\">");
    let mut prev = "a".to_string();
    for (i, n) in ["b", "c", "d", "e", "f", "g", "h", "i", "j"]
        .iter()
        .enumerate()
    {
        let body: String = (0..10).map(|_| format!("&{prev};")).collect();
        doc.push_str(&format!("<!ENTITY {n} \"{body}\">"));
        prev = n.to_string();
        let _ = i;
    }
    doc.push_str("]><gpx creator=\"&j;\"><trk><type>&j;</type><trkseg>");
    doc.push_str("<trkpt lat=\"1\" lon=\"1\"><time>2026-03-01T06:00:00Z</time></trkpt>");
    doc.push_str(
        "<trkpt lat=\"1\" lon=\"1\"><time>2026-03-01T06:01:00Z</time></trkpt></trkseg></trk></gpx>",
    );
    let p = run("bomb.gpx", doc.as_bytes(), None).unwrap();
    assert!(p.source_name.len() < 200);
    assert!(p.activities[0].sport.len() <= 40);
}

#[test]
fn xml_depth_limit() {
    let mut doc = String::from("<gpx>");
    for _ in 0..200 {
        doc.push_str("<a>");
    }
    let r = run("d.gpx", doc.as_bytes(), None);
    assert_eq!(r.unwrap_err(), ImportError::XmlLimits);
}

#[test]
fn xml_mismatched_tags_are_corrupt() {
    assert_eq!(
        run("d.gpx", b"<gpx><trk></gpx>", None).unwrap_err(),
        ImportError::CorruptFile
    );
}

const TCX: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<TrainingCenterDatabase xmlns="http://www.garmin.com/xmlschemas/TrainingCenterDatabase/v2">
<Activities><Activity Sport="Running"><Id>2026-03-01T06:00:00Z</Id>
<Lap StartTime="2026-03-01T06:00:00Z"><TotalTimeSeconds>1000</TotalTimeSeconds><DistanceMeters>3000</DistanceMeters><Calories>200</Calories>
 <AverageHeartRateBpm><Value>140</Value></AverageHeartRateBpm><MaximumHeartRateBpm><Value>170</Value></MaximumHeartRateBpm></Lap>
<Lap StartTime="2026-03-01T06:16:40Z"><TotalTimeSeconds>500</TotalTimeSeconds><DistanceMeters>2000</DistanceMeters><Calories>100</Calories>
 <AverageHeartRateBpm><Value>160</Value></AverageHeartRateBpm><MaximumHeartRateBpm><Value>180</Value></MaximumHeartRateBpm></Lap>
<Creator><Name>Forerunner 245</Name></Creator></Activity></Activities></TrainingCenterDatabase>"#;

#[test]
fn tcx_summary_from_laps() {
    let p = run("a.tcx", TCX.as_bytes(), None).unwrap();
    let a = &p.activities[0];
    assert_eq!(
        (a.sport.as_str(), a.duration_s, a.distance_m),
        ("running", 1500.0, Some(5000.0))
    );
    assert!((a.energy_kj.unwrap() - 300.0 * 4.184).abs() < 1e-9);
    assert!((a.avg_hr.unwrap() - (140.0 * 1000.0 + 160.0 * 500.0) / 1500.0).abs() < 1e-9);
    assert_eq!(a.max_hr, Some(180.0));
    assert_eq!(a.source_name, "Forerunner 245");
}

#[test]
fn local_day_of_activities_follows_the_user_zone() {
    // 23:30 UTC is already the next day at UTC+1 (offset used by these tests).
    let tcx = TCX.replace("2026-03-01T06:00:00Z</Id>", "2026-03-01T23:30:00Z</Id>");
    let p = run("a.tcx", tcx.as_bytes(), None).unwrap();
    assert_eq!(p.activities[0].local_day, "2026-03-02");
}

// ---- FIT ----

fn crc16(data: &[u8]) -> u16 {
    const T: [u16; 16] = [
        0x0000, 0xCC01, 0xD801, 0x1400, 0xF001, 0x3C00, 0x2800, 0xE401, 0xA001, 0x6C00, 0x7800,
        0xB401, 0x5000, 0x9C01, 0x8801, 0x4400,
    ];
    let mut crc = 0u16;
    for &b in data {
        let mut tmp = T[(crc & 0xF) as usize];
        crc = (crc >> 4) & 0x0FFF;
        crc = crc ^ tmp ^ T[(b & 0xF) as usize];
        tmp = T[(crc & 0xF) as usize];
        crc = (crc >> 4) & 0x0FFF;
        crc = crc ^ tmp ^ T[((b >> 4) & 0xF) as usize];
    }
    crc
}

/// A minimal valid FIT file: one `session` message.
fn fit_file() -> Vec<u8> {
    let mut body = Vec::new();
    // Definition message, local type 0, little endian, global message 18 (session), 8 fields.
    body.extend_from_slice(&[0x40, 0x00, 0x00, 18, 0, 8]);
    for (num, size, base) in [
        (2u8, 4u8, 0x86u8),
        (7, 4, 0x86),
        (9, 4, 0x86),
        (11, 2, 0x84),
        (16, 1, 0x02),
        (17, 1, 0x02),
        (5, 1, 0x00),
        (22, 2, 0x84),
    ] {
        body.extend_from_slice(&[num, size, base]);
    }
    body.push(0x00); // data message, local 0
    let fit_epoch = 631_065_600u32;
    let start = 1_772_344_800u32 - fit_epoch; // 2026-03-01T06:00:00Z
    body.extend_from_slice(&start.to_le_bytes());
    body.extend_from_slice(&(1_800_000u32).to_le_bytes()); // 1800 s, scale 1000
    body.extend_from_slice(&(500_000u32).to_le_bytes()); // 5000 m, scale 100
    body.extend_from_slice(&(350u16).to_le_bytes()); // kcal
    body.push(150);
    body.push(175);
    body.push(1); // sport running
    body.extend_from_slice(&(42u16).to_le_bytes());
    let mut f = vec![14, 0x20, 0x34, 0x08];
    f.extend_from_slice(&(body.len() as u32).to_le_bytes());
    f.extend_from_slice(b".FIT");
    let hcrc = crc16(&f);
    f.extend_from_slice(&hcrc.to_le_bytes());
    f.extend_from_slice(&body);
    let crc = crc16(&f);
    f.extend_from_slice(&crc.to_le_bytes());
    f
}

#[test]
fn fit_session_summary() {
    let p = run("a.fit", &fit_file(), None).unwrap();
    assert_eq!(p.adapter_id, "fit");
    let a = &p.activities[0];
    assert_eq!(a.sport, "running");
    assert_eq!(a.start_utc, "2026-03-01T06:00:00Z");
    assert_eq!((a.duration_s, a.distance_m), (1800.0, Some(5000.0)));
    assert!((a.energy_kj.unwrap() - 350.0 * 4.184).abs() < 1e-9);
    assert_eq!(
        (a.avg_hr, a.max_hr, a.ascent_m),
        (Some(150.0), Some(175.0), Some(42.0))
    );
}

#[test]
fn fit_corrupt_crc_and_truncation_are_refused() {
    let mut bad = fit_file();
    let n = bad.len();
    bad[n / 2] ^= 0xFF;
    assert_eq!(
        run("a.fit", &bad, None).unwrap_err(),
        ImportError::CorruptFile
    );
    let good = fit_file();
    assert_eq!(
        run("a.fit", &good[..good.len() - 10], None).unwrap_err(),
        ImportError::CorruptFile
    );
}

// ---- limits, cancel, robustness ----

#[test]
fn unknown_format_is_refused() {
    assert_eq!(
        run("x.bin", &[1, 2, 3, 0, 5], None).unwrap_err(),
        ImportError::UnsupportedFormat
    );
}

#[test]
fn stored_rows_are_capped() {
    // 500_001 sparse rows (one per distinct instant) exceed the cap.
    let mut data = String::from("Date,Weight\n");
    for i in 0..=limits::MAX_STORED_ROWS {
        data.push_str(&format!(
            "2026-03-01T{:02}:{:02}:{:02}Z,80\n",
            (i / 3600) % 24,
            (i / 60) % 60,
            i % 60
        ));
    }
    let r = run(
        "big.csv",
        data.as_bytes(),
        Some(&csv_mapping("kg", Decimal::Dot)),
    );
    assert!(matches!(r, Err(ImportError::TooManyRows { .. })));
}

#[test]
fn cancellation_stops_the_read() {
    static CANCEL: AtomicBool = AtomicBool::new(true);
    let data = "Date,Weight\n2026-03-01,80\n";
    let r = analyze(
        data.as_bytes(),
        "w.csv",
        std::io::Cursor::new(data.as_bytes()),
        0,
        Some(&csv_mapping("kg", Decimal::Dot)),
        &CANCEL,
    );
    assert_eq!(r.unwrap_err(), ImportError::Cancelled);
}

#[test]
fn sha256_covers_the_whole_file() {
    let p = run(
        "w.csv",
        b"Date,Weight\n2026-03-01,80\n",
        Some(&csv_mapping("kg", Decimal::Dot)),
    )
    .unwrap();
    assert_eq!(p.size, 26);
    assert_eq!(p.sha256.len(), 64);
    let q = run(
        "w.csv",
        b"Date,Weight\n2026-03-01,81\n",
        Some(&csv_mapping("kg", Decimal::Dot)),
    )
    .unwrap();
    assert_ne!(p.sha256, q.sha256);
}

#[test]
fn smoke_fuzz_never_panics() {
    // Deterministic pseudo-random mutations of valid files of every format.
    let seeds: Vec<(&str, Vec<u8>)> = vec![
        ("a.csv", b"Date,Weight\n2026-03-01,80\n".to_vec()),
        ("a.json", br#"{"schema":"body-os-import/v1","samples":[{"kind":"body_mass","start":"2026-03-01T07:00:00Z","value":80,"unit":"kg"}]}"#.to_vec()),
        ("a.gpx", GPX.as_bytes().to_vec()),
        ("a.tcx", TCX.as_bytes().to_vec()),
        ("a.fit", fit_file()),
    ];
    let m = csv_mapping("kg", Decimal::Dot);
    let mut state = 0x9E3779B97F4A7C15u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for (name, seed) in &seeds {
        for _ in 0..1000 {
            let mut d = seed.clone();
            for _ in 0..(1 + next() % 4) {
                match next() % 3 {
                    0 if !d.is_empty() => {
                        let i = (next() as usize) % d.len();
                        d[i] = next() as u8;
                    }
                    1 if !d.is_empty() => {
                        let i = (next() as usize) % d.len();
                        d.truncate(i);
                    }
                    _ => {
                        let i = if d.is_empty() {
                            0
                        } else {
                            (next() as usize) % d.len()
                        };
                        d.insert(i, next() as u8);
                    }
                }
            }
            let _ = run(name, &d, Some(&m));
            let _ = run(name, &d, None);
        }
    }
}

#[test]
fn crate_has_no_network_dependencies() {
    let out = std::process::Command::new(env!("CARGO"))
        .args([
            "tree",
            "-p",
            "body-os-import",
            "--prefix",
            "none",
            "--edges",
            "normal",
        ])
        .output()
        .unwrap();
    let tree = String::from_utf8_lossy(&out.stdout);
    for bad in [
        "reqwest",
        "hyper",
        "ureq",
        "rustls",
        "openssl",
        "native-tls",
        "tokio",
        "mio",
        "socket2",
        "curl",
        "isahc",
        "attohttpc",
    ] {
        assert!(
            !tree.lines().any(|l| l.starts_with(bad)),
            "network crate {bad} in tree"
        );
    }
}

/// A reader that invents `rows` CSV lines without ever holding the file in memory.
struct Generated {
    next: u64,
    rows: u64,
    buf: Vec<u8>,
    pos: usize,
}

impl std::io::Read for Generated {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        while self.pos >= self.buf.len() {
            if self.next > self.rows {
                return Ok(0);
            }
            self.buf.clear();
            self.pos = 0;
            if self.next == 0 {
                self.buf.extend_from_slice(b"Date,Steps\n");
            } else {
                let s = self.next % 86_400;
                self.buf.extend_from_slice(
                    format!(
                        "2026-03-01T{:02}:{:02}:{:02}Z,1\n",
                        s / 3600,
                        (s / 60) % 60,
                        s % 60
                    )
                    .as_bytes(),
                );
            }
            self.next += 1;
        }
        let n = out.len().min(self.buf.len() - self.pos);
        out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

impl std::io::Seek for Generated {
    fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
        match to {
            std::io::SeekFrom::Start(0) => {
                self.next = 0;
                self.buf.clear();
                self.pos = 0;
                Ok(0)
            }
            _ => Err(std::io::Error::other("only rewinding is supported")),
        }
    }
}

#[test]
fn a_million_dense_rows_fold_into_one_daily_row() {
    let m = Mapping {
        columns: vec![ColumnMap {
            column: "Steps".into(),
            kind: Kind::Steps,
            unit: "count".into(),
            hrv_method: None,
        }],
        ..csv_mapping("kg", Decimal::Dot)
    };
    let src = Generated {
        next: 0,
        rows: 1_000_000,
        buf: vec![],
        pos: 0,
    };
    let p = analyze(b"Date,Steps\n", "s.csv", src, 0, Some(&m), &NO_CANCEL).unwrap();
    assert_eq!(p.records_read, 1_000_000);
    assert_eq!(p.stored_rows(), 1);
    assert_eq!(p.daily[0].n, 1_000_000);
    assert_eq!(p.preview.len(), 20);
}

#[test]
fn a_file_over_its_format_limit_is_refused_with_the_limit() {
    // JSON is read as a tree: 32 MiB. Whitespace padding keeps the test fast.
    let mut body = br#"{"schema":"body-os-import/v1","source":{"name":"x"},"samples":[]}"#.to_vec();
    body.resize(33 * 1024 * 1024, b' ');
    let e = run("big.json", &body, None).unwrap_err();
    assert_eq!(e, ImportError::TooLarge { limit_mib: 32 });
}
