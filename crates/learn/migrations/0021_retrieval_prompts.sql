-- 0021: question-level retrieval prompts (Phase 8). A card has several prompts, each with its own
-- knowledge state, question type and scheduler. Templates are data: adding a card type or domain
-- needs no schema change. Prompts and templates are never deleted (archived instead).
-- Productive/applied states can never use the FSRS scheduler (CHECK below): there is no verified
-- evidence that FSRS recall probabilities describe performance skills.

CREATE TABLE retrieval_prompt_template (
  key                  TEXT PRIMARY KEY NOT NULL,
  domain_id            TEXT REFERENCES learning_domain (id),            -- NULL = generic
  card_type_keys_json  TEXT CHECK (card_type_keys_json IS NULL OR json_valid(card_type_keys_json)), -- NULL = any type of the domain
  knowledge_state      TEXT NOT NULL CHECK (knowledge_state IN (
                         'recognition', 'meaning_recall', 'form_recall', 'contextual_use',
                         'written_production', 'spoken_production', 'delayed_application')),
  question_type        TEXT NOT NULL CHECK (question_type IN (
                         'free_recall', 'short_answer', 'multiple_choice', 'cloze', 'reverse_recall',
                         'explanation', 'comparison', 'timeline_reconstruction',
                         'argument_reconstruction', 'example_creation')),
  prompt_pattern       TEXT NOT NULL CHECK (length(trim(prompt_pattern)) > 0),
  answer_refs_json     TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(answer_refs_json)),
  requires_json        TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(requires_json)),
  scheduler            TEXT NOT NULL CHECK (scheduler IN ('fsrs', 'skill', 'none')),
  sort_order           INTEGER NOT NULL DEFAULT 1000,
  archived_at          TEXT,
  CHECK (scheduler <> 'fsrs' OR knowledge_state IN (
           'recognition', 'meaning_recall', 'form_recall', 'contextual_use'))
) STRICT;

CREATE TABLE retrieval_prompt (
  id                 INTEGER PRIMARY KEY,
  uid                TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
  item_id            INTEGER NOT NULL REFERENCES knowledge_item (id),
  template_key       TEXT REFERENCES retrieval_prompt_template (key),
  legacy_question_id INTEGER REFERENCES knowledge_question (id),
  knowledge_state    TEXT NOT NULL CHECK (knowledge_state IN (
                       'recognition', 'meaning_recall', 'form_recall', 'contextual_use',
                       'written_production', 'spoken_production', 'delayed_application')),
  question_type      TEXT NOT NULL CHECK (question_type IN (
                       'free_recall', 'short_answer', 'multiple_choice', 'cloze', 'reverse_recall',
                       'explanation', 'comparison', 'timeline_reconstruction',
                       'argument_reconstruction', 'example_creation')),
  prompt             TEXT NOT NULL CHECK (length(trim(prompt)) > 0),
  answer             TEXT NOT NULL DEFAULT '',
  options_json       TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(options_json)),
  context_json       TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(context_json)),
  scheduler          TEXT NOT NULL CHECK (scheduler IN ('fsrs', 'skill', 'none')),
  user_edited        INTEGER NOT NULL DEFAULT 0 CHECK (user_edited IN (0, 1)),
  needs_review       INTEGER NOT NULL DEFAULT 0 CHECK (needs_review IN (0, 1)),
  created_at         TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at         TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  archived_at        TEXT,
  CHECK (scheduler <> 'fsrs' OR knowledge_state IN (
           'recognition', 'meaning_recall', 'form_recall', 'contextual_use')),
  UNIQUE (item_id, template_key)
) STRICT;
CREATE INDEX retrieval_prompt_item ON retrieval_prompt (item_id, archived_at);
CREATE UNIQUE INDEX retrieval_prompt_legacy ON retrieval_prompt (legacy_question_id)
  WHERE legacy_question_id IS NOT NULL;

CREATE TRIGGER retrieval_prompt_no_delete BEFORE DELETE ON retrieval_prompt
BEGIN SELECT RAISE(ABORT, 'retrieval_prompt cannot be deleted; archive it'); END;
CREATE TRIGGER retrieval_prompt_template_no_delete BEFORE DELETE ON retrieval_prompt_template
BEGIN SELECT RAISE(ABORT, 'retrieval_prompt_template cannot be deleted; archive it'); END;
-- A prompt never changes card or origin.
CREATE TRIGGER retrieval_prompt_fixed_origin BEFORE UPDATE ON retrieval_prompt
WHEN NEW.item_id IS NOT OLD.item_id OR NEW.template_key IS NOT OLD.template_key
  OR NEW.legacy_question_id IS NOT OLD.legacy_question_id OR NEW.uid IS NOT OLD.uid
BEGIN SELECT RAISE(ABORT, 'retrieval_prompt origin is immutable'); END;

-- Questions that existed before Phase 8 become free-recall prompts of "meaning recall".
INSERT INTO retrieval_prompt (item_id, legacy_question_id, knowledge_state, question_type, prompt, answer,
                              scheduler, created_at, archived_at)
SELECT item_id, id, 'meaning_recall', 'free_recall', prompt, answer, 'fsrs', created_at, archived_at
FROM knowledge_question WHERE kind = 'question';

-- Template references: field names, `t.<type field>`, `a|b` = first non-empty, `@...` special
-- requirements (@cloze, @distractors:N, @timeline_peers:N, @related:N).
INSERT INTO retrieval_prompt_template
  (key, domain_id, card_type_keys_json, knowledge_state, question_type, prompt_pattern, answer_refs_json, requires_json, scheduler, sort_order)
