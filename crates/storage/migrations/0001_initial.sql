-- 0001_initial: user profile, onboarding choices and muscle selection.
-- Single local user: no user_id columns. Catalog ids (equipment, goals, regions) are
-- validated in Rust, so there are no catalog tables and no foreign keys to them.
-- Reversible by dropping these tables (no previous data to migrate).

CREATE TABLE user_profile (
    id                           INTEGER PRIMARY KEY CHECK (id = 1),
    display_name                 TEXT    NOT NULL,
    age_years                    INTEGER NOT NULL CHECK (age_years BETWEEN 16 AND 100),
    age_recorded_at              TEXT    NOT NULL,
    sex                          TEXT    NULL CHECK (sex IN ('female', 'male')),
    height_m                     REAL    NOT NULL CHECK (height_m BETWEEN 1.0 AND 2.5),
    body_mass_kg                 REAL    NOT NULL CHECK (body_mass_kg BETWEEN 30.0 AND 300.0),
    waist_circumference_m        REAL    NULL CHECK (waist_circumference_m BETWEEN 0.4 AND 2.0),
    training_experience          TEXT    NOT NULL,
    preferred_session_duration_s INTEGER NOT NULL,
    max_session_duration_s       INTEGER NOT NULL,
    onboarding_completed_at      TEXT    NOT NULL,
    created_at                   TEXT    NOT NULL,
    updated_at                   TEXT    NOT NULL
) STRICT;

CREATE TABLE user_equipment (
    equipment_id TEXT PRIMARY KEY
) STRICT;

CREATE TABLE user_goal (
    goal_id    TEXT    PRIMARY KEY,
    is_primary INTEGER NOT NULL CHECK (is_primary IN (0, 1))
) STRICT;

CREATE UNIQUE INDEX user_goal_single_primary ON user_goal (is_primary) WHERE is_primary = 1;

CREATE TABLE user_available_day (
    weekday INTEGER PRIMARY KEY CHECK (weekday BETWEEN 1 AND 7)
) STRICT;

CREATE TABLE user_muscle_selection (
    region_id   TEXT PRIMARY KEY,
    selected_at TEXT NOT NULL
) STRICT;
