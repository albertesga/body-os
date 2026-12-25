-- 0013: card candidates extracted from a learning source. Generated deterministically from text the
-- user wrote in the source; a card is created only when the user approves a candidate.
-- Candidates are never deleted; an approved candidate is final.

CREATE TABLE extraction_candidate (
  id           INTEGER PRIMARY KEY,
  source_id    INTEGER NOT NULL REFERENCES knowledge_source (id),
  origin_kind  TEXT NOT NULL CHECK (origin_kind IN ('concept', 'excerpt', 'timestamp', 'manual')),
  origin_key   TEXT NOT NULL,
  excerpt_id   INTEGER REFERENCES source_excerpt (id),
  timestamp_id INTEGER REFERENCES video_timestamp (id),
  title        TEXT NOT NULL CHECK (length(trim(title)) > 0),
  body         TEXT NOT NULL DEFAULT '',
  status       TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'approved', 'rejected')),
  item_id      INTEGER REFERENCES knowledge_item (id),
  created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  decided_at   TEXT,
  CHECK ((status = 'approved') = (item_id IS NOT NULL)),
  UNIQUE (source_id, origin_kind, origin_key)
) STRICT;
CREATE INDEX extraction_candidate_source ON extraction_candidate (source_id, status);

CREATE TRIGGER extraction_candidate_no_delete BEFORE DELETE ON extraction_candidate
BEGIN SELECT RAISE(ABORT, 'extraction_candidate cannot be deleted'); END;
CREATE TRIGGER extraction_candidate_approved_is_final BEFORE UPDATE ON extraction_candidate
WHEN OLD.status = 'approved'
BEGIN SELECT RAISE(ABORT, 'approved extraction_candidate is final'); END;
CREATE TRIGGER extraction_candidate_origin_immutable BEFORE UPDATE ON extraction_candidate
WHEN NEW.source_id IS NOT OLD.source_id OR NEW.origin_kind IS NOT OLD.origin_kind
  OR NEW.origin_key IS NOT OLD.origin_key OR NEW.excerpt_id IS NOT OLD.excerpt_id
  OR NEW.timestamp_id IS NOT OLD.timestamp_id OR NEW.created_at IS NOT OLD.created_at
BEGIN SELECT RAISE(ABORT, 'extraction_candidate origin is immutable'); END;
