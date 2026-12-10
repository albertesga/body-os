-- 0004_workout_log: live workout logging. A session is editable while in progress
-- and an immutable historical record once completed or cancelled: triggers reject
-- any UPDATE or DELETE on closed sessions, their exercises, sets and decisions.
-- Each session copies the prescription it started with, so later routine edits
-- never change it. Loads in kg, instants ISO 8601 UTC. Additive: does not modify
-- earlier tables. Reversible by dropping these tables and triggers and setting
-- user_version back to 3.

CREATE TABLE workout_session (
    id                 INTEGER PRIMARY KEY,
    calendar_entry_id  INTEGER NULL REFERENCES calendar_entry (id),
    routine_id         INTEGER NULL REFERENCES routine (id),
    routine_version_id INTEGER NULL REFERENCES routine_version (id),
    title              TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 240),
    planned_duration_s INTEGER NULL CHECK (planned_duration_s BETWEEN 60 AND 36000),
    status             TEXT NOT NULL CHECK (status IN ('in-progress', 'completed', 'cancelled')),
    started_at         TEXT NOT NULL,
    ended_at           TEXT NULL,
    duration_s         INTEGER NULL CHECK (duration_s >= 0),
    note               TEXT NULL CHECK (note IS NULL OR length(note) <= 2000),
    rest_timer_set_id  INTEGER NULL,
    rest_adjust_s      INTEGER NOT NULL DEFAULT 0 CHECK (rest_adjust_s BETWEEN -600 AND 600),
    CHECK ((status = 'in-progress') = (ended_at IS NULL)),
    CHECK ((routine_id IS NULL) = (routine_version_id IS NULL))
) STRICT;

-- At most one session in progress.
CREATE UNIQUE INDEX workout_session_single_open ON workout_session (status) WHERE status = 'in-progress';
CREATE INDEX workout_session_started ON workout_session (started_at);
CREATE INDEX workout_session_entry ON workout_session (calendar_entry_id);

CREATE TABLE workout_exercise (
    id                   INTEGER PRIMARY KEY,
    session_id           INTEGER NOT NULL REFERENCES workout_session (id),
    position             INTEGER NOT NULL CHECK (position >= 0),
    exercise_id          TEXT NOT NULL CHECK (length(exercise_id) BETWEEN 1 AND 64),
    exercise_name        TEXT NOT NULL,
    origin               TEXT NOT NULL CHECK (origin IN ('planned', 'substituted', 'improvised')),
    replaced_exercise_id TEXT NULL,
    status               TEXT NOT NULL CHECK (status IN ('pending', 'done', 'skipped')),
    sets_planned         INTEGER NOT NULL CHECK (sets_planned BETWEEN 1 AND 20),
    reps_min             INTEGER NULL CHECK (reps_min BETWEEN 1 AND 100),
    reps_max             INTEGER NULL CHECK (reps_max BETWEEN 1 AND 100),
    duration_min_s       INTEGER NULL CHECK (duration_min_s BETWEEN 1 AND 3600),
    duration_max_s       INTEGER NULL CHECK (duration_max_s BETWEEN 1 AND 3600),
    rir_target           INTEGER NULL CHECK (rir_target BETWEEN 0 AND 10),
    rest_s               INTEGER NOT NULL CHECK (rest_s BETWEEN 0 AND 3600),
    load_intent          TEXT NULL,
    CHECK ((reps_min IS NULL) = (reps_max IS NULL)),
    CHECK ((duration_min_s IS NULL) = (duration_max_s IS NULL)),
    CHECK ((origin = 'substituted') = (replaced_exercise_id IS NOT NULL))
) STRICT;

CREATE INDEX workout_exercise_session ON workout_exercise (session_id);
CREATE INDEX workout_exercise_exercise ON workout_exercise (exercise_id);

CREATE TABLE workout_set (
    id                  INTEGER PRIMARY KEY,
    workout_exercise_id INTEGER NOT NULL REFERENCES workout_exercise (id),
    set_index           INTEGER NOT NULL CHECK (set_index >= 0),
    is_warmup           INTEGER NOT NULL CHECK (is_warmup IN (0, 1)),
    load_kg             REAL NULL CHECK (load_kg BETWEEN 0 AND 1000),
    reps                INTEGER NULL CHECK (reps BETWEEN 0 AND 100),
    duration_s          INTEGER NULL CHECK (duration_s BETWEEN 1 AND 3600),
    rir                 INTEGER NULL CHECK (rir BETWEEN 0 AND 10),
    rpe                 REAL NULL CHECK (rpe BETWEEN 1 AND 10 AND rpe * 2 = CAST(rpe * 2 AS INTEGER)),
    rest_s              INTEGER NULL CHECK (rest_s BETWEEN 0 AND 3600),
    rest_manual         INTEGER NOT NULL DEFAULT 0 CHECK (rest_manual IN (0, 1)),
    pain                INTEGER NULL CHECK (pain BETWEEN 0 AND 10),
    note                TEXT NULL CHECK (note IS NULL OR length(note) <= 500),
    completed_at        TEXT NULL
) STRICT;

