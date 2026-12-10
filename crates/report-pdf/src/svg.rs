//! SVG figures of the PDF, generated from the snapshot: one time chart per series
//! (only stored points, joined in date order, estimates dashed, the period shaded and
//! the target as a labeled line) and the body map with the period's activity.

use std::fmt::Write;

use body_os_domain::assessment::DisplayUnit;
use body_os_domain::dashboard::muscle::{Activity, RegionStatus};
use body_os_domain::report::format::{decimals, display_value, number};
use body_os_domain::report::ReportPoint;
use body_os_domain::units::WeightUnit;
use serde::Deserialize;

const INK: &str = "#1f2933";
const MUTED: &str = "#6b7785";
const GRID: &str = "#e3e7eb";
const SERIES: &str = "#0f766e";
const SHADE: &str = "#eef6f4";

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn days(on: &str) -> f64 {
    // Days since 2000-01-01 (enough for an x scale).
    let p: Vec<i64> = on
        .get(..10)
        .unwrap_or("2000-01-01")
        .split('-')
        .filter_map(|x| x.parse().ok())
        .collect();
    let (y, m, d) = (
        p.first().copied().unwrap_or(2000),
        p.get(1).copied().unwrap_or(1),
        p.get(2).copied().unwrap_or(1),
    );
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe) as f64
}

fn nice_step(raw: f64) -> f64 {
    if raw <= 0.0 || !raw.is_finite() {
        return 1.0;
    }
    let p = 10f64.powf(raw.log10().floor());
    let n = raw / p;
    let m = if n <= 1.0 {
        1.0
    } else if n <= 2.0 {
        2.0
    } else if n <= 2.5 {
        2.5
    } else if n <= 5.0 {
        5.0
    } else {
        10.0
    };
    m * p
}

pub(crate) struct ChartInput<'a> {
    pub points: &'a [ReportPoint],
    pub unit: DisplayUnit,
    pub step_si: f64,
    pub wu: WeightUnit,
    pub target_si: Option<f64>,
    /// Local dates of the report period (shaded).
    pub period: (&'a str, &'a str),
}

