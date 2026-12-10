# Design

## Contexto

Ya existen rutinas con versiones inmutables (`routine_version`, `routine_item`), calendario
(`calendar_entry` con `routine_version_id` al completar) y catálogo de ejercicios con
`load_type`, `laterality`, `equipment` y `tracking`. Falta registrar series. Plataforma
objetivo real: macOS (decisión de Tito); no se prueba en Windows ni Linux.

## Decisiones

### 1. Modelo: sesión con instantánea, inmutable al cerrar
- `workout_session` guarda la versión de rutina usada **y** una copia de la prescripción por
  ejercicio en `workout_exercise`. Las versiones ya son inmutables, pero la copia hace el
  registro autosuficiente (sustituciones, improvisados, catálogo que cambie) y simplifica
  consultas.
- Estados: `in_progress` → `completed` | `cancelled`. Una sola `in_progress` (índice único
  parcial).
- Inmutabilidad en dos capas: Rust rechaza escrituras sobre sesiones cerradas, y triggers
  `BEFORE UPDATE/DELETE` en las tres tablas abortan si la sesión no está `in_progress`
  (cubre bugs futuros y SQL manual). Las series no completadas se borran al cerrar, antes de
  cambiar el estado, en la misma transacción.
- El nombre del ejercicio se copia en `workout_exercise.exercise_name` para que el registro
  se lea aunque se borre un ejercicio propio.

### 2. Serie: borrador o completada
- `workout_set.completed_at` NULL = borrador (se puede borrar). Con valor = completada (se
  corrige pero no se borra mientras la sesión sigue abierta).
- Autoguardado: el frontend guarda con *debounce* de 800 ms y al instante al completar. Cada
  guardado es un comando idempotente `save_workout_set` (upsert por id), así no se pierde
  nada si la app se cierra.
- Descanso real: al completar la serie N+1 del mismo ejercicio o al saltar el temporizador,
  Rust rellena `rest_s` de la serie N si el usuario no lo escribió (`rest_s_manual = 0`).
- Temporizador: estado derivado de `completed_at` de la última serie + descanso planificado
  (+ ajustes ±15 s guardados en la sesión). Sin notificaciones ni sonido del sistema (evita
  plugins y permisos nuevos).

### 3. Unidades
- Siempre kg en BD, redondeado a gramos (3 decimales) al convertir desde lb. La preferencia
  `weight_unit` (`kg` | `lb`) vive en `training_settings`. Conversión y redondeo de
  visualización en Rust (`units.rs`) y replicados en TS solo para formatear, con tests de
  ida y vuelta.

### 4. e1RM y comparabilidad (evidencia)
- Epley con `reps + RIR`, límite `≤ 10` repeticiones efectivas (Reynolds et al. 2006, JSCR
  20(3):584–592, verificada: "no more than 10 repetitions should be used in linear
  equations"; su mejor precisión fue con 5RM). RIR ≤ 2 (fitness-assessments: series cerca
  del fallo). Sin RIR: se calcula con las reps hechas y se marca, porque puede infraestimar.
- Comparación solo por `exercise_id`: Nuzzo et al. 2024 (Sports Med 54(2):303–321,
  verificada) muestran que la relación reps–%1RM difiere entre ejercicios (p. ej. más reps
  en prensa que en press de banca al mismo %1RM). Por eso no se fusionan variantes ni
  sustitutos, y solo se calcula en `load_type = external`. Peso corporal y asistidos usan
  marcas en repeticiones (la carga real no se conoce con el dato guardado).
- Unilaterales: se compara la carga tal como se introduce (por mano o lado), coherente
  dentro del mismo `exercise_id`.
- `metric_version = 1` se devuelve con cada estimación.

### 5. Progresión
- Motor puro en `crates/domain/src/progression.rs`: entrada = prescripción copiada, series
  completadas, incremento efectivo, si hay dolor; salida = `Recommendation { load_kg,
  reps_target: Vec<u8>, action: increase|hold|reps_only|none, reason_code, params }`. Los
  textos se forman en la UI desde `reason_code` + parámetros (sin cadenas libres desde Rust).
- Incremento efectivo: override por ejercicio > equipamiento del ejercicio (primer conjunto
  de `equipment` con carga) > 2,5 kg. Con unidad lb, el incremento se muestra convertido.
- Aceptar guarda `exercise_target` (una fila por `exercise_id`, la última aceptada) y la
  decisión en `progression_decision` (histórica, inmutable con la sesión).

