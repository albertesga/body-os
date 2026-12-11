-- 0012_goal_plans: what to train in each phase of a goal (main practice and support
-- exercises with their dose). Additive: reversible by dropping goal_plan_item and
-- goal_plan_seed and setting user_version back to 11. Phases: a stage (skill), the
-- stretch that ends at a numeric milestone, or the last stretch up to the target.
-- Copies of the catalog for goals created before this migration are made in Rust
-- (`seed_goal_plans`), tracked in goal_plan_seed so they run once per goal.

CREATE TABLE goal_plan_item (
    id           INTEGER PRIMARY KEY,
    goal_id      INTEGER NOT NULL REFERENCES goal (id),
    stage_id     INTEGER NULL REFERENCES goal_stage (id),
    milestone_id INTEGER NULL REFERENCES goal_milestone (id),
    phase_final  INTEGER NOT NULL DEFAULT 0 CHECK (phase_final IN (0, 1)),
    position     INTEGER NOT NULL CHECK (position BETWEEN 1 AND 4),
    role         TEXT NOT NULL CHECK (role IN ('practice','support')),
    exercise_id  TEXT NULL CHECK (exercise_id IS NULL OR length(exercise_id) BETWEEN 1 AND 64),
    name         TEXT NULL CHECK (name IS NULL OR length(name) BETWEEN 1 AND 480),
    sets_min     INTEGER NOT NULL CHECK (sets_min BETWEEN 1 AND 10),
    sets_max     INTEGER NOT NULL CHECK (sets_max BETWEEN sets_min AND 10),
    reps_min     INTEGER NULL CHECK (reps_min IS NULL OR reps_min BETWEEN 1 AND 50),
    reps_max     INTEGER NULL CHECK (reps_max IS NULL OR reps_max BETWEEN reps_min AND 50),
    seconds_min  INTEGER NULL CHECK (seconds_min IS NULL OR seconds_min BETWEEN 1 AND 600),
    seconds_max  INTEGER NULL CHECK (seconds_max IS NULL OR seconds_max BETWEEN seconds_min AND 600),
    per_side     INTEGER NOT NULL CHECK (per_side IN (0, 1)),
    rest_s       INTEGER NOT NULL CHECK (rest_s BETWEEN 15 AND 300),
    days_min     INTEGER NOT NULL CHECK (days_min BETWEEN 1 AND 7),
    days_max     INTEGER NOT NULL CHECK (days_max BETWEEN days_min AND 7),
    rir_target   INTEGER NULL CHECK (rir_target IS NULL OR rir_target BETWEEN 0 AND 10),
    -- JSON array of up to 4 cues.
    cues         TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(cues) AND json_array_length(cues) <= 4 AND length(cues) <= 4000),
    basis        TEXT NOT NULL CHECK (basis IN ('catalog','prescription','user')),
    updated_at   TEXT NOT NULL,
    CHECK ((stage_id IS NOT NULL) + (milestone_id IS NOT NULL) + phase_final = 1),
    CHECK ((reps_min IS NULL) = (reps_max IS NULL)),
    CHECK ((seconds_min IS NULL) = (seconds_max IS NULL)),
    CHECK ((reps_min IS NULL) <> (seconds_min IS NULL)),
    CHECK (role <> 'support' OR exercise_id IS NOT NULL),
    CHECK (role <> 'practice' OR exercise_id IS NULL)
) STRICT;

CREATE INDEX goal_plan_item_goal ON goal_plan_item (goal_id);

CREATE TABLE goal_plan_seed (
    goal_id   INTEGER PRIMARY KEY REFERENCES goal (id),
    seeded_at TEXT NOT NULL
) STRICT;
