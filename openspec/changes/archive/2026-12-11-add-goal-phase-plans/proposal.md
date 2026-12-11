# Proposal

## Why

Tito (2026-12-11): "Que los objetivos y sus entrenamientos tengan también ejercicios y
recomendaciones de cuánto y cómo hacerlo. Y hacerlo por fases y saber cuánto te queda para
llegar a cumplirlo". Hoy un objetivo de habilidad tiene etapas con criterio (p. ej. "L-sit de
10 s"), pero no dice qué entrenar en cada etapa, con qué dosis ni cómo, y el progreso solo es
"etapas logradas / totales".

## What Changes

- **Fases**: las etapas de un objetivo de habilidad se presentan como fases. En objetivos
  de rendimiento y libres, las fases son los tramos entre hitos numéricos (sin hitos, una
  sola fase hasta el target).
- **Plan por fase**: cada fase tiene una práctica principal (el movimiento de la etapa con
  2–4 claves de "cómo hacerlo") y 0–3 ejercicios de apoyo de la biblioteca, cada uno con
  pauta: series, repeticiones o segundos (por lado si aplica), descanso y días por semana.
- **Catálogo**: `data/goals/skills.json` añade el plan de las 138 etapas de las 26
  habilidades; las plantillas de rendimiento añaden ejercicios de apoyo de la biblioteca
  cuando existen (press banca, dominadas, dead hang).
- **Honestidad**: las pautas de práctica son criterio de producto y se rotulan "Pauta
  orientativa, sin referencia verificada". Los ejercicios de apoyo usan la prescripción
  existente (`exercise/prescription.rs`) con sus bases verificadas o heurísticas; la
  frecuencia ≥2 días/semana cita ACSM 2026 solo donde aplica (fuerza).
- **Personalizar**: el plan se copia al objetivo al crearlo (como las etapas) y el usuario
  puede añadir, editar y quitar elementos de cada fase (ejercicio de la biblioteca o
  práctica propia con texto libre). Objetivos ya creados reciben el plan del catálogo por
  coincidencia de habilidad y nombre de etapa.
- **Cuánto falta**: por fase (mejor marca registrada frente al criterio: "faltan 4 s") y en
  total (fases que quedan, % y distancia en la unidad del objetivo). Estimación de tiempo
  solo con tu propio ritmo (≥2 fases logradas), rotulada como estimación y comparada con la
  fecha objetivo si existe.
- **Entrenar la fase**: botón "Entrenar esta fase" que abre una sesión libre del registro
  de entrenamientos con los ejercicios de apoyo de la fase ya añadidos y su pauta como
  objetivo; la práctica principal se registra como intento del objetivo (flujo actual).

**Afecta a**: catálogo de objetivos, migración SQLite 0013 (tabla nueva, aditiva),
comandos IPC nuevos y una variante nueva de `start_workout`. Sin datos de salud nuevos.

## Capabilities

### New Capabilities
- `goal-phase-plans`: fases, plan por fase, pautas, personalización y sesión de la fase.
- `goal-progress-remaining`: cuánto falta por fase y en total, y estimación por ritmo.

### Modified Capabilities
- `goals`: la vista de progresión pasa a ser de fases con su plan.
- `workout-logging`: iniciar una sesión desde una fase de objetivo.

## Suposiciones

- "Fase" = etapa en habilidades; no se agrupan etapas en bloques mayores.
- La práctica principal no es un ejercicio de la biblioteca (la mayoría de etapas, como
  "Tuck L-sit", no existen allí) y no se registra en el entrenamiento, sino como intento.
- Las imágenes de ejercicios y editar o borrar entrenamientos van en otros changes.
- Editar el plan no se anota en el historial del objetivo (evita reconstruir la tabla
  `goal_event` con su CHECK de tipos); el plan muestra su fecha de última edición.

## Fuera de alcance

- Programar las fases en el calendario semanal o mezclarlas con el plan A/B.
- Ajuste automático de la pauta según los intentos (sería otra regla de progresión).
- Plazos "recomendados" por fase: no hay fuente verificada; solo la estimación por ritmo propio.
