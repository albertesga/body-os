//! Evidence-based knowledge statuses. Each status stands for a kind of evidence; moving up requires
//! that evidence to be recorded. The principle (active retrieval spread over time) follows
//! [ROEDIGER-KARPICKE-2006], [CEPEDA-2006] and [DUNLOSKY-2013]; the numeric thresholds below are
//! product conventions, not values taken from those sources.
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::historical_date::iso_day_number;
use super::knowledge::KnowledgeStatus;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum RetrievalOutcome {
    Success,
    Partial,
    Fail,
}

/// Product conventions (configurable): see the module docs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusRules {
    pub consolidating_days: usize,
    pub consolidated_days: usize,
    pub consolidated_span_days: i64,
    pub consolidated_needs_application: bool,
}

impl Default for StatusRules {
    fn default() -> Self {
        Self {
            consolidating_days: 2,
            consolidated_days: 3,
            consolidated_span_days: 21,
            consolidated_needs_application: true,
        }
    }
}

/// A retrieval attempt (corrected records already excluded).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Retrieval {
    pub occurred_at: String,
    pub outcome: RetrievalOutcome,
}

/// Consolidation policy of a card type (Phase 8): which knowledge states need successful reviews.
/// Product convention, configurable; not a scientific threshold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatePolicy {
    /// (state key, Spanish label)
    pub required: Vec<(String, String)>,
    /// A success after at least this many days since the previous review counts as "long interval".
    pub long_interval_days: i64,
    pub needs_application: bool,
}

/// Successful reviews of one knowledge state (valid history only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateEvidence {
    pub state: String,
    pub successes: usize,
    pub long_successes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatePolicyFacts {
    pub policy: StatePolicy,
    pub evidence: Vec<StateEvidence>,
}

impl StatePolicyFacts {
    fn of(&self, state: &str) -> Option<&StateEvidence> {
        self.evidence.iter().find(|e| e.state == state)
    }

