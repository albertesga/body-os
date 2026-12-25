-- 0010: practice attempts of the learning engines. Append-only: an attempt is never updated or
-- deleted. Each attempt also writes knowledge_evidence on its cards (same transaction).

CREATE TABLE practice_attempt (
  id                 INTEGER PRIMARY KEY,
  method_key         TEXT NOT NULL REFERENCES practice_method (key),
  domain_id          TEXT NOT NULL REFERENCES learning_domain (id),
  item_id            INTEGER REFERENCES knowledge_item (id),   -- first card, if any
  item_ids_json      TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(item_ids_json)),
  seed               INTEGER NOT NULL CHECK (seed >= 0),
  exercise_json      TEXT NOT NULL CHECK (json_valid(exercise_json)),
  answer_json        TEXT NOT NULL CHECK (json_valid(answer_json)),
  feedback_json      TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(feedback_json)),
  outcome            TEXT CHECK (outcome IS NULL OR outcome IN ('success', 'partial', 'fail')),
  dimension_key      TEXT NOT NULL REFERENCES capability_dimension (key),
  is_delayed         INTEGER CHECK (is_delayed IS NULL OR is_delayed IN (0, 1)),
  response_count     INTEGER NOT NULL DEFAULT 0 CHECK (response_count >= 0),
  duration_seconds   INTEGER CHECK (duration_seconds IS NULL OR duration_seconds >= 0),
  repeats_attempt_id INTEGER REFERENCES practice_attempt (id),
  occurred_at        TEXT NOT NULL,
  created_at         TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX practice_attempt_domain ON practice_attempt (domain_id, occurred_at);
CREATE INDEX practice_attempt_item ON practice_attempt (item_id, method_key, occurred_at);
CREATE INDEX practice_attempt_method ON practice_attempt (method_key, occurred_at);

CREATE TRIGGER practice_attempt_no_update BEFORE UPDATE ON practice_attempt
BEGIN SELECT RAISE(ABORT, 'practice_attempt is immutable'); END;
CREATE TRIGGER practice_attempt_no_delete BEFORE DELETE ON practice_attempt
BEGIN SELECT RAISE(ABORT, 'practice_attempt is immutable'); END;
