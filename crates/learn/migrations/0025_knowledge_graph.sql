-- 0025: knowledge graph (Phase 9). Manual typed relationships between nodes (card, topic, source).
-- Nodes are not a new entity: persons, events, concepts, expressions and techniques are cards with
-- that card type. Derived relationships are computed from existing data and never stored here.
-- A relationship is never deleted: removal sets removed_at, and every change keeps a history row.

CREATE TABLE graph_link (
  id            INTEGER PRIMARY KEY,
  from_kind     TEXT NOT NULL CHECK (from_kind IN ('card', 'topic', 'source')),
  from_id       INTEGER NOT NULL,
  to_kind       TEXT NOT NULL CHECK (to_kind IN ('card', 'topic', 'source')),
  to_id         INTEGER NOT NULL,
  relation_type TEXT NOT NULL CHECK (relation_type IN (
                  'related_to', 'part_of', 'influenced_by', 'example_of', 'opposite_of',
                  'occurred_before', 'caused_by', 'derived_from', 'used_in', 'associated_with')),
  explanation   TEXT NOT NULL DEFAULT '' CHECK (length(explanation) <= 1000),
  created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  removed_at    TEXT,
  CHECK (NOT (from_kind = to_kind AND from_id = to_id))
) STRICT;
CREATE UNIQUE INDEX graph_link_active ON graph_link (from_kind, from_id, to_kind, to_id, relation_type)
  WHERE removed_at IS NULL;
CREATE INDEX graph_link_from ON graph_link (from_kind, from_id);
CREATE INDEX graph_link_to ON graph_link (to_kind, to_id);
CREATE TRIGGER graph_link_no_delete BEFORE DELETE ON graph_link
BEGIN SELECT RAISE(ABORT, 'graph_link cannot be deleted; remove it'); END;

CREATE TABLE graph_link_history (
  id            INTEGER PRIMARY KEY,
  link_id       INTEGER NOT NULL REFERENCES graph_link (id),
  change_kind   TEXT NOT NULL CHECK (change_kind IN ('create', 'edit', 'remove')),
  from_kind     TEXT NOT NULL,
  from_id       INTEGER NOT NULL,
  to_kind       TEXT NOT NULL,
  to_id         INTEGER NOT NULL,
  relation_type TEXT NOT NULL,
  explanation   TEXT NOT NULL,
  created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX graph_link_history_link ON graph_link_history (link_id, id);
CREATE TRIGGER graph_link_history_no_update BEFORE UPDATE ON graph_link_history
BEGIN SELECT RAISE(ABORT, 'graph_link_history is immutable'); END;
CREATE TRIGGER graph_link_history_no_delete BEFORE DELETE ON graph_link_history
BEGIN SELECT RAISE(ABORT, 'graph_link_history is immutable'); END;
