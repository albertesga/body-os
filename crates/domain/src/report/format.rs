//! Spanish formatting of report values for the PDF and the CSV (the UI has its own
//! mirror in TypeScript). Values are SI in the snapshot; loads are shown in the weight
//! unit chosen in the training settings.

use super::status::{Assessed, ReportStatus};
use crate::assessment::DisplayUnit;
use crate::units::{from_kg, WeightUnit};

pub fn unit_label(unit: DisplayUnit, wu: WeightUnit) -> &'static str {
    match unit {
        DisplayUnit::Kg => wu.as_id(),
        DisplayUnit::Cm => "cm",
        DisplayUnit::M => "m",
        DisplayUnit::S => "s",
        DisplayUnit::Reps => "reps",
        DisplayUnit::Bpm => "lpm",
        DisplayUnit::MlKgMin => "ml/kg/min",
        DisplayUnit::Deg => "°",
        DisplayUnit::Level => "nivel",
    }
}

/// SI value in the unit shown.
pub fn display_value(si: f64, unit: DisplayUnit, wu: WeightUnit) -> f64 {
    match unit {
        DisplayUnit::Cm => si * 100.0,
        DisplayUnit::Kg => from_kg(si, wu),
        _ => si,
    }
}

fn step_decimals(step: f64) -> usize {
    (0..=3)
        .find(|d| {
            let x = step * 10f64.powi(*d as i32);
            (x.round() - x).abs() < 1e-9
        })
        .unwrap_or(3)
}

/// Digits shown: the same as the dashboard (`digits` in labels.ts).
pub fn decimals(unit: DisplayUnit, step_si: f64, wu: WeightUnit) -> usize {
    match unit {
        DisplayUnit::Kg if wu == WeightUnit::Lb => 1,
        DisplayUnit::Kg if step_si > 0.0 => step_decimals(step_si),
        DisplayUnit::S | DisplayUnit::M => 2,
        DisplayUnit::Kg | DisplayUnit::Cm | DisplayUnit::MlKgMin => 1,
        _ => 0,
    }
}

/// `1234,5`, `12.345,6` (grouping from five integer digits, as es-ES).
pub fn number(v: f64, decimals: usize) -> String {
    let s = format!("{:.*}", decimals, v.abs());
    let (int, frac) = s.split_once('.').map_or((s.as_str(), ""), |(a, b)| (a, b));
    let int = if int.len() >= 5 {
        let mut out = String::new();
        for (i, c) in int.chars().enumerate() {
            if i > 0 && (int.len() - i) % 3 == 0 {
                out.push('.');
            }
            out.push(c);
        }
        out
    } else {
        int.to_string()
    };
    let neg = v < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0');
    format!(
        "{}{}{}{}",
        if neg { "−" } else { "" },
        int,
        if frac.is_empty() { "" } else { "," },
        frac
    )
}

pub fn value(si: f64, unit: DisplayUnit, step_si: f64, wu: WeightUnit) -> String {
    format!(
        "{} {}",
        number(display_value(si, unit, wu), decimals(unit, step_si, wu)),
        unit_label(unit, wu)
    )
}

pub fn delta(si: f64, unit: DisplayUnit, step_si: f64, wu: WeightUnit) -> String {
    let d = decimals(unit, step_si, wu);
    let v = display_value(si, unit, wu);
    let shown = number(v.abs(), d);
    let zero = shown.chars().all(|c| !c.is_ascii_digit() || c == '0');
    let sign = if zero {
        "±"
    } else if v > 0.0 {
        "+"
    } else {
        "−"
    };
    format!("{sign}{shown} {}", unit_label(unit, wu))
}

pub fn pct(p: i32) -> String {
    let sign = match p.signum() {
        1 => "+",
        -1 => "−",
        _ => "±",
    };
    format!("{sign}{} %", p.abs())
}

pub fn status_label(s: ReportStatus) -> &'static str {
    match s {
        ReportStatus::InsufficientData => "Sin datos suficientes",
        ReportStatus::NoChange => "Sin variación",
        ReportStatus::PossiblyNotSignificant => "Cambio posiblemente no significativo",
        ReportStatus::Improved => "Mejora observada",
        ReportStatus::Worsened => "Deterioro observado",
        ReportStatus::NeutralChange => "Cambio observado, sin valoración",
    }
}