CREATE INDEX workout_set_exercise ON workout_set (workout_exercise_id);

-- What the user did with a recommendation, kept with the session.
CREATE TABLE progression_decision (
    workout_exercise_id INTEGER PRIMARY KEY REFERENCES workout_exercise (id),
    decision            TEXT NOT NULL CHECK (decision IN ('accepted', 'rejected')),
    load_kg             REAL NULL CHECK (load_kg BETWEEN 0 AND 1000),
    reps_target         TEXT NOT NULL,
    decided_at          TEXT NOT NULL
) STRICT;

-- Latest accepted target per exercise (not history: replaced on each acceptance).
CREATE TABLE exercise_target (
    exercise_id       TEXT PRIMARY KEY,
    load_kg           REAL NULL CHECK (load_kg BETWEEN 0 AND 1000),
    reps_target       TEXT NOT NULL,
    source_session_id INTEGER NOT NULL REFERENCES workout_session (id),
    updated_at        TEXT NOT NULL
) STRICT;

CREATE TABLE equipment_increment (
    equipment_id TEXT PRIMARY KEY,
    increment_kg REAL NOT NULL CHECK (increment_kg BETWEEN 0.25 AND 20)
) STRICT;

-- Professional heuristics, editable by the user.
INSERT INTO equipment_increment (equipment_id, increment_kg) VALUES
    ('barbell', 2.5), ('smith', 2.5), ('dumbbell', 2.0), ('machine', 5.0), ('cable', 5.0), ('kettlebell', 4.0);

CREATE TABLE exercise_increment (
    exercise_id  TEXT PRIMARY KEY,
    increment_kg REAL NOT NULL CHECK (increment_kg BETWEEN 0.25 AND 20)
) STRICT;

CREATE TABLE training_settings (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    weight_unit TEXT NOT NULL CHECK (weight_unit IN ('kg', 'lb'))
) STRICT;

INSERT INTO training_settings (id, weight_unit) VALUES (1, 'kg');

-- Immutability of closed sessions.
CREATE TRIGGER workout_session_closed_update BEFORE UPDATE ON workout_session
WHEN OLD.status <> 'in-progress'
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_session_closed_delete BEFORE DELETE ON workout_session
WHEN OLD.status <> 'in-progress'
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_exercise_closed_insert BEFORE INSERT ON workout_exercise
WHEN (SELECT status FROM workout_session WHERE id = NEW.session_id) <> 'in-progress'
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_exercise_closed_update BEFORE UPDATE ON workout_exercise
WHEN (SELECT status FROM workout_session WHERE id = OLD.session_id) <> 'in-progress'
  OR (SELECT status FROM workout_session WHERE id = NEW.session_id) <> 'in-progress'
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_exercise_closed_delete BEFORE DELETE ON workout_exercise
WHEN (SELECT status FROM workout_session WHERE id = OLD.session_id) <> 'in-progress'
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_set_closed_insert BEFORE INSERT ON workout_set
WHEN (SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = NEW.workout_exercise_id) <> 'in-progress'
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_set_closed_update BEFORE UPDATE ON workout_set
WHEN (SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = OLD.workout_exercise_id) <> 'in-progress'
  OR (SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = NEW.workout_exercise_id) <> 'in-progress'
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_set_closed_delete BEFORE DELETE ON workout_set
WHEN (SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = OLD.workout_exercise_id) <> 'in-progress'
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER progression_decision_closed_insert BEFORE INSERT ON progression_decision
WHEN (SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = NEW.workout_exercise_id) <> 'in-progress'
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER progression_decision_closed_update BEFORE UPDATE ON progression_decision
WHEN (SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = OLD.workout_exercise_id) <> 'in-progress'
  OR (SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = NEW.workout_exercise_id) <> 'in-progress'
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER progression_decision_closed_delete BEFORE DELETE ON progression_decision
WHEN (SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = OLD.workout_exercise_id) <> 'in-progress'
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;
