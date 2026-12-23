## Why

Faltan básicos (peso muerto sumo y con barra
hexagonal, press Arnold, zancada inversa y lateral), ejercicios en casa y retos de entrada para
quien empieza. Los objetivos de fuerza solo cubren el press banca.

## What Changes

- **36 ejercicios nuevos** (116 → 152), todos con ilustración CC BY-SA de las fuentes ya usadas:
  - Empuje (9): Arnold press, push press, decline push-up, incline push-up, knee push-up,
    archer push-up, wall handstand push-up, decline bench press, cable fly inclinado.
  - Tirón (8): T-bar row, chest-supported row, Pendlay row, neutral-grip pull-up, negative
    pull-up, scapular pull-up, concentration curl, incline dumbbell curl.
  - Pierna (11): sumo deadlift, trap-bar deadlift, reverse lunge, walking lunge, lateral lunge,
    cossack squat, wall sit, jump squat, cable kickback, clamshell, reverse hyperextension.
  - Core y cuerpo completo (8): hollow body hold, V-up, reverse crunch, mountain climber,
    L-sit hold, dragon flag, bear crawl, burpee.
- **8 retos de habilidad** (26 → 34): primera flexión, flexión a una mano, plancha (planche),
  dragon flag, hollow hold de 60 s, tocar el suelo con las manos, curl nórdico y 50 burpees.
- **7 objetivos medibles** (7 → 14): sentadilla, peso muerto, press militar, hip thrust, fondos,
  plancha frontal y perímetro de cintura.
- Ilustración para cada reto.

## Capabilities

### Modified Capabilities
- `exercise-library`: catálogo ampliado y límite de tamaño de medios.
- `skill-progressions`: retos nuevos e ilustración por reto.
- `performance-targets`: plantillas nuevas.

## Impact

- **Datos**: `data/exercises/catalog.json`, `data/goals/skills.json` y medios. Solo se añade: ningún
  id existente cambia. Sin migraciones ni comandos nuevos.
- La generación del plan puede proponer ejercicios nuevos solo a quien la vuelva a lanzar.

## Suposiciones

- Las fuentes se citan solo si se verifican; si no, la ficha dice "Sin fuente verificada".
- Los ids definitivos y la lista pueden variar en ±3 si una ilustración no es correcta.
- El objetivo de cintura es descriptivo, sin valores ideales ni consejos de dieta.
