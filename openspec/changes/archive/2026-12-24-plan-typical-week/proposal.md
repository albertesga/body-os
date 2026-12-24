## Why

El usuario quiere organizar una semana tipo, con sus días de pádel, y luego poder cambiar cada semana o las
rutinas. Hoy el patrón semanal está escondido en un plegable con desplegables, añadir pádel pide un
formulario de cinco campos, y no se puede cambiar una rutina solo para un día. Además, guardar el patrón
devuelve al calendario lo que se había borrado a mano.

## What Changes

- Plan pasa a tener tres vistas: "Semana a semana", "Semana tipo" y "Mes".
- Cada día lleva un botón para añadir: pádel con un toque, mis rutinas con su dibujo, cardio o día libre. Cada
  actividad lleva su botón para quitarla.
- La semana tipo se edita igual que una semana, y cada cambio se guarda solo.
- Los ejercicios de una sesión se pueden cambiar solo para ese día o en la rutina para siempre.
- Lo que se quita o se cambia a mano en una semana se respeta al editar la semana tipo.
- Una rutina de movilidad o pliometría no cuenta como sesión de fuerza en el mínimo semanal.

## Impact

- Specs: `training-calendar`, `workout-logging`, `training-volume`, `today-screen`.
- Datos: migración 0015, solo añade dos tablas (`calendar_entry_item`, `calendar_pattern_skip`).
- Código: `crates/storage` (calendario), `crates/domain/src/calendar.rs`, `src-tauri/src/{calendar,workout,plan}.rs`,
  `src/features/calendar`, `src/features/today`. Un comando nuevo: `save_entry_routine`.
