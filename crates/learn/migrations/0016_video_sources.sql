-- 0016: video sources. A VideoSource is a LearningSource (knowledge_source, kind='video') plus a 1:1
-- row with what the video player needs (subtype incl. interview, web or local file, duration,
-- language). knowledge_source.media_kind keeps its CHECK (rebuilding a table referenced by cards,
-- excerpts, timestamps and attachments would put history at risk). The video file itself is never
-- copied: a local video is only a path.

CREATE TABLE video_source (
  source_id        INTEGER PRIMARY KEY REFERENCES knowledge_source (id),
  video_kind       TEXT NOT NULL CHECK (video_kind IN
                     ('youtube', 'documentary', 'lecture', 'talk', 'interview', 'other')),
  location         TEXT NOT NULL CHECK (location IN ('web', 'local')),
  local_path       TEXT NOT NULL DEFAULT '',
  duration_seconds INTEGER CHECK (duration_seconds IS NULL OR duration_seconds > 0),
  language         TEXT NOT NULL DEFAULT '',
  updated_at       TEXT,
  CHECK ((location = 'local') = (length(local_path) > 0))
) STRICT;

-- Existing videos (Phase 4) become web videos with their subtype.
INSERT INTO video_source (source_id, video_kind, location)
SELECT id, CASE media_kind WHEN '' THEN 'other' ELSE media_kind END, 'web'
FROM knowledge_source WHERE kind = 'video';

-- Marks and chapters share video_timestamp; existing rows are marks.
ALTER TABLE video_timestamp ADD COLUMN kind TEXT NOT NULL DEFAULT 'mark'
  CHECK (kind IN ('mark', 'chapter'));

CREATE TRIGGER video_timestamp_chapter_needs_label BEFORE INSERT ON video_timestamp
WHEN NEW.kind = 'chapter' AND length(trim(NEW.label)) = 0
BEGIN SELECT RAISE(ABORT, 'a chapter needs a title'); END;

DROP TRIGGER video_timestamp_only_archive;
CREATE TRIGGER video_timestamp_only_archive BEFORE UPDATE ON video_timestamp
WHEN NEW.source_id IS NOT OLD.source_id OR NEW.seconds IS NOT OLD.seconds OR NEW.label IS NOT OLD.label
  OR NEW.notes IS NOT OLD.notes OR NEW.created_at IS NOT OLD.created_at OR NEW.kind IS NOT OLD.kind
BEGIN SELECT RAISE(ABORT, 'video_timestamp is immutable'); END;
