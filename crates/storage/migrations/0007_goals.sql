-- 0007_goals: long-term goals, skill progressions, attempts, media and history.
-- Additive: reversible by dropping these six tables (and their triggers and indexes)
-- and setting user_version back to 6. Performance goals point to a destination of
-- metric_target (kind, ref_id, side), never to one row, so editing a target in the
-- dashboard keeps them in step. Values SI, instants ISO 8601 UTC, dates local.

CREATE TABLE goal (
    id           INTEGER PRIMARY KEY,
    kind         TEXT NOT NULL CHECK (kind IN ('skill','performance','free')),
    title        TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 480),
    category     TEXT NOT NULL CHECK (category IN ('calisthenics','mobility','movement','performance','other')),
    skill_id     TEXT NULL CHECK (skill_id IS NULL OR length(skill_id) BETWEEN 1 AND 64),
    target_kind  TEXT NULL CHECK (target_kind IS NULL OR target_kind IN ('assessment','exercise-e1rm')),
    ref_id       TEXT NULL CHECK (ref_id IS NULL OR length(ref_id) BETWEEN 1 AND 64),
    side         TEXT NOT NULL DEFAULT 'none' CHECK (side IN ('none','left','right')),
    unit         TEXT NULL CHECK (unit IS NULL OR unit IN ('kg','cm','m','s','reps','bpm','ml-kg-min','deg')),
    direction    TEXT NULL CHECK (direction IS NULL OR direction IN ('higher-better','lower-better')),
    start_si     REAL NULL,
    target_si    REAL NULL,
    due_date     TEXT NULL CHECK (due_date IS NULL OR length(due_date) = 10),
    priority     TEXT NOT NULL CHECK (priority IN ('high','medium','low')),
    status       TEXT NOT NULL CHECK (status IN ('active','paused','completed','abandoned')),
    completed_at TEXT NULL,
    created_at   TEXT NOT NULL,
    CHECK (kind <> 'performance' OR (target_kind IS NOT NULL AND ref_id IS NOT NULL)),
    CHECK (kind <> 'free' OR (unit IS NOT NULL AND direction IS NOT NULL AND start_si IS NOT NULL AND target_si IS NOT NULL)),
    CHECK ((status = 'completed') = (completed_at IS NOT NULL))
) STRICT;

CREATE TABLE goal_stage (
    id              INTEGER PRIMARY KEY,
    goal_id         INTEGER NOT NULL REFERENCES goal (id),
    position        INTEGER NOT NULL CHECK (position BETWEEN 1 AND 20),
    name            TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 480),
    criterion_kind  TEXT NULL CHECK (criterion_kind IS NULL OR criterion_kind IN ('seconds','reps')),
    criterion_value REAL NULL CHECK (criterion_value IS NULL OR criterion_value > 0),
    reached_at      TEXT NULL,
    removed_at      TEXT NULL,
    CHECK ((criterion_kind IS NULL) = (criterion_value IS NULL)),
    CHECK (removed_at IS NULL OR reached_at IS NULL)
) STRICT;

CREATE INDEX goal_stage_goal ON goal_stage (goal_id, position);

CREATE TABLE goal_milestone (
    id         INTEGER PRIMARY KEY,
    goal_id    INTEGER NOT NULL REFERENCES goal (id),
    value_si   REAL NOT NULL,
    created_at TEXT NOT NULL,
    removed_at TEXT NULL
) STRICT;

CREATE INDEX goal_milestone_goal ON goal_milestone (goal_id);

CREATE TABLE goal_attempt (
    id           INTEGER PRIMARY KEY,
    goal_id      INTEGER NOT NULL REFERENCES goal (id),
    stage_id     INTEGER NULL REFERENCES goal_stage (id),
    performed_at TEXT NOT NULL CHECK (length(performed_at) = 20),
    performed_on TEXT NOT NULL CHECK (length(performed_on) = 10),
    success      INTEGER NOT NULL CHECK (success IN (0, 1)),
    value_si     REAL NULL,
    duration_s   REAL NULL CHECK (duration_s IS NULL OR duration_s BETWEEN 0 AND 3600),
    notes        TEXT NULL CHECK (notes IS NULL OR length(notes) <= 8000),
    practice     INTEGER NOT NULL CHECK (practice IN (0, 1)),
    created_at   TEXT NOT NULL
) STRICT;

CREATE INDEX goal_attempt_goal ON goal_attempt (goal_id, performed_at);

-- file_name is generated (32 hex + extension); the original name is never stored.
CREATE TABLE goal_media (
    id         INTEGER PRIMARY KEY,
    attempt_id INTEGER NOT NULL REFERENCES goal_attempt (id),
    kind       TEXT NOT NULL CHECK (kind IN ('photo','video')),
    mime       TEXT NOT NULL CHECK (mime IN ('image/jpeg','image/png','image/heic','video/mp4','video/quicktime')),
    file_name  TEXT NOT NULL UNIQUE CHECK (length(file_name) BETWEEN 36 AND 37),
    size_bytes INTEGER NOT NULL CHECK (size_bytes > 0),
    created_at TEXT NOT NULL
) STRICT;

CREATE INDEX goal_media_attempt ON goal_media (attempt_id);

-- History: insert only.
CREATE TABLE goal_event (
    id      INTEGER PRIMARY KEY,
    goal_id INTEGER NOT NULL REFERENCES goal (id),
    at      TEXT NOT NULL,
    kind    TEXT NOT NULL CHECK (kind IN ('created','details-changed','target-changed','stage-reached','stage-unreached','stages-edited','milestones-edited','milestone-reached','status-changed','attempt-recorded','attempt-deleted','media-added','media-removed')),
    label   TEXT NULL CHECK (label IS NULL OR length(label) <= 480),
    from_v  TEXT NULL CHECK (from_v IS NULL OR length(from_v) <= 480),
    to_v    TEXT NULL CHECK (to_v IS NULL OR length(to_v) <= 480)
) STRICT;

CREATE INDEX goal_event_goal ON goal_event (goal_id, at);

CREATE TRIGGER goal_event_no_update BEFORE UPDATE ON goal_event
BEGIN SELECT RAISE(ABORT, 'goal history is append-only'); END;
CREATE TRIGGER goal_event_no_delete BEFORE DELETE ON goal_event
BEGIN SELECT RAISE(ABORT, 'goal history is append-only'); END;
-- Goals are never deleted: they are completed or abandoned.
CREATE TRIGGER goal_no_delete BEFORE DELETE ON goal
BEGIN SELECT RAISE(ABORT, 'goals are never deleted'); END;
