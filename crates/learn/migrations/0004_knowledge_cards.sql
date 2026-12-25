-- 0004: knowledge library core. Card types are data (fields_json), not schema.
-- History is append-only: items are archived, never deleted; versions, sources, citations,
-- evidence, applications and status changes cannot be deleted (and most cannot be updated).

CREATE TABLE knowledge_card_type (
  id          INTEGER PRIMARY KEY,
  domain_id   TEXT REFERENCES learning_domain (id), -- NULL = available in every domain
  key         TEXT NOT NULL,
  label       TEXT NOT NULL,
  fields_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(fields_json)),
  is_builtin  INTEGER NOT NULL DEFAULT 0 CHECK (is_builtin IN (0, 1)),
  sort_order  INTEGER NOT NULL DEFAULT 1000,
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  archived_at TEXT
) STRICT;
CREATE UNIQUE INDEX knowledge_card_type_key ON knowledge_card_type (ifnull(domain_id, ''), key);

CREATE TABLE knowledge_item (
  id                     INTEGER PRIMARY KEY,
  uid                    TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
  domain_id              TEXT NOT NULL REFERENCES learning_domain (id),
  card_type_id           INTEGER NOT NULL REFERENCES knowledge_card_type (id),
  subcategory_option_id  INTEGER REFERENCES domain_option (id),
  title                  TEXT NOT NULL CHECK (length(trim(title)) > 0),
  short_definition       TEXT NOT NULL DEFAULT '',
  explanation            TEXT NOT NULL DEFAULT '',
  own_explanation        TEXT NOT NULL DEFAULT '',
  context                TEXT NOT NULL DEFAULT '',
  notes                  TEXT NOT NULL DEFAULT '',
  related_concepts_json  TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(related_concepts_json)),
  type_fields_json       TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(type_fields_json)),
  personal_example       TEXT NOT NULL DEFAULT '',
  real_world_application TEXT NOT NULL DEFAULT '',
  writing_application    TEXT NOT NULL DEFAULT '',
  speaking_application   TEXT NOT NULL DEFAULT '',
  related_skills_json    TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(related_skills_json)),
  status                 TEXT NOT NULL DEFAULT 'captured' CHECK (status IN (
                           'captured', 'needs_organization', 'understanding', 'practiced',
                           'retrieved', 'applied', 'consolidating', 'consolidated')),
  difficulty             INTEGER CHECK (difficulty IS NULL OR difficulty BETWEEN 1 AND 5),
  confidence             INTEGER CHECK (confidence IS NULL OR confidence BETWEEN 1 AND 5),
  review_state           TEXT NOT NULL DEFAULT 'new' CHECK (review_state IN ('new', 'learning', 'review', 'suspended')),
  next_review_at         TEXT,
  is_favorite            INTEGER NOT NULL DEFAULT 0 CHECK (is_favorite IN (0, 1)),
  last_opened_at         TEXT,
  current_version        INTEGER NOT NULL DEFAULT 1,
  created_at             TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at             TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  archived_at            TEXT
) STRICT;
CREATE INDEX knowledge_item_domain ON knowledge_item (domain_id, updated_at);
CREATE INDEX knowledge_item_type ON knowledge_item (card_type_id);

CREATE TABLE knowledge_item_version (
  id           INTEGER PRIMARY KEY,
  item_id      INTEGER NOT NULL REFERENCES knowledge_item (id),
  version_no   INTEGER NOT NULL CHECK (version_no >= 1),
  change_kind  TEXT NOT NULL CHECK (change_kind IN ('create', 'edit', 'restore', 'import')),
  payload_json TEXT NOT NULL CHECK (json_valid(payload_json)),
  created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  UNIQUE (item_id, version_no)
) STRICT;

