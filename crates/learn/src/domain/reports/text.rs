//! A stored report as a readable Markdown file. It reads the stored payload, so an old report is
//! written as it was made, and what it does not have is left out.

use serde_json::Value;

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map(Vec::as_slice).unwrap_or_default()
}

/// One line, without what would change the format of the file.
fn line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn section(out: &mut String, title: &str, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    out.push_str(&format!("\n## {title}\n\n"));
    for l in lines {
        out.push_str(&format!("- {l}\n"));
    }
}

/// `3 (antes 1)`, `42 de 60 (antes 20 de 50)` or nothing when there is no data.
fn value(v: &Value) -> Option<String> {
    let n = |v: &Value| v.as_i64().unwrap_or_default();
    match text(v, "type") {
        "count" => Some(match v["previous"].as_i64() {
            Some(p) => format!("{} (antes {p})", n(&v["current"])),
            None => n(&v["current"]).to_string(),
        }),
        "proportion" => {
            let c = &v["comparison"];
            let (now, before) = (n(&c["currentN"]), n(&c["previousN"]));
            if now == 0 {
                return None;
            }
            let mut s = format!("{} de {now}", n(&c["currentSuccesses"]));
            if before > 0 {
                s.push_str(&format!(
                    " (antes {} de {before})",
                    n(&c["previousSuccesses"])
                ));
            }
            Some(s)
        }
        _ => None,
    }
}

pub fn title(report: &Value) -> String {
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
    let start = text(report, "periodStart");
    let year = start.get(..4).unwrap_or_default();
    let month = start
        .get(5..7)
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|m| MONTHS.get(m.checked_sub(1)?));
    match (text(report, "kind"), month) {
        ("monthly", Some(m)) => format!("Aprender en {m} de {year}"),
        _ => format!("Aprender en {year}"),
    }
}

pub fn markdown(report: &Value) -> String {
    let mut out = format!("# {}\n", title(report));
    let domains = list(report, "domains");
    let name = |id: &str| -> String {
        domains
            .iter()
            .find(|d| text(d, "domainId") == id)
            .map_or_else(|| id.to_string(), |d| text(d, "domainName").to_string())
    };
    for d in domains {
        let mut lines = Vec::new();
        for i in list(d, "groups").iter().flat_map(|g| list(g, "indicators")) {
            if let Some(v) = value(&i["value"]) {
                lines.push(format!("{}: {v}", text(i, "label")));
            }
        }
        if lines.is_empty() {
            lines.push("Sin datos en este periodo.".into());
        }
        section(&mut out, text(d, "domainName"), &lines);
    }
    let uses: Vec<String> = list(report, "applications")
        .iter()
        .map(|a| {
            format!(
                "{}, {}: {}",
                text(a, "occurredOn"),
                line(text(a, "itemTitle")),
                line(text(a, "description"))
            )
        })
        .collect();
    section(&mut out, "Lo que has usado", &uses);
    let goals: Vec<String> = list(&report["goals"], "achievedInPeriod")
        .iter()
        .map(|g| format!("{} ({})", line(text(g, "title")), name(text(g, "domainId"))))
        .collect();
    section(&mut out, "Metas conseguidas", &goals);
    let milestones: Vec<String> = list(report, "milestones")
        .iter()
        .map(|m| format!("{}: {}", text(m, "date"), line(text(m, "title"))))
        .collect();
    section(&mut out, "Hitos", &milestones);
    for (key, title) in [
        ("attention", "Qué conviene mirar"),
        ("suggestions", "Ideas para seguir"),
    ] {
        let found: Vec<String> = list(&report["findings"], key)
            .iter()
            .map(|f| format!("{} ({})", line(text(f, "text")), line(text(f, "data"))))
            .collect();
        section(&mut out, title, &found);
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn it_tells_each_domain_apart_and_what_has_no_data() {
        let r = json!({
            "kind": "monthly", "periodStart": "2026-11-01", "periodEnd": "2026-11-30",
            "domains": [
                {"domainId": "english", "domainName": "Inglés", "groups": [{"indicators": [
                    {"label": "Repasos", "value": {"type": "count", "current": 12, "previous": 3}},
                    {"label": "Sin mirar", "value": {"type": "proportion", "comparison":
                        {"currentSuccesses": 42, "currentN": 60, "previousSuccesses": 0, "previousN": 0}}},
                    {"label": "Usos", "value": {"type": "no_data"}}
                ]}]},
                {"domainId": "humor", "domainName": "Humor", "groups": []}
            ],
            "applications": [{"occurredOn": "2026-11-03", "itemTitle": "give\nup", "description": "Con Ana"}],
            "goals": {"achievedInPeriod": [{"title": "20 frases", "domainId": "english"}]},
            "milestones": [], "findings": {"attention": [], "suggestions": []}
        });
        let md = markdown(&r);
        assert!(md.starts_with("# Aprender en noviembre de 2026\n"));
        assert!(md.contains("- Repasos: 12 (antes 3)\n- Sin mirar: 42 de 60\n"));
        assert!(!md.contains("Usos"));
        assert!(md.contains("## Humor\n\n- Sin datos en este periodo.\n"));
        assert!(md.contains("- 2026-11-03, give up: Con Ana\n"));
        assert!(md.contains("- 20 frases (Inglés)\n"));
        assert!(!md.contains("Hitos"), "lo vacío no se escribe");
        assert_eq!(markdown(&json!({})), "# Aprender en \n");
    }
}
