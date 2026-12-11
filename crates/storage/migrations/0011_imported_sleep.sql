-- 0011_imported_sleep: nights of sleep folded from Apple Health exports, and the
-- Apple Health adapter id. Same rules as 0010: imported rows are never updated and can
-- only be deleted together with their batch. Sleep rows are estimates by the device;
-- nothing in the app scores or judges them. No credentials are stored.
-- import_batch is rebuilt because SQLite cannot change a CHECK in place; rows, ids and
-- provenance are copied unchanged. Reversible by restoring a backup (the batch rebuild
-- only widens a CHECK) or dropping imported_sleep and setting user_version back to 10.

CREATE TABLE import_batch_new (
    id          INTEGER PRIMARY KEY,
    adapter_id  TEXT NOT NULL CHECK (adapter_id IN ('csv','json','gpx','tcx','fit','apple_health_export')),
    file_name   TEXT NOT NULL CHECK (length(file_name) BETWEEN 1 AND 255),
    file_sha256 TEXT NOT NULL CHECK (length(file_sha256) = 64),
    file_bytes  INTEGER NOT NULL CHECK (file_bytes >= 0),
    source_name TEXT NOT NULL CHECK (length(source_name) BETWEEN 1 AND 120),
    consent     TEXT NOT NULL CHECK (json_valid(consent) AND json_type(consent) = 'array'),
    mapping     TEXT NULL CHECK (mapping IS NULL OR json_valid(mapping)),
    counts      TEXT NOT NULL CHECK (json_valid(counts)),
    imported_at TEXT NOT NULL,
    first_at    TEXT NULL,
    last_at     TEXT NULL,
    deleted_at  TEXT NULL,
    deleting    INTEGER NOT NULL DEFAULT 0 CHECK (deleting IN (0, 1))
) STRICT;

INSERT INTO import_batch_new
    SELECT id, adapter_id, file_name, file_sha256, file_bytes, source_name, consent, mapping,
           counts, imported_at, first_at, last_at, deleted_at, deleting
    FROM import_batch;

-- Triggers of the child tables read import_batch; SQLite re-checks them on RENAME.
DROP TRIGGER imported_sample_delete_guard;
DROP TRIGGER imported_daily_delete_guard;
DROP TRIGGER imported_activity_delete_guard;
DROP TABLE import_batch;
ALTER TABLE import_batch_new RENAME TO import_batch;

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

CREATE TRIGGER imported_sample_delete_guard BEFORE DELETE ON imported_sample
WHEN (SELECT deleting FROM import_batch WHERE id = OLD.batch_id) = 0
BEGIN SELECT RAISE(ABORT, 'imported data can only be deleted with its batch'); END;
CREATE TRIGGER imported_daily_delete_guard BEFORE DELETE ON imported_daily
WHEN (SELECT deleting FROM import_batch WHERE id = OLD.batch_id) = 0
BEGIN SELECT RAISE(ABORT, 'imported data can only be deleted with its batch'); END;
CREATE TRIGGER imported_activity_delete_guard BEFORE DELETE ON imported_activity
WHEN (SELECT deleting FROM import_batch WHERE id = OLD.batch_id) = 0
BEGIN SELECT RAISE(ABORT, 'imported data can only be deleted with its batch'); END;

-- One row per night (local day of the end of the sleep session) and source. Durations
-- in seconds; stage columns are zero when the source does not record stages.
CREATE TABLE imported_sleep (
    id            INTEGER PRIMARY KEY,
    batch_id      INTEGER NOT NULL REFERENCES import_batch (id),
    local_day     TEXT NOT NULL CHECK (length(local_day) = 10),
    source_name   TEXT NOT NULL CHECK (length(source_name) BETWEEN 1 AND 120),
    in_bed_s      INTEGER NOT NULL CHECK (in_bed_s >= 0),
    asleep_s      INTEGER NOT NULL CHECK (asleep_s >= 0),
    core_s        INTEGER NOT NULL CHECK (core_s >= 0),
    deep_s        INTEGER NOT NULL CHECK (deep_s >= 0),
    rem_s         INTEGER NOT NULL CHECK (rem_s >= 0),
    unspecified_s INTEGER NOT NULL CHECK (unspecified_s >= 0),
    awake_s       INTEGER NOT NULL CHECK (awake_s >= 0),
    sessions      INTEGER NOT NULL CHECK (sessions >= 1),
    natural_key   TEXT NOT NULL UNIQUE CHECK (length(natural_key) = 64)
) STRICT;

CREATE INDEX imported_sleep_day ON imported_sleep (local_day);
CREATE INDEX imported_sleep_batch ON imported_sleep (batch_id);

CREATE TRIGGER imported_sleep_no_update BEFORE UPDATE ON imported_sleep
BEGIN SELECT RAISE(ABORT, 'imported data is immutable'); END;
CREATE TRIGGER imported_sleep_delete_guard BEFORE DELETE ON imported_sleep
WHEN (SELECT deleting FROM import_batch WHERE id = OLD.batch_id) = 0
BEGIN SELECT RAISE(ABORT, 'imported data can only be deleted with its batch'); END;
