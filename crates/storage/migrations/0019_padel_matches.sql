-- 0019_padel_matches: what a padel entry of the calendar knows as a match. Additive: reversible by
-- dropping the table and setting user_version back to 18. Its description is the note of the entry
-- and its hour, the island of the week.

CREATE TABLE padel_match (
    calendar_entry_id INTEGER PRIMARY KEY REFERENCES calendar_entry (id) ON DELETE CASCADE,
    opponents         TEXT NULL CHECK (length(trim(opponents)) BETWEEN 1 AND 120),
    -- From the user's side; NULL until there is a result.
    outcome           TEXT NULL CHECK (outcome IN ('won', 'lost', 'draw')),
    -- Games of each set, the user's first: "6-4 3-6 7-5". Checked in Rust.
    sets              TEXT NULL CHECK (length(sets) >= 3),
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    CHECK (sets IS NULL OR outcome IS NOT NULL)
) STRICT;
