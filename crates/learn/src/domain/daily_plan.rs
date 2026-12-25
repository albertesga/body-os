//! Deterministic daily plan (Phase 9). Same input → same plan, no AI. The plan mixes reviewing,
//! learning new material and practicing a skill inside today's time budget; it is computed fresh
//! from the current state every time, so a missed day never creates a backlog or a penalty.
//! All proportions below are PRODUCT CONVENTIONS (configurable later), not scientific values.
//! What the evidence supports is the principle: keep spaced retrieval in the plan and spread
//! practice over time [CEPEDA-2006] [ROEDIGER-KARPICKE-2006] [DUNLOSKY-2013].
use std::collections::BTreeSet;

use serde::Serialize;
use ts_rs::TS;

use super::calendar::split_minutes;

pub const MIN_BLOCK: u32 = 5;
/// Share of the non-review time given to skill practice when there is also new material.
pub const SKILL_SHARE_PCT: u32 = 25;
/// Minutes counted per skill practice and per new card when capping those blocks.
pub const MIN_PER_SKILL: u32 = 15;
pub const MIN_PER_NEW_CARD: u32 = 5;

#[derive(Debug, Clone)]
pub struct SkillBrief {
    pub plan_id: i64,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct GoalBrief {
    pub id: i64,
    pub title: String,
    pub priority: u8,
    pub days_left: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct DomainInput {
    pub id: String,
    pub name: String,
    pub weekly_minutes: u32,
    pub priority_rank: Option<u32>,
    /// focus | video | walk_talk
    pub preferred_format: String,
    pub spent_week_minutes: i64,
    pub due_reviews: u32,
    pub review_minutes: u32,
    pub new_cards: u32,
    pub skills_due: Vec<SkillBrief>,
    pub goals: Vec<GoalBrief>,
    pub video_available: bool,
    /// Starter path module in progress (cards without evidence).
    pub starter_current: Option<StarterBrief>,
    /// Next starter path module still to import: (title, order).
    pub starter_unimported: Option<(String, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarterBrief {
    pub title: String,
    pub order: u32,
    pub pending: u32,
}

#[derive(Debug, Clone)]
pub struct PlanInput {
    pub date: String,
    pub is_study_day: bool,
    pub rest_reason: Option<String>,
    pub available_today: i64,
    pub daily_minutes: i64,
    pub weekly_minutes: i64,
    pub spent_today: i64,
    pub spent_week: i64,
    pub review_share_pct: u32,
    pub max_new_concepts: u32,
    pub session_max: u32,
    pub domains: Vec<DomainInput>,
    /// Entry kinds that can be launched today (walk_talk is absent until Phase 7).
    pub launchable: BTreeSet<String>,
    /// Light plan on a rest day (half of the daily budget).
    pub light: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "RecommendationReason")]
pub struct Reason {
    pub rule: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    pub id: String,
    /// review | new | skill
    pub kind: String,
    pub domain_id: String,
    pub domain_name: String,
    pub minutes: u32,
    /// Entry kind used in the calendar: focus | video | walk_talk | practice
    pub entry_kind: String,
    pub title: String,
    pub linked_kind: Option<String>,
    pub linked_id: Option<i64>,
    pub reasons: Vec<Reason>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub date: String,
    /// ready | rest
    pub status: String,
    pub budget_minutes: u32,
    pub planned_minutes: u32,
    pub blocks: Vec<Block>,
    /// Plain-language notes: why the budget is what it is, what was left out.
    pub notes: Vec<String>,
    pub light: bool,
}

/// Title, reasons and optional (kind, id) link of one block.
type Described = (String, Vec<Reason>, Option<(String, i64)>);

fn rest(date: &str, msg: String) -> Plan {
    Plan {
        date: date.into(),
        status: "rest".into(),
        budget_minutes: 0,
        planned_minutes: 0,
        blocks: vec![],
        notes: vec![msg],
        light: false,
    }
}

/// Ordering points of a domain (not shown as a score): pending weekly minutes + priority + goals.
pub fn domain_weight(d: &DomainInput) -> u32 {
    let pending = (i64::from(d.weekly_minutes) - d.spent_week_minutes).max(0) as u32;
    let rank = d
        .priority_rank
        .map_or(0, |r| 50u32.saturating_sub(r.min(10) * 5));
    let goals: u32 = d
        .goals
        .iter()
        .map(|g| {
            let urgency = match g.days_left {
                Some(n) if (0..=14).contains(&n) => 20,
                Some(n) if (15..=30).contains(&n) => 10,
                _ => 0,
            };
            u32::from(g.priority) * 10 + urgency
        })
        .sum();
    pending + rank + goals
}

/// Splits `total` minutes among candidates proportionally to weight, never above a candidate's
/// cap and never giving less than `MIN_BLOCK`. Deterministic: ties go to the lower index.
pub fn allocate(total: u32, cands: &[(u32, u32)]) -> Vec<u32> {
    let n = cands.len();
    let mut out = vec![0u32; n];
    let mut active: Vec<usize> = (0..n).filter(|i| cands[*i].1 >= MIN_BLOCK).collect();
    let mut left = total;
    while left >= MIN_BLOCK && !active.is_empty() {
        let wsum: u64 = active.iter().map(|i| u64::from(cands[*i].0.max(1))).sum();
        let mut given = vec![0u32; n];
        for &i in &active {
            let share = (u64::from(left) * u64::from(cands[i].0.max(1)) / wsum) as u32;
            given[i] = share.min(cands[i].1 - out[i]);
        }
        let mut rem = left - active.iter().map(|i| given[*i]).sum::<u32>();
        // Largest remainder: hand out the leftover minutes one by one by weight (stable order).
        let mut order = active.clone();
        order.sort_by(|a, b| cands[*b].0.cmp(&cands[*a].0).then(a.cmp(b)));
        while rem > 0 {
            let mut moved = false;
            for &i in &order {
                if rem > 0 && out[i] + given[i] < cands[i].1 {
                    given[i] += 1;
                    rem -= 1;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        let progress: u32 = active.iter().map(|i| given[*i]).sum();
        for &i in &active {
            out[i] += given[i];
        }
        left -= progress;
        if progress == 0 {
            break;
        }
        active.retain(|i| out[*i] < cands[*i].1);
    }
    // Drop allocations below the minimum and give those minutes to the heaviest remaining one.
    loop {
        let small: Vec<usize> = (0..n)
            .filter(|i| out[*i] > 0 && out[*i] < MIN_BLOCK)
            .collect();
        if small.is_empty() {
            break;
        }
        let freed: u32 = small.iter().map(|i| out[*i]).sum();
        for i in &small {
            out[*i] = 0;
        }
        let best = (0..n)
            .filter(|i| out[*i] > 0 && out[*i] < cands[*i].1)
            .max_by(|a, b| cands[*a].0.cmp(&cands[*b].0).then(b.cmp(a)));
        match best {
            Some(b) => out[b] += freed.min(cands[b].1 - out[b]),
            None => break,
        }
    }
    out
}

fn format_for(
    d: &DomainInput,
    kind: &str,
    launchable: &BTreeSet<String>,
) -> (String, Option<Reason>) {
    if kind == "review" {
        return ("focus".into(), None);
    }
    match d.preferred_format.as_str() {
        "video" if d.video_available && launchable.contains("video") && kind == "new" => (
            "video".into(),
            Some(Reason {
                rule: "format".into(),
                text: "Tu formato preferido en este dominio es el vídeo.".into(),
            }),
        ),
        "video" => (
            "focus".into(),
            Some(Reason {
                rule: "format".into(),
                text:
                    "Prefieres vídeo pero no hay vídeos disponibles para este bloque; será una sesión de estudio."
                        .into(),
            }),
        ),
        "walk_talk" if launchable.contains("walk_talk") => (
            "walk_talk".into(),
            Some(Reason {
                rule: "format".into(),
                text: "Tu formato preferido en este dominio es Walk & Talk.".into(),
            }),
        ),
        "walk_talk" => (
            "focus".into(),
            Some(Reason {
                rule: "format".into(),
                text: "Prefieres Walk & Talk, que no está disponible todavía; será una sesión de estudio.".into(),
            }),
        ),
        _ => ("focus".into(), None),
    }
}

pub fn build_plan(i: &PlanInput) -> Plan {
    if !i.is_study_day && !i.light {
        let why = i
            .rest_reason
            .as_ref()
            .map_or(String::new(), |r| format!(" ({r})"));
        return rest(
            &i.date,
            format!("Hoy es día de descanso{why}. Puedes planificar algo ligero si te apetece."),
        );
    }
    let mut notes = Vec::new();
    let base = if i.light {
        (i.daily_minutes / 2).max(i64::from(MIN_BLOCK))
    } else {
        i.daily_minutes.min(i.available_today)
    };
    let after_today = base - i.spent_today;
    let weekly_left = i.weekly_minutes - i.spent_week;
    let budget = after_today.min(weekly_left).max(0);
    if i.spent_today > 0 {
        notes.push(format!(
            "Hoy ya has dedicado {} min de {base}.",
            i.spent_today
        ));
    }
    if weekly_left < after_today {
        notes.push(format!(
            "Te quedan {} min de tu presupuesto semanal ({}): el plan no pasa de ahí.",
            weekly_left.max(0),
            i.weekly_minutes
        ));
    }
    if i.light {
        notes.push(
            "Plan ligero en día de descanso (mitad de tu presupuesto diario); es opcional.".into(),
        );
    }
    let budget = budget as u32;
    if budget < MIN_BLOCK {
        notes.push("No queda tiempo suficiente para un bloque de al menos 5 min.".into());
        return Plan {
            date: i.date.clone(),
            status: "ready".into(),
            budget_minutes: budget,
            planned_minutes: 0,
            blocks: vec![],
            notes,
            light: i.light,
        };
    }

    let doms = &i.domains;
    let weights: Vec<u32> = doms.iter().map(domain_weight).collect();
    // Type budgets.
    let review_need: u32 = doms.iter().map(|d| d.review_minutes).sum();
    let review_cap = budget * i.review_share_pct.min(100) / 100;
    let review_total = review_need.min(review_cap);
    let rest_min = budget - review_total;
    let has_skills = doms.iter().any(|d| !d.skills_due.is_empty());
    let new_cards: Vec<u32> = doms
        .iter()
        .map(|d| d.new_cards.min(i.max_new_concepts))
        .collect();
    let has_new = new_cards.iter().any(|n| *n > 0);
    let skill_cap: u32 = doms
        .iter()
        .map(|d| d.skills_due.len() as u32 * MIN_PER_SKILL)
        .sum();
    let new_cap: u32 = new_cards.iter().map(|n| n * MIN_PER_NEW_CARD).sum();
    let (skill_total, new_total) = match (has_skills, has_new) {
        (true, true) => {
            let s = (rest_min * SKILL_SHARE_PCT / 100)
                .max(MIN_BLOCK)
                .min(skill_cap)
                .min(rest_min);
            (s, (rest_min - s).min(new_cap))
        }
        (true, false) => (rest_min.min(skill_cap), 0),
        (false, true) => (0, rest_min.min(new_cap)),
        (false, false) => (0, 0),
    };
    if review_need > review_cap && review_total > 0 {
        notes.push(format!("El repaso se limita a {}% de tu tiempo ({review_total} min) para dejar sitio a material nuevo y práctica.", i.review_share_pct));
    }

    let mut blocks: Vec<Block> = Vec::new();
    let mut push = |kind: &str,
                    total: u32,
                    per_domain: Vec<(usize, u32)>,
                    describe: &dyn Fn(&DomainInput) -> Described| {
        let _ = total;
        for (idx, mins) in per_domain {
            if mins == 0 {
                continue;
            }
            let d = &doms[idx];
            let (title, mut reasons, link) = describe(d);
            let (entry, fmt_reason) = if kind == "skill" {
                ("practice".to_string(), None)
            } else {
                format_for(d, kind, &i.launchable)
            };
            reasons.extend(fmt_reason);
            reasons.push(Reason { rule: "domain_weight".into(), text: format!("{} recibe {mins} min por sus minutos semanales pendientes, su prioridad y sus objetivos.", d.name) });
            let parts = split_minutes(mins, i.session_max).unwrap_or_else(|| vec![mins]);
            let many = parts.len() > 1;
            for (n, m) in parts.iter().enumerate() {
                let mut r = reasons.clone();
                if many {
                    r.push(Reason {
                        rule: "session_max".into(),
                        text: format!(
                            "Se divide en {} bloques porque tu sesión máxima es de {} min.",
                            parts.len(),
                            i.session_max
                        ),
                    });
                }
                blocks.push(Block {
                    id: format!("{kind}:{}:{n}", d.id),
                    kind: kind.into(),
                    domain_id: d.id.clone(),
                    domain_name: d.name.clone(),
                    minutes: *m,
                    entry_kind: entry.clone(),
                    title: if many {
                        format!("{title} ({}/{})", n + 1, parts.len())
                    } else {
                        title.clone()
                    },
                    linked_kind: link.as_ref().map(|l| l.0.clone()),
                    linked_id: link.as_ref().map(|l| l.1),
                    reasons: r,
                });
            }
        }
    };

    // Reviews.
    let cands: Vec<(usize, (u32, u32))> = doms
        .iter()
        .enumerate()
        .filter(|(_, d)| d.review_minutes >= MIN_BLOCK)
        .map(|(n, d)| (n, (weights[n], d.review_minutes)))
        .collect();
    let alloc = allocate(review_total, &cands.iter().map(|c| c.1).collect::<Vec<_>>());
    push(
        "review",
        review_total,
        cands.iter().map(|c| c.0).zip(alloc).collect(),
        &|d| {
            (
                format!("Repasar {} tarjetas de {}", d.due_reviews, d.name),
                vec![Reason {
                    rule: "due_reviews".into(),
                    text: format!(
                        "{} repasos pendientes en {} (≈ {} min).",
                        d.due_reviews, d.name, d.review_minutes
                    ),
                }],
                None,
            )
        },
    );
    // New material.
    let cands: Vec<(usize, (u32, u32))> = doms
        .iter()
        .enumerate()
        .filter(|(n, _)| new_cards[*n] > 0)
        .map(|(n, _)| (n, (weights[n], new_cards[n] * MIN_PER_NEW_CARD)))
        .collect();
    let alloc = allocate(new_total, &cands.iter().map(|c| c.1).collect::<Vec<_>>());
    let nc = new_cards.clone();
    push(
        "new",
        new_total,
        cands.iter().map(|c| c.0).zip(alloc).collect(),
        &|d| {
            let n = nc[doms.iter().position(|x| x.id == d.id).unwrap_or(0)];
            let mut reasons = vec![Reason { rule: "new_material".into(), text: format!("{n} tarjetas nuevas o sin consolidar en {} (máximo {} al día en tu presupuesto).", d.name, i.max_new_concepts) }];
            let goal = d.goals.iter().max_by_key(|g| g.priority);
            let link = goal.map(|g| {
                reasons.push(Reason {
                    rule: "goal".into(),
                    text: format!(
                        "Objetivo activo: «{}»{}.",
                        g.title,
                        g.days_left
                            .map_or(String::new(), |n| format!(" (quedan {n} días)"))
                    ),
                });
                ("goal".to_string(), g.id)
            });
            match &d.starter_current {
                Some(st) => {
                    reasons.insert(
                        0,
                        Reason {
                            rule: "starter_path".into(),
                            text: format!(
                                "Ruta de inicio: {} tarjetas pendientes del tema {} de la ruta («{}»); la sesión empieza por ellas.",
                                st.pending, st.order, st.title
                            ),
                        },
                    );
                    (
                        format!("Ruta de inicio · {}", st.title),
                        reasons,
                        // Calendar links cannot point at topics; a domain-scoped Focus
                        // session already starts with the path cards in order.
                        link,
                    )
                }
                None => (
                    format!("Aprender material nuevo de {}", d.name),
                    reasons,
                    link,
                ),
            }
        },
    );
    // Skill practice.
    let cands: Vec<(usize, (u32, u32))> = doms
        .iter()
        .enumerate()
        .filter(|(_, d)| !d.skills_due.is_empty())
        .map(|(n, d)| (n, (weights[n], d.skills_due.len() as u32 * MIN_PER_SKILL)))
        .collect();
    let alloc = allocate(skill_total, &cands.iter().map(|c| c.1).collect::<Vec<_>>());
    push(
        "skill",
        skill_total,
        cands.iter().map(|c| c.0).zip(alloc).collect(),
        &|d| {
            let first = &d.skills_due[0];
            (
            format!("Practicar {} ({})", first.label, d.name),
            vec![Reason { rule: "skill_due".into(), text: format!("{} práctica(s) de habilidad pendiente(s) en {}; se programan por tu último rendimiento, no por memoria.", d.skills_due.len(), d.name) }],
            Some(("skill_plan".to_string(), first.plan_id)),
        )
        },
    );

    let kind_order = |k: &str| match k {
        "review" => 0,
        "new" => 1,
        _ => 2,
    };
    let w = |id: &str| {
        doms.iter()
            .position(|d| d.id == id)
            .map_or(0, |p| weights[p])
    };
    blocks.sort_by(|a, b| {
        kind_order(&a.kind)
            .cmp(&kind_order(&b.kind))
            .then(w(&b.domain_id).cmp(&w(&a.domain_id)))
            .then(a.id.cmp(&b.id))
    });
    for (n, d) in doms.iter().enumerate() {
        if let (0, Some((title, order))) = (new_cards[n], &d.starter_unimported) {
            notes.push(format!(
                "Te queda el tema {order} de la ruta de {} («{title}»): añádelo desde Aprender.",
                d.name
            ));
        }
    }
    let planned: u32 = blocks.iter().map(|b| b.minutes).sum();
    if planned < budget {
        notes.push(format!(
            "Sobran {} min: no hay más material pendiente que proponer hoy.",
            budget - planned
        ));
    }
    if blocks.is_empty() {
        notes.push("No hay repasos, material nuevo ni prácticas pendientes.".into());
    }
    Plan {
        date: i.date.clone(),
        status: "ready".into(),
        budget_minutes: budget,
        planned_minutes: planned,
        blocks,
        notes,
        light: i.light,
    }
}

#[cfg(test)]
#[path = "daily_plan_tests.rs"]
mod tests;
