-- Fase 10: referencias de la analítica longitudinal, accesibles desde las metodologías.
-- Solo datos: no modifica ningún registro existente.
INSERT INTO evidence_reference (id, authors, year, title, venue, doi, url, study_type, population, summary, verification, verified_on, notes) VALUES
  ('JEONG-2015', 'Jeong, H.', 2015, 'Rubrics in the classroom: do teachers really follow them?', 'Language Testing in Asia, 5, 6', '10.1186/s40468-015-0013-5', '', 'experiment', 'Cinco evaluadores y 20 redacciones EFL (muestra pequeña).', 'Tener una rúbrica no garantiza por sí sola fiabilidad ni validez; el estudio no mide fiabilidad ni validez y advierte de su muestra reducida.', 'verified', '2026-12-10', 'Se usa solo para justificar que las rúbricas personales no se presenten como medidas validadas.'),
  ('NEWCOMBE-1998', 'Newcombe, R. G.', 1998, 'Interval estimation for the difference between independent proportions: comparison of eleven methods', 'Statistics in Medicine, 17, 873-890', '', '', 'other', '', 'Compara métodos de intervalo para la diferencia de dos proporciones independientes; la analítica usa el intervalo híbrido de puntuación (Wilson).', 'metadata_only', '2026-12-10', 'Solo metadatos: verificar fórmulas y DOI en el original.');

INSERT INTO method_reference (method_key, reference_id, supports)
SELECT m.key, 'JEONG-2015', 'Rúbrica personal: no es una medida validada externamente'
FROM practice_method m JOIN assessment_method a ON a.key = m.assessment_key
WHERE a.kind = 'rubric';

INSERT INTO method_reference (method_key, reference_id, supports) VALUES
  ('ge_recall', 'NEWCOMBE-1998', 'Intervalo de la diferencia entre periodos en la analítica (solo metadatos)');
