-- 0012: quick capture and learning inbox. A capture is raw material (editable); the cards it
-- produces keep an immutable link to it (capture_card). A capture with cards, or with other
-- captures merged into it, cannot be deleted (only archived).

CREATE TABLE capture_record (
  id                INTEGER PRIMARY KEY,
  uid               TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
  kind              TEXT NOT NULL DEFAULT 'text' CHECK (kind IN (
                      'text', 'vocabulary', 'idea', 'historical_event', 'quote', 'rhetorical_technique',
                      'humor_observation', 'question', 'url', 'book_reference', 'video_reference',
                      'personal_experience')),
  content           TEXT NOT NULL CHECK (length(trim(content)) > 0),
  title             TEXT NOT NULL DEFAULT '',
  domain_id         TEXT REFERENCES learning_domain (id),
  source_id         INTEGER REFERENCES knowledge_source (id),
  source_note       TEXT NOT NULL DEFAULT '',
  url               TEXT NOT NULL DEFAULT '',
  timestamp_seconds INTEGER CHECK (timestamp_seconds IS NULL OR timestamp_seconds >= 0),
  notes             TEXT NOT NULL DEFAULT '',
  examples_json     TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(examples_json)),
  status            TEXT NOT NULL DEFAULT 'pending' CHECK (status IN (
                      'pending', 'postponed', 'processed', 'archived', 'merged')),
  postponed_until   TEXT,
  merged_into_id    INTEGER REFERENCES capture_record (id),
  created_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  CHECK ((status = 'merged') = (merged_into_id IS NOT NULL)),
  CHECK (merged_into_id IS NULL OR merged_into_id <> id)
) STRICT;
CREATE INDEX capture_record_status ON capture_record (status, created_at);

CREATE TABLE capture_card (
  capture_id INTEGER NOT NULL REFERENCES capture_record (id),
  item_id    INTEGER NOT NULL REFERENCES knowledge_item (id),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  PRIMARY KEY (capture_id, item_id)
) STRICT;
CREATE INDEX capture_card_item ON capture_card (item_id);

CREATE TRIGGER capture_card_no_update BEFORE UPDATE ON capture_card
BEGIN SELECT RAISE(ABORT, 'capture_card is immutable'); END;
CREATE TRIGGER capture_card_no_delete BEFORE DELETE ON capture_card
BEGIN SELECT RAISE(ABORT, 'capture_card is immutable'); END;
CREATE TRIGGER capture_record_keep_provenance BEFORE DELETE ON capture_record
WHEN EXISTS (SELECT 1 FROM capture_card WHERE capture_id = OLD.id)
  OR EXISTS (SELECT 1 FROM capture_record WHERE merged_into_id = OLD.id)
BEGIN SELECT RAISE(ABORT, 'capture_record with cards or merged captures cannot be deleted; archive it'); END;
