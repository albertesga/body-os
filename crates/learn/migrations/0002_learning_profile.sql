-- 0002: learning profile schema. Domains and their options are data, not schema:
-- adding a domain never requires a new table or column.

CREATE TABLE user_profile (
  id                      INTEGER PRIMARY KEY CHECK (id = 1),
  nickname                TEXT NOT NULL DEFAULT '',
  ui_language             TEXT NOT NULL DEFAULT 'es',
  onboarding_step         INTEGER NOT NULL DEFAULT 0 CHECK (onboarding_step BETWEEN 0 AND 6),
  onboarding_completed_at TEXT,
  created_at              TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at              TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE learning_domain (
  id          TEXT PRIMARY KEY NOT NULL,
  name        TEXT NOT NULL,
  is_builtin  INTEGER NOT NULL DEFAULT 0 CHECK (is_builtin IN (0, 1)),
  sort_order  INTEGER NOT NULL DEFAULT 1000,
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  archived_at TEXT
) STRICT;
CREATE UNIQUE INDEX learning_domain_name_ci ON learning_domain (lower(name));

CREATE TABLE domain_option (
  id         INTEGER PRIMARY KEY,
  domain_id  TEXT NOT NULL REFERENCES learning_domain (id),
  group_key  TEXT NOT NULL,
  key        TEXT NOT NULL,
  label      TEXT NOT NULL,
  is_builtin INTEGER NOT NULL DEFAULT 0 CHECK (is_builtin IN (0, 1)),
  sort_order INTEGER NOT NULL DEFAULT 1000,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  UNIQUE (domain_id, group_key, key)
) STRICT;
CREATE UNIQUE INDEX domain_option_label_ci ON domain_option (domain_id, group_key, lower(label));

CREATE TABLE user_domain_config (
  domain_id        TEXT PRIMARY KEY NOT NULL REFERENCES learning_domain (id),
  is_selected      INTEGER NOT NULL DEFAULT 0 CHECK (is_selected IN (0, 1)),
  priority_rank    INTEGER CHECK (priority_rank IS NULL OR priority_rank >= 1),
  interest_level   INTEGER NOT NULL DEFAULT 3 CHECK (interest_level BETWEEN 1 AND 5),
  perceived_level  INTEGER CHECK (perceived_level IS NULL OR perceived_level BETWEEN 1 AND 5),
  weekly_minutes   INTEGER NOT NULL DEFAULT 0 CHECK (weekly_minutes >= 0),
  preferred_format TEXT NOT NULL DEFAULT 'focus' CHECK (preferred_format IN ('focus', 'video', 'walk_talk')),
  study_material   TEXT NOT NULL DEFAULT '',
  updated_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE user_domain_option (
  domain_id  TEXT NOT NULL REFERENCES learning_domain (id),
  option_id  INTEGER NOT NULL REFERENCES domain_option (id),
  importance INTEGER CHECK (importance IS NULL OR importance BETWEEN 1 AND 5),
  PRIMARY KEY (domain_id, option_id)
) STRICT;

-- skill_key NULL = goal for the whole domain (desired outcome + overall level).
CREATE TABLE learning_goal (
  id            INTEGER PRIMARY KEY,
  domain_id     TEXT NOT NULL REFERENCES learning_domain (id),
  skill_key     TEXT,
  framework     TEXT CHECK (framework IS NULL OR framework IN ('cefr')),
  current_level TEXT,
  target_level  TEXT,
  description   TEXT NOT NULL DEFAULT '',
  updated_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE UNIQUE INDEX learning_goal_domain_skill ON learning_goal (domain_id, ifnull(skill_key, ''));

CREATE TABLE learning_preference (
  key        TEXT PRIMARY KEY NOT NULL,
  value_json TEXT NOT NULL CHECK (json_valid(value_json)),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE weekly_availability (
  day_of_week       INTEGER PRIMARY KEY CHECK (day_of_week BETWEEN 0 AND 6),
  is_study_day      INTEGER NOT NULL DEFAULT 0 CHECK (is_study_day IN (0, 1)),
  available_minutes INTEGER NOT NULL DEFAULT 0 CHECK (available_minutes BETWEEN 0 AND 720)
) STRICT;

CREATE TABLE session_preference (
  session_type        TEXT PRIMARY KEY NOT NULL CHECK (session_type IN ('focus', 'video', 'walk_talk')),
  enabled             INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
  default_minutes     INTEGER NOT NULL CHECK (default_minutes BETWEEN 1 AND 120),
  preferred_days_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(preferred_days_json)),
  default_activity    TEXT NOT NULL DEFAULT '',
  sources_json        TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(sources_json))
) STRICT;

CREATE TABLE learning_budget (
  id               INTEGER PRIMARY KEY CHECK (id = 1),
  daily_minutes    INTEGER NOT NULL CHECK (daily_minutes BETWEEN 1 AND 720),
  sessions_per_week INTEGER NOT NULL CHECK (sessions_per_week BETWEEN 1 AND 21),
  weekly_minutes   INTEGER NOT NULL CHECK (weekly_minutes BETWEEN 1 AND 5040),
  review_share_pct INTEGER NOT NULL CHECK (review_share_pct BETWEEN 0 AND 100),
  max_new_concepts INTEGER NOT NULL CHECK (max_new_concepts BETWEEN 1 AND 20)
) STRICT;

-- Immutable history: one row per profile save.
CREATE TABLE profile_snapshot (
  id             INTEGER PRIMARY KEY,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  schema_version INTEGER NOT NULL,
  payload_json   TEXT NOT NULL CHECK (json_valid(payload_json))
) STRICT;

CREATE TRIGGER profile_snapshot_no_update BEFORE UPDATE ON profile_snapshot
BEGIN SELECT RAISE(ABORT, 'profile_snapshot is immutable'); END;

CREATE TRIGGER profile_snapshot_no_delete BEFORE DELETE ON profile_snapshot
BEGIN SELECT RAISE(ABORT, 'profile_snapshot is immutable'); END;
