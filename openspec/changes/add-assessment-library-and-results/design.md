# Design

## Contexto

Módulo nuevo e independiente del entrenamiento. No lee ni escribe `workout_*`,
`calendar_entry` ni rutinas. Solo reutiliza `profile` (masa corporal y experiencia, como
valor por defecto editable) y la función Epley de `strength-estimation`.

## Dónde vive cada cosa

| Capa | Contenido |
|---|---|
| `data/assessments/metrics.json` | Catálogo versionado (`catalog_version`), ~40 métricas, textos en es/en |
| `data/assessments/sources.json` | Fuentes con estado V/C, fecha y nota de verificación |
| `crates/domain/src/assessment/` | Tipos, carga y validación del catálogo (`include_str!`), unidades y rangos, puntuación de intentos, e1RM, referencias de comparación, veredicto de error de medición, reglas de la comprobación previa |
| `crates/storage` | Migración nueva y repositorio (`assessment.rs`) |
| `src-tauri/src/assessment.rs` | Comandos (un caso de uso cada uno) |
| `src/features/assessment/` | Biblioteca, ficha, formulario de registro, historial, comparación, comprobación previa |

## Modelo de la ficha (JSON)

```jsonc
{
  "id": "countermovement-jump", "category": "B", "evidence_class": "validated",
  "unit": "m", "display_unit": "cm", "direction": "higher_better", "per_side": false,
  "intensity": "max", "attempts": { "min": 3, "max": 5 }, "scoring": "best_and_mean",
  "default_frequency": "monthly",          // "por defecto de la app"
  "exercise_id": null,                     // referencia opcional al catálogo de ejercicios
  "text": { "es": { "name": "...", "description": "...", "protocol": "...", "method": "...",
            "equipment": "...", "warmup": "...", "rest": "...", "limitations": "...",
            "evidence": "..." }, "en": { ... } },
  "reliability": [ { "statistic": "cv_percent", "low": 2.4, "high": 4.6, "unit": "%",
      "population": "...", "protocol_note": "...", "source_id": "markovic-2004" } ],
  "sources": ["markovic-2004"], "deprecated": false
}
```

Reglas de carga (tests del catálogo): ids únicos y kebab-case, `source_id` existe, todo dato
de fiabilidad tiene fuente, un dato con fuente C no puede tener `verified: true`, métricas
`personal` sin fiabilidad, `exercise_id` existe en `data/exercises/catalog.json`.

## Política de evidencia (lo más delicado)

- Un número de fiabilidad solo entra si se ha leído en el resumen o texto completo de una
  fuente V y su `protocol_note` dice de dónde sale. Si solo se verificó que el artículo
  existe, la fuente es V pero el dato se queda vacío.
- Rangos agregados (p. ej. CV 2,4–4,6 % para varios saltos) se muestran, pero no sirven
  para el veredicto de error de medición.
- Veredicto: con MDC95 puntual se compara directamente. Con error típico (TE) o SEM puntual
  se usa MDC95 = SEM × 1,96 × √2 (Weir 2005). **La fórmula se comprobará en el PDF de Weir
  antes de implementarla (tarea 1.1)**; si no se puede, solo se usa MDC95 publicado. Con CV
  puntual, lo mismo en relativo.
- Siempre se muestra "valor de la población del estudio; tu error puede ser distinto".

### Fuentes comprobadas para esta spec (2026-12-10)

"V (existencia)" = título y autores vistos en un índice o editorial; volumen, páginas o
valores aún no leídos en la fuente se confirman en la tarea 1.2 antes de mostrarse. PubMed
y Crossref están bloqueados desde el contenedor, así que parte se comprobará desde el Mac.

| Id | Cita | Estado | Qué se comprobó |
|---|---|---|---|
| hopkins-2000 | Hopkins WG. Measures of reliability in sports medicine and science. *Sports Med*. 2000;30(1):1–15. doi:10.2165/00007256-200030010-00001 | V | Existencia y DOI; concepto de error típico |
| weir-2005 | Weir JP. Quantifying test-retest reliability using the ICC and the SEM. *J Strength Cond Res*. 2005;19(1):231–240 | V (existencia) | Fórmula MDC pendiente de leer en PDF |
| koo-li-2016 | Koo TK, Li MY. A guideline of selecting and reporting ICC for reliability research. *J Chiropr Med*. 2016;15(2):155–163. PMC4913118 | V | Existencia |
| markovic-2004 | Markovic G, Dizdar D, Jukic I, Cardinale M. Reliability and factorial validity of squat and countermovement jump tests. *J Strength Cond Res*. 2004 (agosto). PMID 15320660; vol./págs. por confirmar | V | Resumen: alfa 0,97–0,98 SJ/CMJ; CV 2,4–4,6 % en el conjunto de saltos (incluye salto horizontal); sin ICC |
| pauole-2000 | Pauole K, Madole K, Garhammer J, Lacourse M, Rozenek R. Reliability and validity of the T-test... *J Strength Cond Res*. 2000;14 (págs. por confirmar). doi:10.1519/00124278-200011000-00012 | V (cita y protocolo) | Distancias 9,14 m y 4,57 m; mejor de 3. Valores de fiabilidad sin leer → vacíos |
| bennell-1998 | Bennell K, et al. Intra-rater and inter-rater reliability of a weight-bearing lunge measure of ankle dorsiflexion. *Aust J Physiother*. 1998;44(3):175–180. PMID 11676731 | V (existencia) | Valores sin leer (PubMed bloqueado) → vacíos |
| molina-garcia-2022 | Molina-Garcia P, et al. Validity of estimating VO2max by consumer wearables (INTERLIVE). *Sports Med*. 2022;52(7):1577–1597. doi:10.1007/s40279-021-01639-y | V | Sesgo con algoritmos en ejercicio −0,09 ml/kg/min, LoA −9,92 a 9,74; en reposo 2,17, LoA −13,07 a 17,41; error individual grande. Corrección publicada en 2026 |
| ats-2002 | ATS statement: guidelines for the six-minute walk test. *Am J Respir Crit Care Med*. 2002;166(1):111–117 | V (existencia) | Pensado para población clínica |
| cole-1999 | Cole CR, et al. Heart-rate recovery immediately after exercise as a predictor of mortality. *N Engl J Med*. 1999;341(18):1351–1357. PMID 10536127 | V (existencia) | Contexto clínico; en la app solo tendencia personal |
| cooper-1968 | Cooper KH. A means of assessing maximal oxygen intake. *JAMA*. 1968;203(3):201–204 | V (existencia) | Fórmula a VO2max no se implementa en fase 1 |
| roberts-2011 | Roberts HC, et al. A review of the measurement of grip strength... towards a standardised approach. *Age Ageing*. 2011;40(4):423–429. PMID 21624928 | V (existencia) | Protocolo a leer antes de redactar la ficha |
| mcgill-1999 | McGill SM, Childs A, Liebenson C. Endurance times for low back stabilization exercises. *Arch Phys Med Rehabil*. 1999;80(8):941–944. PMID 10453772 | V (existencia) | Plancha lateral y Sorensen modificado |
| riebe-2015, tanaka-2001, leong-2015, reynolds-2006, nuzzo-2024 | Ya en `fitness-assessments/references.md` | V | — |

