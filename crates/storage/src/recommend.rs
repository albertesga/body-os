//! Recommendation thresholds, weekly volume targets per muscle group, the
//! append-only decision log, and the per-session summary the recovery rule shows.

use std::collections::BTreeMap;

use body_os_domain::recommend::feedback::{
    Decision, DismissReason, MAX_DECISIONS, MAX_SNAPSHOT_BYTES,
};
use body_os_domain::recommend::{
    ConfidenceLevel, DecisionRecord, RecommendationSettings, RuleId, RuleRecommendation,
};
use rusqlite::params;

use crate::{Db, Result, StorageError};

/// Outcome of appending a decision to the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecisionInsert {
    Inserted(u32),
    /// The log already holds `MAX_DECISIONS` rows.
    Full,
    /// The snapshot is over `MAX_SNAPSHOT_BYTES`.
    TooLarge,
}

/// One closed session with what the recovery rule shows of it.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionSummaryRow {
    pub session_id: u32,
    pub started_at: String,
    pub cancelled: bool,
    pub working_sets: u32,
    pub rir_sum: u32,
    pub rir_n: u32,
    pub rir_target_sum: u32,
    pub rir_target_n: u32,
    pub rest_sum: u32,
    pub rest_n: u32,
    pub pain: bool,
}

fn corrupt(what: &str) -> StorageError {
    StorageError::Corrupt(what.to_string())
}

fn decision_row(r: &rusqlite::Row) -> rusqlite::Result<RawDecision> {
    Ok(RawDecision {
        id: r.get(0)?,
        key: r.get(1)?,
        rule_id: r.get(2)?,
        rule_version: r.get(3)?,
        evidence_key: r.get(4)?,
        decision: r.get(5)?,
        reason: r.get(6)?,
        fatigue: r.get(7)?,
        confidence: r.get(8)?,
        snapshot: r.get(9)?,
        decided_at: r.get(10)?,
    })
}

struct RawDecision {
    id: u32,
    key: String,
    rule_id: String,
    rule_version: u32,
    evidence_key: String,
    decision: String,
    reason: Option<String>,
    fatigue: Option<u32>,
    confidence: String,
    snapshot: String,
    decided_at: String,
}

impl RawDecision {
    fn into_record(self) -> Result<DecisionRecord> {
        Ok(DecisionRecord {
            id: self.id,
            key: self.key,
            rule_id: RuleId::from_id(&self.rule_id).ok_or_else(|| corrupt("regla"))?,
            rule_version: self.rule_version,
            evidence_key: self.evidence_key,
            decision: Decision::from_id(&self.decision).ok_or_else(|| corrupt("decisión"))?,
            reason: match self.reason {
                Some(r) => Some(DismissReason::from_id(&r).ok_or_else(|| corrupt("motivo"))?),
                None => None,
            },
            fatigue: self.fatigue,
            confidence: ConfidenceLevel::from_id(&self.confidence)
                .ok_or_else(|| corrupt("confianza"))?,
            decided_at: self.decided_at,
            snapshot: serde_json::from_str::<RuleRecommendation>(&self.snapshot)
                .map_err(|_| corrupt("instantánea de recomendación"))?,
        })
    }
}

const DECISION_COLS: &str = "id, rec_key, rule_id, rule_version, evidence_key, decision, reason, \
                             fatigue, confidence, snapshot, decided_at";

impl Db {
    pub fn recommendation_settings(&self) -> Result<RecommendationSettings> {
        Ok(self.conn().query_row(
            "SELECT stagnation_weeks, stagnation_min_sessions, volume_weeks, recovery_declines,
                    recovery_min_series, recovery_window_days, asymmetry_pct, goal_stall_weeks,
                    power_declines, power_window_days, ignore_days
             FROM recommendation_settings WHERE id = 1",
            [],
            |r| {
                Ok(RecommendationSettings {
                    stagnation_weeks: r.get(0)?,
                    stagnation_min_sessions: r.get(1)?,
                    volume_weeks: r.get(2)?,
                    recovery_declines: r.get(3)?,
                    recovery_min_series: r.get(4)?,
                    recovery_window_days: r.get(5)?,
                    asymmetry_pct: r.get(6)?,
                    goal_stall_weeks: r.get(7)?,
                    power_declines: r.get(8)?,
                    power_window_days: r.get(9)?,
                    ignore_days: r.get(10)?,
                })
            },
        )?)
    }

    /// `s` must be validated (`RecommendationSettings::validate`).
    pub fn save_recommendation_settings(&self, s: &RecommendationSettings) -> Result<()> {
        self.conn().execute(
            "UPDATE recommendation_settings SET stagnation_weeks = ?1, stagnation_min_sessions = ?2,
                 volume_weeks = ?3, recovery_declines = ?4, recovery_min_series = ?5,
                 recovery_window_days = ?6, asymmetry_pct = ?7, goal_stall_weeks = ?8,
                 power_declines = ?9, power_window_days = ?10, ignore_days = ?11
             WHERE id = 1",
            params![
                s.stagnation_weeks,
                s.stagnation_min_sessions,
                s.volume_weeks,
                s.recovery_declines,
                s.recovery_min_series,
                s.recovery_window_days,
                s.asymmetry_pct,
                s.goal_stall_weeks,
                s.power_declines,
                s.power_window_days,
                s.ignore_days
            ],
        )?;
        Ok(())
    }

