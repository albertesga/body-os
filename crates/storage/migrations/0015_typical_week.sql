-- 0015_typical_week: exercises changed for a single calendar entry, and occurrences of the
-- weekly pattern removed by hand, so that editing the pattern does not bring them back.
-- Additive: reversible by dropping both tables and setting user_version back to 14.

-- Whole list of one entry: when it has rows, they replace those of its routine that day.
-- Same shape and limits as routine_item.
CREATE TABLE calendar_entry_item (
    entry_id       INTEGER NOT NULL REFERENCES calendar_entry (id) ON DELETE CASCADE,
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
    PRIMARY KEY (entry_id, position),
    CHECK ((reps_min IS NULL) = (reps_max IS NULL)),
    CHECK ((duration_min_s IS NULL) = (duration_max_s IS NULL)),
    CHECK ((reps_min IS NULL) <> (duration_min_s IS NULL))
) STRICT;

CREATE TABLE calendar_pattern_skip (
    pattern_date TEXT NOT NULL CHECK (pattern_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    kind         TEXT NOT NULL CHECK (kind IN ('strength', 'sport', 'cardio', 'mobility', 'test', 'rest')),
    routine_id   INTEGER NULL REFERENCES routine (id),
    title        TEXT NOT NULL
) STRICT;

CREATE INDEX calendar_pattern_skip_date ON calendar_pattern_skip (pattern_date);
