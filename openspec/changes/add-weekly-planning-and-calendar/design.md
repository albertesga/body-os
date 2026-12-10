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

**Goals:** todas las reglas (generación, prescripción, volumen, reprogramación, avisos)
en Rust puro y testeadas; UI sin lógica de negocio; rutinas
versionadas e inmutables por versión; calendario por fechas civiles.

**Non-Goals:** recuperación y progresión (fase 2), registro de series, sincronización externa, notificaciones, i18n completa.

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
routine(id INTEGER PK, kind TEXT CHECK (kind IN ('a','b','extra')),
  variant_of INTEGER NULL REFERENCES routine(id), created_at, archived_at NULL)
routine_version(id INTEGER PK, routine_id REFERENCES routine(id), version INTEGER,
  name TEXT, goal TEXT, target_duration_s INTEGER CHECK (600..10800), note NULL, created_at,
  UNIQUE (routine_id, version))
routine_item(version_id REFERENCES routine_version(id), position, exercise_id, slot NULL,
  proposed, sets CHECK (1..10), reps_min/reps_max NULL CHECK (1..50),
  duration_min_s/duration_max_s NULL CHECK (1..600), rir_target NULL CHECK (0..10),
  rest_s CHECK (0..600), load_intent NULL, PRIMARY KEY (version_id, position),
  CHECK reps xor duration)
weekly_pattern(weekday 1..7, position, kind, routine_id NULL, title NULL, duration_s NULL,
  PRIMARY KEY (weekday, position), CHECK ((kind = 'strength') = (routine_id IS NOT NULL)))
calendar_entry(id INTEGER PK, date TEXT GLOB 'YYYY-MM-DD', kind, routine_id NULL,
  routine_version_id NULL /* fijada al completar */, title, planned_duration_s NULL,
  status CHECK (pending|completed|skipped), from_pattern, moved_manually,
  pattern_date NULL /* día en que la puso el patrón */, note NULL, created_at, updated_at,
  completed_at NULL, CHECK ((kind = 'strength') = (routine_id IS NOT NULL)))
plan_settings(id = 1, indirect_factor REAL CHECK (0..1) DEFAULT 0.5,
  pattern_horizon TEXT NULL /* último día materializado */)
```

El nombre vive en `routine_version` para que renombrar también quede versionado.

Las versiones nunca se editan: guardar = insertar versión + items en una transacción. Las
entradas pendientes apuntan a la rutina (usan la última versión); al completarlas se fija
`routine_version_id`. Rangos con `CHECK` iguales a la validación Rust. La fase 2 añadirá sus tablas en una
migración 0004. Reversible: borrar
estas tablas y volver `user_version` a 2.

### D4. Fechas civiles

`domain::civil_date::CivilDate` (año, mes, día) con días desde época (algoritmo de Howard
Hinnant), día de la semana ISO, lunes de la semana y suma de días. Sin dependencia nueva.
La fecha "hoy" la calcula la UI en zona local y la pasa al comando como `YYYY-MM-DD`; Rust
la valida. Los instantes siguen en UTC (RFC 3339) como hasta ahora.

### D5. Calendario y patrón

Al guardar el patrón: borrar entradas futuras `pending` con `from_pattern = 1` y
`moved_manually = 0`, y crear las de las próximas 12 semanas salvo las que ya existan con la
misma `pattern_date`, tipo, rutina y título (así una sesión movida, completada u omitida no se
duplica). `get_calendar` amplía el horizonte al pasar el tiempo, solo con fechas posteriores
al horizonte guardado, para que una entrada borrada no reaparezca. `get_calendar(range)` devuelve
entradas, contador de fuerza por semana, próxima sesión, avisos y recomendaciones. Mover y
omitir devuelven `needs_confirmation` si dejan la semana en <2 y el comando se repite con
`confirmed: true`. Drag and drop con la API HTML nativa más un botón "Mover" con selector
de fecha accesible por teclado; sin librerías nuevas.

### D6. Volumen

`volume::weekly(entries, routines, library, factor)` → por músculo `{direct, indirect,
weighted}`, por grupo (grupo de `muscles.md`) y listas incluidos / solo indirectos / no
incluidos. Se calcula al vuelo, no se guarda (`metric_version = 1` en la respuesta).

### Comandos IPC nuevos (14)

Plan (`src-tauri/src/plan.rs`): `preview_training_plan` (genera sin guardar),
`apply_training_plan` (recalcula en Rust y guarda A/B como versión nueva; propone patrón si no
hay), `get_plan`, `save_routine_version`, `get_routine_versions`, `create_routine` (variante,
copia o desde un ejercicio), `set_routine_archived`, `get_weekly_volume`,
`save_plan_settings`.

Calendario (`src-tauri/src/calendar.rs`): `get_calendar` (rango ≤62 días, semanas, próxima
sesión y patrón), `save_weekly_pattern`, `add_calendar_entry`, `update_calendar_entry`
(mover, completar, omitir, reabrir, nota; devuelve `needs_confirmation` si la semana baja de
2 y se repite con `confirmed: true`), `delete_calendar_entry`.

Cada uno con `allow-*` en `build.rs` y `capabilities/main.json`; errores `AppError`.

### Capabilities, permisos y CSP

Solo permisos nuevos de comandos propios en la capability `main-window`. Sin plugins, sin
red, sin cambios de CSP ni de `tauri.conf.json`.

### Frontend

Pantallas nuevas en la barra: "Plan" (rutinas A/B, edición, versiones, volumen y
cobertura en mapa) y "Calendario" (semana y mes). Tests con `mockIPC`.

## Risks / Trade-offs

- [El crate `src-tauri` no compila en el contenedor (faltan WebKitGTK y no se pueden instalar)]
  → sus módulos se compilan y testean en un crate espejo sin Tauri (mismo código, `State`
  simulado); la compilación real la hace la CI en macOS, Windows y Linux.

- [Volumen planificado confundido con realizado] → etiqueta fija "planificado" y `metric_version`.
- [Fechas civiles vs UTC] → excepción documentada; el día lo decide la UI en zona local.
- [Cambio grande] → tareas por capa con tests en cada grupo; commits pequeños.
- [Ejercicio del catálogo retirado en una rutina] → se muestra "Ejercicio no disponible" como en la selección.

## Migration Plan

Migración 0003 aditiva, en transacción, probada desde una base en versión 2 con datos.
Rollback: eliminar las tablas nuevas y poner `user_version = 2`.
