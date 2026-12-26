-- 0018_calendar_sync: the week and the calendar of the Mac. Additive: reversible by dropping the
-- three tables and setting user_version back to 17. Events of other calendars are never stored.

-- One row, from the first time the user connects.
CREATE TABLE calendar_sync (
    id                 INTEGER PRIMARY KEY CHECK (id = 1),
    connected          INTEGER NOT NULL CHECK (connected IN (0, 1)),
    -- The app's own calendar: the only one it writes in. NULL until the user picks it.
    target_calendar_id TEXT NULL,
    publish_study      INTEGER NOT NULL DEFAULT 1 CHECK (publish_study IN (0, 1)),
    publish_meals      INTEGER NOT NULL DEFAULT 0 CHECK (publish_meals IN (0, 1)),
    -- Why it is stopped waiting for the user; NULL while it works.
    paused_reason      TEXT NULL,
    last_sync_at       TEXT NULL,
    -- The calendar was chosen or connected again and not synced since: an event that is not there
    -- is published again, never taken for deleted.
    relinking          INTEGER NOT NULL DEFAULT 0 CHECK (relinking IN (0, 1)),
    -- Time zone of the last sync. The plan keeps civil hours: in another one they are written again.
    zone               TEXT NULL,
    updated_at         TEXT NOT NULL
) STRICT;

-- Calendars shown in the week.
CREATE TABLE calendar_read (
    calendar_id TEXT PRIMARY KEY
) STRICT;

-- Events the app wrote. No foreign key: study and meals live in other databases.
CREATE TABLE calendar_link (
    id           INTEGER PRIMARY KEY,
    kind         TEXT NOT NULL CHECK (kind IN ('island', 'study', 'meal')),
    item_id      INTEGER NOT NULL,
    event_id     TEXT NOT NULL,
    external_id  TEXT NULL,
    -- Content both sides had the last time they agreed.
    title        TEXT NOT NULL,
    date         TEXT NOT NULL CHECK (date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    start_min    INTEGER NOT NULL CHECK (start_min BETWEEN 0 AND 1439),
    duration_min INTEGER NOT NULL CHECK (duration_min BETWEEN 1 AND 1440),
    -- Its event was deleted in the calendar and the item stays in the plan.
    muted        INTEGER NOT NULL DEFAULT 0 CHECK (muted IN (0, 1)),
    updated_at   TEXT NOT NULL,
    UNIQUE (kind, item_id)
) STRICT;
