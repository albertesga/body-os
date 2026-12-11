## Contexto

`Exercise` se carga en Rust desde `catalog.json` (`include_str!`) y llega a la UI por IPC con
tipos ts-rs. La ficha (`ExerciseSheet.tsx`) muestra `ExerciseFigure` (propia), técnica y
requisitos.

## Decisiones

1. **Formato y ubicación.** `data/exercises/media/<exercise_id>/{start,end}.webp`, WebP sin
   pérdida, 480×480, solo canal alfa útil (trazo negro sobre transparente, alfa cuantizado a 8 niveles). La UI lo pinta con
   `mask-image` y `background-color: currentColor`, así respeta el tema y el contraste.
   SVG descartado por tamaño (22–28 KB por fotograma) y por no ejecutar SVG de terceros.
2. **Empaquetado.** El frontend importa los archivos con `import.meta.glob(..., { query: '?url',
   eager: true })`: Vite los copia al bundle; se sirven desde `'self'`. Rust no lee imágenes.
3. **Esquema.** `media?: [{ file, role: "start"|"end"|"single", match: "exact"|"similar",
   note_es?, credit: { creator, source_name, source_url, license: "CC BY-SA 4.0",
   license_url, changes } }]`. Rust valida: archivo existe (test), roles sin repetir, licencia en
   lista permitida (`CC0 1.0`, `CC BY 4.0`, `CC BY-SA 4.0`), URL https.
4. **Curación.** Script reproducible `scripts/exercise-media/build.py` (Pillow) con un mapa
   revisado a mano `scripts/exercise-media/mapping.json` (id → fuente, fotogramas, match,
   nota). Recolorea a alfa, recorta márgenes, redimensiona, escribe WebP y rellena `media`.
   Las fuentes se descargan fuera del repo; el script registra el commit de origen.
5. **UI.** En la ficha, bloque "Cómo se hace": dos imágenes con pie "Posición inicial" /
   "Posición final", y debajo los pasos de técnica numerados; si `match = similar`, aviso
   "Imagen de una variante parecida: <nota>". Atribución corta bajo la imagen ("Ilustración:
   Everkinetic · CC BY-SA 4.0") con enlace a Créditos. Sin imagen → figura propia como hoy.
6. **Créditos.** Ajustes → pestaña "Créditos" generada del catálogo: fuente, autor, licencia,
   URL de la licencia como texto (la app no abre enlaces externos: no hay plugin opener ni
   navegación fuera de la app) y cambios, y lista de ejercicios por fuente.

## Riesgos

- Estilo desigual entre fuentes: se normaliza a un solo color y grosor no se toca.
- Fotogramas de Workout Guide no siempre son inicio/final reales: solo se usan los revisados;
  si no hay par válido se usa una sola imagen con `role: single`.
