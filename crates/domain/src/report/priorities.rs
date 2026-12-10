//! "Próximas prioridades": facts derived from visible rules, each with the data that
//! produced it. No training advice, prediction or causal claim. The 60-day and
//! 3-month windows are product thresholds without a scientific reference.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::adherence::WeekAdherence;
use super::sections::{ReportSectionId, METRIC_SECTIONS};
use super::status::{Assessed, ReportStatus};
use super::SummaryEntry;
use crate::civil_date::CivilDate;

/// Days ahead in which a due date is listed (product threshold).
pub const DUE_WINDOW_DAYS: i64 = 60;
/// Months without any measure after which a section is listed (product threshold).
pub const UNMEASURED_MONTHS: u32 = 3;

vocabulary!(
    PriorityRule {
        GoalDue => "goal-due",
        TargetDue => "target-due",
        Worsened => "worsened",
        SectionUnmeasured => "section-unmeasured",
        MissedSessions => "missed-sessions",
    }
);

impl PriorityRule {
    /// The rule as shown next to each item.
    pub fn text(self) -> &'static str {
        match self {
            PriorityRule::GoalDue => {
                "Objetivo abierto que vence en los próximos 60 días (umbral de producto)"
            }
            PriorityRule::TargetDue => {
                "Objetivo de métrica que vence en los próximos 60 días (umbral de producto)"
            }
            PriorityRule::Worsened => {
                "Deterioro observado, o lejos de tu objetivo, frente a la referencia principal"
            }
            PriorityRule::SectionUnmeasured => {
                "Sin ninguna medida en los últimos 3 meses (umbral de producto)"
            }
            PriorityRule::MissedSessions => "Semana con sesiones planificadas sin completar",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Priority {
    pub rule: PriorityRule,
    /// What it is about (goal, metric, section or week).
    pub subject: String,
    /// Due date, last measure or week start.
    pub date: Option<String>,
    /// Series key, goal record or section id, to link to the data.
    pub reference: Option<String>,
    /// Numbers of the rule (e.g. "1 de 3 sesiones").
    pub detail: Option<String>,
}

pub struct DueItem {
    pub subject: String,
    pub due: String,
    pub reference: String,
}

pub struct PriorityInput<'a> {
    pub data_until: CivilDate,
    pub goals_due: &'a [DueItem],
    pub targets_due: &'a [DueItem],
    pub changes: &'a [SummaryEntry],
    /// Last local date with any measure per metric section (None: never).
    pub last_measure: &'a [(ReportSectionId, Option<String>)],
    pub weeks: &'a [WeekAdherence],
}

fn due_soon(due: &str, today: CivilDate) -> bool {
    CivilDate::parse(due).is_some_and(|d| {
        let days = today.days_until(d);
        (0..=DUE_WINDOW_DAYS).contains(&days)
    })
}

pub fn priorities(i: &PriorityInput) -> Vec<Priority> {
    let mut out = Vec::new();
    let mut due = |rule, items: &[DueItem]| {
        let mut v: Vec<&DueItem> = items
            .iter()
            .filter(|d| due_soon(&d.due, i.data_until))
            .collect();
        v.sort_by(|a, b| a.due.cmp(&b.due));
        for d in v {
            out.push(Priority {
                rule,
                subject: d.subject.clone(),
                date: Some(d.due.clone()),
                reference: Some(d.reference.clone()),
                detail: None,
            });
        }
    };
    due(PriorityRule::GoalDue, i.goals_due);
    due(PriorityRule::TargetDue, i.targets_due);
    for c in i
        .changes
        .iter()
        .filter(|c| c.assessed.status == ReportStatus::Worsened)
    {
        out.push(Priority {
            rule: PriorityRule::Worsened,
            subject: c.name.clone(),
            date: None,
            reference: Some(c.series_key.clone()),
            detail: worsened_detail(&c.assessed),
        });
    }
    let cutoff =
        crate::assessment::compare::months_before(i.data_until, UNMEASURED_MONTHS).to_string();
    for sec in METRIC_SECTIONS {
        let last = i
            .last_measure
            .iter()
            .find(|(s, _)| *s == sec)
            .and_then(|(_, d)| d.clone());
        if last.as_deref().is_none_or(|d| d < cutoff.as_str()) {
            out.push(Priority {
                rule: PriorityRule::SectionUnmeasured,
                subject: sec.title().to_string(),
                date: last,
                reference: Some(sec.as_id().to_string()),
                detail: None,
            });
        }
    }
    for w in i.weeks.iter().filter(|w| w.planned > w.completed) {
        out.push(Priority {
            rule: PriorityRule::MissedSessions,
            subject: format!("Semana del {}", w.from),
            date: Some(w.from.clone()),
            reference: None,
            detail: Some(format!(
                "{} de {} sesiones completadas",
                w.completed, w.planned
            )),
        });
    }
    out
}

/// "Lejos de tu objetivo" for neutral metrics, plus the reliability tag.
fn worsened_detail(a: &Assessed) -> Option<String> {
    let mut parts = Vec::new();
    if a.toward_target {
        parts.push("lejos de tu objetivo");
    }
    if !a.reliability_known {
        parts.push("sin dato de fiabilidad");
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::status::Assessed;

    fn today() -> CivilDate {
        CivilDate::parse("2026-11-30").unwrap()
    }

    #[test]
    fn goal_due_within_window_with_its_rule() {
        let goals = vec![
            DueItem {
                subject: "Dominada estricta".into(),
                due: "2026-12-20".into(),
                reference: "goal:1".into(),
            },
            DueItem {
                subject: "Lejano".into(),
                due: "2027-06-01".into(),
                reference: "goal:2".into(),
            },
            DueItem {
                subject: "Vencido".into(),
                due: "2026-11-01".into(),
                reference: "goal:3".into(),
            },
        ];
        let p = priorities(&PriorityInput {
            data_until: today(),
            goals_due: &goals,
            targets_due: &[],
            changes: &[],
            last_measure: &METRIC_SECTIONS.map(|s| (s, Some("2026-11-10".to_string()))),
            weeks: &[],
        });
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].rule, PriorityRule::GoalDue);
        assert_eq!(p[0].subject, "Dominada estricta");
        assert!(p[0].rule.text().contains("60 días"));
    }

