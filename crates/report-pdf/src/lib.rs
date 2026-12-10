//! PDF of a Body OS report, rendered in Rust with typst used as a library (no WebView,
//! so the result is the same on every machine). The typst `World` is closed: it serves
//! only the bundled template, the report data, the SVG figures generated here and the
//! bundled Inter fonts (SIL OFL 1.1, `fonts/OFL.txt`). No network, no disk, no clock.

mod svg;
mod view;
mod world;

use body_os_domain::report::Report;
use typst::foundations::{Datetime, Smart};
use typst::WorldExt;
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, Timestamp};

const TEMPLATE: &str = include_str!("../templates/report.typ");

#[derive(Debug, thiserror::Error)]
pub enum PdfError {
    #[error("typst: {0}")]
    Compile(String),
    #[error("pdf: {0}")]
    Export(String),
}

fn timestamp(generated_at: &str) -> Option<Timestamp> {
    let n = |r: std::ops::Range<usize>| generated_at.get(r)?.parse::<i64>().ok();
    let dt = Datetime::from_ymd_hms(
        n(0..4)? as i32,
        n(5..7)? as u8,
        n(8..10)? as u8,
        n(11..13)? as u8,
        n(14..16)? as u8,
        n(17..19)? as u8,
    )?;
    Some(Timestamp::new_utc(dt))
}

/// Renders the snapshot to PDF bytes. The PDF timestamp is the report's generation
/// date, so the same snapshot always gives the same pages.
pub fn render(report: &Report) -> Result<Vec<u8>, PdfError> {
    let v = view::build(report);
    let mut files = v.files;
    files.push((
        "/data.json".into(),
        serde_json::to_vec(&v.data).map_err(|e| PdfError::Compile(e.to_string()))?,
    ));
    let world = world::ReportWorld::new(TEMPLATE, files);
    let doc: PagedDocument = typst::compile(&world).output.map_err(|errs| {
        PdfError::Compile(
            errs.iter()
                .map(|e| {
                    let line = world
                        .range(e.span)
                        .map(|r| TEMPLATE[..r.start.min(TEMPLATE.len())].lines().count())
                        .unwrap_or(0);
                    format!("{} (line {line})", e.message)
                })
                .collect::<Vec<_>>()
                .join("; "),
        )
    })?;
    let options = PdfOptions {
        ident: Smart::Custom(format!("body-os-report-{}", report.period)),
        timestamp: timestamp(&report.generated_at),
        ..PdfOptions::default()
    };
    typst_pdf::pdf(&doc, &options).map_err(|errs| {
        PdfError::Export(
            errs.iter()
                .map(|e| e.message.to_string())
                .collect::<Vec<_>>()
                .join("; "),
        )
    })
}

#[cfg(test)]
pub(crate) mod sample;

#[cfg(test)]
mod tests {
    use super::*;

    fn pages(pdf: &[u8]) -> usize {
        // Count page objects: "/Type/Page" not followed by "s".
        let s = String::from_utf8_lossy(pdf);
        s.matches("/Type/Page").count() - s.matches("/Type/Pages").count()
    }

    #[test]
    fn renders_a_month_with_data() {
        let r = sample::monthly();
        let pdf = render(&r).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        if let Ok(dir) = std::env::var("BODYOS_PDF_OUT") {
            std::fs::write(format!("{dir}/sample-monthly.pdf"), &pdf).unwrap();
            // Same snapshot as JSON: the frontend tests use it as their fixture.
            std::fs::write(
                format!("{dir}/sample-monthly.json"),
                serde_json::to_vec_pretty(&r).unwrap(),
            )
            .unwrap();
        }
        assert!(pages(&pdf) >= 8, "{} pages", pages(&pdf));
    }

    #[test]
    fn renders_an_empty_month() {
        let r = sample::empty();
        let pdf = render(&r).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        if let Ok(dir) = std::env::var("BODYOS_PDF_OUT") {
            std::fs::write(format!("{dir}/sample-empty.pdf"), &pdf).unwrap();
        }
        // Every metric section says so in words, with no chart drawn.
        let v = view::build(&r);
        assert!(!v.files.iter().any(|(name, _)| name.starts_with("/charts/")));
        let sections = v.data["sections"].as_array().unwrap();
        assert_eq!(sections.len(), 8);
        for sec in sections {
            assert_eq!(sec["empty"], "Sin datos en este mes.", "{}", sec["title"]);
        }
        let text = String::from_utf8_lossy(&pdf).to_string();
        assert!(!text.contains("score"));
    }

    #[test]
    fn renders_a_year() {
        let r = sample::annual();
        let pdf = render(&r).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        if let Ok(dir) = std::env::var("BODYOS_PDF_OUT") {
            std::fs::write(format!("{dir}/sample-annual.pdf"), &pdf).unwrap();
            // Same snapshot as JSON: the frontend tests use it as their fixture.
            std::fs::write(
                format!("{dir}/sample-annual.json"),
                serde_json::to_vec_pretty(&r).unwrap(),
            )
            .unwrap();
        }
    }

    #[test]
    fn same_snapshot_same_bytes() {
        let r = sample::monthly();
        assert_eq!(render(&r).unwrap(), render(&r).unwrap());
    }

    #[test]
    fn world_refuses_other_files() {
        use typst::World;
        let w = world::ReportWorld::new("x", vec![]);
        assert!(w.file(world::file_id("/etc/passwd")).is_err());
        assert!(w.today(None).is_none());
    }
}