VALUES
  ('gen_free_recall', NULL, NULL, 'meaning_recall', 'free_recall', '¿Qué es «{title}»?', '["short_definition","explanation"]', '["short_definition|explanation"]', 'fsrs', 10),
  ('gen_reverse_recall', NULL, NULL, 'form_recall', 'reverse_recall', '¿Qué término se describe así: «{short_definition}»?', '["title"]', '["short_definition"]', 'fsrs', 20),

  ('en_meaning', 'english', '["word","expression","idiom","phrasal_verb","collocation"]', 'meaning_recall', 'short_answer', '¿Qué significa «{title}»?', '["t.spanish_meaning","short_definition"]', '["t.spanish_meaning|short_definition"]', 'fsrs', 10),
  ('en_form', 'english', '["word","expression","idiom","phrasal_verb","collocation"]', 'form_recall', 'reverse_recall', '¿Cómo se dice «{t.spanish_meaning|short_definition}» en inglés?', '["title"]', '["t.spanish_meaning|short_definition"]', 'fsrs', 20),
  ('en_cloze', 'english', '["word","expression","idiom","phrasal_verb","collocation"]', 'contextual_use', 'cloze', 'Completa la frase', '["title"]', '["@cloze"]', 'fsrs', 30),
  ('en_choice', 'english', '["word","expression","idiom","phrasal_verb","collocation"]', 'recognition', 'multiple_choice', '¿Cuál es el significado de «{title}»?', '["t.spanish_meaning","short_definition"]', '["t.spanish_meaning|short_definition","@distractors:3"]', 'fsrs', 5),
  ('en_written', 'english', '["word","expression","idiom","phrasal_verb","collocation"]', 'written_production', 'example_creation', 'Escribe una frase original con «{title}»', '[]', '[]', 'skill', 40),
  ('en_spoken', 'english', '["word","expression","idiom","phrasal_verb","collocation"]', 'spoken_production', 'example_creation', 'Úsala en una frase oral original: «{title}»', '[]', '[]', 'skill', 50),
  ('en_applied', 'english', '["word","expression","idiom","phrasal_verb","collocation"]', 'delayed_application', 'example_creation', 'Usa «{title}» en una situación real y anota cuándo lo hiciste', '[]', '[]', 'none', 60),
  ('en_rule_explain', 'english', '["grammar_rule"]', 'meaning_recall', 'explanation', 'Explica la regla «{title}» con tus palabras', '["short_definition","explanation"]', '["short_definition|explanation"]', 'fsrs', 10),
  ('en_rule_reverse', 'english', '["grammar_rule"]', 'form_recall', 'reverse_recall', '¿Qué regla describe esto: «{short_definition}»?', '["title"]', '["short_definition"]', 'fsrs', 20),
  ('en_mistake_fix', 'english', '["common_mistake"]', 'contextual_use', 'short_answer', 'Corrige el error común: «{title}»', '["short_definition","explanation"]', '["short_definition|explanation"]', 'fsrs', 10),

  ('hi_short', 'history', NULL, 'meaning_recall', 'short_answer', '¿Qué es o quién es «{title}»?', '["short_definition","explanation"]', '["short_definition|explanation"]', 'fsrs', 10),
  ('hi_reverse', 'history', NULL, 'form_recall', 'reverse_recall', '¿A qué se refiere esta descripción: «{short_definition}»?', '["title"]', '["short_definition"]', 'fsrs', 20),
  ('hi_timeline', 'history', NULL, 'contextual_use', 'timeline_reconstruction', 'Ordena cronológicamente estos hechos', '[]', '["t.date","@timeline_peers:2"]', 'fsrs', 30),
  ('hi_causes', 'history', NULL, 'contextual_use', 'explanation', 'Explica las causas y consecuencias de «{title}»', '["t.causes","t.consequences","explanation"]', '["t.causes|t.consequences|explanation"]', 'fsrs', 40),
  ('hi_compare', 'history', NULL, 'contextual_use', 'comparison', 'Compara «{title}» con «{related}»', '["explanation","short_definition"]', '["@related:1"]', 'fsrs', 50),

  ('rh_explain', 'rhetoric', NULL, 'meaning_recall', 'explanation', 'Explica «{title}» con tus palabras', '["short_definition","t.purpose","explanation"]', '["short_definition|t.purpose|explanation"]', 'fsrs', 10),
  ('rh_identify', 'rhetoric', '["technique","fallacy","persuasive_device"]', 'recognition', 'multiple_choice', '¿Qué recurso o falacia describe esto: «{short_definition}»?', '["title"]', '["short_definition","@distractors:3"]', 'fsrs', 5),
  ('rh_argument', 'rhetoric', '["argument","claim"]', 'contextual_use', 'argument_reconstruction', 'Reconstruye «{title}»: tesis, razones y garantía', '["explanation","short_definition"]', '["explanation|short_definition"]', 'fsrs', 30),
  ('rh_example', 'rhetoric', NULL, 'written_production', 'example_creation', 'Crea un ejemplo propio de «{title}»', '[]', '[]', 'skill', 40),

  ('hu_explain', 'humor', NULL, 'meaning_recall', 'explanation', 'Explica por qué funciona «{title}»', '["t.technique","short_definition","explanation"]', '["t.technique|short_definition|explanation"]', 'fsrs', 10),
  ('hu_examples', 'humor', NULL, 'written_production', 'example_creation', 'Crea tres ejemplos nuevos con «{title}»', '[]', '[]', 'skill', 40);