    #[test]
    fn without_data_only_unmeasured_sections() {
        let p = priorities(&PriorityInput {
            data_until: today(),
            goals_due: &[],
            targets_due: &[],
            changes: &[],
            last_measure: &[],
            weeks: &[],
        });
        assert_eq!(p.len(), METRIC_SECTIONS.len());
        assert!(p.iter().all(|x| x.rule == PriorityRule::SectionUnmeasured));
    }

    #[test]
    fn worsened_and_missed_sessions() {
        let changes = vec![SummaryEntry {
            series_key: "assessment:sprint-10m:none".into(),
            name: "Sprint 10 m".into(),
            section: ReportSectionId::Speed,
            assessed: Assessed {
                status: ReportStatus::Worsened,
                abs: Some(0.05),
                pct: Some(3),
                reliability_known: false,
                toward_target: false,
            },
        }];
        let weeks = vec![WeekAdherence {
            from: "2026-11-02".into(),
            to: "2026-11-08".into(),
            planned: 3,
            completed: 1,
            skipped: 1,
            upcoming: 0,
            no_plan: false,
        }];
        let p = priorities(&PriorityInput {
            data_until: today(),
            goals_due: &[],
            targets_due: &[],
            changes: &changes,
            last_measure: &METRIC_SECTIONS.map(|s| (s, Some("2026-10-01".to_string()))),
            weeks: &weeks,
        });
        assert_eq!(p[0].rule, PriorityRule::Worsened);
        assert_eq!(p[0].detail.as_deref(), Some("sin dato de fiabilidad"));
        assert_eq!(p[1].rule, PriorityRule::MissedSessions);
        assert_eq!(p[1].detail.as_deref(), Some("1 de 3 sesiones completadas"));
    }
}