    pub fn volume_targets(&self) -> Result<BTreeMap<String, u32>> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare("SELECT group_id, weekly_direct_sets FROM volume_target ORDER BY group_id")?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<BTreeMap<String, u32>>>()?;
        Ok(rows)
    }

    /// Replaces every target in one transaction (validated groups and values).
    pub fn replace_volume_targets(&self, targets: &[(String, u32)], now: &str) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM volume_target", [])?;
        for (g, n) in targets {
            tx.execute(
                "INSERT INTO volume_target (group_id, weekly_direct_sets, updated_at) VALUES (?1, ?2, ?3)",
                params![g, n, now],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn count_recommendation_decisions(&self) -> Result<u32> {
        let n: i64 =
            self.conn()
                .query_row("SELECT count(*) FROM recommendation_decision", [], |r| {
                    r.get(0)
                })?;
        Ok(n as u32)
    }

    /// Appends one decision with the recommendation's snapshot. Returns its id.
    /// Appends a decision unless the log already holds `MAX_DECISIONS` rows or the
    /// snapshot is over `MAX_SNAPSHOT_BYTES`; the count and the insert are one statement.
    pub fn insert_recommendation_decision(
        &self,
        rec: &RuleRecommendation,
        decision: Decision,
        reason: Option<DismissReason>,
        fatigue: Option<u32>,
        now: &str,
    ) -> Result<DecisionInsert> {
        let snapshot = serde_json::to_string(rec).map_err(|_| corrupt("instantánea"))?;
        if snapshot.len() > MAX_SNAPSHOT_BYTES {
            return Ok(DecisionInsert::TooLarge);
        }
        let conn = self.conn();
        let n = conn.execute(
            "INSERT INTO recommendation_decision (rec_key, rule_id, rule_version, evidence_key,
                 decision, reason, fatigue, confidence, snapshot, decided_at)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10
             WHERE (SELECT count(*) FROM recommendation_decision) < ?11",
            params![
                rec.key,
                rec.rule.id.as_id(),
                rec.rule.version,
                rec.evidence_key,
                decision.as_id(),
                reason.map(|r| r.as_id()),
                fatigue,
                rec.confidence.level.as_id(),
                snapshot,
                now,
                MAX_DECISIONS
            ],
        )?;
        if n == 0 {
            return Ok(DecisionInsert::Full);
        }
        let id = u32::try_from(conn.last_insert_rowid()).map_err(|_| corrupt("id de decisión"))?;
        Ok(DecisionInsert::Inserted(id))
    }

    /// Latest decision of each key.
    pub fn latest_recommendation_decisions(&self) -> Result<BTreeMap<String, DecisionRecord>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {DECISION_COLS} FROM recommendation_decision d
             WHERE id = (SELECT max(id) FROM recommendation_decision x WHERE x.rec_key = d.rec_key)"
        ))?;
        let raws = stmt
            .query_map([], decision_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        raws.into_iter()
            .map(|r| r.into_record().map(|d| (d.key.clone(), d)))
            .collect()
    }

    /// Decisions, most recent first.
    pub fn recommendation_decisions(&self, limit: u32, offset: u32) -> Result<Vec<DecisionRecord>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {DECISION_COLS} FROM recommendation_decision ORDER BY id DESC LIMIT ?1 OFFSET ?2"
        ))?;
        let raws = stmt
            .query_map(params![limit, offset], decision_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        raws.into_iter().map(RawDecision::into_record).collect()
    }

    /// Every decision with only what usefulness needs (rule, decision, reason).
    pub fn recommendation_decision_counts(
        &self,
    ) -> Result<Vec<(RuleId, Decision, Option<DismissReason>)>> {
        let conn = self.conn();
        let mut stmt =
            conn.prepare("SELECT rule_id, decision, reason FROM recommendation_decision")?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(rule, d, reason)| {
                Ok((
                    RuleId::from_id(&rule).ok_or_else(|| corrupt("regla"))?,
                    Decision::from_id(&d).ok_or_else(|| corrupt("decisión"))?,
                    match reason {
                        Some(r) => {
                            Some(DismissReason::from_id(&r).ok_or_else(|| corrupt("motivo"))?)
                        }
                        None => None,
                    },
                ))
            })
            .collect()
    }

    /// Closed sessions started at or after `from` (UTC), oldest first.
    pub fn session_summaries(&self, from: &str) -> Result<Vec<SessionSummaryRow>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT w.id, w.started_at, w.status,
                    count(st.id),
                    coalesce(sum(st.rir), 0), count(st.rir),
                    coalesce(sum(CASE WHEN st.id IS NOT NULL THEN e.rir_target END), 0),
                    count(CASE WHEN st.id IS NOT NULL THEN e.rir_target END),
                    coalesce(sum(st.rest_s), 0), count(st.rest_s),
                    coalesce(max(st.pain > 0), 0)
             FROM workout_session w
             LEFT JOIN workout_exercise e ON e.session_id = w.id
             LEFT JOIN workout_set st ON st.workout_exercise_id = e.id
                  AND st.completed_at IS NOT NULL AND st.is_warmup = 0
             WHERE w.status <> 'in-progress' AND w.started_at >= ?1
             GROUP BY w.id
             ORDER BY w.started_at, w.id",
        )?;
        let rows = stmt
            .query_map([from], |r| {
                Ok(SessionSummaryRow {
                    session_id: r.get(0)?,
                    started_at: r.get(1)?,
                    cancelled: r.get::<_, String>(2)? == "cancelled",
                    working_sets: r.get(3)?,
                    rir_sum: r.get(4)?,
                    rir_n: r.get(5)?,
                    rir_target_sum: r.get(6)?,
                    rir_target_n: r.get(7)?,
                    rest_sum: r.get(8)?,
                    rest_n: r.get(9)?,
                    pain: r.get::<_, i64>(10)? != 0,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use body_os_domain::assessment::Side;
    use body_os_domain::recommend::confidence::confidence;
    use body_os_domain::recommend::{
        Evidence, RecoveryEvidence, RuleRef, Subject, SubjectKind, RULE_VERSION,
    };

    fn rec(ek: &str) -> RuleRecommendation {
        RuleRecommendation {
            key: "recovery-decline:recovery".into(),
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

    #[test]
    fn settings_round_trip_and_schema_checks() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(
            db.recommendation_settings().unwrap(),
            RecommendationSettings::default()
        );
        let s = RecommendationSettings {
            asymmetry_pct: 15,
            ..Default::default()
        };
        db.save_recommendation_settings(&s).unwrap();
        assert_eq!(db.recommendation_settings().unwrap().asymmetry_pct, 15);
        assert!(db
            .execute_raw("UPDATE recommendation_settings SET stagnation_weeks = 1")
            .is_err());
    }

    #[test]
    fn volume_targets_are_replaced_together() {
        let db = Db::open_in_memory().unwrap();
        db.replace_volume_targets(&[("back".into(), 10), ("chest".into(), 8)], "t")
            .unwrap();
        db.replace_volume_targets(&[("back".into(), 12)], "t")
            .unwrap();
        let t = db.volume_targets().unwrap();
        assert_eq!(t.len(), 1);
        assert_eq!(t["back"], 12);
        assert!(db
            .execute_raw("INSERT INTO volume_target VALUES ('legs', 41, 't')")
            .is_err());
    }

    #[test]
    fn decisions_are_append_only_with_latest_per_key() {
        let db = Db::open_in_memory().unwrap();
        db.insert_recommendation_decision(
            &rec("a"),
            Decision::Ignored,
            None,
            Some(4),
            "2026-12-01T10:00:00Z",
        )
        .unwrap();
        assert!(matches!(
            db.insert_recommendation_decision(
                &rec("a"),
                Decision::Accepted,
                None,
                None,
                "2026-12-01T11:00:00Z"
            ),
            Ok(DecisionInsert::Inserted(_))
        ));
        db.insert_recommendation_decision(
            &rec("a"),
            Decision::Dismissed,
            Some(DismissReason::AlreadyKnown),
            None,
            "2026-12-02T10:00:00Z",
        )
        .unwrap();
        let latest = db.latest_recommendation_decisions().unwrap();
        let d = &latest["recovery-decline:recovery"];
        assert_eq!(d.decision, Decision::Dismissed);
        assert_eq!(d.snapshot, rec("a"));
        let all = db.recommendation_decisions(50, 0).unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[2].fatigue, Some(4));
        assert_eq!(db.count_recommendation_decisions().unwrap(), 3);
        assert_eq!(db.recommendation_decision_counts().unwrap().len(), 3);
        assert!(db
            .execute_raw("UPDATE recommendation_decision SET decision = 'accepted'")
            .is_err());
        assert!(db
            .execute_raw("DELETE FROM recommendation_decision")
            .is_err());
        // A reason only goes with a dismissal.
        assert!(db
            .execute_raw("INSERT INTO recommendation_decision (rec_key, rule_id, rule_version, evidence_key, decision, reason, confidence, snapshot, decided_at) VALUES ('k', 'goal-stalled', 1, '', 'accepted', 'other', 'low', '{}', 't')")
            .is_err());
    }

    #[test]
    fn session_summaries_of_an_empty_database() {
        let db = Db::open_in_memory().unwrap();
        assert!(db
            .session_summaries("2026-01-01T00:00:00Z")
            .unwrap()
            .is_empty());
    }
}
