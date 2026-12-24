-- 0015: Focus sessions. A session is mutable only while open (active or paused); once completed
-- it is immutable. Plan stages, events and links to attempts/cards are append-only.

CREATE TABLE focus_session (
  id                   INTEGER PRIMARY KEY,
  domain_id            TEXT NOT NULL REFERENCES learning_domain (id),
  origin               TEXT NOT NULL CHECK (origin IN (
                         'domain', 'topic', 'card', 'review_queue', 'objective', 'daily_plan')),
  topic_id             INTEGER REFERENCES knowledge_topic (id),
  item_id              INTEGER REFERENCES knowledge_item (id),
  objective            TEXT NOT NULL DEFAULT '',
  planned_minutes      INTEGER NOT NULL CHECK (planned_minutes BETWEEN 5 AND 240),
  scope_item_ids_json  TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(scope_item_ids_json)),
  status               TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused', 'completed')),
  notes                TEXT NOT NULL DEFAULT '',
  difficulties         TEXT NOT NULL DEFAULT '',
  reflection           TEXT NOT NULL DEFAULT '',
  confidence           INTEGER CHECK (confidence IS NULL OR confidence BETWEEN 1 AND 5),
  active_seconds       INTEGER CHECK (active_seconds IS NULL OR active_seconds >= 0),
  started_at           TEXT NOT NULL,
  ended_at             TEXT,
  created_at           TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  CHECK ((status = 'completed') = (ended_at IS NOT NULL))
) STRICT;
CREATE INDEX focus_session_domain ON focus_session (domain_id, started_at);
-- At most one open session.
CREATE UNIQUE INDEX focus_session_one_open ON focus_session ((1)) WHERE status IN ('active', 'paused');

CREATE TRIGGER focus_session_closed_no_update BEFORE UPDATE ON focus_session
WHEN OLD.status = 'completed'
BEGIN SELECT RAISE(ABORT, 'completed focus_session is immutable'); END;
CREATE TRIGGER focus_session_no_delete BEFORE DELETE ON focus_session
BEGIN SELECT RAISE(ABORT, 'focus_session cannot be deleted'); END;

CREATE TABLE focus_session_stage (
  session_id      INTEGER NOT NULL REFERENCES focus_session (id),
  position        INTEGER NOT NULL CHECK (position >= 0),
  stage_key       TEXT NOT NULL REFERENCES focus_stage (key),
  method_key      TEXT REFERENCES practice_method (key),
  planned_minutes INTEGER NOT NULL CHECK (planned_minutes >= 1),
  PRIMARY KEY (session_id, position)
) STRICT;

CREATE TABLE focus_session_event (
  id         INTEGER PRIMARY KEY,
  session_id INTEGER NOT NULL REFERENCES focus_session (id),
  kind       TEXT NOT NULL CHECK (kind IN (
               'start', 'pause', 'resume', 'auto_pause', 'stage_start', 'stage_complete',
               'stage_skip', 'complete')),
  position   INTEGER,
  at         TEXT NOT NULL
) STRICT;
CREATE INDEX focus_session_event_session ON focus_session_event (session_id, id);

CREATE TABLE focus_session_attempt (
  session_id INTEGER NOT NULL REFERENCES focus_session (id),
  attempt_id INTEGER NOT NULL UNIQUE REFERENCES practice_attempt (id),
  position   INTEGER
) STRICT;
CREATE INDEX focus_session_attempt_session ON focus_session_attempt (session_id);

CREATE TABLE focus_session_item (
  session_id INTEGER NOT NULL REFERENCES focus_session (id),
  item_id    INTEGER NOT NULL REFERENCES knowledge_item (id),
  role       TEXT NOT NULL CHECK (role IN ('studied', 'created')),
  at         TEXT NOT NULL,
  PRIMARY KEY (session_id, item_id, role)
) STRICT;

CREATE TRIGGER focus_session_stage_no_update BEFORE UPDATE ON focus_session_stage
BEGIN SELECT RAISE(ABORT, 'focus_session_stage is immutable'); END;
CREATE TRIGGER focus_session_stage_no_delete BEFORE DELETE ON focus_session_stage
BEGIN SELECT RAISE(ABORT, 'focus_session_stage is immutable'); END;
CREATE TRIGGER focus_session_event_no_update BEFORE UPDATE ON focus_session_event
BEGIN SELECT RAISE(ABORT, 'focus_session_event is immutable'); END;
CREATE TRIGGER focus_session_event_no_delete BEFORE DELETE ON focus_session_event
BEGIN SELECT RAISE(ABORT, 'focus_session_event is immutable'); END;
CREATE TRIGGER focus_session_attempt_no_update BEFORE UPDATE ON focus_session_attempt
BEGIN SELECT RAISE(ABORT, 'focus_session_attempt is immutable'); END;
CREATE TRIGGER focus_session_attempt_no_delete BEFORE DELETE ON focus_session_attempt
BEGIN SELECT RAISE(ABORT, 'focus_session_attempt is immutable'); END;
CREATE TRIGGER focus_session_item_no_update BEFORE UPDATE ON focus_session_item
BEGIN SELECT RAISE(ABORT, 'focus_session_item is immutable'); END;
CREATE TRIGGER focus_session_item_no_delete BEFORE DELETE ON focus_session_item
BEGIN SELECT RAISE(ABORT, 'focus_session_item is immutable'); END;
