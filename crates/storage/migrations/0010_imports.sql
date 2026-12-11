-- 0010_imports: data imported from files exported by other devices and services.
-- Kept apart from manual data on purpose: nothing here references assessment_* or
-- workout_* tables and no import writes to them. Imported rows are never updated; they
-- can only be deleted together with their batch (import_batch.deleting = 1 inside the
-- deleting transaction). Values are SI; the original text and unit are kept next to them.
-- No credentials, tokens or keys are stored. Additive: reversible by dropping these
-- tables and triggers and setting user_version back to 9.

CREATE TABLE import_batch (
    id          INTEGER PRIMARY KEY,
    adapter_id  TEXT NOT NULL CHECK (adapter_id IN ('csv','json','gpx','tcx','fit')),
    -- Base name only, never a path.
    file_name   TEXT NOT NULL CHECK (length(file_name) BETWEEN 1 AND 255),
    file_sha256 TEXT NOT NULL CHECK (length(file_sha256) = 64),
    file_bytes  INTEGER NOT NULL CHECK (file_bytes >= 0),
    source_name TEXT NOT NULL CHECK (length(source_name) BETWEEN 1 AND 120),
    -- Data kinds the user agreed to import (JSON array of ids).
    consent     TEXT NOT NULL CHECK (json_valid(consent) AND json_type(consent) = 'array'),
    mapping     TEXT NULL CHECK (mapping IS NULL OR json_valid(mapping)),
    -- Rows stored and skipped per kind, rejections by reason.
    counts      TEXT NOT NULL CHECK (json_valid(counts)),
    imported_at TEXT NOT NULL,
    first_at    TEXT NULL,
    last_at     TEXT NULL,
    deleted_at  TEXT NULL,
    deleting    INTEGER NOT NULL DEFAULT 0 CHECK (deleting IN (0, 1))
) STRICT;

-- One row per measurement that is not dense (resting heart rate, VO2max, HRV, body mass).
CREATE TABLE imported_sample (
    id          INTEGER PRIMARY KEY,
    batch_id    INTEGER NOT NULL REFERENCES import_batch (id),
    kind        TEXT NOT NULL CHECK (kind IN ('resting_heart_rate','vo2max_estimate','hrv','body_mass')),
    start_at    TEXT NOT NULL,
    end_at      TEXT NULL,
    local_day   TEXT NOT NULL CHECK (length(local_day) = 10),
    value_si    REAL NOT NULL,
    raw_value   TEXT NOT NULL CHECK (length(raw_value) BETWEEN 1 AND 40),
    raw_unit    TEXT NOT NULL CHECK (length(raw_unit) BETWEEN 1 AND 32),
    source_name TEXT NOT NULL CHECK (length(source_name) BETWEEN 1 AND 120),
    hrv_method  TEXT NULL CHECK (hrv_method IS NULL OR hrv_method IN ('sdnn','rmssd')),
    natural_key TEXT NOT NULL UNIQUE CHECK (length(natural_key) = 64),
    CHECK ((kind = 'hrv') = (hrv_method IS NOT NULL))
) STRICT;

CREATE INDEX imported_sample_kind_day ON imported_sample (kind, local_day);
CREATE INDEX imported_sample_batch ON imported_sample (batch_id);

-- Dense kinds: one aggregate per local day and source (sum, or min/mean/max for heart
-- rate). Sources are never added together.
CREATE TABLE imported_daily (
    id           INTEGER PRIMARY KEY,
    batch_id     INTEGER NOT NULL REFERENCES import_batch (id),
    kind         TEXT NOT NULL CHECK (kind IN ('heart_rate','steps','distance_walk_run','active_energy','exercise_time')),
    local_day    TEXT NOT NULL CHECK (length(local_day) = 10),
    source_name  TEXT NOT NULL CHECK (length(source_name) BETWEEN 1 AND 120),
    -- Sum for cumulative kinds, mean for heart rate.
    value_si     REAL NOT NULL,
    min_si       REAL NULL,
    max_si       REAL NULL,
    sample_count INTEGER NOT NULL CHECK (sample_count >= 1),
    raw_unit     TEXT NOT NULL CHECK (length(raw_unit) BETWEEN 1 AND 32),
    natural_key  TEXT NOT NULL UNIQUE CHECK (length(natural_key) = 64)
) STRICT;

