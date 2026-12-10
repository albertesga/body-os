-- 0002_exercises: user's own exercises, favorites and exercise selection with history.
-- The exercise catalog is bundled JSON (data/exercises/catalog.json), not tables, so
-- catalog updates never touch these rows. Catalog ids are validated in Rust; there
-- are no foreign keys to them. Additive: does not modify 0001 tables. Reversible by
-- dropping these five tables and setting user_version back to 1.

CREATE TABLE custom_exercise (
    id                TEXT PRIMARY KEY CHECK (id LIKE 'custom-%'),
    name              TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 320),
    pattern           TEXT NOT NULL,
    level             TEXT NOT NULL,
    prescription_kind TEXT NOT NULL,
    notes             TEXT NULL,
    based_on          TEXT NULL,
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    archived_at       TEXT NULL
) STRICT;

CREATE TABLE custom_exercise_muscle (
    exercise_id   TEXT NOT NULL REFERENCES custom_exercise (id) ON DELETE CASCADE,
    muscle_id     TEXT NOT NULL,
    participation TEXT NOT NULL CHECK (participation IN ('primary', 'secondary', 'stabilizer')),
    PRIMARY KEY (exercise_id, muscle_id)
) STRICT;

CREATE TABLE custom_exercise_equipment (
    exercise_id TEXT NOT NULL REFERENCES custom_exercise (id) ON DELETE CASCADE,
    equipment   TEXT NOT NULL,
    PRIMARY KEY (exercise_id, equipment)
) STRICT;

CREATE TABLE exercise_favorite (
    exercise_id TEXT PRIMARY KEY,
    created_at  TEXT NOT NULL
) STRICT;

-- One row per period. Changing role or removing an exercise closes the row
-- (ended_at); rows are never deleted, so history survives every change.
CREATE TABLE user_exercise_selection (
    id              INTEGER PRIMARY KEY,
    muscle_id       TEXT NOT NULL,
    exercise_id     TEXT NOT NULL,
    role            TEXT NOT NULL CHECK (role IN ('reference', 'secondary', 'alternative')),
    alternative_for TEXT NULL,
    started_at      TEXT NOT NULL,
    ended_at        TEXT NULL
) STRICT;

CREATE UNIQUE INDEX user_exercise_selection_active
    ON user_exercise_selection (muscle_id, exercise_id) WHERE ended_at IS NULL;
CREATE UNIQUE INDEX user_exercise_selection_one_reference
    ON user_exercise_selection (muscle_id) WHERE role = 'reference' AND ended_at IS NULL;
CREATE INDEX user_exercise_selection_muscle ON user_exercise_selection (muscle_id, started_at);
