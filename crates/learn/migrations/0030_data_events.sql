-- Fase 10: registro append-only de exportaciones, copias, restauraciones y borrados.
-- No guarda contenido de los datos: solo el tipo de evento, la fecha y detalles mínimos.
CREATE TABLE data_event (
  id          INTEGER PRIMARY KEY,
  kind        TEXT NOT NULL CHECK (kind IN ('export', 'backup', 'restore', 'audio_deleted', 'data_reset')),
  detail_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(detail_json)),
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX data_event_kind ON data_event (kind, id);
CREATE TRIGGER data_event_no_update BEFORE UPDATE ON data_event
BEGIN SELECT RAISE(ABORT, 'data_event is immutable'); END;
CREATE TRIGGER data_event_no_delete BEFORE DELETE ON data_event
BEGIN SELECT RAISE(ABORT, 'data_event is immutable'); END;
