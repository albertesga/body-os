-- 0017_week_planner: themes and time islands of the week. Additive: reversible by dropping
-- plan_island and plan_theme and setting user_version back to 16.

CREATE TABLE plan_theme (
    id              INTEGER PRIMARY KEY,
    -- Stable id of the themes the app brings; NULL for the user's own.
    key             TEXT NULL UNIQUE CHECK (key IN ('body', 'food', 'learn', 'family')),
    name            TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 24),
    -- Palette id, validated in Rust.
    color           TEXT NOT NULL CHECK (length(color) BETWEEN 1 AND 24),
    weekly_goal_min INTEGER NULL CHECK (weekly_goal_min BETWEEN 15 AND 6000),
    position        INTEGER NOT NULL,
    archived        INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
) STRICT;

INSERT INTO plan_theme (key, name, color, position, created_at, updated_at)
SELECT t.column1, t.column2, t.column3, t.column4, n.now, n.now
FROM (VALUES
        ('body', 'Cuerpo', 'red', 0),
        ('food', 'Comida', 'green', 1),
        ('learn', 'Aprender', 'blue', 2),
        ('family', 'Familia', 'yellow', 3)) AS t,
     (SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now') AS now) AS n;

CREATE TABLE plan_island (
    id                INTEGER PRIMARY KEY,
    -- Local civil date and minutes from local midnight.
    date              TEXT NOT NULL CHECK (date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    start_min         INTEGER NOT NULL CHECK (start_min BETWEEN 0 AND 1425),
    duration_min      INTEGER NOT NULL CHECK (duration_min BETWEEN 15 AND 720),
    theme_id          INTEGER NOT NULL REFERENCES plan_theme (id),
    -- NULL when the island stands for a calendar entry, which owns its title and status.
    title             TEXT NULL,
    note              TEXT NULL,
    done              INTEGER NOT NULL DEFAULT 0 CHECK (done IN (0, 1)),
    calendar_entry_id INTEGER NULL UNIQUE REFERENCES calendar_entry (id) ON DELETE CASCADE,
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    CHECK (start_min + duration_min <= 1440),
    CHECK ((title IS NULL) = (calendar_entry_id IS NOT NULL))
) STRICT;

CREATE INDEX plan_island_date ON plan_island (date);
CREATE INDEX plan_island_theme ON plan_island (theme_id);
