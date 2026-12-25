//! Los informes semanal y mensual, en bloques que valen igual para la pantalla y para el PDF
//! (presentación, redondeada), y en CSV (valores sin redondear, una fila por dato con su unidad).
use super::pdf::{Block, Doc, Table};
use crate::domain::planner::dates;
use crate::domain::planner::totals::PlanMetric;
use crate::domain::reports::{
    AverageRow, DeviationStatus, MealRank, MonthlyReport, PlannedOutcome, Summary, WeeklyReport,
};
use crate::domain::shopping::export::{csv_field, csv_text};
use crate::domain::tracking::analytics::Adherence;
use crate::domain::tracking::day::FoodGroup;

pub fn metric_label(m: PlanMetric) -> &'static str {
    match m {
        PlanMetric::EnergyKcal => "Energía",
        PlanMetric::ProteinG => "Proteína",
        PlanMetric::CarbsG => "Hidratos",
        PlanMetric::FatG => "Grasa",
        PlanMetric::FiberG => "Fibra",
        PlanMetric::VegetablesG => "Verdura",
        PlanMetric::FruitG => "Fruta",
    }
}

pub fn group_label(g: FoodGroup) -> &'static str {
    match g {
        FoodGroup::Vegetables => "Verdura",
        FoodGroup::Fruit => "Fruta",
        FoodGroup::WholeGrains => "Cereales integrales",
        FoodGroup::Legumes => "Legumbres",
        FoodGroup::ProteinSources => "Fuentes de proteína",
        FoodGroup::AddedFats => "Grasas añadidas",
    }
}

/// Número en formato español: miles con «.», decimales con «,».
pub fn num(v: f64, decimals: usize) -> String {
    let s = format!("{:.*}", decimals, v.abs());
    let (int, frac) = s.split_once('.').map_or((s.as_str(), ""), |(a, b)| (a, b));
    let mut grouped = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    let sign = if v < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0') {
        "-"
    } else {
        ""
    };
    if frac.is_empty() {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped},{frac}")
    }
}

fn decimals(m: PlanMetric) -> usize {
    if m == PlanMetric::EnergyKcal {
        0
    } else {
        1
    }
}

fn value(v: Option<f64>, partial: bool, m: PlanMetric) -> String {
    match v {
        None => "sin dato".into(),
        Some(x) => format!(
            "{}{} {}",
            if partial { "al menos " } else { "" },
            num(x, decimals(m)),
            m.unit()
        ),
    }
}

fn average_table(rows: &[AverageRow]) -> Table {
    Table {
        headers: vec![
            "".into(),
            "Media diaria".into(),
            "Objetivo".into(),
            "Días con dato".into(),
        ],
        rows: rows
            .iter()
            .map(|a| {
                vec![
                    metric_label(a.metric).into(),
                    value(a.value, a.partial, a.metric),
                    a.target.map_or("—".into(), |t| {
                        format!("{} {}", num(t, decimals(a.metric)), a.metric.unit())
                    }),
                    a.days_with_data.to_string(),
                ]
            })
            .collect(),
        widths: vec![3.0, 2.0, 2.0, 1.3],
        right: vec![false, true, true, true],
    }
}

const MONTHS: [&str; 12] = [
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
const WEEKDAYS: [&str; 7] = [
    "Lunes",
    "Martes",
    "Miércoles",
    "Jueves",
    "Viernes",
    "Sábado",
    "Domingo",
];

/// Año, mes (1–12) y día de `AAAA-MM-DD`.
fn parts(d: &str) -> (u32, usize, u32) {
    let mut p = d.split('-').map(|x| x.parse().unwrap_or(0));
    let mut next = || p.next().unwrap_or(0);
    (next(), next() as usize, next())
}

fn month_name(m: usize) -> &'static str {
    MONTHS.get(m.wrapping_sub(1)).copied().unwrap_or("")
}

