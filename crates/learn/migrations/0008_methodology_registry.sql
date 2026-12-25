-- 0008: methodology registry. Learning engines, methods, assessments, dimensions, session
-- templates and research references are data (seeded in 0009), validated in Rust.
-- Registry rows are never deleted; content types refer to knowledge_card_type keys.

CREATE TABLE evidence_reference (
  id           TEXT PRIMARY KEY NOT NULL,          -- e.g. 'DUNLOSKY-2013'
  authors      TEXT NOT NULL,
  year         INTEGER NOT NULL,
  title        TEXT NOT NULL,
  venue        TEXT NOT NULL DEFAULT '',
  doi          TEXT NOT NULL DEFAULT '',
  url          TEXT NOT NULL DEFAULT '',
  study_type   TEXT NOT NULL CHECK (study_type IN (
                 'meta_analysis', 'systematic_review', 'scoping_review', 'research_review',
                 'experiment', 'framework', 'official_framework', 'book', 'other')),
  population   TEXT NOT NULL DEFAULT '',
  summary      TEXT NOT NULL DEFAULT '',
  verification TEXT NOT NULL CHECK (verification IN ('verified', 'metadata_only', 'unverified')),
  verified_on  TEXT,
  notes        TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE TABLE learning_core_component (
  key         TEXT PRIMARY KEY NOT NULL,
  label       TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  sort_order  INTEGER NOT NULL DEFAULT 1000
) STRICT;

CREATE TABLE learning_technique (
  key                    TEXT PRIMARY KEY NOT NULL,
  label                  TEXT NOT NULL,
  description            TEXT NOT NULL DEFAULT '',
  evidence_strength      TEXT NOT NULL CHECK (evidence_strength IN (
                           'strong', 'moderate', 'limited', 'practical_heuristic', 'experimental')),
  evidence_statement     TEXT NOT NULL DEFAULT '',
  population_limitations TEXT NOT NULL DEFAULT '',
  sort_order             INTEGER NOT NULL DEFAULT 1000
) STRICT;

CREATE TABLE technique_reference (
  technique_key TEXT NOT NULL REFERENCES learning_technique (key),
  reference_id  TEXT NOT NULL REFERENCES evidence_reference (id),
  supports      TEXT NOT NULL DEFAULT '',
  PRIMARY KEY (technique_key, reference_id)
) STRICT;

-- domain_id NULL = the generic engine, used by every domain without an engine of its own.
CREATE TABLE learning_engine (
  id                        TEXT PRIMARY KEY NOT NULL,
  domain_id                 TEXT UNIQUE REFERENCES learning_domain (id),
  label                     TEXT NOT NULL,
  description               TEXT NOT NULL DEFAULT '',
  portfolio_card_types_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(portfolio_card_types_json)),
  sort_order                INTEGER NOT NULL DEFAULT 1000
) STRICT;

CREATE TABLE capability_dimension (
  key         TEXT PRIMARY KEY NOT NULL,
  engine_id   TEXT NOT NULL REFERENCES learning_engine (id),
  label       TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  sort_order  INTEGER NOT NULL DEFAULT 1000
) STRICT;

CREATE TABLE assessment_method (
  key           TEXT PRIMARY KEY NOT NULL,
  engine_id     TEXT NOT NULL REFERENCES learning_engine (id),
  label         TEXT NOT NULL,
  kind          TEXT NOT NULL CHECK (kind IN ('self_rating', 'auto_check', 'rubric', 'reference_scales')),
  description   TEXT NOT NULL DEFAULT '',
  criteria_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(criteria_json)),
  sort_order    INTEGER NOT NULL DEFAULT 1000
) STRICT;

CREATE TABLE practice_method (
  key                    TEXT PRIMARY KEY NOT NULL,
  engine_id              TEXT NOT NULL REFERENCES learning_engine (id),
  label                  TEXT NOT NULL,
  description            TEXT NOT NULL DEFAULT '',
  instructions           TEXT NOT NULL DEFAULT '',
  interaction            TEXT NOT NULL CHECK (interaction IN (
                           'recall', 'cloze', 'choice', 'ordering', 'structured',
                           'multi_response', 'oral', 'log')),
  content_types_json     TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(content_types_json)),
  techniques_json        TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(techniques_json)),
  dimension_key          TEXT NOT NULL REFERENCES capability_dimension (key),
  assessment_key         TEXT NOT NULL REFERENCES assessment_method (key),
  review_compatible      INTEGER NOT NULL DEFAULT 0 CHECK (review_compatible IN (0, 1)),
  evidence_strength      TEXT NOT NULL CHECK (evidence_strength IN (
                           'strong', 'moderate', 'limited', 'practical_heuristic', 'experimental')),
  evidence_statement     TEXT NOT NULL DEFAULT '',
  population_limitations TEXT NOT NULL DEFAULT '',
  implementation_notes   TEXT NOT NULL DEFAULT '',
  params_json            TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(params_json)),
  sort_order             INTEGER NOT NULL DEFAULT 1000
) STRICT;
CREATE INDEX practice_method_engine ON practice_method (engine_id, sort_order);

CREATE TABLE method_reference (
  method_key   TEXT NOT NULL REFERENCES practice_method (key),
  reference_id TEXT NOT NULL REFERENCES evidence_reference (id),
  supports     TEXT NOT NULL DEFAULT '',
  PRIMARY KEY (method_key, reference_id)
) STRICT;

CREATE TABLE session_template (
  key         TEXT PRIMARY KEY NOT NULL,
  engine_id   TEXT NOT NULL REFERENCES learning_engine (id),
  label       TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  steps_json  TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(steps_json)),
  sort_order  INTEGER NOT NULL DEFAULT 1000
) STRICT;

CREATE TRIGGER evidence_reference_no_delete BEFORE DELETE ON evidence_reference
BEGIN SELECT RAISE(ABORT, 'evidence_reference cannot be deleted'); END;
CREATE TRIGGER practice_method_no_delete BEFORE DELETE ON practice_method
BEGIN SELECT RAISE(ABORT, 'practice_method cannot be deleted'); END;
CREATE TRIGGER learning_engine_no_delete BEFORE DELETE ON learning_engine
BEGIN SELECT RAISE(ABORT, 'learning_engine cannot be deleted'); END;
CREATE TRIGGER capability_dimension_no_delete BEFORE DELETE ON capability_dimension
BEGIN SELECT RAISE(ABORT, 'capability_dimension cannot be deleted'); END;
CREATE TRIGGER assessment_method_no_delete BEFORE DELETE ON assessment_method
BEGIN SELECT RAISE(ABORT, 'assessment_method cannot be deleted'); END;
