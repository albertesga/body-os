-- 0006: topics and collections (nestable, many-to-many) and the FTS5 search index.

CREATE TABLE knowledge_topic (
  id          INTEGER PRIMARY KEY,
  domain_id   TEXT REFERENCES learning_domain (id), -- NULL = cross-domain topic
  parent_id   INTEGER REFERENCES knowledge_topic (id),
  name        TEXT NOT NULL CHECK (length(trim(name)) > 0),
  norm_name   TEXT NOT NULL,
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  archived_at TEXT,
  CHECK (parent_id IS NULL OR parent_id <> id)
) STRICT;
CREATE UNIQUE INDEX knowledge_topic_sibling_name ON knowledge_topic (ifnull(parent_id, 0), norm_name);

CREATE TABLE knowledge_item_topic (
  item_id  INTEGER NOT NULL REFERENCES knowledge_item (id),
  topic_id INTEGER NOT NULL REFERENCES knowledge_topic (id),
  PRIMARY KEY (item_id, topic_id)
) STRICT;
CREATE INDEX knowledge_item_topic_topic ON knowledge_item_topic (topic_id);

CREATE TABLE knowledge_collection (
  id          INTEGER PRIMARY KEY,
  parent_id   INTEGER REFERENCES knowledge_collection (id),
  name        TEXT NOT NULL CHECK (length(trim(name)) > 0),
  norm_name   TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  archived_at TEXT,
  CHECK (parent_id IS NULL OR parent_id <> id)
) STRICT;
CREATE UNIQUE INDEX knowledge_collection_sibling_name ON knowledge_collection (ifnull(parent_id, 0), norm_name);

CREATE TABLE knowledge_collection_item (
  collection_id INTEGER NOT NULL REFERENCES knowledge_collection (id),
  item_id       INTEGER NOT NULL REFERENCES knowledge_item (id),
  sort_order    INTEGER NOT NULL DEFAULT 0,
  added_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  PRIMARY KEY (collection_id, item_id)
) STRICT;
CREATE INDEX knowledge_collection_item_item ON knowledge_collection_item (item_id);

-- Topics and collections are archived, never deleted.
CREATE TRIGGER knowledge_topic_no_delete BEFORE DELETE ON knowledge_topic
BEGIN SELECT RAISE(ABORT, 'knowledge_topic cannot be deleted; archive it'); END;
CREATE TRIGGER knowledge_collection_no_delete BEFORE DELETE ON knowledge_collection
BEGIN SELECT RAISE(ABORT, 'knowledge_collection cannot be deleted; archive it'); END;

-- Full-text index (rowid = knowledge_item.id), maintained from Rust in the same transaction
-- as every card write. Accent- and case-insensitive.
CREATE VIRTUAL TABLE knowledge_fts USING fts5 (
  title, body, tags,
  tokenize = 'unicode61 remove_diacritics 2'
);
CREATE INDEX knowledge_item_recent ON knowledge_item (last_opened_at);
CREATE INDEX knowledge_item_next_review ON knowledge_item (next_review_at);
