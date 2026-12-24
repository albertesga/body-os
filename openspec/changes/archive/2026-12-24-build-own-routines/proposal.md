## Why

El usuario quiere crear sus propias rutinas. Hoy se puede, pero está escondido en un plegable, pide elegir
"un primer ejercicio" de una lista de texto y el resto se añade después en un formulario de números.

## What Changes

- Botón visible **Crear rutina** en Plan. Abre un constructor a pantalla completa: a un lado la galería
  con dibujos, buscador y zonas; al otro, la rutina. Tocar un ejercicio lo añade; tocarlo otra vez lo quita.
- Cada ejercicio entra con la dosis de su tipo y se ajusta con − y + en series y repeticiones (o
  segundos). RIR, descanso y carga siguen ahí, plegados en "Ajustar".
- **El mismo constructor** sirve para editar cualquier rutina, también las sesiones A y B.
- Cualquier rutina se puede quitar, también A y B, y deshacerlo al momento.
- El apartado pasa a llamarse **Mis rutinas**. La propuesta automática de A y B sigue, en segundo plano.

## Capabilities

### Modified Capabilities
- `training-plan`: crear una rutina completa de una vez, constructor visual y quitar cualquier rutina.

## Impact

- `create_routine` recibe la lista de ejercicios en lugar de `first_exercise_id`. Sin migraciones.
- `RoutineEditor` desaparece, sustituido por el constructor.

## Fuera de alcance

- Cambiar una rutina solo una semana (change `plan-typical-week`) y rutinas ya hechas por objetivo
  (`add-training-guides`).

## Suposiciones

- El nombre viene propuesto ("Mi rutina 1") para poder guardar sin escribir nada.
