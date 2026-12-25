-- 0022: review engine (Phase 8). FSRS schedules only declarative prompts (scheduler = 'fsrs').
-- Every review is an immutable log row; a correction is a NEW row that supersedes the old one, and
-- the current schedule (a cache) can always be rebuilt by replaying the valid history.
-- All numeric defaults are product conventions, configurable by the user.

CREATE TABLE review_settings (
  id                         INTEGER PRIMARY KEY CHECK (id = 1),
  max_reviews_per_day        INTEGER NOT NULL DEFAULT 100 CHECK (max_reviews_per_day BETWEEN 1 AND 1000),
  max_minutes_per_day        INTEGER NOT NULL DEFAULT 30 CHECK (max_minutes_per_day BETWEEN 1 AND 480),
  new_per_day                INTEGER NOT NULL DEFAULT 10 CHECK (new_per_day BETWEEN 0 AND 200),
  windows_json               TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(windows_json)),
  desired_retention          REAL NOT NULL DEFAULT 0.90 CHECK (desired_retention BETWEEN 0.70 AND 0.97),
  max_interval_days          INTEGER NOT NULL DEFAULT 365 CHECK (max_interval_days BETWEEN 30 AND 36500),
  relearn_minutes            INTEGER NOT NULL DEFAULT 10 CHECK (relearn_minutes BETWEEN 1 AND 1440),
  default_seconds_per_review INTEGER NOT NULL DEFAULT 20 CHECK (default_seconds_per_review BETWEEN 5 AND 300),
  domain_priority_json       TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(domain_priority_json)),
  algorithm                  TEXT NOT NULL DEFAULT 'fsrs-6',
  utc_offset_minutes         INTEGER NOT NULL DEFAULT 0 CHECK (utc_offset_minutes BETWEEN -840 AND 840),
  updated_at                 TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
INSERT INTO review_settings (id) VALUES (1);

ALTER TABLE knowledge_item ADD COLUMN review_priority INTEGER NOT NULL DEFAULT 1
  CHECK (review_priority BETWEEN 0 AND 2); -- 0 low, 1 normal, 2 high