    pub fn total_long_successes(&self) -> usize {
        self.evidence.iter().map(|e| e.long_successes).sum()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EvidenceFacts {
    pub has_own_explanation: bool,
    pub practices: usize,
    pub retrievals: Vec<Retrieval>,
    pub applications: usize,
    /// Review evidence per knowledge state, when the card type has a policy.
    pub state_policy: Option<StatePolicyFacts>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct StatusOption {
    pub status: KnowledgeStatus,
    pub label: &'static str,
    pub allowed: bool,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceSummary {
    pub has_own_explanation: bool,
    pub practices: usize,
    pub successful_retrievals: usize,
    pub successful_retrieval_days: usize,
    pub retrieval_span_days: i64,
    pub last_retrieval_success: Option<bool>,
    pub applications: usize,
}

impl EvidenceFacts {
    fn success_days(&self) -> BTreeSet<i64> {
        self.retrievals
            .iter()
            .filter(|r| r.outcome == RetrievalOutcome::Success)
            .filter_map(|r| iso_day_number(&r.occurred_at))
            .collect()
    }

    fn last_retrieval(&self) -> Option<&Retrieval> {
        self.retrievals
            .iter()
            .max_by(|a, b| a.occurred_at.cmp(&b.occurred_at))
    }

    pub fn summary(&self) -> EvidenceSummary {
        let days = self.success_days();
        let span = match (days.first(), days.last()) {
            (Some(a), Some(b)) => b - a,
            _ => 0,
        };
        EvidenceSummary {
            has_own_explanation: self.has_own_explanation,
            practices: self.practices,
            successful_retrievals: self
                .retrievals
                .iter()
                .filter(|r| r.outcome == RetrievalOutcome::Success)
                .count(),
            successful_retrieval_days: days.len(),
            retrieval_span_days: span,
            last_retrieval_success: self
                .last_retrieval()
                .map(|r| r.outcome == RetrievalOutcome::Success),
            applications: self.applications,
        }
    }
}

/// What is missing to reach `status` (empty = allowed by the evidence).
pub fn missing_for(status: KnowledgeStatus, f: &EvidenceFacts, rules: &StatusRules) -> Vec<String> {
    let s = f.summary();
    let mut out = vec![];
    match status {
        KnowledgeStatus::Captured | KnowledgeStatus::NeedsOrganization => {}
        KnowledgeStatus::Understanding => {
            if !s.has_own_explanation {
                out.push("Escribe la explicación con tus palabras".into());
            }
        }
        KnowledgeStatus::Practiced => {
            if s.practices == 0 {
                out.push("Registra al menos una práctica".into());
            }
        }
        KnowledgeStatus::Retrieved => {
            if s.successful_retrievals == 0 {
                out.push("Registra al menos una recuperación de memoria acertada".into());
            }
        }
        KnowledgeStatus::Applied => {
            if s.applications == 0 {
                out.push("Registra al menos una aplicación".into());
            }
        }
        KnowledgeStatus::Consolidating => {
            if s.successful_retrieval_days < rules.consolidating_days {
                out.push(format!(
                    "Recuperaciones acertadas en {} días distintos (tienes {})",
                    rules.consolidating_days, s.successful_retrieval_days
                ));
            }
            if let Some(sp) = &f.state_policy {
                for (key, label) in &sp.policy.required {
                    if sp.of(key).is_none_or(|e| e.successes == 0) {
                        out.push(format!("Un repaso acertado de «{label}»"));
                    }
                }
            }
        }
        KnowledgeStatus::Consolidated => {
            if s.successful_retrieval_days < rules.consolidated_days {
                out.push(format!(
                    "Recuperaciones acertadas en {} días distintos (tienes {})",
                    rules.consolidated_days, s.successful_retrieval_days
                ));
            }
            if s.retrieval_span_days < rules.consolidated_span_days {
                out.push(format!(
                    "Que esas recuperaciones abarquen al menos {} días (abarcan {})",
                    rules.consolidated_span_days, s.retrieval_span_days
                ));
            }
            if s.last_retrieval_success != Some(true) {
                out.push("Que la última recuperación sea acertada".into());
            }
            let needs_application = f
                .state_policy
                .as_ref()
                .map_or(rules.consolidated_needs_application, |sp| {
                    sp.policy.needs_application
                });
            if needs_application && s.applications == 0 {
                out.push("Registra al menos una aplicación".into());
            }
            if let Some(sp) = &f.state_policy {
                for (key, label) in &sp.policy.required {
                    if sp.of(key).is_none_or(|e| e.long_successes == 0) {
                        out.push(format!(
                            "Un acierto de «{label}» tras al menos {} días sin repasar",
                            sp.policy.long_interval_days
                        ));
                    }
                }
            }
        }
    }
    out
}

pub fn options(f: &EvidenceFacts, rules: &StatusRules) -> Vec<StatusOption> {
    KnowledgeStatus::ALL
        .into_iter()
        .map(|status| {
            let missing = missing_for(status, f, rules);
            StatusOption {
                status,
                label: status.label(),
                allowed: missing.is_empty(),
                missing,
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionError {
    MissingEvidence(Vec<String>),
    ReasonRequired,
    SameStatus,
}

/// Moving up needs evidence; moving down is always allowed with a reason.
pub fn check_transition(
    from: KnowledgeStatus,
    to: KnowledgeStatus,
    reason: &str,
    f: &EvidenceFacts,
    rules: &StatusRules,
) -> Result<(), TransitionError> {
    if from == to {
        return Err(TransitionError::SameStatus);
    }
    if to < from {
        return if reason.trim().is_empty() {
            Err(TransitionError::ReasonRequired)
        } else {
            Ok(())
        };
    }
    let missing = missing_for(to, f, rules);
    if missing.is_empty() {
        Ok(())
    } else {
        Err(TransitionError::MissingEvidence(missing))
    }
}

/// Highest status the evidence supports. The caller leaves out the retrievals that had the answer
/// in view, so without any success left the card is not above "practised".
pub fn highest_supported(f: &EvidenceFacts, rules: &StatusRules) -> KnowledgeStatus {
    let recalled = f.summary().successful_retrievals > 0;
    KnowledgeStatus::ALL
        .into_iter()
        .filter(|s| {
            // "Needs organizing" is the user's own mark, not something evidence proves.
            *s != KnowledgeStatus::NeedsOrganization
                && (recalled || *s < KnowledgeStatus::Retrieved)
                && missing_for(*s, f, rules).is_empty()
        })
        .max()
        .unwrap_or(KnowledgeStatus::Captured)
}

/// Product convention: a failed retrieval on a consolidated card sends it back to "consolidating".
pub fn regression_after_retrieval(
    current: KnowledgeStatus,
    outcome: RetrievalOutcome,
) -> Option<KnowledgeStatus> {
    (current == KnowledgeStatus::Consolidated && outcome == RetrievalOutcome::Fail)
        .then_some(KnowledgeStatus::Consolidating)
}

#[cfg(test)]
mod tests {
    use super::*;
    use KnowledgeStatus as S;

    fn r(day: &str, outcome: RetrievalOutcome) -> Retrieval {
        Retrieval {
            occurred_at: format!("{day}T10:00:00Z"),
            outcome,
        }
    }

    fn rules() -> StatusRules {
        StatusRules::default()
    }

    #[test]
    fn consolidated_without_evidence_lists_what_is_missing() {
        let f = EvidenceFacts {
            retrievals: vec![r("2026-01-01", RetrievalOutcome::Success)],
            ..Default::default()
        };
        match check_transition(S::Retrieved, S::Consolidated, "", &f, &rules()) {
            Err(TransitionError::MissingEvidence(m)) => {
                assert_eq!(m.len(), 3, "{m:?}"); // days, span, application
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn consolidated_with_spaced_successes_and_application() {
        let f = EvidenceFacts {
            retrievals: vec![
                r("2026-01-01", RetrievalOutcome::Success),
                r("2026-01-08", RetrievalOutcome::Success),
                r("2026-01-25", RetrievalOutcome::Success),
            ],
            applications: 1,
            ..Default::default()
        };
        assert_eq!(
            check_transition(S::Applied, S::Consolidated, "", &f, &rules()),
            Ok(())
        );
    }

    #[test]
    fn last_retrieval_must_succeed_and_same_day_counts_once() {
        let f = EvidenceFacts {
            retrievals: vec![
                r("2026-01-01", RetrievalOutcome::Success),
                r("2026-01-01", RetrievalOutcome::Success),
                r("2026-01-25", RetrievalOutcome::Success),
                r("2026-01-26", RetrievalOutcome::Fail),
            ],
            applications: 1,
            ..Default::default()
        };
        let m = missing_for(S::Consolidated, &f, &rules());
        assert_eq!(m.len(), 2, "{m:?}"); // only 2 distinct days; last failed
        assert!(missing_for(S::Consolidating, &f, &rules()).is_empty());
    }

    #[test]
    fn understanding_needs_own_explanation() {
        let f = EvidenceFacts::default();
        assert!(matches!(
            check_transition(S::Captured, S::Understanding, "", &f, &rules()),
            Err(TransitionError::MissingEvidence(_))
        ));
        let f = EvidenceFacts {
            has_own_explanation: true,
            ..Default::default()
        };
        assert_eq!(
            check_transition(S::Captured, S::Understanding, "", &f, &rules()),
            Ok(())
        );
    }

    #[test]
    fn each_status_maps_to_its_evidence() {
        let empty = EvidenceFacts::default();
        let opts = options(&empty, &rules());
        let allowed: Vec<_> = opts
            .iter()
            .filter(|o| o.allowed)
            .map(|o| o.status)
            .collect();
        assert_eq!(allowed, vec![S::Captured, S::NeedsOrganization]);
        let f = EvidenceFacts {
            practices: 1,
            applications: 1,
            retrievals: vec![r("2026-01-01", RetrievalOutcome::Partial)],
            ..Default::default()
        };
        assert!(missing_for(S::Practiced, &f, &rules()).is_empty());
        assert!(missing_for(S::Applied, &f, &rules()).is_empty());
        assert!(!missing_for(S::Retrieved, &f, &rules()).is_empty()); // partial is not success
    }

    #[test]
    fn highest_supported_needs_a_success_from_memory() {
        let practised = EvidenceFacts {
            practices: 1,
            applications: 1,
            ..Default::default()
        };
        assert_eq!(highest_supported(&practised, &rules()), S::Practiced);
        let recalled = EvidenceFacts {
            retrievals: vec![r("2026-01-01", RetrievalOutcome::Success)],
            applications: 0,
            ..practised
        };
        assert_eq!(highest_supported(&recalled, &rules()), S::Retrieved);
        assert_eq!(
            highest_supported(&EvidenceFacts::default(), &rules()),
            S::Captured
        );
    }

    #[test]
    fn moving_down_needs_a_reason_only() {
        let f = EvidenceFacts::default();
        assert_eq!(
            check_transition(S::Consolidated, S::Practiced, " ", &f, &rules()),
            Err(TransitionError::ReasonRequired)
        );
        assert_eq!(
            check_transition(S::Consolidated, S::Practiced, "Lo olvidé", &f, &rules()),
            Ok(())
        );
        assert_eq!(
            check_transition(S::Practiced, S::Practiced, "x", &f, &rules()),
            Err(TransitionError::SameStatus)
        );
    }

    #[test]
    fn failed_retrieval_regresses_consolidated_only() {
        assert_eq!(
            regression_after_retrieval(S::Consolidated, RetrievalOutcome::Fail),
            Some(S::Consolidating)
        );
        assert_eq!(
            regression_after_retrieval(S::Consolidated, RetrievalOutcome::Partial),
            None
        );
        assert_eq!(
            regression_after_retrieval(S::Applied, RetrievalOutcome::Fail),
            None
        );
    }
}
