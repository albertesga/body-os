//! Transparent, rule-based recommendations (Phase 9). Pure and deterministic: each rule has a
//! stable key, a documented condition, the concrete data that triggered it and an action. There
//! is no score and no AI. Thresholds are PRODUCT CONVENTIONS (configurable later), not evidence.
use serde::Serialize;
use ts_rs::TS;

use super::daily_plan::Reason;

/// A few at a time, each one from a different rule.
pub const MAX_SHOWN: usize = 3;

#[derive(Debug, Clone)]
pub struct Thresholds {
    pub receptive_min_cards: usize,
    pub timeline_min_events: u32,
    pub timeline_days: i64,
    pub skill_extra_days: i64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            receptive_min_cards: 3,
            timeline_min_events: 5,
            timeline_days: 14,
            skill_extra_days: 7,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CardRef {
    pub id: i64,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct Overdue {
    pub count: u32,
    pub oldest_days: i64,
}

#[derive(Debug, Clone)]
pub struct TimelineGroup {
    /// "topic" | "domain"
    pub kind: String,
    pub id: String,
    pub name: String,
    pub events: Vec<CardRef>,
    /// Days since the last timeline attempt on these events; None = never.
    pub days_since_attempt: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct StaleSkill {
    pub plan_id: i64,
    pub label: String,
    pub domain_name: String,
    pub interval_days: i64,
    /// Days since the last practice (or since the plan started when there is none).
    pub days_since: i64,
}

#[derive(Debug, Clone)]
pub struct Pair {
    pub a: CardRef,
    pub b: CardRef,
    pub topic: String,
}

#[derive(Debug, Clone)]
pub struct Revisit {
    pub card: CardRef,
    pub source_id: i64,
    pub source_title: String,
    /// "p. 12" or "03:25"; empty when the citation has no locator.
    pub locator: String,
}

#[derive(Debug, Clone)]
pub struct GoalPace {
    pub id: i64,
    pub title: String,
    pub unit: String,
    pub deadline_on: String,
    pub days_left: i64,
    pub current: i64,
    pub target: i64,
    pub needed_per_week: f64,
    /// Progress per week since the goal started (convention: at least one week of data).
    pub observed_per_week: f64,
    pub days_since_start: i64,
}

#[derive(Debug, Clone)]
pub struct Feedback {
    pub rule_key: String,
    pub subject_kind: String,
    pub subject_id: String,
    pub fingerprint: String,
    /// dismissed | snoozed
    pub action: String,
    pub until_on: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub today: String,
    pub overdue: Option<Overdue>,
    pub receptive: Vec<CardRef>,
    pub timelines: Vec<TimelineGroup>,
    pub stale_skills: Vec<StaleSkill>,
    pub unconnected: Vec<Pair>,
    pub revisit: Vec<Revisit>,
    pub goals: Vec<GoalPace>,
    pub feedback: Vec<Feedback>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "RecommendationAction")]
pub struct Action {
    /// Screen to open: review | practice | card | source | graph | goals
    pub screen: String,
    pub label: String,
    pub target_id: Option<i64>,
    pub target_ids: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Recommendation {
    pub rule_key: String,
    pub rule_name: String,
    /// The rule's condition in plain language.
    pub condition: String,
    pub subject_kind: String,
    pub subject_id: String,
    pub title: String,
    /// The concrete data that met the condition.
    pub why: Vec<Reason>,
    pub action: Action,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Recommendations {
    pub items: Vec<Recommendation>,
    /// Active recommendations left out by the limit (shown with "Ver más").
    pub more: u32,
    pub total: u32,
}

/// FNV-1a, stable across runs and platforms (unlike `DefaultHasher`).
pub fn fingerprint(parts: &[&str]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in p.bytes().chain(std::iter::once(0x1f)) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

fn why(rule: &str, text: String) -> Reason {
    Reason {
        rule: rule.into(),
        text,
    }
}

fn names(cards: &[CardRef], max: usize) -> String {
    let rest = cards.len().saturating_sub(max);
    let mut out = cards
        .iter()
        .take(max)
        .map(|c| c.title.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    if rest > 0 {
        out.push_str(&format!(" y {rest} más"));
    }
    out
}

fn many(n: i64, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

/// One decimal, with a comma, and none when it is a whole number.
fn spanish(n: f64) -> String {
    let text = format!("{n:.1}");
    text.strip_suffix(".0")
        .map_or_else(|| text.replace('.', ","), String::from)
}

fn ids(cards: &[CardRef]) -> Vec<i64> {
    cards.iter().map(|c| c.id).collect()
}

fn rank(rule: &str) -> u8 {
    match rule {
        "overdue_review" => 0,
        "skill_stale" => 1,
        "goal_pace" => 2,
        "receptive_only_vocabulary" => 3,
        "timeline_reconstruction" => 4,
        "revisit_source" => 5,
        _ => 6,
    }
}

fn hidden(f: &[Feedback], r: &Recommendation, today: &str) -> bool {
    // Only the latest feedback of the subject counts (list is in chronological order).
    let last = f.iter().rev().find(|x| {
        x.rule_key == r.rule_key && x.subject_kind == r.subject_kind && x.subject_id == r.subject_id
    });
    match last {
        Some(x) if x.action == "dismissed" => x.fingerprint == r.fingerprint,
        Some(x) if x.action == "snoozed" => x.until_on.as_deref().is_some_and(|u| u > today),
        _ => false,
    }
}

pub fn recommend(s: &Snapshot, t: &Thresholds, show_all: bool) -> Recommendations {
    let mut out: Vec<Recommendation> = Vec::new();
    let mut push = |rule_key: &str,
                    rule_name: &str,
                    condition: &str,
                    kind: &str,
                    id: String,
                    title: String,
                    why: Vec<Reason>,
                    action: Action,
                    data: String| {
        let fp = fingerprint(&[rule_key, kind, &id, &data]);
        out.push(Recommendation {
            rule_key: rule_key.into(),
            rule_name: rule_name.into(),
            condition: condition.into(),
            subject_kind: kind.into(),
            subject_id: id,
            title,
            why,
            action,
            fingerprint: fp,
        });
    };

    if let Some(o) = &s.overdue {
        if o.count > 0 {
            push(
                "overdue_review",
                "Repasos vencidos",
                "Hay repasos con fecha anterior a hoy.",
                "review",
                "all".into(),
                "Repasa lo que se quedó esperando".into(),
                vec![why(
                    "overdue_review",
                    format!(
                        "{}; {}. Hoy entra lo que cabe en tu límite.",
                        many(i64::from(o.count), "pregunta espera", "preguntas esperan"),
                        if o.oldest_days == 1 {
                            "la más antigua, desde ayer".to_string()
                        } else {
                            format!("la más antigua, desde hace {} días", o.oldest_days)
                        }
                    ),
                )],
                Action {
                    screen: "review".into(),
                    label: "Repasar".into(),
                    target_id: None,
                    target_ids: vec![],
                },
                format!("{}", o.count),
            );
        }
    }
    if s.receptive.len() >= t.receptive_min_cards {
        push(
            "receptive_only_vocabulary",
            "Vocabulario solo receptivo",
            &format!("Al menos {} tarjetas de Inglés se han recuperado solo con reconocimiento o significado y ninguna con producción oral.", t.receptive_min_cards),
            "domain",
            "english".into(),
            format!("Di en voz alta {} expresiones que ya reconoces", s.receptive.len()),
            vec![why("receptive_only_vocabulary", format!("Las recuerdas al leerlas, pero aún no las has dicho: {}.", names(&s.receptive, 4)))],
            Action { screen: "practice".into(), label: "Practicar hablando".into(), target_id: None, target_ids: ids(&s.receptive) },
            ids(&s.receptive).iter().map(i64::to_string).collect::<Vec<_>>().join(","),
        );
    }
    for g in &s.timelines {
        let stale = g.days_since_attempt.is_none_or(|d| d >= t.timeline_days);
        if g.events.len() as u32 >= t.timeline_min_events && stale {
            let since = g.days_since_attempt.map_or(
                "todavía no los has ordenado en el tiempo".to_string(),
                |d| format!("los ordenaste por última vez hace {d} días"),
            );
            push(
                "timeline_reconstruction",
                "Reconstruir cronología",
                &format!("Al menos {} acontecimientos con fecha en un tema o dominio y ningún intento de cronología en {} días.", t.timeline_min_events, t.timeline_days),
                &g.kind,
                g.id.clone(),
                format!("Ordena en el tiempo lo de «{}»", g.name),
                vec![why("timeline_reconstruction", format!("Tienes {} acontecimientos con fecha ({}) y {since}.", g.events.len(), names(&g.events, 4)))],
                Action { screen: "practice".into(), label: "Practicar la cronología".into(), target_id: None, target_ids: ids(&g.events) },
                format!("{}|{}", g.events.len(), g.days_since_attempt.is_some()),
            );
        }
    }
    for k in &s.stale_skills {
        if k.days_since > k.interval_days + t.skill_extra_days {
            push(
                "skill_stale",
                "Habilidad sin practicar",
                &format!(
                    "Un plan activo lleva sin práctica más que su intervalo esperado + {} días.",
                    t.skill_extra_days
                ),
                "skill_plan",
                k.plan_id.to_string(),
                format!("Vuelve a practicar «{}»", k.label),
                vec![why(
                    "skill_stale",
                    format!(
                        "{}: llevas {} días sin practicarla y la tenías cada {}.",
                        k.domain_name,
                        k.days_since,
                        many(k.interval_days, "día", "días")
                    ),
                )],
                Action {
                    screen: "review".into(),
                    label: "Ver la práctica".into(),
                    target_id: Some(k.plan_id),
                    target_ids: vec![],
                },
                format!("{}", k.interval_days),
            );
        }
    }
    for p in &s.unconnected {
        push(
            "connect_concepts",
            "Conectar conceptos",
            "Dos tarjetas ya recordadas comparten un tema y no tienen una conexión que diga cómo se relacionan.",
            "card_pair",
            format!("{}-{}", p.a.id.min(p.b.id), p.a.id.max(p.b.id)),
            format!("Conecta «{}» con «{}»", p.a.title, p.b.title),
            vec![why("connect_concepts", format!("Recuerdas las dos{}, pero no has dicho cómo se relacionan.", if p.topic.is_empty() { String::new() } else { format!(" y son del tema «{}»", p.topic) }))],
            Action { screen: "graph".into(), label: "Conectarlas".into(), target_id: Some(p.a.id), target_ids: vec![p.a.id, p.b.id] },
            String::new(),
        );
    }
    for r in &s.revisit {
        let at = if r.locator.is_empty() {
            String::new()
        } else {
            format!(" en {}", r.locator)
        };
        push(
            "revisit_source",
            "Revisitar fuente",
            "Una tarjeta sin explicación propia o por ordenar cita una fuente.",
            "card",
            r.card.id.to_string(),
            format!("Vuelve a «{}»{at}", r.source_title),
            vec![why(
                "revisit_source",
                format!(
                    "La tarjeta «{}» sale de ahí y todavía no tiene tu propia explicación.",
                    r.card.title
                ),
            )],
            Action {
                screen: "source".into(),
                label: "Abrir la fuente".into(),
                target_id: Some(r.source_id),
                target_ids: vec![r.card.id],
            },
            r.locator.clone(),
        );
    }
    for g in &s.goals {
        if g.days_since_start >= 7 && g.observed_per_week < g.needed_per_week {
            push(
                "goal_pace",
                "Ritmo de un objetivo",
                "Un objetivo con fecha va por debajo del ritmo semanal necesario (ritmo desde su inicio).",
                "goal",
                g.id.to_string(),
                format!("Mira la fecha de «{}»", g.title),
                vec![why(
                    "goal_pace",
                    format!(
                        "Llevas {} de {} {} y quedan {}. Para llegar harían falta unas {} por semana y vas a unas {}. Es solo información: puedes cambiar la fecha o la cantidad.",
                        g.current,
                        g.target,
                        g.unit,
                        many(g.days_left, "día", "días"),
                        spanish(g.needed_per_week),
                        spanish(g.observed_per_week)
                    ),
                )],
                Action { screen: "goals".into(), label: "Ver la meta".into(), target_id: Some(g.id), target_ids: vec![] },
                format!("{}|{}", g.target, g.deadline_on),
            );
        }
    }

    out.retain(|r| !hidden(&s.feedback, r, &s.today));
    let num = |s: &str| s.parse::<i64>().ok();
    out.sort_by(|a, b| {
        rank(&a.rule_key)
            .cmp(&rank(&b.rule_key))
            .then(a.rule_key.cmp(&b.rule_key))
            .then(num(&a.subject_id).cmp(&num(&b.subject_id)))
            .then(a.subject_id.cmp(&b.subject_id))
    });
    let total = out.len() as u32;
    if !show_all {
        // Only the first of each rule: ten pairs to connect are not ten things to do.
        out.dedup_by(|b, a| a.rule_key == b.rule_key);
        out.truncate(MAX_SHOWN);
    }
    let more = total - out.len() as u32;
    Recommendations {
        items: out,
        more,
        total,
    }
}

#[cfg(test)]
#[path = "recommendations_tests.rs"]
mod tests;
