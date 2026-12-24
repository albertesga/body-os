-- 0018: catalog of active-video-viewing activities (registry data, validated in Rust). Generic
-- activities apply to every domain; domain activities belong to one built-in domain. Self-assessment
-- criteria come from the Phase 3 rubrics (assessment_method). The catalog is data: a custom domain
-- uses the generic activities without any schema change. These activities record what the user
-- produced; they do not create capability evidence or change card states.

CREATE TABLE video_activity_type (
  key             TEXT PRIMARY KEY NOT NULL,
  domain_id       TEXT REFERENCES learning_domain (id),
  label           TEXT NOT NULL,
  instructions    TEXT NOT NULL,
  fields_json     TEXT NOT NULL CHECK (json_valid(fields_json)),
  assessment_key  TEXT REFERENCES assessment_method (key),
  retrieval_first INTEGER NOT NULL DEFAULT 0 CHECK (retrieval_first IN (0, 1)),
  sort_order      INTEGER NOT NULL UNIQUE
) STRICT;

CREATE TRIGGER video_activity_type_no_delete BEFORE DELETE ON video_activity_type
BEGIN SELECT RAISE(ABORT, 'video_activity_type cannot be deleted'); END;

INSERT INTO video_activity_type (key, domain_id, label, instructions, fields_json, assessment_key, retrieval_first, sort_order) VALUES
  ('pause_recall', NULL, 'Pausa y recuerda', 'Sin mirar tus notas ni la transcripción, escribe lo que recuerdas de este tramo. Después compararás con lo que anotaste.', '[{"key": "recall", "label": "Lo que recuerdo de este tramo", "kind": "long_text"}]', NULL, 1, 10),
  ('predict', NULL, 'Predice lo siguiente', 'Antes de seguir viendo, escribe qué crees que ocurrirá o se dirá a continuación. Más tarde comprobarás si acertaste.', '[{"key": "prediction", "label": "Mi predicción", "kind": "long_text"}]', NULL, 0, 20),
  ('explain_concept', NULL, 'Explica el concepto actual', 'Explica con tus palabras el concepto que se está tratando, como si se lo contaras a alguien.', '[{"key": "concept", "label": "Concepto", "kind": "text"}, {"key": "explanation", "label": "Mi explicación", "kind": "long_text"}]', 'ge_explanation_rubric', 0, 30),
  ('key_arguments', NULL, 'Identifica argumentos importantes', 'Anota los argumentos que te parecen más importantes de este tramo.', '[{"key": "arguments", "label": "Argumentos", "kind": "items"}]', NULL, 0, 40),
  ('write_questions', NULL, 'Escribe preguntas', 'Escribe preguntas que este tramo te hace plantearte o que podrías hacerte para repasarlo.', '[{"key": "questions", "label": "Preguntas", "kind": "items"}]', NULL, 0, 50),
  ('key_moments', NULL, 'Marca momentos clave', 'Apunta los momentos que quieres volver a ver y por qué (por ejemplo, «12:30 — cambio de postura»).', '[{"key": "moments", "label": "Momentos clave", "kind": "items"}]', NULL, 0, 60),
  ('summarize_segment', NULL, 'Resume el tramo', 'Resume con tus palabras lo que acabas de ver.', '[{"key": "summary", "label": "Mi resumen", "kind": "long_text"}]', NULL, 0, 70),
  ('connect_knowledge', NULL, 'Conecta con lo que ya sabes', 'Relaciona lo nuevo con algo que ya conocías: ¿qué confirma, corrige o amplía?', '[{"key": "new", "label": "Lo nuevo", "kind": "long_text"}, {"key": "previous", "label": "Lo que ya sabía", "kind": "long_text"}]', 'ge_explanation_rubric', 0, 80),
  ('en_listening', 'english', 'Comprensión oral', 'Escribe la idea general y los detalles que has entendido sin mirar la transcripción.', '[{"key": "gist", "label": "Idea general", "kind": "long_text"}, {"key": "details", "label": "Detalles que he entendido", "kind": "items"}]', 'en_listening_rubric', 0, 90),
  ('en_vocabulary', 'english', 'Extracción de vocabulario', 'Anota palabras nuevas o útiles que has oído, una por elemento.', '[{"key": "words", "label": "Vocabulario", "kind": "items"}]', NULL, 0, 100),
  ('en_expressions', 'english', 'Captura de expresiones', 'Anota expresiones, idioms o frases completas que quieres aprender.', '[{"key": "expressions", "label": "Expresiones", "kind": "items"}]', NULL, 0, 110),
  ('en_pronunciation_obs', 'english', 'Observación de pronunciación', 'Anota palabras cuya pronunciación te llama la atención y qué observas (sonidos, acento de la palabra, entonación). La meta es la inteligibilidad, no imitar un acento.', '[{"key": "words", "label": "Palabras", "kind": "items"}, {"key": "observation", "label": "Qué observo", "kind": "long_text"}]', 'en_pronunciation_rubric', 0, 120),
  ('en_oral_summary', 'english', 'Resumen oral', 'Resume el tramo en inglés. Puedes decirlo en voz alta y anotar aquí los puntos que dijiste; la app no graba audio.', '[{"key": "summary", "label": "Mi resumen (o puntos que dije en voz alta)", "kind": "long_text"}]', 'en_oral_rubric', 0, 130),
  ('hi_timeline', 'history', 'Línea temporal', 'Añade hechos con su fecha, uno por elemento (por ejemplo, «49 a. C. — Cruce del Rubicón»).', '[{"key": "events", "label": "Elementos de la línea temporal", "kind": "items"}]', NULL, 0, 140),
  ('hi_people_events', 'history', 'Personas y acontecimientos', 'Anota las personas y los acontecimientos que aparecen en este tramo.', '[{"key": "people", "label": "Personas", "kind": "items"}, {"key": "events", "label": "Acontecimientos", "kind": "items"}]', NULL, 0, 150),
  ('hi_cause_consequence', 'history', 'Causas y consecuencias', 'Anota las causas y las consecuencias que se plantean y cómo se relacionan.', '[{"key": "causes", "label": "Causas", "kind": "items"}, {"key": "consequences", "label": "Consecuencias", "kind": "items"}]', 'hi_causal_rubric', 0, 160),
  ('hi_source_check', 'history', 'Verificación de fuentes', 'Anota afirmaciones que necesitas contrastar con otras fuentes y qué usarías para comprobarlas.', '[{"key": "claims", "label": "Afirmaciones a verificar", "kind": "items"}, {"key": "plan", "label": "Cómo las comprobaría", "kind": "long_text"}]', 'hi_corroboration_rubric', 0, 170),
  ('hi_alt_interpretations', 'history', 'Interpretaciones alternativas', 'Anota la interpretación que presenta el vídeo y otras interpretaciones posibles.', '[{"key": "presented", "label": "Interpretación del vídeo", "kind": "long_text"}, {"key": "alternatives", "label": "Interpretaciones alternativas", "kind": "long_text"}]', NULL, 0, 180),
  ('rh_claims', 'rhetoric', 'Identificar tesis', 'Anota la tesis principal y las afirmaciones que defiende la persona que habla.', '[{"key": "claims", "label": "Tesis y afirmaciones", "kind": "items"}]', 'rh_toulmin_rubric', 0, 190),
  ('rh_evidence', 'rhetoric', 'Identificar pruebas', 'Anota las pruebas o datos con los que apoya cada afirmación.', '[{"key": "evidence", "label": "Pruebas", "kind": "items"}]', 'rh_toulmin_rubric', 0, 200),
  ('rh_techniques', 'rhetoric', 'Analizar técnicas persuasivas', 'Anota técnicas persuasivas que detectas (ejemplos, repetición, preguntas retóricas…) y su efecto.', '[{"key": "techniques", "label": "Técnicas y su efecto", "kind": "items"}]', 'rh_analysis_rubric', 0, 210),
  ('rh_reconstruct', 'rhetoric', 'Reconstruir el discurso', 'Escribe la estructura del discurso con tus palabras: introducción, ideas principales y cierre.', '[{"key": "structure", "label": "Estructura reconstruida", "kind": "long_text"}]', 'rh_map_rubric', 0, 220),
  ('rh_counterarguments', 'rhetoric', 'Identificar contraargumentos', 'Anota objeciones posibles o contraargumentos, estén o no en el vídeo.', '[{"key": "counterarguments", "label": "Contraargumentos", "kind": "items"}]', 'rh_counter_rubric', 0, 230),
  ('hu_setup_punchline', 'humor', 'Preparación y remate', 'Separa la preparación (setup) del remate (punchline) de un chiste o momento gracioso.', '[{"key": "setup", "label": "Preparación", "kind": "long_text"}, {"key": "punchline", "label": "Remate", "kind": "long_text"}]', 'hu_structure_rubric', 0, 240),
  ('hu_timing', 'humor', 'Análisis del timing', 'Describe cómo influyen las pausas, el ritmo y el momento del remate.', '[{"key": "timing", "label": "Mi análisis del timing", "kind": "long_text"}]', 'hu_delivery_rubric', 0, 250),
  ('hu_techniques', 'humor', 'Técnicas de humor', 'Anota las técnicas que identificas (contraste, exageración, ironía…) y dónde.', '[{"key": "techniques", "label": "Técnicas", "kind": "items"}]', 'hu_structure_rubric', 0, 260),
  ('hu_callbacks', 'humor', 'Callbacks', 'Anota un callback: el minuto donde se originó la referencia y cómo vuelve a aparecer.', '[{"key": "origin", "label": "Minuto del origen", "kind": "text"}, {"key": "callback", "label": "El callback", "kind": "long_text"}]', 'hu_structure_rubric', 0, 270),
  ('hu_alternative', 'humor', 'Versiones alternativas', 'Escribe una versión alternativa del chiste o de su remate.', '[{"key": "original", "label": "Original", "kind": "long_text"}, {"key": "alternative", "label": "Mi versión alternativa", "kind": "long_text"}]', 'hu_ideation_rubric', 0, 280);
