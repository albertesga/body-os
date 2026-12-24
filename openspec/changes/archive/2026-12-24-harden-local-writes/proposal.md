## Why

La revisión de seguridad encontró dos escrituras que podían quedar a medias y una marca que, al corregirse,
podía cambiar de ejercicio.

## What Changes

- Corregir una marca nunca la mueve a otro ejercicio.
- Añadir una actividad al calendario es una sola transacción: si falla, no se olvida lo que se quitó a mano.
- Al rehacer A y B, primero se guarda la versión nueva y luego se recupera la rutina.

## Capabilities

### New Capabilities

### Modified Capabilities
- `personal-marks`: la corrección mantiene el ejercicio.
- `training-calendar`: añadir una actividad se guarda entera o no se guarda.

## Impact

- `crates/storage/src/{marks,calendar}.rs`, `src-tauri/src/plan.rs`. Sin migraciones ni cambios de interfaz.
