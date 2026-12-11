# Proposal

## Why

Petición de Tito (2026-12-11): poder **editar y eliminar entrenamientos** ya registrados.
Hoy un entrenamiento finalizado o cancelado es inmutable (spec `workout-history`, triggers
de la migración 0004): un error de tecleo (100 kg en vez de 10 kg) o una sesión duplicada
falsean para siempre el e1RM, las marcas, el dashboard y las recomendaciones.

## What Changes

- **Editar un registro cerrado** (finalizado o cancelado) desde el detalle del historial:
  valores de cada serie (carga, reps, duración, RIR/RPE, calentamiento, dolor, nota),
  añadir y quitar series, quitar un ejercicio entero, nota de la sesión, fecha y hora de
  inicio y duración. Se guarda todo junto ("Guardar cambios" / "Descartar") con la misma
  validación en Rust que el registro en vivo. El registro queda marcado "Editado el …".
- **Eliminar un registro** con confirmación que dice qué se pierde (n series, ejercicios).
  Borrado definitivo (datos de salud: borrar es borrar). Arrastra sus decisiones de
  progresión y el objetivo de carga propuesto desde esa sesión; si completaba una entrada
  del calendario, la entrada vuelve a pendiente y ya se puede mover o borrar.
- **Datos derivados coherentes**: historial, e1RM, marcas, dashboard, calendario y
  recomendaciones se calculan al vuelo, así que reflejan la edición o el borrado al
  momento. Los **informes ya generados no cambian** (instantáneas inmutables, spec
  `progress-reports`); se avisa en la confirmación.
- **Fuera de alcance**: los datos importados no se editan (solo borrado por lote, ya
  existe); los objetivos no leen entrenamientos; la sesión en curso ya permite editar y
  quitar series no completadas; las entradas planificadas sin registro ya se pueden mover,
  omitir y borrar (spec `training-calendar`). No se cambia el ejercicio de un registro
  (para eso, quitarlo; añadir ejercicios a un registro cerrado queda para otro change).

## Suposiciones

- Borrado definitivo, sin papelera ni deshacer (más simple y coherente con privacidad).
- Sin historial de versiones de la edición; solo la marca `edited_at`.
- Un ejercicio que se queda sin series en la edición pasa a "omitido".

## Capabilities

### New Capabilities
- (ninguna)

### Modified Capabilities
- `workout-history`: el registro deja de ser inmutable; se añaden edición y borrado con
  coherencia de datos derivados.

## Impact

- Migración **0012**: los triggers de inmutabilidad de 0004 se recrean para permitir
  escribir en una sesión cerrada solo dentro de la edición o el borrado explícitos
  (tabla `workout_record_unlock`); añade `workout_session.edited_at` y un trigger que
  impide reabrir una sesión cerrada.
- `crates/storage/src/workout.rs`: `update_workout_record`, `delete_workout_record`.
- `crates/domain`: validación de la edición (reutiliza la de series).
- `src-tauri`: dos comandos nuevos (`update_workout_record`, `delete_workout_record`) y su
  permiso en la capability de la ventana principal.
- Frontend: modo edición y borrado en `src/features/history/`.
