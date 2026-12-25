-- 0003: built-in domains, their option catalogs and default preferences.
-- Default values are product conventions (editable), not scientific recommendations.

INSERT INTO user_profile (id) VALUES (1);

INSERT INTO learning_domain (id, name, is_builtin, sort_order) VALUES
  ('english',  'Inglés',   1, 1),
  ('history',  'Historia', 1, 2),
  ('rhetoric', 'Retórica', 1, 3),
  ('humor',    'Humor',    1, 4);

INSERT INTO domain_option (domain_id, group_key, key, label, is_builtin, sort_order) VALUES
  ('english', 'english_skill', 'vocabulary',           'Vocabulario',             1, 1),
  ('english', 'english_skill', 'listening',            'Listening',               1, 2),
  ('english', 'english_skill', 'speaking',             'Speaking',                1, 3),
  ('english', 'english_skill', 'pronunciation',        'Pronunciación',           1, 4),
  ('english', 'english_skill', 'grammar',              'Gramática',               1, 5),
  ('english', 'english_skill', 'natural_expressions',  'Expresiones naturales',   1, 6),
  ('english', 'english_skill', 'fluency',              'Fluidez',                 1, 7),
  ('english', 'english_skill', 'professional_english', 'Inglés profesional',      1, 8),
  ('english', 'english_skill', 'social_english',       'Inglés social',           1, 9),

  ('history', 'history_period', 'ancient',          'Historia antigua',        1, 1),
  ('history', 'history_period', 'greek',            'Civilización griega',     1, 2),
  ('history', 'history_period', 'roman',            'Civilización romana',     1, 3),
  ('history', 'history_period', 'medieval',         'Historia medieval',       1, 4),
  ('history', 'history_period', 'modern',           'Historia moderna',        1, 5),
  ('history', 'history_period', 'contemporary',     'Historia contemporánea',  1, 6),
  ('history', 'history_period', 'world',            'Historia mundial',        1, 7),
  ('history', 'history_period', 'european',         'Historia de Europa',      1, 8),
  ('history', 'history_period', 'spanish',          'Historia de España',      1, 9),
  ('history', 'history_period', 'political',        'Historia política',       1, 10),
  ('history', 'history_period', 'military',         'Historia militar',        1, 11),
  ('history', 'history_period', 'intellectual',     'Historia intelectual',    1, 12),
  ('history', 'history_period', 'economic',         'Historia económica',      1, 13),
  ('history', 'history_period', 'biographies',      'Biografías',              1, 14),

  ('rhetoric', 'rhetoric_capability', 'argumentation',     'Argumentación',          1, 1),
  ('rhetoric', 'rhetoric_capability', 'debate',            'Debate',                 1, 2),
  ('rhetoric', 'rhetoric_capability', 'persuasion',        'Persuasión',             1, 3),
  ('rhetoric', 'rhetoric_capability', 'public_speaking',   'Hablar en público',      1, 4),
  ('rhetoric', 'rhetoric_capability', 'storytelling',      'Storytelling',           1, 5),
  ('rhetoric', 'rhetoric_capability', 'critical_thinking', 'Pensamiento crítico',    1, 6),
  ('rhetoric', 'rhetoric_capability', 'logical_fallacies', 'Falacias lógicas',       1, 7),
  ('rhetoric', 'rhetoric_capability', 'communication',     'Comunicación',           1, 8),
  ('rhetoric', 'rhetoric_capability', 'negotiation',       'Negociación',            1, 9),
  ('rhetoric', 'rhetoric_capability', 'presentation',      'Presentaciones',         1, 10),

  ('humor', 'humor_style', 'observational',   'Humor observacional',          1, 1),
  ('humor', 'humor_style', 'irony',           'Ironía',                       1, 2),
  ('humor', 'humor_style', 'sarcasm',         'Sarcasmo',                     1, 3),
  ('humor', 'humor_style', 'wordplay',        'Juegos de palabras',           1, 4),
  ('humor', 'humor_style', 'storytelling',    'Storytelling cómico',          1, 5),
  ('humor', 'humor_style', 'improvisation',   'Improvisación',                1, 6),
  ('humor', 'humor_style', 'punchlines',      'Creación de remates',          1, 7),
  ('humor', 'humor_style', 'comic_timing',    'Timing cómico',                1, 8),
  ('humor', 'humor_style', 'situational',     'Humor situacional',            1, 9),
  ('humor', 'humor_style', 'social_humor',    'Humor en conversaciones',      1, 10);

INSERT INTO user_domain_config (domain_id) SELECT id FROM learning_domain;

INSERT INTO weekly_availability (day_of_week, is_study_day, available_minutes) VALUES
  (0, 1, 30), (1, 1, 30), (2, 1, 30), (3, 1, 30), (4, 1, 30), (5, 0, 0), (6, 0, 0);

INSERT INTO session_preference (session_type, enabled, default_minutes, preferred_days_json, default_activity, sources_json) VALUES
  ('focus',     1, 25, '[]', '', '[]'),
  ('video',     1, 30, '[]', '', '["documentaries"]'),
  ('walk_talk', 1, 20, '[]', '', '[]');

INSERT INTO learning_budget (id, daily_minutes, sessions_per_week, weekly_minutes, review_share_pct, max_new_concepts)
VALUES (1, 30, 5, 150, 30, 5);

INSERT INTO learning_preference (key, value_json) VALUES ('preferred_time_slots', '[]');
