-- Personal marks written down by hand: one working set done outside a logged workout.
-- They feed the evolution of the exercise and its estimated 1RM, never volume or history.
CREATE TABLE exercise_mark (
    id           INTEGER PRIMARY KEY,
    exercise_id  TEXT NOT NULL,
    performed_at TEXT NOT NULL CHECK (length(performed_at) = 20),
    performed_on TEXT NOT NULL CHECK (length(performed_on) = 10),
    load_kg      REAL NULL CHECK (load_kg IS NULL OR (load_kg > 0 AND load_kg <= 1000)),
    reps         INTEGER NULL CHECK (reps IS NULL OR reps BETWEEN 1 AND 100),
    duration_s   INTEGER NULL CHECK (duration_s IS NULL OR duration_s BETWEEN 1 AND 3600),
    rir          INTEGER NULL CHECK (rir IS NULL OR rir BETWEEN 0 AND 10),
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL,
    CHECK ((reps IS NULL) <> (duration_s IS NULL))
) STRICT;

CREATE INDEX exercise_mark_exercise ON exercise_mark (exercise_id, performed_at);
