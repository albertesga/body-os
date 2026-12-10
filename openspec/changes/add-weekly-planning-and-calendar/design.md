# Design

## Context

Base: `add-exercise-library` (PR 6). Catálogo de ejercicios embebido (JSON), ejercicios
propios y selección por músculo con historial en SQLite (migración 0002), prescripción
orientativa en `crates/domain/src/exercise/prescription.rs` con bases verificadas o
heurísticas. Perfil con objetivo principal, días disponibles, duración preferida y máxima y
equipamiento. Un solo usuario local. Motivación en `proposal.md`.

Lo verificado de ACSM 2026 (Currier et al., MSSE 58(4):851–872, PMC12965823, leído
2026-12-10): ≥2 sesiones/semana con todos los grupos principales; fuerza ≥80 % 1RM, 2–3
series/sesión y ejercicio al inicio de la sesión; hipertrofia con más volumen (≥10
series/semana, dosis-respuesta) y ≥2 series por ejercicio; potencia 30–70 % 1RM con máxima
velocidad intencional; entrenar al fallo no mejora de forma consistente fuerza, hipertrofia
ni potencia. No da rangos de repeticiones, descansos, duración de sesión, reglas de
progresión, recuento de series indirectas ni pautas para otros deportes (datos
insuficientes sobre entrenamiento concurrente). No exige cuerpo completo. Todo lo que no
está en esa lista se etiqueta como heurística.

## Goals / Non-Goals

**Goals:** todas las reglas (generación, prescripción, volumen, reprogramación, avisos,
recomendaciones, progresión) en Rust puro y testeadas; UI sin lógica de negocio; rutinas
versionadas e inmutables por versión; calendario por fechas civiles.

**Non-Goals:** registro de series, sincronización externa, notificaciones, i18n completa.

## Decisions

### D1. Huecos de rutina como datos del dominio

`plan::slots` define cada hueco: id (`horizontal-push`, `vertical-pull`, `knee-dominant`,
`knee-flexion`, `calf`, `accessory`, `hip-extension`, `upper-push`, `horizontal-pull`,
`knee-extension`, `shoulders-arms`, `core`), patrones admitidos, músculos principales
admitidos, rol (principal o accesorio) y si es opcional. Resolver un hueco = filtrar la
biblioteca (catálogo + propios no archivados) por esa regla. Así los patrones gruesos del
catálogo (`isolation-lower`) se distinguen por músculo principal sin cambiar el catálogo.
Alternativa descartada: añadir patrones nuevos al catálogo (toca datos versionados).

Orden: huecos principales en el orden del enunciado, accesorios al final. Elección:
selección del usuario (referencia > secundario > alternativa) y, si no hay, catálogo
filtrado por equipamiento del perfil y nivel ≤ experiencia, desempate estable por id.
Un ejercicio no se repite dentro de la misma rutina.

### D2. Prescripción

Se reutiliza `exercise::prescription` y se amplía con `power` (30–70 % 1RM, intención de
velocidad máxima, RIR alto) y con `load_intent` y `rest_s`. Cada campo mantiene
`PrescriptionBasis { verified }`. Descanso por defecto: 150 s principales, 90 s accesorios
(heurística). Duración estimada = Σ series × (40 s de trabajo + descanso) + 5 min de
calentamiento (heurística, editable en el futuro); solo para avisar.

### D3. Modelo de datos (migración `0003_training_plan.sql`, aditiva)

```sql
routine(id TEXT PK, name TEXT, kind TEXT CHECK (kind IN ('a','b','extra')),
  variant_of TEXT NULL REFERENCES routine(id), created_at, archived_at NULL)
routine_version(id INTEGER PK, routine_id TEXT REFERENCES routine(id), version INTEGER,
  target_duration_s INTEGER, goal TEXT, created_at, note TEXT NULL,
  UNIQUE (routine_id, version))
routine_item(version_id INTEGER REFERENCES routine_version(id), position INTEGER,
  exercise_id TEXT, slot TEXT NULL, proposed INTEGER, sets INTEGER, reps_min INTEGER NULL,
  reps_max INTEGER NULL, duration_min_s INTEGER NULL, duration_max_s INTEGER NULL,
  rir_target INTEGER NULL, rest_s INTEGER, load_intent TEXT NULL,
  progression TEXT NULL /* JSON de la regla */, PRIMARY KEY (version_id, position))
weekly_pattern(weekday INTEGER, position INTEGER, entry_kind TEXT, routine_id TEXT NULL,
  title TEXT NULL, duration_s INTEGER NULL, PRIMARY KEY (weekday, position))
calendar_entry(id INTEGER PK, date TEXT /* YYYY-MM-DD civil */, entry_kind TEXT CHECK (...),
  routine_id TEXT NULL, routine_version_id INTEGER NULL /* fijada al completar */,
  title TEXT, planned_duration_s NULL, status TEXT CHECK (status IN ('pending','completed','skipped')),
  from_pattern INTEGER, moved_manually INTEGER, intensity_cr10 INTEGER NULL,
  actual_duration_s INTEGER NULL, note NULL, created_at, updated_at, completed_at NULL)
recovery_check_in(date TEXT PK, fatigue INTEGER NULL, pain INTEGER NULL, pain_region TEXT NULL,
  pain_note NULL, sleep_quality INTEGER NULL, availability TEXT NULL, available_s INTEGER NULL,
  updated_at)
training_block(id INTEGER PK, start_date TEXT, weeks INTEGER, goal TEXT, rir_by_week TEXT /* JSON */,
  created_at, ended_at NULL)
deload_week(week_start TEXT PK, created_at)
plan_settings(id INTEGER PK CHECK (id = 1), indirect_factor REAL CHECK (... BETWEEN 0 AND 1),
  increments TEXT /* JSON por equipamiento */)
```