/// Time chart; None with fewer than 2 points (a single value is shown as text).
pub(crate) fn chart(c: &ChartInput) -> Option<String> {
    if c.points.len() < 2 {
        return None;
    }
    let (w, h) = (520.0, 150.0);
    let (l, r, t, b) = (54.0, 62.0, 10.0, 24.0);
    let vals: Vec<f64> = c
        .points
        .iter()
        .map(|p| display_value(p.value, c.unit, c.wu))
        .collect();
    let target = c.target_si.map(|v| display_value(v, c.unit, c.wu));
    let mut all = vals.clone();
    all.extend(target);
    let lo = all.iter().cloned().fold(f64::INFINITY, f64::min);
    let hi = all.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let span = if hi - lo > 0.0 {
        hi - lo
    } else {
        (hi.abs() * 0.1).max(1.0)
    };
    let step = nice_step(span / 3.0);
    let y0 = (lo / step).floor() * step
        - if (lo / step).fract() == 0.0 {
            step
        } else {
            0.0
        };
    let y1 = (hi / step).ceil() * step
        + if (hi / step).fract() == 0.0 {
            step
        } else {
            0.0
        };
    let t0 = days(&c.points[0].on).min(days(c.period.0));
    let t1 = days(&c.points[c.points.len() - 1].on).max(days(c.period.1));
    let x = |d: f64| l + (d - t0) / (t1 - t0).max(1.0) * (w - l - r);
    let y = |v: f64| t + (1.0 - (v - y0) / (y1 - y0).max(1e-9)) * (h - t - b);
    let dec = decimals(c.unit, c.step_si, c.wu);
    let tick_dec = if step.fract() == 0.0 { 0 } else { dec.max(1) };
    let mut s = String::new();
    let _ = write!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" font-family="Inter" font-size="9">"#
    );
    // Report period.
    let (px0, px1) = (x(days(c.period.0)), x(days(c.period.1) + 1.0).min(w - r));
    let _ = write!(
        s,
        r#"<rect x="{px0:.1}" y="{t}" width="{:.1}" height="{:.1}" fill="{SHADE}"/>"#,
        (px1 - px0).max(1.0),
        h - t - b
    );
    let mut v = y0;
    while v <= y1 + step / 2.0 {
        let yy = y(v);
        let _ = write!(
            s,
            r#"<line x1="{l}" x2="{:.1}" y1="{yy:.1}" y2="{yy:.1}" stroke="{GRID}" stroke-width="0.8"/><text x="{:.1}" y="{:.1}" text-anchor="end" fill="{MUTED}">{}</text>"#,
            w - r,
            l - 6.0,
            yy + 3.0,
            esc(&number(v, tick_dec))
        );
        v += step;
    }
    let first = &c.points[0].on;
    let last = &c.points[c.points.len() - 1].on;
    // Two date labels need room; when the points are close, keep the latest only.
    let close = x(days(last)) - x(days(first)) < 90.0;
    let labels: &[(&String, &str)] = if close {
        &[(last, "end")]
    } else {
        &[(first, "start"), (last, "end")]
    };
    for &(on, anchor) in labels {
        let _ = write!(
            s,
            r#"<text x="{:.1}" y="{:.1}" text-anchor="{anchor}" fill="{MUTED}">{}</text>"#,
            x(days(on)),
            h - 8.0,
            esc(&body_os_domain::report::format::day(on))
        );
    }
    if let Some(tv) = target {
        let ty = y(tv);
        let _ = write!(
            s,
            r#"<line x1="{l}" x2="{:.1}" y1="{ty:.1}" y2="{ty:.1}" stroke="{INK}" stroke-width="1" stroke-dasharray="2 3"/><text x="{:.1}" y="{:.1}" fill="{INK}">Objetivo</text>"#,
            w - r,
            w - r + 5.0,
            ty + 3.0
        );
    }
    let dashed = c.points.iter().any(|p| p.estimated);
    let mut d = String::new();
    for (i, p) in c.points.iter().enumerate() {
        let _ = write!(
            d,
            "{}{:.1},{:.1}",
            if i == 0 { "M" } else { " L" },
            x(days(&p.on)),
            y(vals[i])
        );
    }
    let _ = write!(
        s,
        r#"<path d="{d}" fill="none" stroke="{SERIES}" stroke-width="1.6"{}/>"#,
        if dashed {
            r#" stroke-dasharray="5 4""#
        } else {
            ""
        }
    );
    for (i, p) in c.points.iter().enumerate() {
        let _ = write!(
            s,
            r#"<circle cx="{:.1}" cy="{:.1}" r="2.6" fill="{SERIES}" stroke="white" stroke-width="1"/>"#,
            x(days(&p.on)),
            y(vals[i])
        );
    }
    s.push_str("</svg>");
    Some(s)
}

#[derive(Deserialize)]
struct Geometry {
    viewbox: ViewBox,
    midline_x: f64,
    head: Head,
    silhouette_left: Vec<[f64; 2]>,
    views: Views,
}

#[derive(Deserialize)]
struct ViewBox {
    width: f64,
    height: f64,
}

#[derive(Deserialize)]
struct Head {
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
}

#[derive(Deserialize)]
struct Views {
    anterior: Vec<Shape>,
    posterior: Vec<Shape>,
}

#[derive(Deserialize)]
struct Shape {
    region_id: String,
    points: Vec<[f64; 2]>,
    #[serde(default)]
    mirror: Option<bool>,
}

const GEOMETRY_JSON: &str = include_str!("../../../data/anatomy/body-map-geometry.json");

/// Closed Catmull-Rom spline (same as `smoothClosedPath` in the UI).
fn smooth(points: &[[f64; 2]], tension: f64) -> String {
    let n = points.len() as isize;
    let p = |i: isize| points[(((i % n) + n) % n) as usize];
    let k = tension / 6.0;
    let r = |v: f64| (v * 10.0).round() / 10.0;
    let mut d = format!("M{},{}", r(p(0)[0]), r(p(0)[1]));
    for i in 0..n {
        let (a, b, c, e) = (p(i - 1), p(i), p(i + 1), p(i + 2));
        let _ = write!(
            d,
            " C{},{} {},{} {},{}",
            r(b[0] + (c[0] - a[0]) * k),
            r(b[1] + (c[1] - a[1]) * k),
            r(c[0] - (e[0] - b[0]) * k),
            r(c[1] - (e[1] - b[1]) * k),
            r(c[0]),
            r(c[1])
        );
    }
    d.push_str(" Z");
    d
}

