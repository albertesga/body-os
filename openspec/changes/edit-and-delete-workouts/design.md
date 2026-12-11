# Design

## Modelo y migración 0012

- `ALTER TABLE workout_session ADD COLUMN edited_at TEXT NULL` (UTC ISO 8601).
- `DROP TRIGGER` de los 11 triggers `*_closed_*` de 0004 (sesión, ejercicio, serie,
  decisión de progresión).
- Nuevo `workout_session_no_reopen`: `BEFORE UPDATE OF status` cuando
  `OLD.status <> 'in-progress' AND NEW.status <> OLD.status` → `RAISE(ABORT)`. Una sesión
  cerrada nunca vuelve a "en curso" ni cambia de finalizada a cancelada.
- Los CHECK de columnas de 0004 siguen protegiendo rangos.
- Reversible: recrear los triggers de 0004, `edited_at` se ignora; `user_version` a 11.

## Edición (Rust)

Comando `update_workout_record(id, edit: WorkoutRecordEdit)`:

```
WorkoutRecordEdit {
  started_at: String,          // ISO 8601 UTC, no futuro
  duration_s: u32,             // 60..=36000
  note: Option<String>,        // ≤ 2000
  exercises: Vec<{ workout_exercise_id, sets: Vec<{ id: Option<u32>, values: SetValues, is_warmup }> }>
}
```

- La sesión debe existir y estar cerrada; si no → `AppError::NotFound` / `Conflict`.
- Cada `workout_exercise_id` debe pertenecer a la sesión; un ejercicio omitido de la lista
  se borra con sus series (quitar ejercicio). Series con `id` se actualizan, sin `id` se
  insertan (con `completed_at` = `started_at` de la sesión), las ausentes se borran.
- Validación con las mismas reglas de dominio que `complete_workout_set` (carga 0–1000 kg,
  reps 0–100, RIR 0–10, RPE 1–10 en pasos de 0,5, dolor 0–10, nota ≤ 500).
- `ended_at = started_at + duration_s`; `set_index` se renumera; estado del ejercicio
  `done` si tiene series, `skipped` si no; `edited_at = now`. Todo en una transacción.

## Borrado (Rust)

Comando `delete_workout_record(id)` (solo sesiones cerradas; la en curso se cancela).
En una transacción:
1. `DELETE FROM exercise_target WHERE source_session_id = id`.
2. Borrar `progression_decision`, `workout_set`, `workout_exercise` y la sesión.
3. Si la sesión estaba finalizada y tenía `calendar_entry_id`, y no queda otra sesión
   finalizada para esa entrada: entrada a `pending`, `completed_at = NULL`.

## Datos derivados

Historial, e1RM y progresión (`strength-estimation`), dashboard, volumen, calendario y
recomendaciones consultan las tablas `workout_*` en cada lectura: no hay caché que
invalidar. Se añaden tests que lo comprueban tras editar y borrar. Informes: la
instantánea guarda sus datos de origen y no se toca; sus referencias a ids borrados
quedan como datos históricos del informe. Las decisiones de recomendaciones guardan su
propia instantánea JSON.

## UI

- Detalle del historial: botones "Editar" y "Eliminar".
- Modo edición en la misma vista: filas de serie editables (unidad elegida, kg/lb),
  "+ Serie", quitar serie, quitar ejercicio, nota, fecha/hora (local → UTC) y duración.
  "Guardar cambios" envía el `WorkoutRecordEdit`; errores tipados se muestran en línea.
- Eliminar: diálogo "¿Eliminar el entrenamiento del 9 dic? Se borrarán 18 series de 5
  ejercicios. Los informes ya generados no cambian. Esta acción no se puede deshacer."
- Registro editado: etiqueta "Editado el …" en lista y detalle.

## Seguridad

Dos comandos nuevos con permiso explícito en la capability de la ventana principal; sin
acceso a disco ni red. Entradas validadas en Rust; errores sin detalles internos.
