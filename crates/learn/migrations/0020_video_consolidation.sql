-- 0020: after-video consolidation. Follow-up reviews of a finished video session and suggestions on
-- card proposals (domain, card type, originating session). Nothing is deleted; a follow-up is
-- completed once.

CREATE TABLE video_follow_up (
  id           INTEGER PRIMARY KEY,
  session_id   INTEGER NOT NULL REFERENCES video_session (id),
  -- local calendar date, like the "next review" of a card
  due_on       TEXT NOT NULL CHECK (due_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]' AND date(due_on) = due_on),
  done_at      TEXT,
  answers_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(answers_json)),
  created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX video_follow_up_due ON video_follow_up (due_on) WHERE done_at IS NULL;
CREATE INDEX video_follow_up_session ON video_follow_up (session_id);

CREATE TRIGGER video_follow_up_no_delete BEFORE DELETE ON video_follow_up
BEGIN SELECT RAISE(ABORT, 'video_follow_up cannot be deleted'); END;
CREATE TRIGGER video_follow_up_immutable BEFORE UPDATE ON video_follow_up
WHEN NEW.session_id IS NOT OLD.session_id OR NEW.due_on IS NOT OLD.due_on OR NEW.created_at IS NOT OLD.created_at
  OR OLD.done_at IS NOT NULL
BEGIN SELECT RAISE(ABORT, 'video_follow_up is immutable once completed'); END;

ALTER TABLE extraction_candidate ADD COLUMN suggested_domain_id TEXT REFERENCES learning_domain (id);
ALTER TABLE extraction_candidate ADD COLUMN suggested_type_key TEXT;
ALTER TABLE extraction_candidate ADD COLUMN video_session_id INTEGER REFERENCES video_session (id);
CREATE INDEX extraction_candidate_video_session ON extraction_candidate (video_session_id);