Sin fuente aún (quedarán "personal" o con evidencia vacía hasta verificar): dead hang,
salto lateral, lanzamiento de balón medicinal, 5-0-5, sprints 5–30 m, rotación de cadera,
movilidad de hombro, rotación torácica, progresión de puente, masa grasa por báscula. La
tarea 1.2 busca fuentes V para cada una; lo que no se verifique se publica vacío.

## Esquema SQLite (migración aditiva, siguiente número libre)

```sql
assessment_custom_metric(id TEXT PK, category, unit, direction, per_side, intensity,
  scoring, archived_at, created_at)
assessment_custom_metric_version(metric_id, version, name, protocol, notes, created_at,
  PK(metric_id, version))
assessment_result(id TEXT PK, metric_id, metric_origin CHECK IN ('catalog','custom'),
  metric_version /* catalog_version o versión propia */, metric_name_snapshot, unit,
  performed_at TEXT /* UTC */, value_kind CHECK IN ('measured','estimated'),
  measurement_source CHECK IN ('lab','field','wearable','formula','bia_scale','manual'),
  side CHECK IN ('none','left','right'), best_value REAL, mean_value REAL,
  e1rm_kg REAL, e1rm_metric_version INT, body_mass_kg REAL, external_load_kg REAL,
  grip_type, timing_method, warmup_done INT, sleep_quality INT, hard_training_24h INT,
  discomfort INT, discomfort_area, notes, supersedes_result_id REFERENCES assessment_result,
  created_at)
assessment_attempt(result_id, attempt_index, value REAL, valid INT, stop_reason,
  load_kg, reps, rir, PK(result_id, attempt_index))
assessment_readiness_check(id, checked_on TEXT /* fecha local */, outcome
  CHECK IN ('clear','caution','not_cleared'), flagged_item_ids TEXT /* JSON array */)
```

- Un resultado por lado: knee-to-wall D/I son dos filas con el mismo `group_id`
  (columna adicional) para mostrarlos juntos.
- Triggers `BEFORE UPDATE`/`BEFORE DELETE` con `RAISE(ABORT)` en `assessment_result`,
  `assessment_attempt` y `assessment_custom_metric_version`. Correcciones: un índice único
  sobre `supersedes_result_id` impide dos correcciones del mismo resultado.
- Reversible: solo tablas nuevas; bajar de versión = soltar estas tablas (no se automatiza).
- No toca tablas existentes.

## Comandos IPC nuevos

`list_assessment_metrics`, `get_assessment_metric`, `create_custom_metric`,
`update_custom_metric`, `archive_custom_metric`, `record_assessment_result`,
`correct_assessment_result`, `list_assessment_results`, `get_assessment_comparison`,
`compare_assessment_months`, `submit_readiness_check`, `get_today_readiness`. Cada uno con
permiso en `build.rs`, capability `main`, `AppError` tipado y tipos ts-rs.

## Capabilities, permisos y CSP

Solo los permisos de los 12 comandos nuevos en la capability `main`. CSP, plugins, asset
protocol y red: **ninguno**.

## Interfaz

Entrada "Assessment" en la navegación, separada de Entrenamiento. Biblioteca con filtros por
categoría y clase; ficha; formulario de registro adaptado al tipo (intentos, lados, fuerza,
dead hang, sprint); historial con gráfico (skill `dataviz`); comparación de meses. Clase y
origen siempre con texto.

## Riesgos

- Catálogo grande con mucho texto: se escribe en tandas por categoría y lo revisa
  `fitness-evidence-reviewer`.
- Fiabilidad poblacional mal leída como individual: texto fijo de advertencia.
- Rotura de ids: test de que ningún id de la versión anterior desaparece.
