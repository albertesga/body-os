-- 0024: learning goals (Phase 9). A goal is a concrete, measurable objective with milestones,
-- related cards and skills. Goals are never deleted; edits keep an immutable snapshot; manual
-- checks are immutable (a correction is a new row that voids the old one).

CREATE TABLE study_goal (
  id           INTEGER PRIMARY KEY,
  domain_id    TEXT NOT NULL REFERENCES learning_domain (id),
  title        TEXT NOT NULL CHECK (length(trim(title)) > 0),
  start_level  TEXT NOT NULL DEFAULT '',
  target_value INTEGER NOT NULL CHECK (target_value >= 1),
  unit         TEXT NOT NULL DEFAULT '',
  deadline_on  TEXT CHECK (deadline_on IS NULL OR (deadline_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]' AND date(deadline_on) = deadline_on)),
  priority     INTEGER NOT NULL DEFAULT 2 CHECK (priority BETWEEN 1 AND 3),
  status       TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused', 'achieved', 'abandoned')),
  measure_kind TEXT NOT NULL CHECK (measure_kind IN ('cards_created', 'cards_status', 'practice_successes', 'manual_checks')),
  measure_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(measure_json)),
  started_on   TEXT NOT NULL CHECK (started_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]' AND date(started_on) = started_on),
  created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX study_goal_domain ON study_goal (domain_id, status);
CREATE TRIGGER study_goal_no_delete BEFORE DELETE ON study_goal
BEGIN SELECT RAISE(ABORT, 'study_goal cannot be deleted'); END;

CREATE TABLE study_goal_milestone (
  id           INTEGER PRIMARY KEY,
  goal_id      INTEGER NOT NULL REFERENCES study_goal (id),
  title        TEXT NOT NULL CHECK (length(trim(title)) > 0),
  target_value INTEGER CHECK (target_value IS NULL OR target_value >= 1),
  done_at      TEXT,
  sort_order   INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX study_goal_milestone_goal ON study_goal_milestone (goal_id, sort_order);

CREATE TABLE study_goal_card (
  goal_id INTEGER NOT NULL REFERENCES study_goal (id),
  item_id INTEGER NOT NULL REFERENCES knowledge_item (id),
  PRIMARY KEY (goal_id, item_id)
) STRICT;
CREATE INDEX study_goal_card_item ON study_goal_card (item_id);

CREATE TABLE study_goal_skill (
  goal_id   INTEGER NOT NULL REFERENCES study_goal (id),
  skill_key TEXT NOT NULL REFERENCES practice_skill (key),
  PRIMARY KEY (goal_id, skill_key)
) STRICT;

CREATE TABLE study_goal_check (
  id           INTEGER PRIMARY KEY,
  goal_id      INTEGER NOT NULL REFERENCES study_goal (id),
  occurred_on  TEXT NOT NULL CHECK (occurred_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]' AND date(occurred_on) = occurred_on),
  note         TEXT NOT NULL DEFAULT '',
  rubric_ratio REAL CHECK (rubric_ratio IS NULL OR rubric_ratio BETWEEN 0 AND 1),
  voids_id     INTEGER REFERENCES study_goal_check (id),
  created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX study_goal_check_goal ON study_goal_check (goal_id, occurred_on);
CREATE UNIQUE INDEX study_goal_check_one_void ON study_goal_check (voids_id) WHERE voids_id IS NOT NULL;
CREATE TRIGGER study_goal_check_no_update BEFORE UPDATE ON study_goal_check
BEGIN SELECT RAISE(ABORT, 'study_goal_check is immutable'); END;
CREATE TRIGGER study_goal_check_no_delete BEFORE DELETE ON study_goal_check
BEGIN SELECT RAISE(ABORT, 'study_goal_check is immutable'); END;

CREATE TABLE study_goal_history (
  id            INTEGER PRIMARY KEY,
  goal_id       INTEGER NOT NULL REFERENCES study_goal (id),
  snapshot_json TEXT NOT NULL CHECK (json_valid(snapshot_json)),
  created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX study_goal_history_goal ON study_goal_history (goal_id, id);
CREATE TRIGGER study_goal_history_no_update BEFORE UPDATE ON study_goal_history
BEGIN SELECT RAISE(ABORT, 'study_goal_history is immutable'); END;
CREATE TRIGGER study_goal_history_no_delete BEFORE DELETE ON study_goal_history
BEGIN SELECT RAISE(ABORT, 'study_goal_history is immutable'); END;
