//! Deterministic, rule-based findings for reports: areas that need attention and suggestions.
//! No AI is involved: every finding names its rule and the figures that triggered it. The
//! thresholds are product conventions (configurable later), not scientific values.
use serde::Serialize;

use crate::domain::analytics::stats::DEFAULT_MIN_OBSERVATIONS;

/// More overdue reviews than this raise a finding (convention).
pub const OVERDUE_THRESHOLD: i64 = 20;
/// Captured cards without any review that raise the "capture without recall" finding (convention).
pub const CAPTURE_WITHOUT_RECALL: i64 = 10;
/// Reviews with no recorded application that raise the "apply it" finding (convention).
pub const REVIEWS_WITHOUT_APPLICATION: i64 = 20;

#[derive(Debug, Clone, Default)]
pub struct DomainFacts {
    pub domain_id: String,
    pub domain_name: String,
    pub captured: i64,
    pub reviews: i64,
    pub recall_n: u32,
    pub applications: i64,
    pub minutes: i64,
    pub previous_minutes: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub domains: Vec<DomainFacts>,
    pub overdue_reviews: i64,
    pub planned: i64,
    pub completed: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub rule_id: String,
    pub domain_id: Option<String>,
    pub text: String,
    /// The figures that triggered the rule, shown next to the finding.
    pub data: String,
    /// Source id from the verified registry when the suggestion rests on research.
    pub reference: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Findings {
    pub attention: Vec<Finding>,
    pub suggestions: Vec<Finding>,
}

fn finding(
    rule: &str,
    domain: Option<&DomainFacts>,
    text: String,
    data: String,
    reference: Option<&str>,
) -> Finding {
    Finding {
        rule_id: rule.into(),
        domain_id: domain.map(|d| d.domain_id.clone()),
        text,
        data,
        reference: reference.map(String::from),
    }
}

pub fn evaluate(f: &Facts) -> Findings {
    let mut out = Findings::default();

    if f.overdue_reviews > OVERDUE_THRESHOLD {
        out.attention.push(finding(
            "overdue_reviews",
            None,
            "Tienes repasos vencidos acumulados.".into(),
            format!(
                "{} repasos vencidos (umbral {OVERDUE_THRESHOLD}, convención del producto)",
                f.overdue_reviews
            ),
            None,
        ));
        out.suggestions.push(finding(
            "suggest_review_session",
            None,
            "Dedica una sesión corta de repaso a ponerte al día antes de capturar más.".into(),
            format!("{} repasos vencidos", f.overdue_reviews),
            None,
        ));
    }

    if f.planned > 0 && f.completed * 2 < f.planned {
        out.attention.push(finding(
            "plan_completion",
            None,
            "Completaste menos de la mitad de lo planificado; puede que el plan sea demasiado ambicioso.".into(),
            format!("{} completadas de {} planificadas", f.completed, f.planned),
            None,
        ));
        out.suggestions.push(finding(
            "suggest_lighter_plan",
            None,
            "Prueba a planificar menos sesiones o más cortas el mes siguiente.".into(),
            format!("{} de {}", f.completed, f.planned),
            None,
        ));
    }

    for d in &f.domains {
        if d.minutes == 0 && d.previous_minutes.unwrap_or(0) > 0 {
            out.attention.push(finding(
                "domain_inactive",
                Some(d),
                format!(
                    "{} no tuvo actividad este periodo, pero sí en el anterior.",
                    d.domain_name
                ),
                format!("0 min ahora, {} min antes", d.previous_minutes.unwrap_or(0)),
                None,
            ));
        }
        if d.captured >= CAPTURE_WITHOUT_RECALL && d.reviews == 0 {
            out.attention.push(finding(
                "capture_without_recall",
                Some(d),
                format!("En {} capturaste conocimiento pero no lo recuperaste: capturar no es haber aprendido.", d.domain_name),
                format!("{} tarjetas capturadas, 0 repasos", d.captured),
                None,
            ));
            out.suggestions.push(finding(
                "suggest_retrieval",
                Some(d),
                format!(
                    "Haz una sesión de recuperación activa de {} antes de capturar más.",
                    d.domain_name
                ),
                format!("{} tarjetas sin repasar", d.captured),
                Some("ROEDIGER-KARPICKE-2006"),
            ));
        } else if d.reviews > 0 && d.recall_n < DEFAULT_MIN_OBSERVATIONS {
            out.suggestions.push(finding(
                "suggest_more_data",
                Some(d),
                format!(
                    "Faltan respuestas en {} para valorar el recuerdo: sigue repasando.",
                    d.domain_name
                ),
                format!(
                    "{} respuestas de un día para otro; se necesitan al menos {DEFAULT_MIN_OBSERVATIONS} por periodo",
                    d.recall_n
                ),
                None,
            ));
        }
        if d.reviews >= REVIEWS_WITHOUT_APPLICATION && d.applications == 0 {
            out.suggestions.push(finding(
                "suggest_application",
                Some(d),
                format!("Registra alguna aplicación real de lo que repasas en {}: recordar y aplicar son cosas distintas.", d.domain_name),
                format!("{} repasos, 0 aplicaciones", d.reviews),
                None,
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dom(id: &str) -> DomainFacts {
        DomainFacts {
            domain_id: id.into(),
            domain_name: id.into(),
            ..Default::default()
        }
    }

    #[test]
    fn no_findings_for_a_quiet_balanced_month() {
        let f = Facts {
            domains: vec![DomainFacts {
                reviews: 30,
                recall_n: 30,
                applications: 3,
                minutes: 90,
                ..dom("english")
            }],
            ..Default::default()
        };
        assert_eq!(evaluate(&f), Findings::default());
    }

    #[test]
    fn overdue_reviews_cite_the_rule_and_its_data() {
        let r = evaluate(&Facts {
            overdue_reviews: 25,
            ..Default::default()
        });
        assert_eq!(r.attention[0].rule_id, "overdue_reviews");
        assert!(r.attention[0].data.contains("25"));
        // Catching up before adding more is a convention of the app: no study is cited for it.
        assert_eq!(r.suggestions[0].reference, None);
    }

    #[test]
    fn capture_without_recall_is_flagged_per_domain() {
        let f = Facts {
            domains: vec![DomainFacts {
                captured: 12,
                ..dom("history")
            }],
            ..Default::default()
        };
        let r = evaluate(&f);
        assert_eq!(r.attention[0].rule_id, "capture_without_recall");
        assert_eq!(r.attention[0].domain_id.as_deref(), Some("history"));
        assert_eq!(
            r.suggestions[0].reference.as_deref(),
            Some("ROEDIGER-KARPICKE-2006")
        );
    }

    #[test]
    fn few_reviews_suggest_collecting_data_not_a_verdict() {
        let f = Facts {
            domains: vec![DomainFacts {
                reviews: 4,
                recall_n: 4,
                minutes: 10,
                ..dom("english")
            }],
            ..Default::default()
        };
        let r = evaluate(&f);
        assert!(r.attention.is_empty());
        assert_eq!(r.suggestions[0].rule_id, "suggest_more_data");
    }

    #[test]
    fn plan_completion_reports_both_numbers() {
        let r = evaluate(&Facts {
            planned: 10,
            completed: 3,
            ..Default::default()
        });
        assert!(r.attention[0].data.contains("3 completadas de 10"));
    }

    #[test]
    fn inactive_domain_is_flagged_only_if_it_was_active_before() {
        let mut d = dom("humor");
        assert!(evaluate(&Facts {
            domains: vec![d.clone()],
            ..Default::default()
        })
        .attention
        .is_empty());
        d.previous_minutes = Some(60);
        assert_eq!(
            evaluate(&Facts {
                domains: vec![d],
                ..Default::default()
            })
            .attention[0]
                .rule_id,
            "domain_inactive"
        );
    }

    #[test]
    fn reviews_without_applications_suggest_applying() {
        let f = Facts {
            domains: vec![DomainFacts {
                reviews: 25,
                recall_n: 25,
                minutes: 10,
                ..dom("english")
            }],
            ..Default::default()
        };
        assert!(evaluate(&f)
            .suggestions
            .iter()
            .any(|s| s.rule_id == "suggest_application"));
    }
}
