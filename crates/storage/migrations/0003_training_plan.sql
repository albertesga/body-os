-- 0003_training_plan: strength routines with immutable versions, weekly pattern,
-- calendar entries and plan settings. Additive: does not modify 0001/0002 tables.
-- Exercise ids are validated in Rust (the catalog is not in tables). Calendar dates
-- are local civil dates (YYYY-MM-DD); instants stay ISO 8601 UTC.
-- Reversible by dropping these tables and setting user_version back to 2.

CREATE TABLE routine (
    id          INTEGER PRIMARY KEY,
    kind        TEXT NOT NULL CHECK (kind IN ('a', 'b', 'extra')),
    variant_of  INTEGER NULL REFERENCES routine (id),
    created_at  TEXT NOT NULL,
    archived_at TEXT NULL
) STRICT;

-- One row per saved version; rows are never updated.
CREATE TABLE routine_version (
    id                INTEGER PRIMARY KEY,
    routine_id        INTEGER NOT NULL REFERENCES routine (id),
    version           INTEGER NOT NULL CHECK (version >= 1),
    name              TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 240),
    goal              TEXT NOT NULL,
    target_duration_s INTEGER NOT NULL CHECK (target_duration_s BETWEEN 600 AND 10800),
    note              TEXT NULL,
    created_at        TEXT NOT NULL,
    UNIQUE (routine_id, version)
) STRICT;

CREATE TABLE routine_item (
    version_id     INTEGER NOT NULL REFERENCES routine_version (id),
    position       INTEGER NOT NULL CHECK (position >= 0),
    exercise_id    TEXT NOT NULL,
    slot           TEXT NULL,
    proposed       INTEGER NOT NULL CHECK (proposed IN (0, 1)),
    sets           INTEGER NOT NULL CHECK (sets BETWEEN 1 AND 10),
    reps_min       INTEGER NULL CHECK (reps_min BETWEEN 1 AND 50),
    reps_max       INTEGER NULL CHECK (reps_max BETWEEN 1 AND 50),
    duration_min_s INTEGER NULL CHECK (duration_min_s BETWEEN 1 AND 600),
    duration_max_s INTEGER NULL CHECK (duration_max_s BETWEEN 1 AND 600),
    rir_target     INTEGER NULL CHECK (rir_target BETWEEN 0 AND 10),
    rest_s         INTEGER NOT NULL CHECK (rest_s BETWEEN 0 AND 600),
    load_intent    TEXT NULL,
    PRIMARY KEY (version_id, position),
    CHECK ((reps_min IS NULL) = (reps_max IS NULL)),
    CHECK ((duration_min_s IS NULL) = (duration_max_s IS NULL)),
    CHECK ((reps_min IS NULL) <> (duration_min_s IS NULL))
) STRICT;

CREATE TABLE weekly_pattern (
    weekday    INTEGER NOT NULL CHECK (weekday BETWEEN 1 AND 7),
    position   INTEGER NOT NULL CHECK (position >= 0),
    kind       TEXT NOT NULL CHECK (kind IN ('strength', 'sport', 'cardio', 'mobility', 'test', 'rest')),
    routine_id INTEGER NULL REFERENCES routine (id),
    title      TEXT NULL,
    duration_s INTEGER NULL CHECK (duration_s BETWEEN 60 AND 36000),
    PRIMARY KEY (weekday, position),
    CHECK ((kind = 'strength') = (routine_id IS NOT NULL))
) STRICT;

CREATE TABLE calendar_entry (
    id                 INTEGER PRIMARY KEY,
    date               TEXT NOT NULL CHECK (date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    kind               TEXT NOT NULL CHECK (kind IN ('strength', 'sport', 'cardio', 'mobility', 'test', 'rest')),
    routine_id         INTEGER NULL REFERENCES routine (id),
    routine_version_id INTEGER NULL REFERENCES routine_version (id),
    title              TEXT NOT NULL,
    planned_duration_s INTEGER NULL CHECK (planned_duration_s BETWEEN 60 AND 36000),
    status             TEXT NOT NULL CHECK (status IN ('pending', 'completed', 'skipped')),
    from_pattern       INTEGER NOT NULL CHECK (from_pattern IN (0, 1)),
    moved_manually     INTEGER NOT NULL CHECK (moved_manually IN (0, 1)),
    pattern_date       TEXT NULL,
    note               TEXT NULL,
    created_at         TEXT NOT NULL,
    updated_at         TEXT NOT NULL,
    completed_at       TEXT NULL,
    CHECK ((kind = 'strength') = (routine_id IS NOT NULL))
) STRICT;

CREATE INDEX calendar_entry_date ON calendar_entry (date);

CREATE TABLE plan_settings (
    id              INTEGER PRIMARY KEY CHECK (id = 1),
    indirect_factor REAL NOT NULL CHECK (indirect_factor BETWEEN 0 AND 1),
    -- Last date the weekly pattern was expanded to (YYYY-MM-DD), NULL if never.
    pattern_horizon TEXT NULL
) STRICT;

INSERT INTO plan_settings (id, indirect_factor, pattern_horizon) VALUES (1, 0.5, NULL);