/// «14 de diciembre».
fn day_es(d: &str) -> String {
    let (_, m, day) = parts(d);
    format!("{day} de {}", month_name(m))
}

/// «Lunes 14».
fn weekday_es(d: &str) -> String {
    let name = dates::parse("date", d)
        .ok()
        .and_then(|n| WEEKDAYS.get((n - dates::week_start(n)) as usize))
        .copied()
        .unwrap_or("");
    format!("{name} {}", parts(d).2)
}

fn list(days: &[String]) -> String {
    days.iter()
        .map(|d| day_es(d))
        .collect::<Vec<_>>()
        .join(", ")
}

fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn table(headers: &[&str], rows: Vec<Vec<String>>, widths: &[f32]) -> Block {
    Block::Table(Table {
        headers: headers.iter().map(|h| (*h).to_string()).collect(),
        rows,
        widths: widths.to_vec(),
        // La primera columna es el nombre; las demás, cifras.
        right: (0..headers.len()).map(|i| i > 0).collect(),
    })
}

fn summary_blocks(s: &Summary, incomplete: &[String], b: &mut Vec<Block>) {
    b.push(Block::Heading("Lo que has apuntado".into()));
    if s.entries == 0 {
        b.push(Block::Paragraph(
            "No hay nada apuntado en estas fechas.".into(),
        ));
        return;
    }
    let mut kinds = vec![plural(s.consumed, "con cantidades", "con cantidades")];
    if s.estimated > 0 {
        kinds.push(plural(s.estimated, "a ojo", "a ojo"));
    }
    if s.imported > 0 {
        kinds.push(plural(s.imported, "importado", "importados"));
    }
    b.push(Block::Paragraph(format!(
        "{} de {} días con algo apuntado, {}. {}: {}.",
        s.days_logged,
        s.days_in_range,
        plural(s.days_complete, "de ellos completo", "de ellos completos"),
        plural(s.entries, "registro", "registros"),
        kinds.join(", ")
    )));
    if !incomplete.is_empty() {
        b.push(Block::Paragraph(format!(
            "Días incompletos, con alguna comida sin apuntar: {}. Sus cifras se quedan cortas.",
            list(incomplete)
        )));
    }
}

fn meals_block(rows: &[MealRank], b: &mut Vec<Block>) {
    if rows.is_empty() {
        return;
    }
    b.push(Block::Heading("Lo que más has comido".into()));
    b.push(table(
        &["Plato", "Veces"],
        rows.iter()
            .map(|m| vec![m.name.clone(), m.count.to_string()])
            .collect(),
        &[4.0, 1.0],
    ));
}

fn outcome_label(o: PlannedOutcome) -> &'static str {
    match o {
        PlannedOutcome::Eaten => "Comida",
        PlannedOutcome::Changed => "Comida con cambios",
        PlannedOutcome::Skipped => "Saltada",
        PlannedOutcome::NotLogged => "Sin apuntar",
        PlannedOutcome::Pending => "Pendiente",
    }
}

fn near_sentence(rows: &[Adherence], tolerance_pct: f64) -> Option<String> {
    let parts: Vec<String> = rows
        .iter()
        .filter(|a| a.days_evaluated > 0)
        .map(|a| {
            format!(
                "{}, {} de {}",
                metric_label(a.metric).to_lowercase(),
                a.days_within,
                a.days_evaluated
            )
        })
        .collect();
    (!parts.is_empty()).then(|| {
        format!(
            "Días completos que quedaron a un {} % o menos de cada objetivo: {}.",
            num(tolerance_pct, 0),
            parts.join("; ")
        )
    })
}

fn notices(n: &[String], b: &mut Vec<Block>) {
    b.extend(n.iter().cloned().map(Block::Note));
}

