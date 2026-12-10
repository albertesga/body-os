//! What the user did with each recommendation and whether it is shown again.
//!
//! | Last decision | Shown again when |
//! |---|---|
//! | none | the rule fires |
//! | accepted | the data behind it change (`evidence_key`) |
//! | ignored | the data change or `ignore_days` have passed (product criterion) |
//! | dismissed | the user restores it |
//!
//! Decisions are append-only. Usefulness per rule is plain counts; the acceptance
//! rate is only given with at least `MIN_DECISIONS_FOR_RATE` decisions.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{ConfidenceLevel, RuleId, RuleRecommendation};
use crate::civil_date::CivilDate;
use crate::ValidationError;

pub const MIN_DECISIONS_FOR_RATE: u32 = 5;
pub const MAX_KEY_LEN: usize = 160;
pub const MAX_EVIDENCE_KEY_LEN: usize = 2000;
/// Product limit of stored decisions; beyond it new ones are refused, never deleted.
pub const MAX_DECISIONS: u32 = 20_000;
/// Largest stored snapshot (JSON bytes); the table checks the same limit.
pub const MAX_SNAPSHOT_BYTES: usize = 65_536;

vocabulary!(
    Decision {
        Accepted => "accepted",
        Ignored => "ignored",
        Dismissed => "dismissed",
        Restored => "restored",
    }
);

