-- 0027: feedback on recommendations (Phase 9). Dismissing or snoozing a recommendation is recorded
-- append-only; it never affects the daily plan or the reviews. A dismissal holds while the data
-- that triggered the rule does not change (same fingerprint); a snooze holds until its date.

CREATE TABLE recommendation_feedback (
  id           INTEGER PRIMARY KEY,
  rule_key     TEXT NOT NULL,
  subject_kind TEXT NOT NULL,
  subject_id   TEXT NOT NULL,
  fingerprint  TEXT NOT NULL,
  action       TEXT NOT NULL CHECK (action IN ('dismissed', 'snoozed')),
  until_on     TEXT CHECK (until_on IS NULL OR (until_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]' AND date(until_on) = until_on)),
  created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  CHECK ((action = 'snoozed') = (until_on IS NOT NULL))
) STRICT;
CREATE INDEX recommendation_feedback_subject ON recommendation_feedback (rule_key, subject_kind, subject_id, id);
CREATE TRIGGER recommendation_feedback_no_update BEFORE UPDATE ON recommendation_feedback
BEGIN SELECT RAISE(ABORT, 'recommendation_feedback is immutable'); END;
CREATE TRIGGER recommendation_feedback_no_delete BEFORE DELETE ON recommendation_feedback
BEGIN SELECT RAISE(ABORT, 'recommendation_feedback is immutable'); END;
