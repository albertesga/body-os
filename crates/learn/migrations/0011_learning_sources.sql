-- 0011: learning sources as first-class records. knowledge_source becomes LearningSource (new
-- columns only; existing rows are untouched). Excerpts, video timestamps and text attachments are
-- immutable (only their archive mark may change) and never deleted. A card↔source link
-- (knowledge_item_source, "SourceLink") may point to one excerpt or one timestamp of its source.

ALTER TABLE knowledge_source ADD COLUMN media_kind TEXT NOT NULL DEFAULT ''
  CHECK (media_kind IN ('', 'youtube', 'documentary', 'lecture', 'talk', 'other'));
ALTER TABLE knowledge_source ADD COLUMN summary TEXT NOT NULL DEFAULT '';
ALTER TABLE knowledge_source ADD COLUMN main_concepts_json TEXT NOT NULL DEFAULT '[]'
  CHECK (json_valid(main_concepts_json));
ALTER TABLE knowledge_source ADD COLUMN personal_notes TEXT NOT NULL DEFAULT '';
ALTER TABLE knowledge_source ADD COLUMN updated_at TEXT;

CREATE TABLE source_excerpt (
  id          INTEGER PRIMARY KEY,
  source_id   INTEGER NOT NULL REFERENCES knowledge_source (id),
  text        TEXT NOT NULL CHECK (length(trim(text)) > 0),
  chapter     TEXT NOT NULL DEFAULT '',
  page        TEXT NOT NULL DEFAULT '',
  notes       TEXT NOT NULL DEFAULT '',
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  archived_at TEXT
) STRICT;
CREATE INDEX source_excerpt_source ON source_excerpt (source_id);

CREATE TABLE video_timestamp (
  id          INTEGER PRIMARY KEY,
  source_id   INTEGER NOT NULL REFERENCES knowledge_source (id),
  seconds     INTEGER NOT NULL CHECK (seconds >= 0),
  label       TEXT NOT NULL DEFAULT '',
  notes       TEXT NOT NULL DEFAULT '',
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  archived_at TEXT
) STRICT;
CREATE INDEX video_timestamp_source ON video_timestamp (source_id, seconds);

CREATE TABLE source_attachment (
  id          INTEGER PRIMARY KEY,
  source_id   INTEGER NOT NULL REFERENCES knowledge_source (id),
  kind        TEXT NOT NULL CHECK (kind IN ('transcript', 'notes', 'outline', 'other')),
  title       TEXT NOT NULL DEFAULT '',
  body        TEXT NOT NULL CHECK (length(trim(body)) > 0),
  origin      TEXT NOT NULL CHECK (origin IN ('user_provided', 'lawful_source', 'official_api')),
  origin_url  TEXT NOT NULL DEFAULT '',
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  archived_at TEXT,
  CHECK (origin <> 'lawful_source' OR length(trim(origin_url)) > 0)
) STRICT;
CREATE INDEX source_attachment_source ON source_attachment (source_id);

ALTER TABLE knowledge_item_source ADD COLUMN excerpt_id INTEGER REFERENCES source_excerpt (id);
ALTER TABLE knowledge_item_source ADD COLUMN timestamp_id INTEGER REFERENCES video_timestamp (id);

-- The citation immutability trigger now also covers the new columns.
DROP TRIGGER knowledge_item_source_only_removal;
CREATE TRIGGER knowledge_item_source_only_removal BEFORE UPDATE ON knowledge_item_source
WHEN NEW.item_id IS NOT OLD.item_id OR NEW.source_id IS NOT OLD.source_id OR NEW.page IS NOT OLD.page
  OR NEW.timestamp_seconds IS NOT OLD.timestamp_seconds OR NEW.excerpt IS NOT OLD.excerpt
  OR NEW.captured_at IS NOT OLD.captured_at OR NEW.notes IS NOT OLD.notes OR NEW.created_at IS NOT OLD.created_at
  OR NEW.excerpt_id IS NOT OLD.excerpt_id OR NEW.timestamp_id IS NOT OLD.timestamp_id
BEGIN SELECT RAISE(ABORT, 'knowledge_item_source data is immutable'); END;

CREATE TRIGGER source_excerpt_no_delete BEFORE DELETE ON source_excerpt
BEGIN SELECT RAISE(ABORT, 'source_excerpt cannot be deleted; archive it'); END;
CREATE TRIGGER source_excerpt_only_archive BEFORE UPDATE ON source_excerpt
WHEN NEW.source_id IS NOT OLD.source_id OR NEW.text IS NOT OLD.text OR NEW.chapter IS NOT OLD.chapter
  OR NEW.page IS NOT OLD.page OR NEW.notes IS NOT OLD.notes OR NEW.created_at IS NOT OLD.created_at
BEGIN SELECT RAISE(ABORT, 'source_excerpt is immutable'); END;

CREATE TRIGGER video_timestamp_no_delete BEFORE DELETE ON video_timestamp
BEGIN SELECT RAISE(ABORT, 'video_timestamp cannot be deleted; archive it'); END;
CREATE TRIGGER video_timestamp_only_archive BEFORE UPDATE ON video_timestamp
WHEN NEW.source_id IS NOT OLD.source_id OR NEW.seconds IS NOT OLD.seconds OR NEW.label IS NOT OLD.label
  OR NEW.notes IS NOT OLD.notes OR NEW.created_at IS NOT OLD.created_at
BEGIN SELECT RAISE(ABORT, 'video_timestamp is immutable'); END;

CREATE TRIGGER source_attachment_no_delete BEFORE DELETE ON source_attachment
BEGIN SELECT RAISE(ABORT, 'source_attachment cannot be deleted; archive it'); END;
CREATE TRIGGER source_attachment_only_archive BEFORE UPDATE ON source_attachment
WHEN NEW.source_id IS NOT OLD.source_id OR NEW.kind IS NOT OLD.kind OR NEW.title IS NOT OLD.title
  OR NEW.body IS NOT OLD.body OR NEW.origin IS NOT OLD.origin OR NEW.origin_url IS NOT OLD.origin_url
  OR NEW.created_at IS NOT OLD.created_at
BEGIN SELECT RAISE(ABORT, 'source_attachment is immutable'); END;
