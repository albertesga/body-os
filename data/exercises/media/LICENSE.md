# Imágenes y clips de ejecución de ejercicios

## Imágenes (`*.webp`)

Las imágenes de esta carpeta son adaptaciones de ilustraciones de terceros publicadas bajo
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Como adaptaciones, se
distribuyen bajo la misma licencia, **CC BY-SA 4.0**. Esta licencia solo cubre las imágenes de
esta carpeta, no los clips ni el resto del repositorio.

Fuentes:

- **Everkinetic** — https://github.com/everkinetic/data (CC BY-SA 4.0).
- **Workout Guide**, de Bryl Lim — https://github.com/bryllim/workout-guide (recursos visuales
  CC BY-SA 4.0; parte de los fotogramas derivan de Everkinetic).

Cambios: convertidas a trazo de un solo color sobre fondo transparente, recortadas y
redimensionadas a 480 × 480 px (WebP sin pérdida).

La atribución de cada imagen (autor, URL de origen con commit, licencia y cambios) está en el
campo `media` de `data/exercises/catalog.json`. Se generan con
`scripts/exercise-media/build.py` a partir de `scripts/exercise-media/mapping.json`.

## Clips (`clip.mp4`)

Los 8 clips (`barbell-back-squat`, `barbell-bench-press`, `barbell-bent-over-row`,
`barbell-incline-bench-press`, `barbell-overhead-press`, `conventional-deadlift`,
`hanging-knee-raise` y `pull-up`) son adaptaciones de vídeos de **FitnessScape** publicados en
Wikimedia Commons bajo [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/).

Cambios: recortado el inicio, sin sonido, a 960 × 540 px en H.264 y con el rótulo original
sustituido por el nombre en español.

La atribución de cada clip (autor, URL de origen, licencia y cambios) está en el campo `clip` de
`data/exercises/catalog.json`. Se generan con `scripts/exercise-media/clips.mjs` a partir de
`scripts/exercise-media/clips.json`.