CREATE TABLE knowledge_tag (
  id         INTEGER PRIMARY KEY,
  name       TEXT NOT NULL,
  norm_name  TEXT NOT NULL UNIQUE, -- lowercase, accent-free (computed in Rust)
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE knowledge_item_tag (
  item_id INTEGER NOT NULL REFERENCES knowledge_item (id),
  tag_id  INTEGER NOT NULL REFERENCES knowledge_tag (id),
  PRIMARY KEY (item_id, tag_id)
) STRICT;
CREATE INDEX knowledge_item_tag_tag ON knowledge_item_tag (tag_id);

CREATE TABLE knowledge_source (
  id                INTEGER PRIMARY KEY,
  kind              TEXT NOT NULL CHECK (kind IN (
                      'book', 'video', 'article', 'website', 'podcast', 'course',
                      'conversation', 'personal', 'other')),
  title             TEXT NOT NULL CHECK (length(trim(title)) > 0),
  author            TEXT NOT NULL DEFAULT '',
  url               TEXT NOT NULL DEFAULT '',
  publisher         TEXT NOT NULL DEFAULT '',
  published_on      TEXT NOT NULL DEFAULT '',
  reliability_notes TEXT NOT NULL DEFAULT '',
  created_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  archived_at       TEXT
) STRICT;

CREATE TABLE knowledge_item_source (
  id                INTEGER PRIMARY KEY,
  item_id           INTEGER NOT NULL REFERENCES knowledge_item (id),
  source_id         INTEGER NOT NULL REFERENCES knowledge_source (id),
  page              TEXT NOT NULL DEFAULT '',
  timestamp_seconds INTEGER CHECK (timestamp_seconds IS NULL OR timestamp_seconds >= 0),
  excerpt           TEXT NOT NULL DEFAULT '',
  captured_at       TEXT,
  notes             TEXT NOT NULL DEFAULT '',
  created_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  removed_at        TEXT
) STRICT;
CREATE INDEX knowledge_item_source_item ON knowledge_item_source (item_id);
CREATE INDEX knowledge_item_source_source ON knowledge_item_source (source_id);

CREATE TABLE knowledge_example (
  id          INTEGER PRIMARY KEY,
  item_id     INTEGER NOT NULL REFERENCES knowledge_item (id),
  kind        TEXT NOT NULL CHECK (kind IN ('example', 'counterexample', 'sentence', 'own')),
  text        TEXT NOT NULL CHECK (length(trim(text)) > 0),
  translation TEXT NOT NULL DEFAULT '',
  sort_order  INTEGER NOT NULL DEFAULT 0,
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  archived_at TEXT
) STRICT;
CREATE INDEX knowledge_example_item ON knowledge_example (item_id);

CREATE TABLE knowledge_question (
  id          INTEGER PRIMARY KEY,
  item_id     INTEGER NOT NULL REFERENCES knowledge_item (id),
  kind        TEXT NOT NULL CHECK (kind IN ('question', 'practice_task')),
  prompt      TEXT NOT NULL CHECK (length(trim(prompt)) > 0),
  answer      TEXT NOT NULL DEFAULT '',
  sort_order  INTEGER NOT NULL DEFAULT 0,
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  archived_at TEXT
) STRICT;
CREATE INDEX knowledge_question_item ON knowledge_question (item_id);

-- Bidirectional link stored once: low_id < high_id.
CREATE TABLE knowledge_relation (
  low_id     INTEGER NOT NULL REFERENCES knowledge_item (id),
  high_id    INTEGER NOT NULL REFERENCES knowledge_item (id),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  removed_at TEXT,
  PRIMARY KEY (low_id, high_id),
  CHECK (low_id < high_id)
) STRICT;
CREATE INDEX knowledge_relation_high ON knowledge_relation (high_id);

CREATE TABLE knowledge_evidence (
  id          INTEGER PRIMARY KEY,
  item_id     INTEGER NOT NULL REFERENCES knowledge_item (id),
  kind        TEXT NOT NULL CHECK (kind IN ('practice', 'retrieval')),
  outcome     TEXT CHECK (outcome IS NULL OR outcome IN ('success', 'partial', 'fail')),
  notes       TEXT NOT NULL DEFAULT '',
  occurred_at TEXT NOT NULL,
  origin      TEXT NOT NULL DEFAULT 'manual' CHECK (origin IN ('manual', 'review', 'import')),
  corrects_id INTEGER REFERENCES knowledge_evidence (id),
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  CHECK ((kind = 'retrieval') = (outcome IS NOT NULL))
) STRICT;
CREATE INDEX knowledge_evidence_item ON knowledge_evidence (item_id, occurred_at);

CREATE TABLE knowledge_application (
  id          INTEGER PRIMARY KEY,
  item_id     INTEGER NOT NULL REFERENCES knowledge_item (id),
  kind        TEXT NOT NULL CHECK (kind IN ('personal', 'real_world', 'writing', 'speaking', 'other')),
  description TEXT NOT NULL CHECK (length(trim(description)) > 0),
  occurred_on TEXT NOT NULL,
  corrects_id INTEGER REFERENCES knowledge_application (id),
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX knowledge_application_item ON knowledge_application (item_id);

CREATE TABLE knowledge_status_history (
  id            INTEGER PRIMARY KEY,
  item_id       INTEGER NOT NULL REFERENCES knowledge_item (id),
  from_status   TEXT,
  to_status     TEXT NOT NULL,
  reason        TEXT NOT NULL DEFAULT '',
  evidence_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(evidence_json)),
  created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX knowledge_status_history_item ON knowledge_status_history (item_id);

-- No deletion of knowledge or its history.
CREATE TRIGGER knowledge_item_no_delete BEFORE DELETE ON knowledge_item
BEGIN SELECT RAISE(ABORT, 'knowledge_item cannot be deleted; archive it'); END;
CREATE TRIGGER knowledge_source_no_delete BEFORE DELETE ON knowledge_source
BEGIN SELECT RAISE(ABORT, 'knowledge_source cannot be deleted; archive it'); END;
CREATE TRIGGER knowledge_item_source_no_delete BEFORE DELETE ON knowledge_item_source
BEGIN SELECT RAISE(ABORT, 'knowledge_item_source cannot be deleted; mark it removed'); END;
CREATE TRIGGER knowledge_example_no_delete BEFORE DELETE ON knowledge_example
BEGIN SELECT RAISE(ABORT, 'knowledge_example cannot be deleted; archive it'); END;
CREATE TRIGGER knowledge_question_no_delete BEFORE DELETE ON knowledge_question
BEGIN SELECT RAISE(ABORT, 'knowledge_question cannot be deleted; archive it'); END;
CREATE TRIGGER knowledge_card_type_no_delete BEFORE DELETE ON knowledge_card_type
BEGIN SELECT RAISE(ABORT, 'knowledge_card_type cannot be deleted; archive it'); END;

-- Immutable records.
CREATE TRIGGER knowledge_item_version_no_update BEFORE UPDATE ON knowledge_item_version
BEGIN SELECT RAISE(ABORT, 'knowledge_item_version is immutable'); END;
CREATE TRIGGER knowledge_item_version_no_delete BEFORE DELETE ON knowledge_item_version
BEGIN SELECT RAISE(ABORT, 'knowledge_item_version is immutable'); END;
CREATE TRIGGER knowledge_evidence_no_update BEFORE UPDATE ON knowledge_evidence
BEGIN SELECT RAISE(ABORT, 'knowledge_evidence is immutable'); END;
CREATE TRIGGER knowledge_evidence_no_delete BEFORE DELETE ON knowledge_evidence
BEGIN SELECT RAISE(ABORT, 'knowledge_evidence is immutable'); END;
CREATE TRIGGER knowledge_application_no_update BEFORE UPDATE ON knowledge_application
BEGIN SELECT RAISE(ABORT, 'knowledge_application is immutable'); END;
CREATE TRIGGER knowledge_application_no_delete BEFORE DELETE ON knowledge_application
BEGIN SELECT RAISE(ABORT, 'knowledge_application is immutable'); END;
CREATE TRIGGER knowledge_status_history_no_update BEFORE UPDATE ON knowledge_status_history
BEGIN SELECT RAISE(ABORT, 'knowledge_status_history is immutable'); END;
CREATE TRIGGER knowledge_status_history_no_delete BEFORE DELETE ON knowledge_status_history
BEGIN SELECT RAISE(ABORT, 'knowledge_status_history is immutable'); END;
-- A citation keeps its data; only its removal mark may change.
CREATE TRIGGER knowledge_item_source_only_removal BEFORE UPDATE ON knowledge_item_source
WHEN NEW.item_id IS NOT OLD.item_id OR NEW.source_id IS NOT OLD.source_id OR NEW.page IS NOT OLD.page
  OR NEW.timestamp_seconds IS NOT OLD.timestamp_seconds OR NEW.excerpt IS NOT OLD.excerpt
  OR NEW.captured_at IS NOT OLD.captured_at OR NEW.notes IS NOT OLD.notes OR NEW.created_at IS NOT OLD.created_at
BEGIN SELECT RAISE(ABORT, 'knowledge_item_source data is immutable'); END;
