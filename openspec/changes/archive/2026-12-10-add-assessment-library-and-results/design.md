# Design

## Contexto

Módulo nuevo e independiente del entrenamiento. No lee ni escribe `workout_*`,
`calendar_entry` ni rutinas. Solo reutiliza `profile` (masa corporal y experiencia, como
valor por defecto editable) y la función Epley de `strength-estimation`.

## Dónde vive cada cosa

| Capa | Contenido |
|---|---|
| `data/assessments/metrics.json` | Catálogo versionado (`version`), ~40 métricas; nombre en es/en y textos en es, como el catálogo de ejercicios |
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
  se usa MDC95 = 1,96 × √2 × SEM (Mokkink et al. 2023, V; el error típico de Hopkins 2000
  equivale al SEM). El PDF de Weir 2005 no fue accesible, así que no se cita para la
  fórmula. Con CV puntual, lo mismo en relativo sobre el valor de referencia. MDC90 se
  muestra pero no se usa para el veredicto.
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

### Datos de fiabilidad leídos en la implementación (tarea 1.2)

Chisholm 2012 (knee-to-wall: ICC 0,98, SEM 4,7 mm, MDC90 10,9 mm; lesión de tobillo),
Logerstedt 2010 (salto unipodal en sanos: ICC 0,92, SEM 4,61 cm, MDC95 12,78 cm), Sammoud
2021 (505: ICC 0,75, TEM 0,07 s, CV 2,59 %; prepúberes), Pauole 2000 (T-test: ICC 0,98
entre intentos, no test-retest). Descartados: un estudio de prensión en Parkinson (población
y SEM poco plausible) y uno de lanzamiento unilateral normalizado (otra prueba).

## Fecha local

Cada resultado guarda el instante UTC y la fecha local que envía la UI (validada a ±1 día
del UTC, como `CivilDate::parse_local_today`). Meses y ventanas de "hace N meses" usan la
fecha local.

## Esquema SQLite (migración `0005_assessment.sql`, aditiva)

- `assessment_custom_metric` (id `custom-<n>`, unidad, sentido, lados, `archived_at`) y
  `assessment_custom_metric_version` (nombre, categoría, intensidad, protocolo, notas).
  Unidad, sentido y lados no cambian (trigger); las versiones son inmutables.
- `assessment_measurement`: una medición con snapshot de la métrica (id, origen, versión,
  nombre, unidad, clase), instante UTC, fecha local, extras (masa corporal, lastre, agarre,
  cronometraje) y condiciones.
- `assessment_side_result` (una fila por lado: origen, medido/estimado, valor, mejor, media,
  motivo de exclusión, incompleto) y `assessment_attempt` (valor, válido, motivo de parada,
  carga, reps, RIR).
- `assessment_correction` (`superseded_id` único → `by_id` único): una medición se corrige
  una sola vez y nunca se borra.
- `assessment_readiness_check`: fecha local, resultado e ids marcados (JSON), sin texto libre.
- Triggers `BEFORE UPDATE/DELETE` con `RAISE(ABORT)` en mediciones, lados, intentos,
  correcciones, versiones y comprobaciones. No toca tablas existentes ni las referencia.
- Reversible: soltar estas tablas y volver a `user_version` 4 (no automatizado).

## Comandos IPC nuevos (9)

`get_assessment_library`, `save_custom_metric`, `set_custom_metric_archived`,
`submit_readiness_check`, `get_readiness_check`, `record_assessment_result` (también
corrige con `supersedes`), `get_metric_history`, `get_measurement_comparison`,
`compare_assessment_months`. Cada uno con permiso en `build.rs`, capability `main`,
`AppError` tipado y tipos ts-rs. Las pruebas máximas exigen la comprobación de hoy (la
fecha local la envía la UI y Rust la valida contra el reloj); el 1RM directo exige además
resultado "clear" y experiencia intermedia o avanzada del perfil.

## Capabilities, permisos y CSP

Solo los permisos de los 9 comandos nuevos en la capability `main`. CSP, plugins, asset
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

## Cambios tras la revisión (2026-12-10)

Detalle de hallazgos y respuesta en `evidence/reviews.md`.

- **Clase "validada"**: solo con datos de fiabilidad o validez leídos en una fuente V, o
  medición de referencia (VO2max de laboratorio). Prensión, plancha lateral, Sorensen,
  Cooper, 6 minutos marcha y cintura pasan a "personal" hasta leer sus valores.
- **Intensidad**: prensión, planchas y Sorensen son esfuerzos hasta el máximo y pasan a "máximo".
- **Alcance de los síntomas**: un síntoma marcado bloquea ese día las pruebas máximas y
  submáximas; enfermedad conocida o dolor en la zona, solo las máximas. Nuevo ítem
  `other-symptoms`. La lista es "inspirada en" Riebe 2015, no el algoritmo completo.
- **Correcciones**: misma fecha local que el resultado corregido; si añaden un 1RM directo
  que no había, pasan `check_direct_max` con la comprobación de ese día. Una carrera entre
  dos correcciones devuelve un error de validación, no `Internal`.
- **Comparación**: `Point` lleva `value_kind` y `timing_method`; cada referencia y cada fila
  de meses indica `timing_differs` y `both_estimates`. La UI muestra las condiciones del
  resultado y de cada referencia. `Measurement.side_difference` = derecho − izquierdo (SI).
- **Migración 0005**: CHECK en `category`, `display_unit`, `grip_type`, `timing_method` y
  `exclusion`. `check_id` solo acepta `[a-z0-9-]`.
- **Id**: `pro-agility-505` se renombra a `cod-505` antes de publicarse (el 5-10-5 es otra prueba).
- **Ángulos**: rotación de cadera y torácica se guardan en grados (`deg`); es la excepción
  al contrato SI y queda anotada en CLAUDE.md.
