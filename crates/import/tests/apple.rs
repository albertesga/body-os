//! Apple Health export adapter. The files are synthetic, built from the structure described
//! in the change's `research.md`; they must still be checked against a real export.

use std::io::{Cursor, Write};
use std::sync::atomic::AtomicBool;

use body_os_import::*;

static NO_CANCEL: AtomicBool = AtomicBool::new(false);

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE HealthData [
<!ELEMENT HealthData (ExportDate,Me,(Record|Workout|ActivitySummary)*)>
<!ATTLIST HealthData locale CDATA #REQUIRED>
<!ELEMENT Record (MetadataEntry*)>
]>
<HealthData locale="es_ES">
 <ExportDate value="2026-12-01 08:00:00 +0100"/>
 <Me HKCharacteristicTypeIdentifierBiologicalSex="HKBiologicalSexNotSet"/>
"#;

fn export(body: &str) -> String {
    format!("{HEAD}{body}</HealthData>\n")
}

fn rec(ty: &str, src: &str, unit: &str, value: &str, start: &str) -> String {
    format!(
        r#" <Record type="HKQuantityTypeIdentifier{ty}" sourceName="{src}" sourceVersion="17.1" unit="{unit}" creationDate="{start}" startDate="{start}" endDate="{start}" value="{value}"><MetadataEntry key="HKWasUserEntered" value="0"/></Record>
"#
    )
}

fn sleep(value: &str, start: &str, end: &str, src: &str) -> String {
    format!(
        r#" <Record type="HKCategoryTypeIdentifierSleepAnalysis" sourceName="{src}" creationDate="{end}" startDate="{start}" endDate="{end}" value="HKCategoryValueSleepAnalysis{value}"/>
"#
    )
}

fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in entries {
        w.start_file(*name, o).unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn run(name: &str, bytes: &[u8]) -> Result<Prepared, ImportError> {
    analyze(
        &bytes[..bytes.len().min(512)],
        name,
        Cursor::new(bytes),
        60,
        None,
        &NO_CANCEL,
    )
}

fn sample_export() -> String {
    export(&[
        rec("RestingHeartRate", "Apple Watch de Tito", "count/min", "52", "2026-03-01 07:00:00 +0100"),
        rec("VO2Max", "Apple Watch de Tito", "mL/min·kg", "44.5", "2026-03-01 18:00:00 +0100"),
        rec("HeartRateVariabilitySDNN", "Apple Watch de Tito", "ms", "48.2", "2026-03-01 03:00:00 +0100"),
        rec("BodyMass", "Báscula", "lb", "176.4", "2026-03-01 08:00:00 +0100"),
        rec("StepCount", "iPhone de Tito", "count", "3000", "2026-03-01 09:00:00 +0100"),
        rec("StepCount", "iPhone de Tito", "count", "4000", "2026-03-01 15:00:00 +0100"),
        rec("StepCount", "Apple Watch de Tito", "count", "2500", "2026-03-01 09:00:00 +0100"),
        rec("HeartRate", "Apple Watch de Tito", "count/min", "60", "2026-03-01 09:00:00 +0100"),
        rec("HeartRate", "Apple Watch de Tito", "count/min", "140", "2026-03-01 09:10:00 +0100"),
        rec("EnvironmentalAudioExposure", "Apple Watch de Tito", "dBASPL", "70", "2026-03-01 09:00:00 +0100"),
        r#" <Workout workoutActivityType="HKWorkoutActivityTypeRunning" duration="30" durationUnit="min" totalDistance="5" totalDistanceUnit="km" totalEnergyBurned="300" totalEnergyBurnedUnit="kcal" sourceName="Apple Watch de Tito" creationDate="2026-03-01 18:30:00 +0100" startDate="2026-03-01 18:00:00 +0100" endDate="2026-03-01 18:30:00 +0100">
  <WorkoutStatistics type="HKQuantityTypeIdentifierHeartRate" average="150" minimum="100" maximum="175" unit="count/min"/>
 </Workout>
"#
        .to_string(),
    ]
    .concat())
}

#[test]
fn a_zip_with_the_export_is_read_by_content() {
    let xml = sample_export();
    let z = zip_of(&[
        ("apple_health_export/export_cda.xml", b"<ClinicalDocument/>"),
        ("apple_health_export/export.xml", xml.as_bytes()),
        ("apple_health_export/workout-routes/route_1.gpx", b"<gpx/>"),
    ]);
    let p = run("export.zip", &z).unwrap();
    assert_eq!(p.adapter_id, "apple_health_export");
    let rows = p.rows_by_kind();
    assert_eq!(rows[&DataKind::BodyMass], 1);
    assert_eq!(rows[&DataKind::Activity], 1);
    // Two sources of steps and one of heart rate stay as separate daily rows.
    let steps: Vec<_> = p.daily.iter().filter(|d| d.kind == Kind::Steps).collect();
    assert_eq!(steps.len(), 2);
    let phone = steps
        .iter()
        .find(|d| d.source_name == "iPhone de Tito")
        .unwrap();
    assert_eq!((phone.sum, phone.n), (7000.0, 2));
    let watch = steps
        .iter()
        .find(|d| d.source_name == "Apple Watch de Tito")
        .unwrap();
    assert_eq!(watch.sum, 2500.0);
    let hr = p.daily.iter().find(|d| d.kind == Kind::HeartRate).unwrap();
    assert_eq!((hr.min, hr.max, hr.value()), (60.0, 140.0, 100.0));
    // Original and normalized values.
    let w = p.samples.iter().find(|s| s.kind == Kind::BodyMass).unwrap();
    assert_eq!((w.raw_value.as_str(), w.raw_unit.as_str()), ("176.4", "lb"));
    assert!((w.value_si - 80.01).abs() < 0.01);
    assert_eq!(w.local_day, "2026-03-01");
    let hrv = p.samples.iter().find(|s| s.kind == Kind::Hrv).unwrap();
    assert_eq!(hrv.hrv_method, Some(HrvMethod::Sdnn));
    let vo2 = p
        .samples
        .iter()
        .find(|s| s.kind == Kind::Vo2maxEstimate)
        .unwrap();
    assert_eq!(vo2.value_si, 44.5);
    // Workout.
    let a = &p.activities[0];
    assert_eq!(a.sport, "running");
    assert_eq!((a.duration_s, a.distance_m), (1800.0, Some(5000.0)));
    assert!((a.energy_kj.unwrap() - 1255.2).abs() < 1e-6);
    assert_eq!((a.avg_hr, a.max_hr), (Some(150.0), Some(175.0)));
    // A type that is not imported is counted, not an error.
    assert_eq!(p.ignored, 1);
    assert!(p.rejects.is_empty());
    assert_eq!(p.source_name, "Apple Health");
    assert_eq!(p.sha256.len(), 64);
    assert_eq!(
        p.size as usize,
        z.len(),
        "the hash and size are those of the zip"
    );
}

#[test]
fn the_entry_is_found_even_with_another_name() {
    let xml = sample_export();
    let z = zip_of(&[
        ("apple_health_export/exportar.xml", xml.as_bytes()),
        ("apple_health_export/export_cda.xml", b"<ClinicalDocument/>"),
    ]);
    let p = run("exportar.zip", &z).unwrap();
    assert_eq!(p.adapter_id, "apple_health_export");
    assert!(p.records_read > 5);
}

#[test]
fn a_zip_without_health_data_is_not_a_supported_format() {
    let z = zip_of(&[("fotos/a.xml", b"<otra/>"), ("notas.txt", b"hola")]);
    assert_eq!(
        run("cosas.zip", &z).unwrap_err(),
        ImportError::UnsupportedFormat
    );
    let z = zip_of(&[
        ("a/export.xml", sample_export().as_bytes()),
        ("b/export.xml", sample_export().as_bytes()),
    ]);
    assert_eq!(
        run("doble.zip", &z).unwrap_err(),
        ImportError::UnsupportedFormat,
        "two candidates are not guessed"
    );
    assert_eq!(
        run("roto.zip", b"PK\x03\x04 esto no es un zip").unwrap_err(),
        ImportError::CorruptFile
    );
}

#[test]
fn an_extracted_export_xml_works_too() {
    let xml = sample_export();
    let p = run("export.xml", xml.as_bytes()).unwrap();
    assert_eq!(p.adapter_id, "apple_health_export");
    assert_eq!(p.sha256.len(), 64);
    assert_eq!(p.size as usize, xml.len());
}

#[test]
fn bad_records_are_rejected_one_by_one() {
    let xml = export(
        &[
            rec("BodyMass", "x", "stone", "12", "2026-03-01 08:00:00 +0100"),
            rec("BodyMass", "x", "kg", "5", "2026-03-01 08:00:00 +0100"),
            rec("BodyMass", "x", "kg", "abc", "2026-03-01 08:00:00 +0100"),
            rec("BodyMass", "x", "kg", "80", "ayer"),
            rec("BodyMass", "x", "kg", "80", "2026-03-01 08:00:00 +0100"),
        ]
        .concat(),
    );
    let p = run("export.xml", xml.as_bytes()).unwrap();
    assert_eq!(p.samples.len(), 1);
    let n = |r: RejectReason| p.rejects.iter().find(|x| x.reason == r).map(|x| x.count);
    assert_eq!(n(RejectReason::UnknownUnit), Some(1));
    assert_eq!(n(RejectReason::OutOfRange), Some(1));
    assert_eq!(n(RejectReason::InvalidValue), Some(1));
    assert_eq!(n(RejectReason::InvalidTimestamp), Some(1));
}

#[test]
fn declared_entities_are_not_expanded() {
    let xml = format!(
        "{}",
        r#"<?xml version="1.0"?><!DOCTYPE HealthData [<!ENTITY lol "lol"><!ENTITY lol2 "&lol;&lol;&lol;">]><HealthData>
 <Record type="HKQuantityTypeIdentifierBodyMass" sourceName="&lol2;" unit="kg" startDate="2026-03-01 08:00:00 +0100" endDate="2026-03-01 08:00:00 +0100" value="80"/>
</HealthData>"#
    );
    let p = run("export.xml", xml.as_bytes()).unwrap();
    assert!(p
        .rejects
        .iter()
        .any(|r| r.reason == RejectReason::EntityIgnored));
    assert!(p.samples.iter().all(|s| !s.source_name.contains("lol")));
}

#[test]
fn sleep_is_folded_into_nights_per_source() {
    let xml = export(
        &[
            sleep(
                "InBed",
                "2026-03-01 23:00:00 +0100",
                "2026-03-02 07:00:00 +0100",
                "Apple Watch",
            ),
            sleep(
                "AsleepCore",
                "2026-03-01 23:10:00 +0100",
                "2026-03-02 02:10:00 +0100",
                "Apple Watch",
            ),
            sleep(
                "AsleepDeep",
                "2026-03-02 02:10:00 +0100",
                "2026-03-02 03:10:00 +0100",
                "Apple Watch",
            ),
            sleep(
                "Awake",
                "2026-03-02 03:10:00 +0100",
                "2026-03-02 03:20:00 +0100",
                "Apple Watch",
            ),
            sleep(
                "AsleepREM",
                "2026-03-02 03:20:00 +0100",
                "2026-03-02 06:50:00 +0100",
                "Apple Watch",
            ),
            sleep(
                "Asleep",
                "2026-03-01 23:30:00 +0100",
                "2026-03-02 06:30:00 +0100",
                "iPhone",
            ),
            sleep(
                "Dreaming",
                "2026-03-01 23:30:00 +0100",
                "2026-03-02 06:30:00 +0100",
                "iPhone",
            ),
        ]
        .concat(),
    );
    let p = run("export.xml", xml.as_bytes()).unwrap();
    assert_eq!(p.sleep.len(), 2);
    let watch = p
        .sleep
        .iter()
        .find(|n| n.source_name == "Apple Watch")
        .unwrap();
    assert_eq!(watch.local_day, "2026-03-02");
    assert_eq!(watch.in_bed_s, 8 * 3600);
    assert_eq!(
        (watch.core_s, watch.deep_s, watch.rem_s, watch.awake_s),
        (3 * 3600, 3600, 3 * 3600 + 1800, 600)
    );
    assert_eq!(
        watch.asleep_s,
        watch.core_s + watch.deep_s + watch.rem_s,
        "core + deep + REM"
    );
    let phone = p.sleep.iter().find(|n| n.source_name == "iPhone").unwrap();
    assert_eq!((phone.asleep_s, phone.unspecified_s), (7 * 3600, 7 * 3600));
    assert_eq!(
        p.rejects
            .iter()
            .find(|r| r.reason == RejectReason::UnknownKind)
            .map(|r| r.count),
        Some(1)
    );
    assert_eq!(p.rows_by_kind()[&DataKind::Sleep], 2);
    assert!(p
        .preview
        .iter()
        .any(|r| r.kind == DataKind::Sleep && r.value.contains("dormido")));
}

#[test]
fn a_big_export_is_folded_without_growing_with_the_records() {
    let mut body = String::new();
    for i in 0..120_000u32 {
        body.push_str(&rec(
            "StepCount",
            "iPhone",
            "count",
            "1",
            &format!("2026-03-01 09:{:02}:{:02} +0100", (i / 60) % 60, i % 60),
        ));
    }
    let xml = export(&body);
    let p = run("export.xml", xml.as_bytes()).unwrap();
    assert_eq!(p.records_read, 120_000);
    assert_eq!(p.stored_rows(), 1);
    assert_eq!(p.daily[0].sum, 120_000.0);
}

#[test]
fn cancelling_stops_the_read() {
    static CANCEL: AtomicBool = AtomicBool::new(true);
    let xml = sample_export();
    let z = zip_of(&[("apple_health_export/export.xml", xml.as_bytes())]);
    let e = analyze(
        &z[..z.len().min(512)],
        "export.zip",
        Cursor::new(&z[..]),
        0,
        None,
        &CANCEL,
    )
    .unwrap_err();
    assert_eq!(e, ImportError::Cancelled);
}

#[test]
fn garbage_inside_the_zip_never_panics() {
    let xml = sample_export().into_bytes();
    let z = zip_of(&[("e/export.xml", &xml)]);
    let mut state = 0x2545F4914F6CDD1Du64;
    for _ in 0..200 {
        let mut b = z.clone();
        for _ in 0..4 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let i = (state as usize) % b.len();
            b[i] ^= (state >> 32) as u8 | 1;
        }
        let _ = run("export.zip", &b);
    }
}
