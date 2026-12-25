## Why

Tito pide más recetas, ejercicios con vídeo, objetivos y temas de aprendizaje. Hoy la app trae 627 recetas (pocas de cocina
española y de otros países), 237 ejercicios (65 sin ningún vídeo), 49 objetivos de Cuerpo y cuatro dominios en Aprender.

## What Changes

- **Recetas (+103, hasta 730)**: cocina española y mediterránea de diario, platos de cuchara, cenas de 20 minutos, comida para
  llevar y platos de México, Italia, India, Japón, Corea y Oriente Medio. Todas con foto de licencia libre.
- **Vídeos**: tutorial para los 65 ejercicios que no tienen ni clip ni tutorial.
- **Ejercicios (+40, hasta 277)**, cada uno con ilustración y tutorial. Empuje, tirón, brazos, pierna, glúteo y abdomen.
- **Objetivos de Cuerpo (+22)**: 12 retos por fases y 10 objetivos medibles.
- **Aprender: tres dominios nuevos**, Economía, Ciencia y Filosofía, con 12 temas y 96 tarjetas cada uno (288 en total),
  sus objetivos de estudio y vídeos o documentales en español cuando los haya.

## Capabilities

### Modified Capabilities
- `food-recipes`: catálogo ampliado, con foto en toda receta nueva.
- `exercise-library`: 40 ejercicios nuevos, que no entran solos en los planes.
- `exercise-videos`: todo ejercicio tiene clip o tutorial.
- `skill-progressions`: 12 retos nuevos.
- `performance-targets`: 10 plantillas nuevas.
- `learn-path`: dominios Economía, Ciencia y Filosofía.
- `learn-goals`: plantillas de los dominios nuevos.
- `learn-documentaries`: vídeos de los dominios nuevos.

## Impact

- **Datos**: solo se añade. Ningún id existente cambia ni desaparece, y nada de lo que el usuario tiene guardado se toca.
- **Base de Aprender**: al abrirse se añaden los tres dominios si faltan, sin migración ni cambio de versión. Llegan sin
  seleccionar: no aparecen en las sesiones hasta que el usuario los elige.
- Sin comandos, permisos ni conexiones nuevas. El instalador crece unos 6 MB, sobre todo por las fotos.

## Fuera de alcance

- Incluir los vídeos de YouTube dentro de la app: su licencia no lo permite. Se ven como los actuales, al pulsar y con conexión.
- Foto para las 235 recetas antiguas que no la tienen, y ejercicios de cardio (piden otra forma de registro).
- Pantallas, filtros y navegación: los lleva el repaso de toda la app.

## Suposiciones

- «Con videos» se cumple con un tutorial de YouTube revisado, preferiblemente en español.
- Cada tarjeta de los dominios nuevos lleva su fuente. Economía explica conceptos y no da consejos de inversión.
