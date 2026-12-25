-- 0017: structured transcripts. A transcript stays a source_attachment (kind 'transcript', with its
-- declared origin and untouched original text); its segments are rows here. Segments are immutable
-- and never deleted. A source_excerpt may now carry the time range and the transcript it was
-- selected from. Nothing is downloaded or generated: segments come only from text the user supplied.

CREATE TABLE transcript_segment (
  id            INTEGER PRIMARY KEY,
  attachment_id INTEGER NOT NULL REFERENCES source_attachment (id),
  ordinal       INTEGER NOT NULL CHECK (ordinal >= 0),
  start_seconds INTEGER CHECK (start_seconds IS NULL OR start_seconds >= 0),
  end_seconds   INTEGER CHECK (end_seconds IS NULL OR end_seconds >= 0),
  speaker       TEXT NOT NULL DEFAULT '',
  section       TEXT NOT NULL DEFAULT '',
  text          TEXT NOT NULL CHECK (length(trim(text)) > 0),
  created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  UNIQUE (attachment_id, ordinal),
  CHECK (end_seconds IS NULL OR (start_seconds IS NOT NULL AND end_seconds >= start_seconds))
) STRICT;
CREATE INDEX transcript_segment_start ON transcript_segment (attachment_id, start_seconds);

CREATE TRIGGER transcript_segment_no_update BEFORE UPDATE ON transcript_segment
BEGIN SELECT RAISE(ABORT, 'transcript_segment is immutable'); END;
CREATE TRIGGER transcript_segment_no_delete BEFORE DELETE ON transcript_segment
BEGIN SELECT RAISE(ABORT, 'transcript_segment cannot be deleted'); END;

ALTER TABLE source_excerpt ADD COLUMN start_seconds INTEGER
  CHECK (start_seconds IS NULL OR start_seconds >= 0);
ALTER TABLE source_excerpt ADD COLUMN end_seconds INTEGER
  CHECK (end_seconds IS NULL OR end_seconds >= 0);
ALTER TABLE source_excerpt ADD COLUMN attachment_id INTEGER REFERENCES source_attachment (id);

DROP TRIGGER source_excerpt_only_archive;
CREATE TRIGGER source_excerpt_only_archive BEFORE UPDATE ON source_excerpt
WHEN NEW.source_id IS NOT OLD.source_id OR NEW.text IS NOT OLD.text OR NEW.chapter IS NOT OLD.chapter
  OR NEW.page IS NOT OLD.page OR NEW.notes IS NOT OLD.notes OR NEW.created_at IS NOT OLD.created_at
  OR NEW.start_seconds IS NOT OLD.start_seconds OR NEW.end_seconds IS NOT OLD.end_seconds
  OR NEW.attachment_id IS NOT OLD.attachment_id
BEGIN SELECT RAISE(ABORT, 'source_excerpt is immutable'); END;
