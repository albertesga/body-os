-- Monthly and annual reports. Additive: only a new table. A report is an immutable
-- snapshot (JSON) of the data used, with its generation date: rows are inserted and
-- may be deleted by the user, never updated (enforced by the trigger).
CREATE TABLE report (
    id             INTEGER PRIMARY KEY,
    kind           TEXT NOT NULL CHECK (kind IN ('monthly', 'annual')),
    period         TEXT NOT NULL CHECK (
                       (kind = 'monthly' AND length(period) = 7)
                       OR (kind = 'annual' AND length(period) = 4)),
    generated_at   TEXT NOT NULL,
    format_version INTEGER NOT NULL CHECK (format_version >= 1),
    metric_version INTEGER NOT NULL CHECK (metric_version >= 1),
    snapshot_json  TEXT NOT NULL CHECK (json_valid(snapshot_json))
) STRICT;

CREATE INDEX report_by_period ON report (kind, period, generated_at);

CREATE TRIGGER report_immutable BEFORE UPDATE ON report
BEGIN
    SELECT RAISE(ABORT, 'report is immutable');
END;
