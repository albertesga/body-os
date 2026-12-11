## Why

Tito quiere que cada ficha de la biblioteca muestre cómo se hace el ejercicio con imágenes y
recomendaciones. Hoy la ficha solo tiene una figura propia (mapa muscular + pictograma) y los
pasos de técnica en texto. El repo es público: solo valen imágenes con licencia que permita
redistribuir, con atribución por imagen.

## What Changes

- Imágenes de ejecución (posición inicial y final) empaquetadas con la app para las fichas del
  catálogo que tengan una ilustración abierta que represente el mismo ejercicio.
- Fuentes (verificadas 2026-12-11, ambas CC BY-SA 4.0):
  - **Everkinetic** (github.com/everkinetic/data, `LICENSE.md` = CC BY-SA 4.0): pares
    `relaxation`/`tension` (inicio/final). Preferida cuando existe.
  - **Workout Guide** de Bryl Lim (github.com/bryllim/workout-guide, `LICENSE-ASSETS` =
    CC BY-SA 4.0; parte derivada de Everkinetic, con atribución por fotograma en `manifest.json`).
- Descartada: free-exercise-db / exercises.json (se declara dominio público pero no documenta el
  origen de las fotos; el autor admite en el issue #12 que no lo ha aclarado).
- Cobertura tras revisión visual: 100 de 116 fichas con imagen (85 con inicio y final, 15 con una sola); cada imagen se revisa a mano
  y se marca `exact` o `similar` (p. ej. mancuernas en vez de kettlebell). Las que no
  representan el ejercicio se descartan. Sin imagen: `band-chest-press`,
  `kettlebell-one-arm-press`, `band-lateral-raise`, `band-triceps-pushdown`, `curl-up`,
  `machine-crunch`, `suitcase-carry`, `single-leg-dumbbell-hip-thrust`,
  `kettlebell-front-squat`, `stiff-leg-deadlift`, `glute-ham-raise`, `wall-tibialis-raise`,
  `band-dorsiflexion`, `heel-walk`, `wrist-curl`, `wrist-extension` (16; las dos últimas se
  descartaron en la revisión porque la ilustración no deja ver la muñeca). Esas fichas siguen
  con la figura propia.
- **Catálogo** (`data/exercises/catalog.json`): campo opcional `media` por ejercicio con
  archivo, papel (`start`/`end`), coincidencia (`exact`/`similar`) y atribución (autor, URL de
  origen, licencia, cambios).
- Ficha: galería inicio/final junto a los pasos de técnica y requisitos (las
  "recomendaciones" ya existen en el catálogo); se mantiene la figura muscular propia.
- Ajustes → "Créditos de imágenes": lista de fuentes, licencias y cambios.

## Impact

- Datos: cambia el esquema del catálogo (campo nuevo opcional, sin migración SQLite).
- Tamaño: imágenes convertidas a WebP sin pérdida de una sola capa alfa (~480 px);
  estimado ≤ 2,5 MB en repo y bundle. Se mide y se fija un límite en test.
- Licencia: las imágenes adaptadas (recoloreadas/redimensionadas) quedan bajo CC BY-SA 4.0
  (`data/exercises/media/LICENSE.md`); no afecta al código. Sin red ni contenido remoto; CSP
  sin cambios (`img-src 'self'`).
- Ejercicios personalizados: sin imágenes (fuera de alcance).