vocabulary!(
    DismissReason {
        NotApplicable => "not-applicable",
        Incorrect => "incorrect",
        AlreadyKnown => "already-known",
        Other => "other",
    }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DecisionInput {
    pub key: String,
    pub evidence_key: String,
    pub decision: Decision,
    pub reason: Option<DismissReason>,
    /// 1 (very low) – 5 (very high); only for recovery recommendations.
    pub fatigue: Option<u32>,
}

impl DecisionInput {
    pub fn validate(self) -> Result<Self, ValidationError> {
        if self.key.is_empty() || self.key.len() > MAX_KEY_LEN {
            return Err(ValidationError::new("key", "Recomendación no válida."));
        }
        if self.evidence_key.len() > MAX_EVIDENCE_KEY_LEN {
            return Err(ValidationError::new(
                "evidence_key",
                "Recomendación no válida.",
            ));
        }
        if self.reason.is_some() && self.decision != Decision::Dismissed {
            return Err(ValidationError::new(
                "reason",
                "El motivo solo se indica al descartar.",
            ));
        }
        if let Some(f) = self.fatigue {
            if !(1..=5).contains(&f) {
                return Err(ValidationError::new("fatigue", "La fatiga va de 1 a 5."));
            }
            let recovery = self
                .key
                .starts_with(&format!("{}:", RuleId::RecoveryDecline.as_id()));
            if !recovery || matches!(self.decision, Decision::Restored) {
                return Err(ValidationError::new(
                    "fatigue",
                    "La fatiga solo se pregunta en recomendaciones de recuperación.",
                ));
            }
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DecisionRecord {
    pub id: u32,
    pub key: String,
    pub rule_id: RuleId,
    pub rule_version: u32,
    pub evidence_key: String,
    pub decision: Decision,
    pub reason: Option<DismissReason>,
    pub fatigue: Option<u32>,
    pub confidence: ConfidenceLevel,
    /// UTC instant.
    pub decided_at: String,
    /// The recommendation as it was when decided.
    pub snapshot: RuleRecommendation,
}

/// Whether a recommendation computed now is shown, given the last decision on its
/// key. `decided_on`: local date of that decision.
pub fn is_visible(
    rec: &RuleRecommendation,
    last: Option<(&DecisionRecord, CivilDate)>,
    today: CivilDate,
    ignore_days: u32,
) -> bool {
    let Some((d, decided_on)) = last else {
        return true;
    };
    let changed = d.evidence_key != rec.evidence_key;
    match d.decision {
        Decision::Restored => true,
        Decision::Dismissed => false,
        Decision::Accepted => changed,
        Decision::Ignored => changed || decided_on.days_until(today) >= i64::from(ignore_days),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RuleUsefulness {
    pub rule_id: RuleId,
    pub accepted: u32,
    pub ignored: u32,
    pub dismissed: u32,
    pub reasons: Vec<(DismissReason, u32)>,
    /// Whole percent of accepted over accepted + ignored + dismissed, with ≥5.
    pub acceptance_pct: Option<u32>,
}

/// Counts per rule over every stored decision (restorations are not counted).
pub fn usefulness(decisions: &[DecisionRecord]) -> Vec<RuleUsefulness> {
    let rows: Vec<_> = decisions
        .iter()
        .map(|d| (d.rule_id, d.decision, d.reason))
        .collect();
    usefulness_from(&rows)
}

/// Same, from (rule, decision, reason) rows.
pub fn usefulness_from(rows: &[(RuleId, Decision, Option<DismissReason>)]) -> Vec<RuleUsefulness> {
    RuleId::ALL
        .iter()
        .map(|rule| {
            let mine: Vec<_> = rows.iter().filter(|d| d.0 == *rule).collect();
            let count = |k: Decision| mine.iter().filter(|d| d.1 == k).count() as u32;
            let (a, i, x) = (
                count(Decision::Accepted),
                count(Decision::Ignored),
                count(Decision::Dismissed),
            );
            let mut reasons: BTreeMap<DismissReason, u32> = BTreeMap::new();
            for r in mine.iter().filter_map(|d| d.2) {
                *reasons.entry(r).or_default() += 1;
            }
            let total = a + i + x;
            RuleUsefulness {
                rule_id: *rule,
                accepted: a,
                ignored: i,
                dismissed: x,
                reasons: reasons.into_iter().collect(),
                acceptance_pct: (total >= MIN_DECISIONS_FOR_RATE)
                    .then(|| (f64::from(a) / f64::from(total) * 100.0).round() as u32),
            }
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::assessment::Side;
    use crate::recommend::confidence::confidence;
    use crate::recommend::{
        Evidence, RecoveryEvidence, RuleRef, Subject, SubjectKind, RULE_VERSION,
    };

    pub(crate) fn rec(key: &str, ek: &str) -> RuleRecommendation {
        RuleRecommendation {
            key: key.into(),
            rule: RuleRef {
                id: RuleId::RecoveryDecline,
                version: RULE_VERSION,
                params: vec![],
            },
            subject: Subject {
                kind: SubjectKind::Global,
                ref_id: "recovery".into(),
                side: Side::None,
                name: String::new(),
            },
            evidence: Evidence::RecoveryDecline(RecoveryEvidence {
                window_days: 28,
                series: vec![],
                sessions: vec![],
            }),
            options: vec![],
            confidence: confidence(2, 2, &[]),
            question: None,
            evidence_key: ek.into(),
        }
    }

    pub(crate) fn record(d: Decision, ek: &str, rule: RuleId) -> DecisionRecord {
        DecisionRecord {
            id: 1,
            key: "recovery-decline:recovery".into(),
            rule_id: rule,
            rule_version: 1,
            evidence_key: ek.into(),
            decision: d,
            reason: (d == Decision::Dismissed).then_some(DismissReason::AlreadyKnown),
            fatigue: None,
            confidence: ConfidenceLevel::Moderate,
            decided_at: "2026-12-01T10:00:00Z".into(),
            snapshot: rec("recovery-decline:recovery", ek),
        }
    }

    fn day(s: &str) -> CivilDate {
        CivilDate::parse(s).unwrap()
    }

    #[test]
    fn visibility_after_each_decision() {
        let r = rec("recovery-decline:recovery", "a");
        let t = day("2026-12-10");
        let on = day("2026-12-01");
        assert!(is_visible(&r, None, t, 14));
        let acc = record(Decision::Accepted, "a", RuleId::RecoveryDecline);
        assert!(!is_visible(&r, Some((&acc, on)), t, 14));
        assert!(is_visible(&rec("k", "b"), Some((&acc, on)), t, 14));
        let ign = record(Decision::Ignored, "a", RuleId::RecoveryDecline);
        assert!(!is_visible(&r, Some((&ign, on)), t, 14));
        assert!(is_visible(&r, Some((&ign, on)), day("2026-12-15"), 14));
        assert!(is_visible(&rec("k", "b"), Some((&ign, on)), t, 14));
        let dis = record(Decision::Dismissed, "a", RuleId::RecoveryDecline);
        assert!(!is_visible(
            &rec("k", "b"),
            Some((&dis, on)),
            day("2027-06-01"),
            14
        ));
        let res = record(Decision::Restored, "a", RuleId::RecoveryDecline);
        assert!(is_visible(&r, Some((&res, on)), t, 14));
    }

    #[test]
    fn usefulness_rate_needs_five_decisions() {
        let mut v = vec![
            record(Decision::Accepted, "a", RuleId::PowerDecline),
            record(Decision::Dismissed, "a", RuleId::PowerDecline),
            record(Decision::Ignored, "a", RuleId::PowerDecline),
        ];
        let u = usefulness(&v);
        let p = u
            .iter()
            .find(|u| u.rule_id == RuleId::PowerDecline)
            .unwrap();
        assert_eq!((p.accepted, p.ignored, p.dismissed), (1, 1, 1));
        assert_eq!(p.acceptance_pct, None);
        assert_eq!(p.reasons, vec![(DismissReason::AlreadyKnown, 1)]);
        v.push(record(Decision::Accepted, "b", RuleId::PowerDecline));
        v.push(record(Decision::Accepted, "c", RuleId::PowerDecline));
        v.push(record(Decision::Restored, "c", RuleId::PowerDecline));
        let u = usefulness(&v);
        let p = u
            .iter()
            .find(|u| u.rule_id == RuleId::PowerDecline)
            .unwrap();
        assert_eq!(p.acceptance_pct, Some(60));
        assert_eq!(u.len(), 6);
    }

    #[test]
    fn decision_input_rules() {
        let ok = DecisionInput {
            key: "recovery-decline:recovery".into(),
            evidence_key: "x".into(),
            decision: Decision::Accepted,
            reason: None,
            fatigue: Some(4),
        };
        assert!(ok.clone().validate().is_ok());
        let bad = DecisionInput {
            fatigue: Some(6),
            ..ok.clone()
        };
        assert_eq!(bad.validate().unwrap_err().field, "fatigue");
        let not_recovery = DecisionInput {
            key: "side-difference:grip-strength".into(),
            ..ok.clone()
        };
        assert_eq!(not_recovery.validate().unwrap_err().field, "fatigue");
        let reason = DecisionInput {
            reason: Some(DismissReason::Other),
            fatigue: None,
            ..ok
        };
        assert_eq!(reason.validate().unwrap_err().field, "reason");
    }
}
