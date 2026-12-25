-- 0014: Focus session stages and the stage → method map (registry data, validated in Rust),
-- plus the English grammar practice method and its dimension (the grammar_rule card type had no method).
-- Stage weights are product conventions used to split a session's minutes, not evidence.

CREATE TABLE focus_stage (
  key            TEXT PRIMARY KEY NOT NULL,
  label          TEXT NOT NULL,
  description    TEXT NOT NULL DEFAULT '',
  weight         INTEGER NOT NULL CHECK (weight BETWEEN 1 AND 100),
  offers_methods INTEGER NOT NULL CHECK (offers_methods IN (0, 1)),
  sort_order     INTEGER NOT NULL UNIQUE
) STRICT;

CREATE TABLE focus_stage_method (
  stage_key  TEXT NOT NULL REFERENCES focus_stage (key),
  method_key TEXT NOT NULL REFERENCES practice_method (key),
  sort_order INTEGER NOT NULL DEFAULT 1000,
  PRIMARY KEY (stage_key, method_key)
) STRICT;

CREATE TRIGGER focus_stage_no_delete BEFORE DELETE ON focus_stage
BEGIN SELECT RAISE(ABORT, 'focus_stage cannot be deleted'); END;

INSERT INTO focus_stage (key, label, description, weight, offers_methods, sort_order) VALUES
  ('warm_up',       'Calentamiento', 'Repasar lo aprendido antes: intenta recordar antes de mirar.', 2, 1, 1),
  ('input',         'Input',         'Estudiar material nuevo de tus tarjetas o crear tarjetas.', 3, 0, 2),
  ('understanding', 'Comprensión',   'Explicar, analizar o relacionar los conceptos con tus palabras.', 2, 1, 3),
  ('retrieval',     'Recuperación',  'Responder sin consultar la fuente.', 3, 1, 4),
  ('application',   'Aplicación',    'Crear un ejemplo, argumento, explicación u otra producción.', 3, 1, 5),
  ('reflection',    'Reflexión',     'Anotar qué te costó y cómo de seguro te sientes.', 1, 0, 6);

-- Grammar has its own capability dimension (not mixed with vocabulary in written production).
INSERT INTO capability_dimension (key, engine_id, label, description, sort_order) VALUES
  ('en_grammar', 'english', 'Gramática', 'Explicar y aplicar reglas gramaticales y corregir errores típicos.', 22);

INSERT INTO assessment_method (key, engine_id, label, kind, description, criteria_json, sort_order) VALUES
  ('en_grammar_rubric', 'english', 'Rúbrica de práctica gramatical', 'rubric', '',
   '[{"key": "rule", "label": "Explico la regla con mis palabras"}, {"key": "correct", "label": "Mis frases aplican la regla correctamente"}, {"key": "mistake", "label": "Corrijo el error típico y explico por qué"}, {"key": "varied", "label": "Las frases son de contextos distintos"}]',
   40);

INSERT INTO practice_method (key, engine_id, label, description, instructions, interaction, content_types_json, techniques_json, dimension_key, assessment_key, review_compatible, evidence_strength, evidence_statement, population_limitations, implementation_notes, params_json, sort_order) VALUES
  ('en_grammar_practice', 'english', 'Práctica gramatical', 'Explicar una regla gramatical, aplicarla en frases propias y corregir el error típico.', 'Sin mirar la tarjeta, explica la regla, escribe dos frases que la apliquen y corrige un error típico; después compara.', 'structured', '["grammar_rule", "common_mistake"]', '["self_explanation", "example_generation"]', 'en_grammar', 'en_grammar_rubric', 0, 'practical_heuristic', 'Heurística práctica: no hay estudios verificados específicos para este método; se apoya en técnicas generales del núcleo.', '', 'Tras escribir, compara con la explicación y los ejemplos de la tarjeta.',
   '{"fields": [{"key": "rule", "label": "La regla con mis palabras", "kind": "long_text"}, {"key": "sentence_1", "label": "Frase 1", "kind": "long_text"}, {"key": "sentence_2", "label": "Frase 2", "kind": "long_text"}, {"key": "correction", "label": "Error típico y su corrección", "kind": "long_text"}], "promptField": ["title"], "modelFields": ["short_definition", "explanation", "t.english_text"], "showExamples": true}',
   15);

INSERT INTO focus_stage_method (stage_key, method_key, sort_order) VALUES
  -- Warm-up: retrieval of what was learned before.
  ('warm_up', 'en_meaning_recall', 1), ('warm_up', 'en_form_recall', 2), ('warm_up', 'en_collocations', 3),
  ('warm_up', 'hi_fact_recall', 4), ('warm_up', 'hi_concept_recall', 5), ('warm_up', 'hi_timeline', 6),
  ('warm_up', 'rh_theory_recall', 7), ('warm_up', 'rh_identify_fallacy', 8),
  ('warm_up', 'hu_technique_recall', 9), ('warm_up', 'ge_recall', 10),
  -- Understanding: explain in your own words.
  ('understanding', 'ge_self_explanation', 1), ('understanding', 'ge_elaboration', 2),
  ('understanding', 'hi_cause_consequence', 3), ('understanding', 'hi_contextualization', 4),
  ('understanding', 'hi_significance', 5), ('understanding', 'hi_comparison', 6),
  ('understanding', 'rh_argument_map', 7), ('understanding', 'rh_rhetorical_analysis', 8),
  ('understanding', 'hu_context_check', 9), ('understanding', 'en_listening', 10),
  ('understanding', 'ge_example_generation', 11),
  -- Retrieval: answer without the source.
  ('retrieval', 'en_meaning_recall', 1), ('retrieval', 'en_form_recall', 2), ('retrieval', 'en_context_recall', 3),
  ('retrieval', 'en_collocations', 4), ('retrieval', 'hi_fact_recall', 5), ('retrieval', 'hi_timeline', 6),
  ('retrieval', 'hi_concept_recall', 7), ('retrieval', 'rh_theory_recall', 8), ('retrieval', 'rh_identify_fallacy', 9),
  ('retrieval', 'hu_technique_recall', 10), ('retrieval', 'ge_recall', 11),
  -- Application: produce something.
  ('application', 'en_productive_vocab', 1), ('application', 'en_grammar_practice', 2), ('application', 'en_speaking', 3),
  ('application', 'en_task_repetition', 4), ('application', 'en_pronunciation', 5),
  ('application', 'hi_source_analysis', 6), ('application', 'hi_explanation', 7), ('application', 'hi_corroboration', 8),
  ('application', 'rh_build_argument', 9), ('application', 'rh_steelman', 10), ('application', 'rh_defend_opposite', 11),
  ('application', 'rh_counterargument', 12), ('application', 'rh_one_minute', 13),
  ('application', 'hu_observation_log', 14), ('application', 'hu_punchlines', 15), ('application', 'hu_storytelling', 16),
  ('application', 'hu_incongruity', 17), ('application', 'hu_misdirection', 18), ('application', 'hu_exaggeration', 19),
  ('application', 'hu_contrast', 20), ('application', 'hu_rule_of_three', 21), ('application', 'hu_callback', 22),
  ('application', 'hu_improv', 23), ('application', 'ge_application', 24), ('application', 'ge_example_generation', 25);
