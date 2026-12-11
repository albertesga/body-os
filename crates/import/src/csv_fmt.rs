//! CSV adapter: UTF-8 (BOM allowed), delimiter `,` `;` or tab detected from the header line.

use std::io::{BufRead, BufReader, Read};

use crate::adapter::{extension, head_text, FormatAdapter, ReadOptions, ReadSummary};
use crate::error::ImportError;
use crate::limits::MAX_CSV_BYTES;
use crate::model::Sink;
use crate::table::drive_table;

pub struct CsvAdapter;

fn detect_delimiter(first_line: &[u8]) -> u8 {
    let count = |d: u8| first_line.iter().filter(|b| **b == d).count();
    b",;\t"
        .iter()
        .copied()
        .max_by_key(|d| count(*d))
        .filter(|d| count(*d) > 0)
        .unwrap_or(b',')
}

impl FormatAdapter for CsvAdapter {
    fn id(&self) -> &'static str {
        "csv"
    }
    fn label(&self) -> &'static str {
        "CSV"
    }
    fn max_bytes(&self) -> u64 {
        MAX_CSV_BYTES
    }
    fn sniff(&self, head: &[u8], file_name: &str) -> u8 {
        if head.contains(&0) {
            return 0;
        }
        let ext = extension(file_name);
        let t = head_text(head);
        if t.starts_with('<') || t.starts_with('{') || t.starts_with('[') {
            return 0;
        }
        match ext.as_str() {
            "csv" | "tsv" => 60,
            "txt" if t.contains(',') || t.contains(';') || t.contains('\t') => 20,
            _ => 0,
        }
    }

    fn read(
        &self,
        src: &mut dyn Read,
        opts: &ReadOptions<'_>,
        sink: &mut dyn Sink,
    ) -> Result<ReadSummary, ImportError> {
        let mut br = BufReader::with_capacity(64 * 1024, src);
        let peek = br.fill_buf()?;
        let skip_bom = peek.starts_with(&[0xEF, 0xBB, 0xBF]);
        let body = if skip_bom { &peek[3..] } else { peek };
        let line_end = body.iter().position(|b| *b == b'\n').unwrap_or(body.len());
        let delim = detect_delimiter(&body[..line_end]);
        if skip_bom {
            br.consume(3);
        }
        let mut rdr = csv::ReaderBuilder::new()
            .delimiter(delim)
            .flexible(true)
            .has_headers(true)
            .from_reader(br);
        let headers: Vec<String> = rdr
            .headers()
            .map_err(map_csv_err)?
            .iter()
            .map(|h| h.trim().to_string())
            .collect();
        if headers.is_empty() || headers.iter().all(|h| h.is_empty()) {
            return Err(ImportError::CorruptFile);
        }
        let rows = rdr.records().map(|r| {
            r.map(|rec| rec.iter().map(str::to_string).collect::<Vec<_>>())
                .map_err(map_csv_err)
        });
        drive_table(headers, rows, opts, sink)
    }
}

fn map_csv_err(e: csv::Error) -> ImportError {
    match e.kind() {
        csv::ErrorKind::Utf8 { .. } => ImportError::NotUtf8,
        csv::ErrorKind::Io(_) => ImportError::Io,
        _ => ImportError::CorruptFile,
    }
}
