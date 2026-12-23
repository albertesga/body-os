## Why

Faltan básicos (peso muerto sumo y con barra
hexagonal, press Arnold, zancada inversa y lateral), ejercicios en casa y retos de entrada para
quien empieza. Los objetivos de fuerza solo cubren el press banca.

## What Changes

- **40 ejercicios nuevos** (116 → 156), todos con ilustración CC BY-SA de las fuentes ya usadas:
  - Empuje (10): flexión en la pared, Arnold press, push press, decline push-up, incline push-up, knee push-up,
    archer push-up, wall handstand push-up, decline bench press, cable fly inclinado.
  - Tirón (8): T-bar row, chest-supported row, Pendlay row, neutral-grip pull-up, negative
    pull-up, scapular pull-up, concentration curl, incline dumbbell curl.
  - Pierna (12): sumo deadlift, trap-bar deadlift, reverse lunge, walking lunge, lateral lunge,
    cossack squat, wall sit, jump squat, cable kickback, donkey kick,
    clamshell, superman.
  - Core y cuerpo completo (10): hollow body hold, V-up, reverse crunch, mountain climber,
    L-sit hold, dragon flag, bear crawl, crab walk, inchworm, burpee.
- **8 retos de habilidad** (26 → 34): primera flexión, flexión a una mano, plancha (planche),
  dragon flag, hollow hold de 60 s, tocar el suelo con las manos, curl nórdico y 50 burpees.
- **8 objetivos medibles** (7 → 15): sentadilla, peso muerto, peso muerto sumo, press militar, hip thrust, fondos,
  plancha frontal y perímetro de cintura.
- Ilustración para cada reto y tutorial de vídeo en 23 de los ejercicios nuevos.

## Capabilities

### Modified Capabilities
- `exercise-library`: catálogo ampliado, ejercicios que solo se eligen a mano y tamaño de imágenes.
- `skill-progressions`: retos nuevos e ilustración por reto.
- `performance-targets`: plantillas nuevas.
- `today-screen`: imagen también antes del primer plan.

## Impact

- **Datos**: `data/exercises/catalog.json`, `data/goals/skills.json` y medios. Solo se añade: ningún
  id existente cambia. Sin migraciones ni comandos nuevos.
- La generación del plan puede proponer ejercicios nuevos solo a quien la vuelva a lanzar.

## Fuera de alcance

- Clips de los ejercicios nuevos: no hay ninguno con licencia compatible.
- Cambiar planes ya creados, importar ejercicios de otras apps y consejos de dieta o de peso.

## Suposiciones

- Las fuentes se citan solo si se verifican; si no, la ficha dice "Sin fuente verificada".
- La hiperextensión inversa se descarta: su ilustración no enseña bien el movimiento. En su lugar
  entran superman y patada de glúteo, y se añaden flexión en la pared, crab walk e inchworm, que
  sirven de apoyo o de imagen a varios retos.
- El objetivo de cintura es descriptivo, sin valores ideales ni consejos de dieta.
