-- 0005_assessment: Monthly Assessment, independent from training (no reference to
-- workout or calendar tables). Measurements are immutable: triggers reject UPDATE and
-- DELETE; a correction is a new measurement linked in assessment_correction. Values in
-- SI, instants ISO 8601 UTC, performed_on is the local calendar day. Additive:
-- reversible by dropping these tables and triggers and setting user_version back to 4.

CREATE TABLE assessment_custom_metric (
    id           TEXT PRIMARY KEY CHECK (id GLOB 'custom-[0-9]*'),
    display_unit TEXT NOT NULL CHECK (display_unit IN ('kg','cm','m','s','reps','bpm','ml-kg-min','deg','level')),
    direction    TEXT NOT NULL CHECK (direction IN ('higher-better','lower-better','neutral')),
    per_side     INTEGER NOT NULL CHECK (per_side IN (0, 1)),
    archived_at  TEXT NULL,
    created_at   TEXT NOT NULL
) STRICT;

CREATE TABLE assessment_custom_metric_version (
    metric_id  TEXT NOT NULL REFERENCES assessment_custom_metric (id),
    version    INTEGER NOT NULL CHECK (version >= 1),
    name       TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 240),
    category   TEXT NOT NULL CHECK (category IN ('strength-endurance','power-jumps','speed-agility','cardio','mobility','balance-coordination','body-composition','skills-calisthenics')),
    intensity  TEXT NOT NULL CHECK (intensity IN ('max','submax','non-fatiguing')),
    protocol   TEXT NULL CHECK (protocol IS NULL OR length(protocol) <= 8000),
    notes      TEXT NULL CHECK (notes IS NULL OR length(notes) <= 8000),
    created_at TEXT NOT NULL,
    PRIMARY KEY (metric_id, version)
) STRICT;

CREATE TABLE assessment_measurement (
    id                   INTEGER PRIMARY KEY,
    metric_id            TEXT NOT NULL CHECK (length(metric_id) BETWEEN 1 AND 64),
    metric_origin        TEXT NOT NULL CHECK (metric_origin IN ('catalog','custom')),
    metric_version       INTEGER NOT NULL CHECK (metric_version >= 1),
    metric_name          TEXT NOT NULL CHECK (length(metric_name) BETWEEN 1 AND 240),
    display_unit         TEXT NOT NULL CHECK (display_unit IN ('kg','cm','m','s','reps','bpm','ml-kg-min','deg','level')),
    evidence_class       TEXT NOT NULL CHECK (evidence_class IN ('validated','estimate','personal')),
    performed_at         TEXT NOT NULL,
    performed_on         TEXT NOT NULL CHECK (length(performed_on) = 10),
    body_mass_kg         REAL NULL CHECK (body_mass_kg IS NULL OR body_mass_kg BETWEEN 20 AND 400),
    external_load_kg     REAL NULL CHECK (external_load_kg IS NULL OR external_load_kg BETWEEN 0 AND 300),
    grip_type            TEXT NULL CHECK (grip_type IS NULL OR grip_type IN ('pronated','supinated','mixed','straps')),
    timing_method        TEXT NULL CHECK (timing_method IS NULL OR timing_method IN ('photocells','contact-mat','video-app','stopwatch','other')),
    local_time           TEXT NULL,
    warmup_done          INTEGER NULL CHECK (warmup_done IS NULL OR warmup_done IN (0, 1)),
    surface_or_equipment TEXT NULL CHECK (surface_or_equipment IS NULL OR length(surface_or_equipment) <= 2000),
    sleep_quality        INTEGER NULL CHECK (sleep_quality IS NULL OR sleep_quality BETWEEN 1 AND 5),
    hard_training_24h    INTEGER NULL CHECK (hard_training_24h IS NULL OR hard_training_24h IN (0, 1)),
    discomfort           INTEGER NULL CHECK (discomfort IS NULL OR discomfort BETWEEN 0 AND 10),
    discomfort_area      TEXT NULL CHECK (discomfort_area IS NULL OR length(discomfort_area) <= 2000),
    notes                TEXT NULL CHECK (notes IS NULL OR length(notes) <= 2000),
    stopped_for_symptoms INTEGER NOT NULL CHECK (stopped_for_symptoms IN (0, 1)),
    created_at           TEXT NOT NULL
) STRICT;

CREATE INDEX assessment_measurement_metric ON assessment_measurement (metric_id, performed_at);
CREATE INDEX assessment_measurement_day ON assessment_measurement (performed_on);

CREATE TABLE assessment_side_result (
    measurement_id     INTEGER NOT NULL REFERENCES assessment_measurement (id),
    side               TEXT NOT NULL CHECK (side IN ('none','left','right')),
    measurement_source TEXT NOT NULL CHECK (measurement_source IN ('lab','field','manual','wearable','formula','bia-scale')),
    value_kind         TEXT NOT NULL CHECK (value_kind IN ('measured','estimated')),
    value              REAL NULL,
    best               REAL NULL,
    mean               REAL NULL,
    exclusion          TEXT NULL CHECK (exclusion IS NULL OR exclusion IN ('warmup','not-external-load','no-load','no-reps','too-many-reps','far-from-failure')),
    incomplete         INTEGER NOT NULL CHECK (incomplete IN (0, 1)),
    PRIMARY KEY (measurement_id, side)
) STRICT;

