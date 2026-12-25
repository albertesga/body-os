-- 0026: learning calendar (Phase 9). Only what exists nowhere else is stored here: planned entries
-- (with an append-only event history), one-off rest days and the session-length setting. Focus and
-- video sessions, reviews, skill practices and goal deadlines are read from their own tables.
-- The entry type is DATA (calendar_entry_kind): a new type needs no schema change.

CREATE TABLE calendar_entry_kind (
  key           TEXT PRIMARY KEY NOT NULL,
  label         TEXT NOT NULL,
  launch_screen TEXT NOT NULL DEFAULT '',
  launchable    INTEGER NOT NULL DEFAULT 0 CHECK (launchable IN (0, 1)),
  sort_order    INTEGER NOT NULL DEFAULT 1000
) STRICT;
CREATE TRIGGER calendar_entry_kind_no_delete BEFORE DELETE ON calendar_entry_kind
BEGIN SELECT RAISE(ABORT, 'calendar_entry_kind cannot be deleted'); END;

-- walk_talk can be planned but not launched until Phase 7 provides the session (launchable = 0).
INSERT INTO calendar_entry_kind (key, label, launch_screen, launchable, sort_order) VALUES
  ('focus', 'Sesión Focus', 'focus', 1, 1),
  ('video', 'Sesión de vídeo', 'video', 1, 2),
  ('walk_talk', 'Walk & Talk', 'walk_talk', 0, 3),
  ('practice', 'Práctica', 'practice', 1, 4);

CREATE TABLE calendar_entry (
  id              INTEGER PRIMARY KEY,
  kind_key        TEXT NOT NULL REFERENCES calendar_entry_kind (key),
  domain_id       TEXT REFERENCES learning_domain (id),
  title           TEXT NOT NULL CHECK (length(trim(title)) > 0),
  planned_on      TEXT NOT NULL CHECK (planned_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]' AND date(planned_on) = planned_on),
  start_time      TEXT CHECK (start_time IS NULL OR start_time GLOB '[0-2][0-9]:[0-5][0-9]'),
  planned_minutes INTEGER NOT NULL CHECK (planned_minutes BETWEEN 5 AND 240),
  status          TEXT NOT NULL DEFAULT 'planned' CHECK (status IN ('planned', 'done', 'skipped', 'deferred', 'discarded')),
  linked_kind     TEXT CHECK (linked_kind IS NULL OR linked_kind IN ('goal', 'card', 'source', 'skill_plan', 'session')),
  linked_id       INTEGER,
  notes           TEXT NOT NULL DEFAULT '',
  origin          TEXT NOT NULL DEFAULT 'manual' CHECK (origin IN ('manual', 'plan')),
  created_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  CHECK ((linked_kind IS NULL) = (linked_id IS NULL))
) STRICT;
CREATE INDEX calendar_entry_day ON calendar_entry (planned_on, status);
CREATE TRIGGER calendar_entry_no_delete BEFORE DELETE ON calendar_entry
BEGIN SELECT RAISE(ABORT, 'calendar_entry cannot be deleted; discard it'); END;

CREATE TABLE calendar_entry_event (
  id       INTEGER PRIMARY KEY,
  entry_id INTEGER NOT NULL REFERENCES calendar_entry (id),
  kind     TEXT NOT NULL CHECK (kind IN ('create', 'move', 'done', 'skip', 'defer', 'discard', 'reopen', 'edit')),
  from_on  TEXT,
  to_on    TEXT,
  note     TEXT NOT NULL DEFAULT '',
  at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX calendar_entry_event_entry ON calendar_entry_event (entry_id, id);
CREATE TRIGGER calendar_entry_event_no_update BEFORE UPDATE ON calendar_entry_event
BEGIN SELECT RAISE(ABORT, 'calendar_entry_event is immutable'); END;
CREATE TRIGGER calendar_entry_event_no_delete BEFORE DELETE ON calendar_entry_event
BEGIN SELECT RAISE(ABORT, 'calendar_entry_event is immutable'); END;

-- Maximum length of one session (product convention, configurable).
CREATE TABLE calendar_settings (
  id                  INTEGER PRIMARY KEY CHECK (id = 1),
  session_max_minutes INTEGER NOT NULL DEFAULT 45 CHECK (session_max_minutes BETWEEN 5 AND 240),
  updated_at          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
INSERT INTO calendar_settings (id) VALUES (1);

-- One-off rest days (local date). Configuration, not learning history.
CREATE TABLE rest_day (
  date       TEXT PRIMARY KEY NOT NULL CHECK (date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]' AND date(date) = date),
  reason     TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