pub fn monthly_doc(r: &MonthlyReport) -> Doc {
    let (year, month, _) = parts(&r.from);
    let title = format!("Comida · {} de {year}", month_name(month));
    let mut b = vec![Block::Title(title.clone())];
    summary_blocks(&r.summary, &r.incomplete_days, &mut b);
    if r.summary.entries > 0 {
        b.push(Block::Heading("Media de los días apuntados".into()));
        b.push(Block::Table(average_table(&r.averages)));
        b.extend(near_sentence(&r.adherence, r.tolerance_pct).map(Block::Paragraph));
        b.push(Block::Heading("Comidas del día".into()));
        b.push(table(
            &["Comida", "Días apuntada", "Días saltada"],
            r.slot_regularity
                .iter()
                .map(|x| {
                    vec![
                        x.slot.clone(),
                        format!("{} de {}", x.days_logged, x.days_in_range),
                        x.days_skipped.to_string(),
                    ]
                })
                .collect(),
            &[3.0, 1.5, 1.5],
        ));
        meals_block(&r.top_meals, &mut b);
        b.push(Block::Heading("Alimentos".into()));
        b.push(Block::Paragraph(format!(
            "{}.",
            plural(
                r.variety.distinct_foods,
                "alimento distinto",
                "alimentos distintos"
            )
        )));
        b.push(table(
            &["Alimento", "Veces", "En total"],
            r.top_ingredients
                .iter()
                .map(|i| {
                    vec![
                        i.name.clone(),
                        i.entries.to_string(),
                        match (i.grams > 0.0, i.ml > 0.0) {
                            (true, true) => format!("{} g y {} ml", num(i.grams, 0), num(i.ml, 0)),
                            (false, true) => format!("{} ml", num(i.ml, 0)),
                            _ => format!("{} g", num(i.grams, 0)),
                        },
                    ]
                })
                .collect(),
            &[4.0, 1.0, 1.5],
        ));
        b.push(table(
            &["Grupo", "En total"],
            r.variety
                .groups
                .iter()
                .filter(|g| g.grams > 0.0)
                .map(|g| {
                    vec![
                        group_label(g.group).into(),
                        format!("{} g", num(g.grams, 0)),
                    ]
                })
                .collect(),
            &[4.0, 1.5],
        ));
    }
    let p = &r.plan_vs_actual;
    if p.planned_meals > 0 {
        b.push(Block::Heading("Lo planificado y lo que comiste".into()));
        b.push(Block::Paragraph(format!(
            "De {}: {}, {} y {} por apuntar. Aparte del plan, {}.",
            plural(
                p.planned_meals,
                "comida planificada",
                "comidas planificadas"
            ),
            plural(p.consumed, "comida", "comidas"),
            plural(p.skipped, "saltada", "saltadas"),
            p.pending,
            plural(p.unplanned, "registro", "registros"),
        )));
    }
    if !r.targets.changes.is_empty() {
        b.push(Block::Heading("Cambios de objetivo".into()));
        b.push(table(
            &["Desde el", "Cambio"],
            r.targets
                .changes
                .iter()
                .map(|c| {
                    let diffs: Vec<String> = PlanMetric::ALL
                        .iter()
                        .zip(&c.diff)
                        .filter_map(|(m, d)| {
                            d.filter(|x| x.abs() > 1e-9).map(|d| {
                                format!(
                                    "{} {}{} {}",
                                    metric_label(*m).to_lowercase(),
                                    if d > 0.0 { "+" } else { "" },
                                    num(d, decimals(*m)),
                                    m.unit()
                                )
                            })
                        })
                        .collect();
                    vec![
                        day_es(&c.version.created_at.chars().take(10).collect::<String>()),
                        if diffs.is_empty() {
                            "Primer objetivo o cambio de otros nutrientes".into()
                        } else {
                            diffs.join("; ")
                        },
                    ]
                })
                .collect(),
            &[1.5, 5.0],
        ));
    }
    notices(&r.notices, &mut b);
    Doc { title, blocks: b }
}