/// Fill, stroke and dash of an activity: readable in grey too.
fn style(a: Activity) -> (&'static str, &'static str, &'static str) {
    match a {
        Activity::Assessed => ("#0f5f59", "#0b3f3b", ""),
        Activity::Trained => ("#62c2b2", "#2f8f80", ""),
        Activity::SelectedUntrained => ("#ffffff", "#2f8f80", r#" stroke-dasharray="3 2""#),
        Activity::Unselected => ("#e6e9ec", "#c3c9cf", ""),
    }
}

/// Anterior and posterior views side by side.
pub(crate) fn body_map(regions: &[RegionStatus]) -> String {
    let g: Geometry = serde_json::from_str(GEOMETRY_JSON).expect("bundled geometry is valid");
    let (vw, vh) = (g.viewbox.width, g.viewbox.height);
    let mut outline = g.silhouette_left.clone();
    outline.extend(
        g.silhouette_left
            .iter()
            .rev()
            .map(|[x, y]| [2.0 * g.midline_x - x, *y]),
    );
    let mut s = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}" font-family="Inter" font-size="22">"#,
        vw * 2.0 + 40.0,
        vh + 40.0
    );
    for (i, (label, shapes)) in [
        ("Vista anterior", &g.views.anterior),
        ("Vista posterior", &g.views.posterior),
    ]
    .into_iter()
    .enumerate()
    {
        let dx = i as f64 * (vw + 40.0);
        let _ = write!(s, r#"<g transform="translate({dx},0)">"#);
        let _ = write!(
            s,
            r##"<path d="{}" fill="#f6f7f8" stroke="#c3c9cf" stroke-width="2"/><ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="#f6f7f8" stroke="#c3c9cf" stroke-width="2"/>"##,
            smooth(&outline, 0.85),
            g.head.cx,
            g.head.cy,
            g.head.rx,
            g.head.ry
        );
        for sh in shapes {
            let a = regions
                .iter()
                .find(|r| r.region_id == sh.region_id)
                .map_or(Activity::Unselected, |r| r.activity);
            let (fill, stroke, dash) = style(a);
            let mut polys = vec![sh.points.clone()];
            if sh.mirror != Some(false) {
                polys.push(
                    sh.points
                        .iter()
                        .map(|[x, y]| [2.0 * g.midline_x - x, *y])
                        .collect(),
                );
            }
            for p in polys {
                let _ = write!(
                    s,
                    r#"<path d="{}" fill="{fill}" stroke="{stroke}" stroke-width="2"{dash}/>"#,
                    smooth(&p, 0.85)
                );
            }
        }
        let _ = write!(
            s,
            r#"<text x="{}" y="{}" text-anchor="middle" fill="{MUTED}">{label}</text></g>"#,
            g.midline_x,
            vh + 30.0
        );
    }
    s.push_str("</svg>");
    s
}

/// Legend swatch of an activity (small SVG).
pub(crate) fn swatch(a: Activity) -> String {
    let (fill, stroke, dash) = style(a);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 12"><rect x="1" y="1" width="18" height="10" rx="2" fill="{fill}" stroke="{stroke}" stroke-width="1.2"{dash}/></svg>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(on: &str, v: f64, est: bool) -> ReportPoint {
        ReportPoint {
            on: on.into(),
            at: format!("{on}T10:00:00Z"),
            value: v,
            estimated: est,
            record: "r".into(),
        }
    }

    #[test]
    fn no_chart_for_a_single_point() {
        let pts = [p("2026-11-02", 74.0, false)];
        assert!(chart(&ChartInput {
            points: &pts,
            unit: DisplayUnit::Kg,
            step_si: 0.1,
            wu: WeightUnit::Kg,
            target_si: None,
            period: ("2026-11-01", "2026-11-30"),
        })
        .is_none());
    }

    #[test]
    fn estimates_are_dashed_and_target_labeled() {
        let pts = [p("2026-10-02", 100.0, true), p("2026-11-02", 105.0, true)];
        let s = chart(&ChartInput {
            points: &pts,
            unit: DisplayUnit::Kg,
            step_si: 2.5,
            wu: WeightUnit::Kg,
            target_si: Some(110.0),
            period: ("2026-11-01", "2026-11-30"),
        })
        .unwrap();
        assert!(s.contains("stroke-dasharray=\"5 4\""));
        assert!(s.contains("Objetivo"));
        assert_eq!(s.matches("<circle").count(), 2);
    }

    #[test]
    fn body_map_draws_every_region_shape() {
        let s = body_map(&[]);
        assert!(s.contains("Vista anterior") && s.contains("Vista posterior"));
        assert!(s.matches("<path").count() > 30);
    }
}