-- Cache of the current state of each reviewed (or postponed) prompt. Rebuildable from review_log.
CREATE TABLE review_schedule (
  prompt_id        INTEGER PRIMARY KEY REFERENCES retrieval_prompt (id),
  phase            TEXT NOT NULL CHECK (phase IN ('new', 'learning', 'review', 'relearning')),
  stability        REAL,
  difficulty       REAL,
  stability_fast   REAL,
  due_at           TEXT NOT NULL,
  last_reviewed_at TEXT,
  interval_days    REAL NOT NULL DEFAULT 0,
  reps             INTEGER NOT NULL DEFAULT 0,
  lapses           INTEGER NOT NULL DEFAULT 0,
  updated_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX review_schedule_due ON review_schedule (due_at);

CREATE TABLE review_log (
  id                   INTEGER PRIMARY KEY,
  prompt_id            INTEGER NOT NULL REFERENCES retrieval_prompt (id),
  item_id              INTEGER NOT NULL REFERENCES knowledge_item (id),
  knowledge_state      TEXT NOT NULL,
  question_type        TEXT NOT NULL,
  attempt_no           INTEGER NOT NULL CHECK (attempt_no >= 1),
  rating               INTEGER NOT NULL CHECK (rating BETWEEN 1 AND 4),   -- 1 again, 2 hard, 3 good, 4 easy
  outcome              TEXT NOT NULL CHECK (outcome IN ('success', 'partial', 'fail')),
  reviewed_at          TEXT NOT NULL,
  shown_at             TEXT,
  duration_seconds     INTEGER CHECK (duration_seconds IS NULL OR duration_seconds >= 0),
  elapsed_days         REAL,
  due_before           TEXT,
  state_before_json    TEXT CHECK (state_before_json IS NULL OR json_valid(state_before_json)),
  state_after_json     TEXT NOT NULL CHECK (json_valid(state_after_json)),
  next_due_at          TEXT NOT NULL,
  interval_days        REAL NOT NULL DEFAULT 0,
  perceived_difficulty INTEGER CHECK (perceived_difficulty IS NULL OR perceived_difficulty BETWEEN 1 AND 5),
  feedback             TEXT NOT NULL DEFAULT '',
  answer_text          TEXT NOT NULL DEFAULT '',
  origin               TEXT NOT NULL DEFAULT 'review' CHECK (origin IN ('review', 'focus')),
  focus_session_id     INTEGER,
  algorithm            TEXT NOT NULL,
  desired_retention    REAL NOT NULL,
  evidence_id          INTEGER REFERENCES knowledge_evidence (id),
  voids_id             INTEGER REFERENCES review_log (id),     -- correction: supersedes this row
  created_at           TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX review_log_prompt ON review_log (prompt_id, reviewed_at);
CREATE INDEX review_log_item ON review_log (item_id, reviewed_at);
CREATE INDEX review_log_day ON review_log (reviewed_at);
CREATE UNIQUE INDEX review_log_one_correction ON review_log (voids_id) WHERE voids_id IS NOT NULL;

CREATE TRIGGER review_log_no_update BEFORE UPDATE ON review_log
BEGIN SELECT RAISE(ABORT, 'review_log is immutable'); END;
CREATE TRIGGER review_log_no_delete BEFORE DELETE ON review_log
BEGIN SELECT RAISE(ABORT, 'review_log is immutable'); END;

-- Postponements and "review on this date" events. Not reviews: they never change the memory state.
CREATE TABLE review_deferral (
  id         INTEGER PRIMARY KEY,
  prompt_id  INTEGER NOT NULL REFERENCES retrieval_prompt (id),
  kind       TEXT NOT NULL CHECK (kind IN ('manual', 'manual_date')),
  from_due   TEXT,
  to_due     TEXT NOT NULL,
  reason     TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX review_deferral_prompt ON review_deferral (prompt_id, created_at);
CREATE TRIGGER review_deferral_no_update BEFORE UPDATE ON review_deferral
BEGIN SELECT RAISE(ABORT, 'review_deferral is immutable'); END;
CREATE TRIGGER review_deferral_no_delete BEFORE DELETE ON review_deferral
BEGIN SELECT RAISE(ABORT, 'review_deferral is immutable'); END;

-- Consolidation policy by card type (NULL type = generic default of the domain or of everything).
CREATE TABLE consolidation_policy (
  id                  INTEGER PRIMARY KEY,
  domain_id           TEXT REFERENCES learning_domain (id),
  card_type_key       TEXT,
  required_states_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(required_states_json)),
  long_interval_days  INTEGER NOT NULL DEFAULT 7 CHECK (long_interval_days BETWEEN 1 AND 3650),
  needs_application   INTEGER NOT NULL DEFAULT 1 CHECK (needs_application IN (0, 1)),
  updated_at          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE UNIQUE INDEX consolidation_policy_scope
  ON consolidation_policy (ifnull(domain_id, ''), ifnull(card_type_key, ''));

CREATE TABLE consolidation_policy_history (
  id         INTEGER PRIMARY KEY,
  domain_id  TEXT,
  card_type_key TEXT,
  policy_json TEXT NOT NULL CHECK (json_valid(policy_json)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE TRIGGER consolidation_policy_history_no_update BEFORE UPDATE ON consolidation_policy_history
BEGIN SELECT RAISE(ABORT, 'consolidation_policy_history is immutable'); END;
CREATE TRIGGER consolidation_policy_history_no_delete BEFORE DELETE ON consolidation_policy_history
BEGIN SELECT RAISE(ABORT, 'consolidation_policy_history is immutable'); END;

-- Default policies (conventions). A card type without its own policy uses the generic row.
INSERT INTO consolidation_policy (domain_id, card_type_key, required_states_json, long_interval_days, needs_application) VALUES
  (NULL, NULL, '[]', 7, 1),
  ('english', 'word', '["meaning_recall","form_recall","contextual_use"]', 7, 1),
  ('english', 'expression', '["meaning_recall","form_recall","contextual_use"]', 7, 1),
  ('english', 'idiom', '["meaning_recall","form_recall","contextual_use"]', 7, 1),
  ('english', 'phrasal_verb', '["meaning_recall","form_recall","contextual_use"]', 7, 1),
  ('english', 'collocation', '["meaning_recall","form_recall","contextual_use"]', 7, 1),
  ('history', 'event', '["meaning_recall"]', 7, 0),
  ('history', 'person', '["meaning_recall"]', 7, 0),
  ('history', 'concept', '["meaning_recall"]', 7, 0),
  ('rhetoric', 'technique', '["meaning_recall"]', 7, 1),
  ('rhetoric', 'fallacy', '["meaning_recall"]', 7, 1),
  ('humor', 'technique', '["meaning_recall"]', 7, 1);