pub fn weekly_doc(r: &WeeklyReport) -> Doc {
    let title = format!(
        "Comida · del {} al {} de {}",
        day_es(&r.from),
        day_es(&r.to),
        parts(&r.to).0
    );
    let mut b = vec![Block::Title(title.clone())];
    let incomplete: Vec<String> = r
        .days
        .iter()
        .filter(|d| d.provisional)
        .map(|d| d.date.clone())
        .collect();
    summary_blocks(&r.summary, &incomplete, &mut b);
    let main = [
        PlanMetric::EnergyKcal,
        PlanMetric::ProteinG,
        PlanMetric::CarbsG,
        PlanMetric::FatG,
    ];
    if r.summary.entries > 0 {
        b.push(Block::Heading("Día a día".into()));
        let mut headers = vec!["Día"];
        headers.extend(main.map(metric_label));
        b.push(table(
            &headers,
            r.days
                .iter()
                .map(|d| {
                    let mut row = vec![weekday_es(&d.date)];
                    row.extend(main.map(|m| {
                        let v = &d.deviations[m as usize];
                        match v.status {
                            DeviationStatus::NoLog => "—".into(),
                            _ => value(v.registered.value, v.registered.partial, m),
                        }
                    }));
                    row
                })
                .collect(),
            &[1.6, 1.5, 1.5, 1.5, 1.5],
        ));
        b.push(Block::Heading("Media de los días apuntados".into()));
        b.push(Block::Table(average_table(&r.averages)));
        let missing: Vec<Vec<String>> = r
            .days
            .iter()
            .filter(|d| d.provisional)
            .map(|d| vec![weekday_es(&d.date), d.missing_slots.join(", ")])
            .collect();
        if !missing.is_empty() {
            b.push(Block::Heading("Sin apuntar".into()));
            b.push(table(&["Día", "Comidas"], missing, &[1.0, 4.0]));
        }
    }
    if !r.planned.is_empty() {
        b.push(Block::Heading("Lo planificado y lo que comiste".into()));
        b.push(table(
            &["Comida", "Día", "Qué pasó"],
            r.planned
                .iter()
                .map(|p| {
                    vec![
                        p.name.clone(),
                        format!("{}, {}", weekday_es(&p.date), p.slot_name.to_lowercase()),
                        outcome_label(p.outcome).into(),
                    ]
                })
                .collect(),
            &[3.0, 2.0, 1.6],
        ));
    }
    meals_block(&r.top_meals, &mut b);
    notices(&r.notices, &mut b);
    Doc { title, blocks: b }
}

/// «sección, elemento, medida, valor, unidad, nota».
struct Csv(String);

impl Csv {
    fn new() -> Self {
        Self("sección,elemento,medida,valor,unidad,nota\r\n".into())
    }

    /// `item` y `note` pueden llevar texto del usuario: nunca se leen como una fórmula.
    fn row(&mut self, section: &str, item: &str, what: &str, v: String, unit: &str, note: &str) {
        let cells = [
            section.to_string(),
            csv_text(item),
            what.to_string(),
            v,
            unit.to_string(),
            csv_text(note),
        ];
        self.0.push_str(&cells.map(|c| csv_field(&c)).join(","));
        self.0.push_str("\r\n");
    }

    fn averages(&mut self, rows: &[AverageRow]) {
        for a in rows {
            let (name, unit) = (metric_label(a.metric), a.metric.unit());
            let note = if a.partial { "parcial" } else { "" };
            self.row("media", name, "registrado", opt(a.value), unit, note);
            self.row("media", name, "objetivo", opt(a.target), unit, "");
        }
    }

    fn summary(&mut self, s: &Summary) {
        for (k, v) in [
            ("días del periodo", s.days_in_range),
            ("días con registros", s.days_logged),
            ("días completos", s.days_complete),
            ("registros", s.entries),
            ("a ojo", s.estimated),
            ("importados", s.imported),
        ] {
            self.row("resumen", k, "", v.to_string(), "", "");
        }
    }

    fn meals(&mut self, rows: &[MealRank]) {
        for m in rows {
            self.row("platos", &m.name, "veces", m.count.to_string(), "", "");
        }
    }

