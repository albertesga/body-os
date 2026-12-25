-- 0019: video sessions. A session is mutable only while open (active or paused); once completed it
-- is immutable. Events, notes and activity responses are append-only (notes may be archived or
-- verified once; a prediction's outcome and an activity's self-check are set once).

CREATE TABLE video_session (
  id                     INTEGER PRIMARY KEY,
  source_id              INTEGER NOT NULL REFERENCES knowledge_source (id),
  domain_id              TEXT NOT NULL REFERENCES learning_domain (id),
  objective              TEXT NOT NULL DEFAULT '',
  -- NULL = continuous viewing (no pause prompts)
  pause_interval_minutes INTEGER CHECK (pause_interval_minutes IS NULL OR pause_interval_minutes BETWEEN 2 AND 60),
  activity_keys_json     TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(activity_keys_json)),
  prompt_count           INTEGER NOT NULL DEFAULT 0 CHECK (prompt_count >= 0),
  last_pause_position    INTEGER NOT NULL DEFAULT 0 CHECK (last_pause_position >= 0),
  position_seconds       INTEGER NOT NULL DEFAULT 0 CHECK (position_seconds >= 0),
  status                 TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused', 'completed')),
  last_seen_at           TEXT NOT NULL,
  reflection             TEXT NOT NULL DEFAULT '',
  active_seconds         INTEGER CHECK (active_seconds IS NULL OR active_seconds >= 0),
  started_at             TEXT NOT NULL,
  ended_at               TEXT,
  created_at             TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  CHECK ((status = 'completed') = (ended_at IS NOT NULL))
) STRICT;
CREATE INDEX video_session_source ON video_session (source_id, started_at);
-- At most one open video session.
CREATE UNIQUE INDEX video_session_one_open ON video_session ((1)) WHERE status IN ('active', 'paused');

CREATE TRIGGER video_session_closed_no_update BEFORE UPDATE ON video_session
WHEN OLD.status = 'completed'
BEGIN SELECT RAISE(ABORT, 'completed video_session is immutable'); END;
CREATE TRIGGER video_session_no_delete BEFORE DELETE ON video_session
BEGIN SELECT RAISE(ABORT, 'video_session cannot be deleted'); END;
CREATE TRIGGER video_session_identity_immutable BEFORE UPDATE ON video_session
WHEN NEW.source_id IS NOT OLD.source_id OR NEW.domain_id IS NOT OLD.domain_id
  OR NEW.started_at IS NOT OLD.started_at OR NEW.created_at IS NOT OLD.created_at
BEGIN SELECT RAISE(ABORT, 'video_session identity is immutable'); END;

CREATE TABLE video_session_event (
  id         INTEGER PRIMARY KEY,
  session_id INTEGER NOT NULL REFERENCES video_session (id),
  kind       TEXT NOT NULL CHECK (kind IN ('start', 'pause', 'resume', 'auto_pause', 'complete')),
  position   INTEGER CHECK (position IS NULL OR position >= 0),
  at         TEXT NOT NULL
) STRICT;
CREATE INDEX video_session_event_session ON video_session_event (session_id, id);
CREATE TRIGGER video_session_event_no_update BEFORE UPDATE ON video_session_event
BEGIN SELECT RAISE(ABORT, 'video_session_event is immutable'); END;
CREATE TRIGGER video_session_event_no_delete BEFORE DELETE ON video_session_event
BEGIN SELECT RAISE(ABORT, 'video_session_event is immutable'); END;

CREATE TABLE video_note (
  id          INTEGER PRIMARY KEY,
  source_id   INTEGER NOT NULL REFERENCES knowledge_source (id),
  session_id  INTEGER REFERENCES video_session (id),
  seconds     INTEGER CHECK (seconds IS NULL OR seconds >= 0),
  kind        TEXT NOT NULL CHECK (kind IN ('note', 'question', 'concept', 'verify')),
  body        TEXT NOT NULL CHECK (length(trim(body)) > 0),
  verified_at TEXT,
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  archived_at TEXT
) STRICT;
CREATE INDEX video_note_source ON video_note (source_id, seconds);
CREATE INDEX video_note_session ON video_note (session_id);
CREATE TRIGGER video_note_no_delete BEFORE DELETE ON video_note
BEGIN SELECT RAISE(ABORT, 'video_note cannot be deleted; archive it'); END;
CREATE TRIGGER video_note_immutable BEFORE UPDATE ON video_note
WHEN NEW.source_id IS NOT OLD.source_id OR NEW.session_id IS NOT OLD.session_id
  OR NEW.seconds IS NOT OLD.seconds OR NEW.kind IS NOT OLD.kind OR NEW.body IS NOT OLD.body
  OR NEW.created_at IS NOT OLD.created_at
  OR (OLD.verified_at IS NOT NULL AND NEW.verified_at IS NOT OLD.verified_at)
BEGIN SELECT RAISE(ABORT, 'video_note is immutable'); END;

CREATE TABLE video_learning_activity (
  id                   INTEGER PRIMARY KEY,
  session_id           INTEGER NOT NULL REFERENCES video_session (id),
  type_key             TEXT NOT NULL REFERENCES video_activity_type (key),
  seconds              INTEGER CHECK (seconds IS NULL OR seconds >= 0),
  window_start_seconds INTEGER CHECK (window_start_seconds IS NULL OR window_start_seconds >= 0),
  response_json        TEXT NOT NULL CHECK (json_valid(response_json)),
  -- Set once, after the answer (and, in "pause and recall", after the reveal).
  self_check_json      TEXT CHECK (self_check_json IS NULL OR json_valid(self_check_json)),
  -- Prediction check, set once.
  outcome              TEXT CHECK (outcome IS NULL OR outcome IN ('correct', 'partial', 'wrong')),
  created_at           TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX video_learning_activity_session ON video_learning_activity (session_id, id);
CREATE TRIGGER video_learning_activity_no_delete BEFORE DELETE ON video_learning_activity
BEGIN SELECT RAISE(ABORT, 'video_learning_activity is append-only'); END;
CREATE TRIGGER video_learning_activity_immutable BEFORE UPDATE ON video_learning_activity
WHEN NEW.session_id IS NOT OLD.session_id OR NEW.type_key IS NOT OLD.type_key
  OR NEW.seconds IS NOT OLD.seconds OR NEW.window_start_seconds IS NOT OLD.window_start_seconds
  OR NEW.response_json IS NOT OLD.response_json OR NEW.created_at IS NOT OLD.created_at
  OR (OLD.self_check_json IS NOT NULL AND NEW.self_check_json IS NOT OLD.self_check_json)
  OR (OLD.outcome IS NOT NULL AND NEW.outcome IS NOT OLD.outcome)
BEGIN SELECT RAISE(ABORT, 'video_learning_activity is append-only'); END;

-- Marks captured during a session link to it.
ALTER TABLE video_timestamp ADD COLUMN session_id INTEGER REFERENCES video_session (id);
DROP TRIGGER video_timestamp_only_archive;
CREATE TRIGGER video_timestamp_only_archive BEFORE UPDATE ON video_timestamp
WHEN NEW.source_id IS NOT OLD.source_id OR NEW.seconds IS NOT OLD.seconds OR NEW.label IS NOT OLD.label
  OR NEW.notes IS NOT OLD.notes OR NEW.created_at IS NOT OLD.created_at OR NEW.kind IS NOT OLD.kind
  OR NEW.session_id IS NOT OLD.session_id
BEGIN SELECT RAISE(ABORT, 'video_timestamp is immutable'); END;