CREATE TABLE assessment_attempt (
    measurement_id INTEGER NOT NULL,
    side           TEXT NOT NULL,
    attempt_index  INTEGER NOT NULL CHECK (attempt_index BETWEEN 0 AND 9),
    value          REAL NULL,
    valid          INTEGER NOT NULL CHECK (valid IN (0, 1)),
    stop_reason    TEXT NULL CHECK (stop_reason IS NULL OR stop_reason IN ('symptoms','pain','technique')),
    load_kg        REAL NULL CHECK (load_kg IS NULL OR load_kg BETWEEN 0 AND 600),
    reps           INTEGER NULL CHECK (reps IS NULL OR reps BETWEEN 0 AND 100),
    rir            INTEGER NULL CHECK (rir IS NULL OR rir BETWEEN 0 AND 10),
    PRIMARY KEY (measurement_id, side, attempt_index),
    FOREIGN KEY (measurement_id, side) REFERENCES assessment_side_result (measurement_id, side)
) STRICT;

-- A measurement is corrected at most once; the correction is another measurement.
CREATE TABLE assessment_correction (
    superseded_id INTEGER PRIMARY KEY REFERENCES assessment_measurement (id),
    by_id         INTEGER NOT NULL UNIQUE REFERENCES assessment_measurement (id),
    created_at    TEXT NOT NULL,
    CHECK (superseded_id <> by_id)
) STRICT;

-- Only date, outcome and flagged item ids (JSON array of ids), no free text.
CREATE TABLE assessment_readiness_check (
    id         INTEGER PRIMARY KEY,
    checked_on TEXT NOT NULL CHECK (length(checked_on) = 10),
    outcome    TEXT NOT NULL CHECK (outcome IN ('clear','caution','not-cleared')),
    flagged    TEXT NOT NULL CHECK (json_valid(flagged) AND json_type(flagged) = 'array'),
    created_at TEXT NOT NULL
) STRICT;

CREATE INDEX assessment_readiness_day ON assessment_readiness_check (checked_on, id);

CREATE TRIGGER assessment_measurement_no_update BEFORE UPDATE ON assessment_measurement
BEGIN SELECT RAISE(ABORT, 'assessment results are immutable'); END;
CREATE TRIGGER assessment_measurement_no_delete BEFORE DELETE ON assessment_measurement
BEGIN SELECT RAISE(ABORT, 'assessment results are immutable'); END;
CREATE TRIGGER assessment_side_result_no_update BEFORE UPDATE ON assessment_side_result
BEGIN SELECT RAISE(ABORT, 'assessment results are immutable'); END;
CREATE TRIGGER assessment_side_result_no_delete BEFORE DELETE ON assessment_side_result
BEGIN SELECT RAISE(ABORT, 'assessment results are immutable'); END;
CREATE TRIGGER assessment_attempt_no_update BEFORE UPDATE ON assessment_attempt
BEGIN SELECT RAISE(ABORT, 'assessment results are immutable'); END;
CREATE TRIGGER assessment_attempt_no_delete BEFORE DELETE ON assessment_attempt
BEGIN SELECT RAISE(ABORT, 'assessment results are immutable'); END;
CREATE TRIGGER assessment_correction_no_update BEFORE UPDATE ON assessment_correction
BEGIN SELECT RAISE(ABORT, 'assessment results are immutable'); END;
CREATE TRIGGER assessment_correction_no_delete BEFORE DELETE ON assessment_correction
BEGIN SELECT RAISE(ABORT, 'assessment results are immutable'); END;
CREATE TRIGGER assessment_custom_version_no_update BEFORE UPDATE ON assessment_custom_metric_version
BEGIN SELECT RAISE(ABORT, 'custom metric versions are immutable'); END;
CREATE TRIGGER assessment_custom_version_no_delete BEFORE DELETE ON assessment_custom_metric_version
BEGIN SELECT RAISE(ABORT, 'custom metric versions are immutable'); END;
CREATE TRIGGER assessment_custom_metric_no_delete BEFORE DELETE ON assessment_custom_metric
BEGIN SELECT RAISE(ABORT, 'custom metrics are archived, not deleted'); END;
-- Only archiving may change on a custom metric.
CREATE TRIGGER assessment_custom_metric_only_archive BEFORE UPDATE ON assessment_custom_metric
WHEN NEW.id IS NOT OLD.id OR NEW.display_unit IS NOT OLD.display_unit
  OR NEW.direction IS NOT OLD.direction OR NEW.per_side IS NOT OLD.per_side
  OR NEW.created_at IS NOT OLD.created_at
BEGIN SELECT RAISE(ABORT, 'only archived_at may change'); END;
CREATE TRIGGER assessment_readiness_no_update BEFORE UPDATE ON assessment_readiness_check
BEGIN SELECT RAISE(ABORT, 'readiness checks are immutable'); END;
CREATE TRIGGER assessment_readiness_no_delete BEFORE DELETE ON assessment_readiness_check
BEGIN SELECT RAISE(ABORT, 'readiness checks are immutable'); END;
