-- 0023: scheduler of productive skills (Phase 8). Performance skills (speaking, storytelling,
-- argument building, source analysis, humor, repeated narratives) and production prompts are
-- scheduled by simple performance rules, NOT by FSRS: there is no verified evidence behind recall
-- probabilities for these skills. All factors, the ladder and the limits are configurable conventions.

CREATE TABLE practice_skill (
  key              TEXT PRIMARY KEY NOT NULL,
  label            TEXT NOT NULL,
  description      TEXT NOT NULL DEFAULT '',
  domains_json     TEXT NOT NULL CHECK (json_valid(domains_json)),
  method_keys_json TEXT NOT NULL CHECK (json_valid(method_keys_json)),
  sort_order       INTEGER NOT NULL DEFAULT 1000
) STRICT;
CREATE TRIGGER practice_skill_no_delete BEFORE DELETE ON practice_skill
BEGIN SELECT RAISE(ABORT, 'practice_skill cannot be deleted'); END;

INSERT INTO practice_skill (key, label, description, domains_json, method_keys_json, sort_order) VALUES
  ('speaking', 'Speaking', 'Hablar con fluidez y claridad.', '["english", "rhetoric"]', '["en_speaking", "en_pronunciation", "rh_one_minute"]', 1),
  ('storytelling', 'Storytelling', 'Contar historias con estructura y ritmo.', '["english", "humor"]', '["hu_storytelling", "en_speaking"]', 2),
  ('argument_building', 'Construcción de argumentos', 'Construir, rebatir y defender argumentos.', '["rhetoric"]', '["rh_build_argument", "rh_counterargument", "rh_steelman", "rh_defend_opposite"]', 3),
  ('source_analysis', 'Análisis de fuentes', 'Analizar, contrastar y contextualizar fuentes.', '["history"]', '["hi_source_analysis", "hi_corroboration", "hi_contextualization"]', 4),
  ('humor_generation', 'Generación de humor', 'Producir chistes y material cómico con técnica.', '["humor"]', '["hu_punchlines", "hu_exaggeration", "hu_incongruity", "hu_misdirection", "hu_contrast", "hu_rule_of_three", "hu_callback", "hu_improv"]', 5),
  ('repeated_narratives', 'Narraciones repetidas', 'Repetir la misma narración para ganar fluidez.', '["english", "humor"]', '["en_task_repetition", "hu_storytelling"]', 6);

CREATE TABLE skill_settings (
  id             INTEGER PRIMARY KEY CHECK (id = 1),
  max_per_day    INTEGER NOT NULL DEFAULT 3 CHECK (max_per_day BETWEEN 1 AND 50),
  fail_factor    REAL NOT NULL DEFAULT 0.5 CHECK (fail_factor > 0 AND fail_factor <= 1),
  partial_factor REAL NOT NULL DEFAULT 0.75 CHECK (partial_factor > 0 AND partial_factor <= 1),
  ladder_json    TEXT NOT NULL DEFAULT '[1,3,7,14,30]' CHECK (json_valid(ladder_json)),
  suggest_after  INTEGER NOT NULL DEFAULT 2 CHECK (suggest_after BETWEEN 2 AND 10),
  suggest_ratio  REAL NOT NULL DEFAULT 0.8 CHECK (suggest_ratio > 0 AND suggest_ratio <= 1),
  updated_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
INSERT INTO skill_settings (id) VALUES (1);

CREATE TABLE skill_practice_plan (
  id                   INTEGER PRIMARY KEY,
  skill_key            TEXT NOT NULL REFERENCES practice_skill (key),
  domain_id            TEXT NOT NULL REFERENCES learning_domain (id),
  goal                 TEXT NOT NULL DEFAULT '' CHECK (length(goal) <= 500),
  frequency_per_week   INTEGER NOT NULL CHECK (frequency_per_week BETWEEN 1 AND 7),
  difficulty           INTEGER NOT NULL CHECK (difficulty BETWEEN 1 AND 5),
  assessment_key       TEXT NOT NULL REFERENCES assessment_method (key),
  target_repetitions   INTEGER CHECK (target_repetitions IS NULL OR target_repetitions BETWEEN 2 AND 20),
  reference_attempt_id INTEGER REFERENCES practice_attempt (id),
  status               TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused', 'completed')),
  created_at           TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at           TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX skill_practice_plan_domain ON skill_practice_plan (domain_id, status);
CREATE TRIGGER skill_practice_plan_no_delete BEFORE DELETE ON skill_practice_plan
BEGIN SELECT RAISE(ABORT, 'skill_practice_plan cannot be deleted'); END;

-- Every edit of a plan keeps its previous state.
CREATE TABLE skill_plan_history (
  id            INTEGER PRIMARY KEY,
  plan_id       INTEGER NOT NULL REFERENCES skill_practice_plan (id),
  snapshot_json TEXT NOT NULL CHECK (json_valid(snapshot_json)),
  reason        TEXT NOT NULL DEFAULT '',
  created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE TRIGGER skill_plan_history_no_update BEFORE UPDATE ON skill_plan_history
BEGIN SELECT RAISE(ABORT, 'skill_plan_history is immutable'); END;
CREATE TRIGGER skill_plan_history_no_delete BEFORE DELETE ON skill_plan_history
BEGIN SELECT RAISE(ABORT, 'skill_plan_history is immutable'); END;

-- One row per scheduled practice (of a plan or of a production prompt). Immutable.
CREATE TABLE skill_practice_log (
  id                  INTEGER PRIMARY KEY,
  plan_id             INTEGER REFERENCES skill_practice_plan (id),
  prompt_id           INTEGER REFERENCES retrieval_prompt (id),
  practice_attempt_id INTEGER NOT NULL REFERENCES practice_attempt (id),
  outcome             TEXT NOT NULL CHECK (outcome IN ('success', 'partial', 'fail')),
  rubric_ratio        REAL CHECK (rubric_ratio IS NULL OR rubric_ratio BETWEEN 0 AND 1),
  difficulty          INTEGER CHECK (difficulty IS NULL OR difficulty BETWEEN 1 AND 5),
  occurred_at         TEXT NOT NULL,
  next_due_at         TEXT NOT NULL,
  ladder_step         INTEGER CHECK (ladder_step IS NULL OR ladder_step >= 0),
  reason_json         TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(reason_json)),
  created_at          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  CHECK ((plan_id IS NULL) <> (prompt_id IS NULL))
) STRICT;
CREATE INDEX skill_practice_log_plan ON skill_practice_log (plan_id, occurred_at);
CREATE INDEX skill_practice_log_prompt ON skill_practice_log (prompt_id, occurred_at);
CREATE TRIGGER skill_practice_log_no_update BEFORE UPDATE ON skill_practice_log
BEGIN SELECT RAISE(ABORT, 'skill_practice_log is immutable'); END;
CREATE TRIGGER skill_practice_log_no_delete BEFORE DELETE ON skill_practice_log
BEGIN SELECT RAISE(ABORT, 'skill_practice_log is immutable'); END;
