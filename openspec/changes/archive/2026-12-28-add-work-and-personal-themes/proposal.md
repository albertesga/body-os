## Why

Se quiere reservar tiempo de trabajo y personal en la semana, cada uno con su color. Hoy hay que crear antes esos temas a mano.

## What Changes

- Al elegir el tema de una isla salen también **Trabajo** (violeta) y **Personal** (marrón), en la Semana y en «Prepara tu semana».
- El tema se crea al guardar la primera isla con él. Desde entonces es uno más: se renombra, cambia de color, lleva objetivo semanal y se archiva.
- En «Lo tuyo» son también las dos primeras sugerencias.
- Sus dos colores no se dan a otros temas nuevos mientras no se usen.

## Capabilities

### New Capabilities
Ninguna.

### Modified Capabilities
- `week-planner`: temas Trabajo y Personal.
- `weekly-prep`: sugerencias de Lo tuyo.

## Impact

- **Datos, migraciones, permisos y seguridad**: sin cambios. Se crean con `save_theme`, como cualquier tema propio.
- **Interfaz**: `IslandPanel`, `WeekScreen` y `prep/`.

## Suposiciones

- Se reconocen por su nombre. Si se renombra «Trabajo», se vuelve a ofrecer; si se archiva, no.

## Fuera de alcance

- Horario de trabajo fijo que se repita solo, y colores nuevos en la paleta.