Las versiones nunca se editan: guardar = insertar versión + items en una transacción. Las
entradas pendientes apuntan a la rutina (usan la última versión); al completarlas se fija
`routine_version_id`. Rangos con `CHECK` iguales a la validación Rust. Reversible: borrar
estas tablas y volver `user_version` a 2.

### D4. Fechas civiles

`domain::civil_date::CivilDate` (año, mes, día) con días desde época (algoritmo de Howard
Hinnant), día de la semana ISO, lunes de la semana y suma de días. Sin dependencia nueva.
La fecha "hoy" la calcula la UI en zona local y la pasa al comando como `YYYY-MM-DD`; Rust
la valida. Los instantes siguen en UTC (RFC 3339) como hasta ahora.

### D5. Calendario y patrón

Al guardar el patrón: borrar entradas futuras `pending` con `from_pattern = 1` y
`moved_manually = 0`, y crear las de las próximas 12 semanas. `get_calendar(range)` devuelve
entradas, contador de fuerza por semana, próxima sesión, avisos y recomendaciones. Mover y
omitir devuelven `needs_confirmation` si dejan la semana en <2 y el comando se repite con
`confirmed: true`. Drag and drop con la API HTML nativa más un botón "Mover" con selector
de fecha accesible por teclado; sin librerías nuevas.

### D6. Volumen y recomendaciones

`volume::weekly(entries, routines, library, factor)` → por músculo `{direct, indirect,
weighted}`, por grupo (grupo de `muscles.md`) y listas incluidos / solo indirectos / no
incluidos. Se calcula al vuelo, no se guarda (`metric_version = 1` en la respuesta).
`recovery::recommendations(date, entries, check_ins)` → lista de recomendaciones con
`reason` y `heuristic: true`. No escriben en la base.

### D7. Progresión

`progression::next(rule, last_session_sets, increment)` → propuesta y explicación en
español. Incrementos por equipamiento en `plan_settings`; el del ejercicio se elige por su
equipamiento principal. Sin consumo real en esta fase: la UI muestra la regla y una vista
previa con un ejemplo.

### Comandos IPC nuevos

`generate_training_plan`, `list_routines`, `get_routine` (con versiones),
`save_routine_version`, `create_routine` (variante, duplicado o vacía),
`set_routine_archived`, `get_weekly_pattern`, `save_weekly_pattern`, `get_calendar`,
`add_calendar_entry`, `update_calendar_entry` (mover, completar, omitir, intensidad),
`delete_calendar_entry`, `get_weekly_volume`, `save_recovery_check_in`,
`get_plan_settings`, `save_plan_settings`, `save_training_block`, `set_deload_week`.
Cada uno con `allow-*` en `build.rs` y `capabilities/main.json`; errores `AppError`.
18 comandos: se agrupan en `src-tauri/src/plan.rs` y `calendar.rs`.

### Capabilities, permisos y CSP

Solo permisos nuevos de comandos propios en la capability `main-window`. Sin plugins, sin
red, sin cambios de CSP ni de `tauri.conf.json`.

### Frontend

Pantallas nuevas en la barra: "Plan" (rutinas A/B, edición, versiones, volumen y
cobertura en mapa) y "Calendario" (semana, mes, recuperación). Tests con `mockIPC`.

## Risks / Trade-offs

- [Volumen planificado confundido con realizado] → etiqueta fija "planificado" y `metric_version`.
- [Recomendaciones percibidas como médicas] → texto de heurística, sin diagnóstico, derivación ante dolor (regla 4).
- [Fechas civiles vs UTC] → excepción documentada; el día lo decide la UI en zona local.
- [Cambio grande] → tareas por capa con tests en cada grupo; commits pequeños.
- [Ejercicio del catálogo retirado en una rutina] → se muestra "Ejercicio no disponible" como en la selección.

## Migration Plan

Migración 0003 aditiva, en transacción, probada desde una base en versión 2 con datos.
Rollback: eliminar las tablas nuevas y poner `user_version = 2`.