CREATE INDEX imported_daily_kind_day ON imported_daily (kind, local_day);
CREATE INDEX imported_daily_batch ON imported_daily (batch_id);

CREATE TABLE imported_activity (
    id          INTEGER PRIMARY KEY,
    batch_id    INTEGER NOT NULL REFERENCES import_batch (id),
    sport       TEXT NOT NULL CHECK (length(sport) BETWEEN 1 AND 40),
    start_at    TEXT NOT NULL,
    local_day   TEXT NOT NULL CHECK (length(local_day) = 10),
    duration_s  REAL NOT NULL CHECK (duration_s > 0),
    distance_m  REAL NULL CHECK (distance_m IS NULL OR distance_m >= 0),
    energy_kj   REAL NULL CHECK (energy_kj IS NULL OR energy_kj >= 0),
    avg_hr      REAL NULL,
    max_hr      REAL NULL,
    ascent_m    REAL NULL CHECK (ascent_m IS NULL OR ascent_m >= 0),
    source_name TEXT NOT NULL CHECK (length(source_name) BETWEEN 1 AND 120),
    origin_note TEXT NULL CHECK (origin_note IS NULL OR length(origin_note) <= 500),
    natural_key TEXT NOT NULL UNIQUE CHECK (length(natural_key) = 64)
) STRICT;

CREATE INDEX imported_activity_start ON imported_activity (start_at);
CREATE INDEX imported_activity_batch ON imported_activity (batch_id);

-- Batches are never deleted; they keep the record that an import existed. Only the
-- deletion mark and the counts can change.
CREATE TRIGGER import_batch_no_delete BEFORE DELETE ON import_batch
BEGIN SELECT RAISE(ABORT, 'import batches are kept as a record'); END;
CREATE TRIGGER import_batch_guard BEFORE UPDATE ON import_batch
WHEN NEW.id IS NOT OLD.id OR NEW.adapter_id IS NOT OLD.adapter_id OR NEW.file_name IS NOT OLD.file_name
  OR NEW.file_sha256 IS NOT OLD.file_sha256 OR NEW.file_bytes IS NOT OLD.file_bytes
  OR NEW.source_name IS NOT OLD.source_name OR NEW.consent IS NOT OLD.consent
  OR NEW.mapping IS NOT OLD.mapping OR NEW.imported_at IS NOT OLD.imported_at
  OR NEW.first_at IS NOT OLD.first_at OR NEW.last_at IS NOT OLD.last_at
  OR OLD.deleted_at IS NOT NULL
BEGIN SELECT RAISE(ABORT, 'import batch provenance is immutable'); END;

CREATE TRIGGER imported_sample_no_update BEFORE UPDATE ON imported_sample
BEGIN SELECT RAISE(ABORT, 'imported data is immutable'); END;
CREATE TRIGGER imported_sample_delete_guard BEFORE DELETE ON imported_sample
WHEN (SELECT deleting FROM import_batch WHERE id = OLD.batch_id) = 0
BEGIN SELECT RAISE(ABORT, 'imported data can only be deleted with its batch'); END;

CREATE TRIGGER imported_daily_no_update BEFORE UPDATE ON imported_daily
BEGIN SELECT RAISE(ABORT, 'imported data is immutable'); END;
CREATE TRIGGER imported_daily_delete_guard BEFORE DELETE ON imported_daily
WHEN (SELECT deleting FROM import_batch WHERE id = OLD.batch_id) = 0
BEGIN SELECT RAISE(ABORT, 'imported data can only be deleted with its batch'); END;

CREATE TRIGGER imported_activity_no_update BEFORE UPDATE ON imported_activity
BEGIN SELECT RAISE(ABORT, 'imported data is immutable'); END;
CREATE TRIGGER imported_activity_delete_guard BEFORE DELETE ON imported_activity
WHEN (SELECT deleting FROM import_batch WHERE id = OLD.batch_id) = 0
BEGIN SELECT RAISE(ABORT, 'imported data can only be deleted with its batch'); END;
