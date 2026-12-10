//! CSV export of a report snapshot: one long UTF-8 table (RFC 4180, comma, CRLF).
//!
//! Formula injection (OWASP "CSV Injection"): a text field that starts with `=`, `+`,
//! `-`, `@`, tab or carriage return is written with a leading apostrophe, so a
//! spreadsheet shows it as text. Every text field is quoted; numeric fields are plain
//! numbers with a dot and never start with an apostrophe.

use super::format::{decimals, display_value, unit_label};
use super::sections::ReportSectionId;
use super::series::ReportSeries;
use super::{format, Report};
use crate::assessment::{DisplayUnit, Side};

pub const HEADER: [&str; 16] = [
    "row_type",
    "section",
    "item",
    "side",
    "source",
    "unit",
    "period",
    "date",
    "value",
    "reference",
    "reference_date",
    "reference_value",
    "change_abs",
    "change_pct",
    "status",
    "record",
];

/// Quoted text field, neutralised against formulas.
pub fn text(s: &str) -> String {
    // First character, and first one after leading blanks (some spreadsheets trim),
    // including the full-width forms of the formula signs.
    let formula = |c: Option<char>| {
        matches!(
            c,
            Some('=' | '+' | '-' | '@' | '\t' | '\r' | '\n' | '＝' | '＋' | '－' | '＠')
        )
    };
    let dangerous = formula(s.chars().next())
        || formula(
            s.trim_start_matches([' ', '\u{a0}', '\u{3000}', '\n', '\r', '\t'])
                .chars()
                .next(),
        );
    let body = if dangerous {
        format!("'{s}")
    } else {
        s.to_string()
    };
    format!("\"{}\"", body.replace('"', "\"\""))
}

fn num(v: Option<f64>, d: usize) -> String {
    match v {
        Some(v) if v.is_finite() => {
            let s = format!("{:.*}", d, v);
            // "-0.0" → "0.0"
            if s.trim_start_matches('-')
                .chars()
                .all(|c| c == '0' || c == '.')
            {
                s.trim_start_matches('-').to_string()
            } else {
                s
            }
        }
        _ => String::new(),
    }
}

fn int(v: Option<i64>) -> String {
    v.map(|v| v.to_string()).unwrap_or_default()
}

struct Row {
    cells: [String; 16],
}

impl Row {
    fn new(row_type: &str, section: ReportSectionId, item: &str) -> Self {
        let mut cells: [String; 16] = Default::default();
        cells[0] = text(row_type);
        cells[1] = text(section.as_id());
        cells[2] = text(item);
        for c in cells.iter_mut().skip(3) {
            *c = text("");
        }
        // Numeric columns start empty, not quoted.
        for i in [8, 11, 12, 13] {
            cells[i] = String::new();
        }
        Self { cells }
    }
    fn set_text(mut self, i: usize, v: &str) -> Self {
        self.cells[i] = text(v);
        self
    }
    fn set_num(mut self, i: usize, v: String) -> Self {
        self.cells[i] = v;
        self
    }
    fn line(&self) -> String {
        self.cells.join(",")
    }
}

fn side_label(s: Side) -> &'static str {
    match s {
        Side::None => "",
        Side::Left => "izquierdo",
        Side::Right => "derecho",
    }
}

fn series_rows(r: &Report, s: &ReportSeries, out: &mut Vec<String>) {
    let m = &s.meta;
    let wu = r.weight_unit;
    let d = decimals(m.unit, m.display_step_si, wu);
    let shown = |si: f64| Some(display_value(si, m.unit, wu));
    let unit = unit_label(m.unit, wu);
    let base = |t: &str| {
        Row::new(t, m.section, &m.name)
            .set_text(3, side_label(m.side))
            .set_text(4, m.source.as_id())
            .set_text(5, unit)
            .set_text(6, &r.period)
    };
    for p in &s.points {
        out.push(
            base("point")
                .set_text(7, &p.on)
                .set_num(8, num(shown(p.value), d))
                .set_text(14, if p.estimated { "estimated" } else { "measured" })
                .set_text(15, &p.record)
                .line(),
        );
    }
    let Some(v) = &s.value else { return };
    for c in &s.comparisons {
        let pct_digits = matches!(m.unit, DisplayUnit::Level);
        out.push(
            base("comparison")
                .set_text(7, &v.on)
                .set_num(8, num(shown(v.value), d))
                .set_text(9, &format!("{} {}", c.reference.as_id(), c.label))
                .set_text(10, c.point.as_ref().map_or("", |p| p.on.as_str()))
                .set_num(11, num(c.point.as_ref().and_then(|p| shown(p.value)), d))
                .set_num(
                    12,
                    num(c.assessed.abs.map(|a| display_value(a, m.unit, wu)), d),
                )
                .set_num(
                    13,
                    if pct_digits {
                        String::new()
                    } else {
                        int(c.assessed.pct.map(i64::from))
                    },
                )
                .set_text(14, &format::assessed_label(&c.assessed))
                .set_text(15, &v.record)
                .line(),
        );
    }
    if let Some(t) = &s.trend {
        out.push(
            base("trend")
                .set_num(8, num(shown(v.value), d))
                .set_text(14, &format::assessed_label(t))
                .line(),
        );
    }
}

