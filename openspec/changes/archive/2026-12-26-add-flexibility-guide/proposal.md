## Why

Tito quiere ganar flexibilidad en isquios, caderas, espalda baja y rotación de tronco, con fuerza y con estiramientos. La
app ya tiene ejercicios para ello, pero no dice cuáles son ni cómo cambiar la ejecución y la dosis para ese fin.

## What Changes

- **Marca de flexibilidad** en 36 ejercicios del catálogo: zona, tipo (fuerza, estiramiento o movilidad) y cómo hacerlo.
- **Filtro «Flexibilidad»** en Ejercicios, con las cuatro zonas.
- **Bloque «Para ganar flexibilidad»** en la ficha, a la vista, con la indicación y la dosis propia.
- **Quinta guía en Plan, «Ganar flexibilidad»**, con tres rutinas: fuerza, estiramientos, y giro y espalda.
- **8 ejercicios nuevos**, con ilustración y tutorial, aprobados por Tito (2026-12-26).

## Capabilities

### Modified Capabilities
- `exercise-library`: marca, filtro, bloque en la ficha y ejercicios nuevos.
- `training-guides`: quinta guía, con dosis de flexibilidad.

## Impact

- **Datos**: campo opcional `flexibility` en `data/exercises/catalog.json` y en el tipo `Exercise`. Solo se añade: sin
  migración, sin cambio de ids y sin tocar nada guardado por el usuario.
- Sin comandos, permisos ni conexiones nuevas.

## Fuera de alcance

- Apuntar y dibujar la medida dedos-suelo a lo largo del tiempo. El reto «Tocar el suelo con las manos» ya existe.
- Prometer que previene lesiones o que la ganancia dura para siempre.
