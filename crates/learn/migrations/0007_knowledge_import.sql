-- Imports keep the original file and one raw record per card, immutably.
CREATE TABLE knowledge_import (
  id           INTEGER PRIMARY KEY,
  format       TEXT NOT NULL CHECK (format IN ('markdown', 'csv', 'json')),
  file_name    TEXT NOT NULL,
  raw_content  TEXT NOT NULL,
  summary_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(summary_json)),
  imported_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE knowledge_import_record (
  id        INTEGER PRIMARY KEY,
  import_id INTEGER NOT NULL REFERENCES knowledge_import (id),
  position  TEXT NOT NULL,
  raw_text  TEXT NOT NULL DEFAULT '',
  outcome   TEXT NOT NULL CHECK (outcome IN ('created', 'skipped_duplicate', 'skipped_user', 'error')),
  item_id   INTEGER REFERENCES knowledge_item (id),
  message   TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE INDEX knowledge_import_record_import ON knowledge_import_record (import_id);
CREATE INDEX knowledge_import_record_item ON knowledge_import_record (item_id);

CREATE TRIGGER knowledge_import_no_update BEFORE UPDATE ON knowledge_import
BEGIN SELECT RAISE(ABORT, 'knowledge_import is immutable'); END;
CREATE TRIGGER knowledge_import_no_delete BEFORE DELETE ON knowledge_import
BEGIN SELECT RAISE(ABORT, 'knowledge_import cannot be deleted'); END;
CREATE TRIGGER knowledge_import_record_no_delete BEFORE DELETE ON knowledge_import_record
BEGIN SELECT RAISE(ABORT, 'knowledge_import_record cannot be deleted'); END;
-- The only allowed change: linking the created card once (item_id NULL → id).
CREATE TRIGGER knowledge_import_record_no_update BEFORE UPDATE ON knowledge_import_record
WHEN OLD.item_id IS NOT NULL
  OR NEW.item_id IS NULL
  OR NEW.import_id IS NOT OLD.import_id
  OR NEW.position IS NOT OLD.position
  OR NEW.raw_text IS NOT OLD.raw_text
  OR NEW.outcome IS NOT OLD.outcome
  OR NEW.message IS NOT OLD.message
  OR NEW.id IS NOT OLD.id
BEGIN SELECT RAISE(ABORT, 'knowledge_import_record is immutable'); END;