/// The whole snapshot as CSV (with a UTF-8 BOM so spreadsheets read accents).
pub fn report_csv(r: &Report) -> String {
    let mut out = vec![HEADER.map(text).join(",")];
    for s in &r.sessions {
        out.push(
            Row::new("session", ReportSectionId::Training, &s.title)
                .set_text(6, &r.period)
                .set_text(7, &s.on)
                .set_num(8, int(Some(i64::from(s.working_sets))))
                .set_text(5, "series de trabajo")
                .set_text(14, s.status.as_id())
                .set_text(15, &s.record)
                .line(),
        );
    }
    for w in &r.adherence {
        let row = Row::new(
            "adherence",
            ReportSectionId::Adherence,
            &format!("{} – {}", w.from, w.to),
        )
        .set_text(6, &r.period)
        .set_text(7, &w.from)
        .set_text(5, "sesiones");
        out.push(if w.no_plan {
            row.set_text(14, "sin plan").line()
        } else {
            row.set_num(8, int(Some(i64::from(w.completed))))
                .set_num(11, int(Some(i64::from(w.planned))))
                .set_text(9, "planificadas")
                .line()
        });
    }
    for m in &r.months {
        out.push(
            Row::new("month", ReportSectionId::Training, &m.month)
                .set_text(6, &r.period)
                .set_text(5, "sesiones")
                .set_num(8, int(Some(i64::from(m.totals.sessions))))
                .set_num(11, int(Some(i64::from(m.planned))))
                .set_text(9, "planificadas")
                .line(),
        );
    }
    for sec in &r.sections {
        for sub in &sec.subsections {
            for s in &sub.series {
                series_rows(r, s, &mut out);
            }
        }
    }
    for m in &r.muscles {
        out.push(
            Row::new("muscle", ReportSectionId::Muscular, &m.name)
                .set_text(5, "series directas")
                .set_text(6, &r.period)
                .set_num(8, int(Some(i64::from(m.direct_sets))))
                .set_text(9, "series indirectas")
                .set_num(11, int(Some(i64::from(m.indirect_sets))))
                .set_text(14, m.activity.as_id())
                .line(),
        );
    }
    for g in &r.goals {
        out.push(
            Row::new("goal", ReportSectionId::Goals, &g.title)
                .set_text(5, "%")
                .set_text(6, &r.period)
                .set_text(7, g.completed_at.as_deref().unwrap_or(""))
                .set_num(8, int(g.progress_pct.map(i64::from)))
                .set_text(14, g.status.as_id())
                .set_text(15, &g.record)
                .line(),
        );
    }
    for rec in &r.records {
        let wu = r.weight_unit;
        let d = decimals(rec.unit, rec.display_step_si, wu);
        out.push(
            Row::new("record", ReportSectionId::Records, &rec.name)
                .set_text(3, side_label(rec.side))
                .set_text(4, rec.source.as_id())
                .set_text(5, unit_label(rec.unit, wu))
                .set_text(6, &r.period)
                .set_text(7, &rec.value.on)
                .set_num(
                    8,
                    num(Some(display_value(rec.value.value, rec.unit, wu)), d),
                )
                .set_text(9, "previous-best")
                .set_text(10, &rec.previous_best.on)
                .set_num(
                    11,
                    num(
                        Some(display_value(rec.previous_best.value, rec.unit, wu)),
                        d,
                    ),
                )
                .set_text(14, &format::assessed_label(&rec.assessed))
                .set_text(15, &rec.value.record)
                .line(),
        );
    }
    for m in &r.missing {
        out.push(
            Row::new("missing", ReportSectionId::Missing, &m.name)
                .set_text(3, side_label(m.side))
                .set_text(6, &r.period)
                .set_text(10, m.last_on.as_deref().unwrap_or(""))
                .set_text(
                    14,
                    if m.metric_id.is_some() {
                        "sin medir"
                    } else {
                        "sin métrica en el catálogo"
                    },
                )
                .line(),
        );
    }
    for p in &r.priorities {
        out.push(
            Row::new("priority", ReportSectionId::Priorities, &p.subject)
                .set_text(6, &r.period)
                .set_text(7, p.date.as_deref().unwrap_or(""))
                .set_text(9, p.rule.text())
                .set_text(14, p.detail.as_deref().unwrap_or(""))
                .line(),
        );
    }
    format!("\u{feff}{}\r\n", out.join("\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formula_fields_are_neutralised_and_quoted() {
        assert_eq!(
            text("=HYPERLINK(\"http://x\")"),
            "\"'=HYPERLINK(\"\"http://x\"\")\""
        );
        for s in [
            "+1", "-1", "@SUM(A1)", "\tx", "\rx", " =1+1", "\n=1", "＝1+1", "＠x",
        ] {
            assert!(text(s).starts_with("\"'"), "{s}");
        }
        assert_eq!(text("Peso"), "\"Peso\"");
        assert_eq!(text("a,b"), "\"a,b\"");
    }

    #[test]
    fn numbers_are_plain() {
        assert_eq!(num(Some(-0.6), 1), "-0.6");
        assert_eq!(num(Some(-0.04), 1), "0.0");
        assert_eq!(num(None, 1), "");
        assert_eq!(num(Some(f64::NAN), 1), "");
    }
}