### 6. Calendario
- `start_workout(calendar_entry_id)` exige entrada de fuerza pendiente. Finalizar marca la
  entrada `completed` con la versión de la sesión. Desde una rutina: se crea al empezar
  una entrada de fuerza para hoy (fecha civil local enviada por la UI, validada). Libre: sin
  entrada, porque `calendar_entry` exige rutina en las de fuerza; solo aparece en el historial.
- `update_calendar_entry` rechaza con error de validación (campo `id`) toda acción salvo la
  nota en entradas con sesión en curso o completada; `delete_calendar_entry` rechaza
  cualquier entrada con registro, también cancelado.

## Rust y frontend

| Capa | Contenido |
|---|---|
| `crates/domain` | `workout` (tipos, validación de series y sesión, reglas de edición), `units`, `e1rm`, `progression`, `progress` (serie temporal y comparación de periodos) |
| `crates/storage` | migración 0004, `workout.rs` (sesión, ejercicios, series, cierre transaccional, historial paginado, consultas de progreso), ajustes e incrementos |
| `src-tauri` | comandos (abajo), permisos en `build.rs`, capability `main` |
| `src/features/workout` | pantalla en curso, tarjeta de ejercicio, fila de serie, temporizador, resumen de ejercicio, banner de recuperación |
| `src/features/history` | lista, filtros, detalle, gráfico por ejercicio y comparación de periodos (skill `dataviz`) |
| `src/features/settings` | unidad e incrementos |

## Comandos IPC nuevos

`start_workout`, `get_active_workout`, `save_workout_set`, `complete_workout_set`,
`delete_workout_set`, `add_workout_set`, `substitute_workout_exercise`,
`skip_workout_exercise`, `add_workout_exercise`, `reorder_workout_exercises`,
`control_rest_timer`, `set_workout_note`, `finish_workout`, `cancel_workout`, `list_workout_history`,
`get_workout`, `get_exercise_progress`, `compare_exercise_periods`,
`decide_progression`, `get_training_settings`, `save_training_settings`.
Modificados: `update_calendar_entry`, `delete_calendar_entry` y `get_calendar` (lista los
registros de cada entrada).

## Capabilities, permisos y CSP

Solo se añaden los permisos `allow-<comando>` de los comandos nuevos a la capability
`main` (generados en `build.rs`). Sin plugins, sin acceso a disco o red, sin cambios de CSP
ni de `tauri.conf.json`.

## Migración `0004_workout_log.sql` (aditiva, reversible)

```
workout_session(id, calendar_entry_id NULL → calendar_entry, routine_id NULL,
  routine_version_id NULL → routine_version, title, planned_duration_s NULL,
  status CHECK in_progress|completed|cancelled, started_at, ended_at NULL,
  rest_adjust_s, note NULL)          UNIQUE parcial: status = 'in_progress'
workout_exercise(id, session_id, position, exercise_id, exercise_name,
  origin CHECK planned|substituted|improvised, replaced_exercise_id NULL,
  status CHECK pending|done|skipped, sets_planned, reps_min, reps_max,
  duration_min_s, duration_max_s, rir_target, rest_s, load_intent)
workout_set(id, workout_exercise_id, set_index, is_warmup, load_kg NULL, reps NULL,
  duration_s NULL, rir NULL, rpe NULL, rest_s NULL, rest_s_manual, pain NULL,
  note NULL, completed_at NULL)      CHECKs con los rangos de la spec
progression_decision(id, workout_exercise_id, action, load_kg NULL, reps_target,
  decision CHECK accepted|rejected, decided_at)
exercise_target(exercise_id PK, load_kg NULL, reps_target, source_session_id, updated_at)
equipment_increment(equipment_id PK, increment_kg)   + filas por defecto
exercise_increment(exercise_id PK, increment_kg)
training_settings(id = 1, weight_unit CHECK kg|lb)
triggers BEFORE UPDATE/DELETE en workout_session, workout_exercise, workout_set,
  progression_decision → RAISE(ABORT) si la sesión no está in_progress
```

Reversible: `DROP` de estas tablas y triggers y `user_version = 3`. No toca tablas
anteriores. El número 0004 pasa a este change; la fase 2 usará el siguiente.

## Riesgos

- Volumen del change (≈20 tareas). Se implementa por capas con commits pequeños; la UI de
  progreso es la última y se puede separar si hace falta.
- `src-tauri` no compila en el contenedor (falta WebKitGTK): sus tests corren en CI
  (Ubuntu) y la prueba real en el Mac de Tito.
- Autoguardado con muchas escrituras: SQLite local lo soporta sin problema a esta
  escala (decenas de escrituras por minuto).