    fn end(mut self, notices: &[String]) -> String {
        for n in notices {
            self.row("aviso", n, "", String::new(), "", "");
        }
        self.0
    }
}

/// Un dato que falta sale vacío, no como cero.
fn opt(v: Option<f64>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}

pub fn monthly_csv(r: &MonthlyReport) -> String {
    let mut w = Csv::new();
    w.summary(&r.summary);
    for d in &r.incomplete_days {
        w.row("día incompleto", d, "", String::new(), "", "");
    }
    w.averages(&r.averages);
    for x in &r.slot_regularity {
        let (logged, skipped) = (x.days_logged.to_string(), x.days_skipped.to_string());
        w.row("comidas del día", &x.slot, "días apuntada", logged, "", "");
        w.row("comidas del día", &x.slot, "días saltada", skipped, "", "");
    }
    w.meals(&r.top_meals);
    for i in &r.top_ingredients {
        w.row("alimentos", &i.name, "veces", i.entries.to_string(), "", "");
        w.row(
            "alimentos",
            &i.name,
            "en total",
            i.grams.to_string(),
            "g",
            "",
        );
        if i.ml > 0.0 {
            w.row("alimentos", &i.name, "en total", i.ml.to_string(), "ml", "");
        }
    }
    for g in &r.variety.groups {
        w.row(
            "grupos",
            group_label(g.group),
            "en total",
            g.grams.to_string(),
            "g",
            "",
        );
    }
    for m in &r.plan_vs_actual.metrics {
        let (name, unit) = (metric_label(m.metric), m.metric.unit());
        let note = |partial| if partial { "parcial" } else { "" };
        w.row(
            "plan y realidad",
            name,
            "planificado",
            opt(m.planned),
            unit,
            note(m.planned_partial),
        );
        w.row(
            "plan y realidad",
            name,
            "registrado",
            opt(m.registered),
            unit,
            note(m.registered_partial),
        );
    }
    for a in &r.adherence {
        w.row(
            "cerca del objetivo",
            metric_label(a.metric),
            "días",
            a.days_within.to_string(),
            "",
            &format!(
                "de {} días, con un margen del {} %",
                a.days_evaluated, r.tolerance_pct
            ),
        );
    }
    for c in &r.targets.changes {
        for (m, d) in PlanMetric::ALL.iter().zip(&c.diff) {
            w.row(
                "cambio de objetivo",
                &c.version.created_at,
                metric_label(*m),
                opt(*d),
                m.unit(),
                "",
            );
        }
    }
    w.end(&r.notices)
}

pub fn weekly_csv(r: &WeeklyReport) -> String {
    let mut w = Csv::new();
    w.summary(&r.summary);
    for d in &r.days {
        for v in &d.deviations {
            let name = metric_label(v.metric);
            let mut note = Vec::new();
            if v.registered.partial {
                note.push("parcial");
            }
            if d.provisional {
                note.push("día incompleto");
            }
            let unit = v.metric.unit();
            let eaten = opt(v.registered.value);
            w.row("día", &d.date, name, eaten, unit, &note.join("; "));
            w.row("objetivo del día", &d.date, name, opt(v.target), unit, "");
        }
    }
    w.averages(&r.averages);
    for p in &r.planned {
        w.row(
            "plan y realidad",
            &p.name,
            &format!("{} {}", p.date, p.slot_name),
            outcome_label(p.outcome).into(),
            "",
            "",
        );
    }
    w.meals(&r.top_meals);
    w.end(&r.notices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeros_en_espanol() {
        assert_eq!(num(2000.0, 0), "2.000");
        assert_eq!(num(1234567.891, 1), "1.234.567,9");
        assert_eq!(num(-200.0, 0), "-200");
        assert_eq!(num(-0.04, 1), "0,0");
        assert_eq!(num(5.0, 1), "5,0");
    }
}
