-- Fase 10: instantáneas inmutables de informes e hitos personales (append-only).
CREATE TABLE report_snapshot (
  id                 INTEGER PRIMARY KEY,
  kind               TEXT NOT NULL CHECK (kind IN ('monthly', 'yearly')),
  period_start       TEXT NOT NULL CHECK (period_start GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  period_end         TEXT NOT NULL CHECK (period_end GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  utc_offset_minutes INTEGER NOT NULL,
  schema_version     INTEGER NOT NULL,
  payload_json       TEXT NOT NULL CHECK (json_valid(payload_json)),
  generated_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX report_snapshot_period ON report_snapshot (kind, period_start, id);
CREATE TRIGGER report_snapshot_no_update BEFORE UPDATE ON report_snapshot
BEGIN SELECT RAISE(ABORT, 'report_snapshot is immutable'); END;
CREATE TRIGGER report_snapshot_no_delete BEFORE DELETE ON report_snapshot
BEGIN SELECT RAISE(ABORT, 'report_snapshot is immutable'); END;

-- Personal milestones. A correction is a new row with supersedes_id; nothing is overwritten.
CREATE TABLE milestone (
  id            INTEGER PRIMARY KEY,
  occurred_on   TEXT NOT NULL CHECK (occurred_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]' AND date(occurred_on) = occurred_on),
  title         TEXT NOT NULL CHECK (length(trim(title)) > 0),
  domain_id     TEXT REFERENCES learning_domain (id),
  note          TEXT NOT NULL DEFAULT '',
  supersedes_id INTEGER REFERENCES milestone (id),
  created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX milestone_day ON milestone (occurred_on);
CREATE UNIQUE INDEX milestone_one_correction ON milestone (supersedes_id) WHERE supersedes_id IS NOT NULL;
CREATE TRIGGER milestone_no_update BEFORE UPDATE ON milestone
BEGIN SELECT RAISE(ABORT, 'milestone is immutable; add a correction'); END;
CREATE TRIGGER milestone_no_delete BEFORE DELETE ON milestone
BEGIN SELECT RAISE(ABORT, 'milestone cannot be deleted'); END;
