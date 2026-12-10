-- 0009_recommendations: thresholds of the recommendation rules, optional weekly
-- direct-set targets per muscle group, and the append-only log of what the user did
-- with each recommendation (with a JSON snapshot of it). Additive: only new tables.
-- Nothing here touches plan, calendar, sessions, goals or assessments. Reversible by
-- dropping these tables and triggers and setting user_version back to 8.

CREATE TABLE recommendation_settings (
    id                      INTEGER PRIMARY KEY CHECK (id = 1),
    stagnation_weeks        INTEGER NOT NULL CHECK (stagnation_weeks BETWEEN 2 AND 12),
    stagnation_min_sessions INTEGER NOT NULL CHECK (stagnation_min_sessions BETWEEN 2 AND 10),
    volume_weeks            INTEGER NOT NULL CHECK (volume_weeks BETWEEN 1 AND 8),
    recovery_declines       INTEGER NOT NULL CHECK (recovery_declines BETWEEN 2 AND 5),
    recovery_min_series     INTEGER NOT NULL CHECK (recovery_min_series BETWEEN 1 AND 5),
    recovery_window_days    INTEGER NOT NULL CHECK (recovery_window_days BETWEEN 7 AND 90),
    asymmetry_pct           INTEGER NOT NULL CHECK (asymmetry_pct BETWEEN 5 AND 50),
    goal_stall_weeks        INTEGER NOT NULL CHECK (goal_stall_weeks BETWEEN 2 AND 26),
    power_declines          INTEGER NOT NULL CHECK (power_declines BETWEEN 2 AND 5),
    power_window_days       INTEGER NOT NULL CHECK (power_window_days BETWEEN 14 AND 180),
    ignore_days             INTEGER NOT NULL CHECK (ignore_days BETWEEN 1 AND 90)
) STRICT;

-- Product defaults (stagnation_min_sessions: skill heuristic). See domain::recommend::settings.
INSERT INTO recommendation_settings VALUES (1, 3, 3, 2, 2, 2, 28, 10, 4, 2, 60, 14);

CREATE TABLE volume_target (
    group_id           TEXT PRIMARY KEY CHECK (length(group_id) BETWEEN 1 AND 64),
    weekly_direct_sets INTEGER NOT NULL CHECK (weekly_direct_sets BETWEEN 1 AND 40),
    updated_at         TEXT NOT NULL
) STRICT;

CREATE TABLE recommendation_decision (
    id           INTEGER PRIMARY KEY,
    rec_key      TEXT NOT NULL CHECK (length(rec_key) BETWEEN 1 AND 160),
    rule_id      TEXT NOT NULL CHECK (rule_id IN ('exercise-stagnation', 'volume-deficit',
                     'recovery-decline', 'side-difference', 'goal-stalled', 'power-decline')),
    rule_version INTEGER NOT NULL CHECK (rule_version >= 1),
    evidence_key TEXT NOT NULL CHECK (length(evidence_key) <= 2000),
    decision     TEXT NOT NULL CHECK (decision IN ('accepted', 'ignored', 'dismissed', 'restored')),
    reason       TEXT NULL CHECK (reason IN ('not-applicable', 'incorrect', 'already-known', 'other')),
    fatigue      INTEGER NULL CHECK (fatigue BETWEEN 1 AND 5),
    confidence   TEXT NOT NULL CHECK (confidence IN ('low', 'moderate', 'high')),
    snapshot     TEXT NOT NULL CHECK (length(snapshot) <= 65536 AND json_valid(snapshot)),
    decided_at   TEXT NOT NULL,
    CHECK (reason IS NULL OR decision = 'dismissed')
) STRICT;

CREATE INDEX recommendation_decision_key ON recommendation_decision (rec_key, id);

CREATE TRIGGER recommendation_decision_no_update BEFORE UPDATE ON recommendation_decision
BEGIN SELECT RAISE(ABORT, 'recommendation decisions are append-only'); END;
CREATE TRIGGER recommendation_decision_no_delete BEFORE DELETE ON recommendation_decision
BEGIN SELECT RAISE(ABORT, 'recommendation decisions are append-only'); END;
