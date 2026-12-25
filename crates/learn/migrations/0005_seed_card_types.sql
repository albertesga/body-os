-- 0005: built-in card types. Fields that already exist in the general card (context, examples,
-- definition, sources) are not repeated here. Field kinds: text, long_text, list, url,
-- historical_date, rating, choice.

INSERT INTO knowledge_card_type (domain_id, key, label, fields_json, is_builtin, sort_order) VALUES
  (NULL, 'note',        'Nota',                '[]', 1, 1),
  (NULL, 'idea',        'Idea útil',           '[]', 1, 2),
  (NULL, 'observation', 'Observación personal','[]', 1, 3);

INSERT INTO knowledge_card_type (domain_id, key, label, fields_json, is_builtin, sort_order)
SELECT 'english', t.column1, t.column2, '[
  {"key":"english_text","label":"Texto en inglés","kind":"text"},
  {"key":"spanish_meaning","label":"Significado en español","kind":"text"},
  {"key":"collocations","label":"Colocaciones","kind":"list"},
  {"key":"pronunciation","label":"Pronunciación","kind":"text"},
  {"key":"audio_ref","label":"Audio (URL o nota)","kind":"text"},
  {"key":"register","label":"Registro / formalidad","kind":"choice","options":["very_formal","formal","neutral","informal","colloquial","vulgar"]},
  {"key":"similar_expressions","label":"Expresiones similares","kind":"list"}
]', 1, t.column3
FROM (VALUES
  ('word',                   'Palabra',                         1),
  ('expression',             'Expresión',                       2),
  ('idiom',                  'Idiom',                           3),
  ('phrasal_verb',           'Phrasal verb',                    4),
  ('collocation',            'Colocación',                      5),
  ('grammar_rule',           'Regla gramatical',                6),
  ('pronunciation_pattern',  'Patrón de pronunciación',         7),
  ('common_mistake',         'Error común',                     8),
  ('conversation_pattern',   'Patrón de conversación',          9),
  ('storytelling_expression','Expresión para contar historias', 10)
) AS t;

INSERT INTO knowledge_card_type (domain_id, key, label, fields_json, is_builtin, sort_order)
SELECT 'history', t.column1, t.column2, '[
  {"key":"date","label":"Fecha o rango","kind":"historical_date"},
  {"key":"location","label":"Ubicación geográfica","kind":"text"},
  {"key":"period","label":"Periodo histórico","kind":"text"},
  {"key":"main_actors","label":"Actores principales","kind":"list"},
  {"key":"background","label":"Antecedentes","kind":"long_text"},
  {"key":"causes","label":"Causas","kind":"list"},
  {"key":"consequences","label":"Consecuencias","kind":"list"},
  {"key":"significance","label":"Relevancia histórica","kind":"long_text"},
  {"key":"competing_interpretations","label":"Interpretaciones en disputa","kind":"list"}
]', 1, t.column3
FROM (VALUES
  ('event',             'Acontecimiento',      1),
  ('person',            'Persona',             2),
  ('civilization',      'Civilización',        3),
  ('empire',            'Imperio',             4),
  ('concept',           'Concepto histórico',  5),
  ('process',           'Proceso',             6),
  ('primary_source',    'Fuente primaria',     7),
  ('secondary_source',  'Fuente secundaria',   8),
  ('interpretation',    'Interpretación',      9),
  ('timeline_entry',    'Entrada de cronología', 10)
) AS t;

INSERT INTO knowledge_card_type (domain_id, key, label, fields_json, is_builtin, sort_order)
SELECT 'rhetoric', t.column1, t.column2, '[
  {"key":"purpose","label":"Propósito","kind":"long_text"},
  {"key":"structure","label":"Estructura","kind":"long_text"},
  {"key":"when_useful","label":"Cuándo es útil","kind":"long_text"},
  {"key":"when_inappropriate","label":"Cuándo es inapropiado","kind":"long_text"},
  {"key":"personal_application","label":"Aplicación personal","kind":"long_text"}
]', 1, t.column3
FROM (VALUES
  ('technique',               'Técnica retórica',          1),
  ('argument',                'Argumento',                 2),
  ('fallacy',                 'Falacia',                   3),
  ('persuasive_device',       'Recurso persuasivo',        4),
  ('speech',                  'Discurso',                  5),
  ('debate_topic',            'Tema de debate',            6),
  ('communication_principle', 'Principio de comunicación', 7)
) AS t;

INSERT INTO knowledge_card_type (domain_id, key, label, fields_json, is_builtin, sort_order)
SELECT 'humor', t.column1, t.column2, '[
  {"key":"setup","label":"Setup","kind":"long_text"},
  {"key":"punchline","label":"Remate","kind":"long_text"},
  {"key":"technique","label":"Técnica","kind":"text"},
  {"key":"intended_audience","label":"Público objetivo","kind":"text"},
  {"key":"alternative_versions","label":"Versiones alternativas","kind":"list"},
  {"key":"delivery_notes","label":"Notas de interpretación","kind":"long_text"},
  {"key":"personal_rating","label":"Valoración personal (1–5)","kind":"rating"},
  {"key":"personal_evaluation","label":"Valoración personal","kind":"long_text"},
  {"key":"audience_feedback","label":"Reacción del público (opcional)","kind":"long_text"}
]', 1, t.column3
FROM (VALUES
  ('technique',          'Técnica de humor',          1),
  ('observation',        'Observación',               2),
  ('premise',            'Premisa',                   3),
  ('punchline',          'Remate',                    4),
  ('joke',               'Chiste',                    5),
  ('story',              'Historia',                  6),
  ('callback',           'Callback',                  7),
  ('wordplay',           'Juego de palabras',         8),
  ('improv_exercise',    'Ejercicio de improvisación',9)
) AS t;
