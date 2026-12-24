## Why

El usuario pide "un modo de recomendaciones para mejorar en el pádel (qué ejercicios y cómo hacerlos)" y lo mismo
para hipertrofia, fuerza y longevidad. Los Consejos actuales salen de los datos registrados: no dicen por
dónde empezar ni qué rutina hacer.

## What Changes

- Plan gana "Recomendaciones para mejorar": cuatro guías con dibujo (pádel, músculo, fuerza y longevidad).
- Cada guía enseña lo que más cuenta en frases cortas, y sus rutinas con los ejercicios dibujados, la dosis
  y para qué sirve cada uno. Tocar un ejercicio abre su ficha con vídeo y técnica.
- "Añadir a mis rutinas" la guarda con un toque; desde ahí se pone en la semana tipo.
- Cada rutina se adapta al material y al nivel del perfil. Dosis de las mismas reglas que el resto de la app.
- Los avisos de salud están siempre a la vista. Cada afirmación dice su fuente o que es criterio práctico.

## Capabilities

### New Capabilities
- `training-guides`: guías por objetivo con principios citados y rutinas listas para añadir.

### Modified Capabilities
- `training-plan`: los avisos de salud cubren todas las rutinas activas, no solo el objetivo del perfil.
- `exercise-library`: añadir una rutina de una guía cuenta como elegir sus ejercicios.

## Impact

- `data/guides/guides.json` (nuevo), `crates/domain/src/guides.rs`, `src-tauri/src/guides.rs`.
- Comandos nuevos `get_training_guides` y `add_guide_routine`. Sin migraciones.
- `src/features/guides/`, `PlanScreen`, `CalendarScreen` (vista controlable desde fuera).
- Referencias nuevas en `.claude/skills/fitness-science/references.md`.
