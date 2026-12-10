-- Per-metric targets of the performance dashboard. Additive: only a new table.
-- Editing archives the active target and inserts a new one (history is kept).
CREATE TABLE metric_target (
    id          INTEGER PRIMARY KEY,
    target_kind TEXT NOT NULL CHECK (target_kind IN ('assessment', 'exercise-e1rm')),
    ref_id      TEXT NOT NULL CHECK (length(ref_id) BETWEEN 1 AND 64),
    side        TEXT NOT NULL DEFAULT 'none' CHECK (side IN ('none', 'left', 'right')),
    value_si    REAL NOT NULL,
    baseline_si REAL NULL,
    due_date    TEXT NULL CHECK (due_date IS NULL OR length(due_date) = 10),
    created_at  TEXT NOT NULL,
    archived_at TEXT NULL
) STRICT;

CREATE UNIQUE INDEX metric_target_one_active
    ON metric_target (target_kind, ref_id, side) WHERE archived_at IS NULL;