/// Status with the reliability tag where it applies. Neutral metrics judged against
/// their target say "Hacia/Lejos de tu objetivo", never improvement.
pub fn assessed_label(a: &Assessed) -> String {
    let base = match (a.status, a.toward_target) {
        (ReportStatus::Improved, true) => "Hacia tu objetivo",
        (ReportStatus::Worsened, true) => "Lejos de tu objetivo",
        (s, _) => status_label(s),
    };
    match a.status {
        ReportStatus::Improved | ReportStatus::Worsened if !a.reliability_known => {
            format!("{base} · sin dato de fiabilidad")
        }
        _ => base.to_string(),
    }
}

const MONTHS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic",
];
const MONTHS_LONG: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

/// `2026-11-28` → `28 nov 2026`.
pub fn day(iso: &str) -> String {
    let parts: Vec<&str> = iso.get(..10).unwrap_or(iso).split('-').collect();
    match parts.as_slice() {
        [y, m, d] => match (m.parse::<usize>(), d.parse::<u32>()) {
            (Ok(m @ 1..=12), Ok(d)) => format!("{d} {} {y}", MONTHS[m - 1]),
            _ => iso.to_string(),
        },
        _ => iso.to_string(),
    }
}

/// `2026-11` → `noviembre de 2026`; `2026` → `2026`.
pub fn period(p: &str) -> String {
    match p.split_once('-') {
        Some((y, m)) => match m.parse::<usize>() {
            Ok(m @ 1..=12) => format!("{} de {y}", MONTHS_LONG[m - 1]),
            _ => p.to_string(),
        },
        None => p.to_string(),
    }
}

/// `2026-11` → `nov 2026`.
pub fn month_short(p: &str) -> String {
    match p.split_once('-') {
        Some((y, m)) => match m.parse::<usize>() {
            Ok(m @ 1..=12) => format!("{} {y}", MONTHS[m - 1]),
            _ => p.to_string(),
        },
        None => p.to_string(),
    }
}

pub fn duration(s: u32) -> String {
    let h = s / 3600;
    let m = (s % 3600 + 30) / 60;
    if h > 0 {
        format!("{h} h {m:02} min")
    } else {
        format!("{m} min")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_numbers() {
        assert_eq!(number(74.2, 1), "74,2");
        assert_eq!(number(-0.6, 1), "−0,6");
        assert_eq!(number(2650.0, 0), "2650");
        assert_eq!(number(12345.67, 1), "12.345,7");
        assert_eq!(number(-0.04, 1), "0,0");
    }

    #[test]
    fn values_and_deltas() {
        assert_eq!(
            value(0.385, DisplayUnit::Cm, 0.001, WeightUnit::Kg),
            "38,5 cm"
        );
        assert_eq!(
            value(100.0, DisplayUnit::Kg, 2.5, WeightUnit::Kg),
            "100,0 kg"
        );
        assert_eq!(
            value(100.0, DisplayUnit::Kg, 2.5, WeightUnit::Lb),
            "220,5 lb"
        );
        assert_eq!(delta(-0.6, DisplayUnit::Kg, 0.1, WeightUnit::Kg), "−0,6 kg");
        assert_eq!(delta(0.0, DisplayUnit::S, 0.01, WeightUnit::Kg), "±0,00 s");
        assert_eq!(pct(-2), "−2 %");
    }

    #[test]
    fn labels_say_reliability() {
        let a = Assessed {
            status: ReportStatus::Improved,
            abs: Some(2.0),
            pct: Some(5),
            reliability_known: false,
            toward_target: false,
        };
        assert_eq!(
            assessed_label(&a),
            "Mejora observada · sin dato de fiabilidad"
        );
        let b = Assessed {
            status: ReportStatus::PossiblyNotSignificant,
            ..a
        };
        assert_eq!(assessed_label(&b), "Cambio posiblemente no significativo");
        let c = Assessed {
            status: ReportStatus::Worsened,
            reliability_known: true,
            toward_target: true,
            ..b
        };
        assert_eq!(assessed_label(&c), "Lejos de tu objetivo");
    }

    #[test]
    fn dates() {
        assert_eq!(day("2026-11-28"), "28 nov 2026");
        assert_eq!(period("2026-11"), "noviembre de 2026");
        assert_eq!(period("2026"), "2026");
        assert_eq!(duration(3900), "1 h 05 min");
    }
}
