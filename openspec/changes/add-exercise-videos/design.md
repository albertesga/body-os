## Decisions

1. **Servidor puente en Rust.** `TcpListener` en `127.0.0.1` y en `::1` (`localhost` puede ser
   cualquiera de los dos), con el mismo puerto libre. Solo `GET /v/<código>/<id>`: el código es
   aleatorio en cada arranque, para que una web abierta en el navegador no pueda averiguar que la app
   está en marcha probando puertos, y `<id>` debe existir en el catálogo cargado (no basta con el formato). Devuelve HTML fijo con un iframe a
   `https://www.youtube-nocookie.com/embed/<id>`, CSP propia (`default-src 'none'; frame-src
   https://www.youtube-nocookie.com; style-src 'unsafe-inline'`) y `Referrer-Policy:
   strict-origin-when-cross-origin`. Arranca al pedir el primer tutorial, exige `Host: localhost:<puerto>`,
   limita tamaño, tiempo y conexiones, y no lee disco ni expone comandos.
   Sin `frame-ancestors`: la página no tiene datos ni acciones que proteger, y nombrar ahí el
   esquema propio de la app no es fiable en todos los WebView. Con los vídeos desactivados responde
   404. Alternativa descartada: `tauri-plugin-localhost` sirve toda la app por HTTP y amplía permisos.
2. **IPC**: `get_tutorial_url(exercise_id)` devuelve la URL local; `open_tutorial_in_browser(exercise_id)`
   abre la URL construida en Rust, con la crate `open` y sin permiso de `opener` para la WebView.
   `get_app_preferences` y `save_app_preferences` leen y guardan el interruptor; con él apagado,
   Rust rechaza los otros dos. La WebView nunca envía URLs ni ids de vídeo.
3. **CSP**: `frame-src http://localhost:*` (el puerto es dinámico); `media-src` no cambia.
   El iframe lleva `sandbox="allow-scripts allow-same-origin allow-presentation"`.
   Capabilities: ninguna nueva para el origen local, así que no tiene IPC. `localhost:*` es más
   amplio que un puerto, pero la página solo crea marcos con la URL que devuelve Rust.
   El marco comparte WebView con la app, así que dos cosas no dependen de la CSP: las fotos y vídeos
   del usuario se sirven en `bodyos-media://localhost/<código>/<id>` con otro código aleatorio que
   viaja por IPC (`GoalDetail.media_base`), y toda petición de cámara, micrófono o ubicación se
   deniega en `on_permission_request`.
4. **Clips**: H.264 MP4, 960 px, sin audio, ≤300 KB cada uno, en `data/exercises/media/<id>/clip.mp4`.
   Van dentro del binario y se sirven en `bodyos-media://localhost/clip/<id>/clip.mp4`, con rangos:
   WebKit no reproduce vídeo de un servidor que no los admite, y el protocolo de los archivos de la
   interfaz no los garantiza. Se generan con `scripts/exercise-media/clips.mjs`. Si un clip no se
   puede reproducir, queda la ilustración.
5. **Migración 0014**: tabla `app_preference(key, value)`; aditiva. Reversible borrando la tabla.
   Sin fila, vídeos activados; con un valor que no se entiende, desactivados.
6. **`reviewed_on`** es el día en que se consultaron título y canal del vídeo en el oEmbed de YouTube.
7. **Dolor sin series hechas**: al cerrar la sesión, Rust lo escribe en la nota, porque las series sin
   hacer se descartan. Antes lo escribía la interfaz al saltar, y se perdía con una nota larga.

## Ejercicios sin tutorial

De 116, 55 tienen tutorial. Para estos 61 no se ha buscado o no se ha encontrado uno en español
verificable; siguen con clip o ilustración:
`machine-chest-press`, `pec-deck`, `band-chest-press`, `machine-seated-row`, `straight-arm-
pulldown`, `band-row`, `band-pull-apart`, `barbell-shrug`, `dumbbell-pullover`, `machine-shoulder-
press`, `landmine-press`, `kettlebell-one-arm-press`, `cable-lateral-raise`, `band-lateral-raise`,
`dumbbell-front-raise`, `reverse-pec-deck`, `ez-bar-curl`, `dumbbell-alternating-curl`, `cable-
curl`, `preacher-curl`, `band-curl`, `dumbbell-overhead-triceps-extension`, `lying-barbell-
triceps-extension`, `bench-dip`, `diamond-push-up`, `band-triceps-pushdown`, `wrist-curl`, `wrist-
extension`, `reverse-curl`, `dead-hang`, `curl-up`, `crunch`, `cable-crunch`, `machine-crunch`,
`russian-twist`, `cable-woodchop`, `back-extension`, `suitcase-carry`, `single-leg-dumbbell-hip-
thrust`, `band-glute-bridge`, `cable-pull-through`, `kettlebell-front-squat`, `bodyweight-squat`,
`stiff-leg-deadlift`, `good-morning`, `seated-leg-curl`, `glute-ham-raise`, `single-leg-
kettlebell-romanian-deadlift`, `stability-ball-leg-curl`, `machine-hip-adduction`, `cable-hip-
adduction`, `machine-hip-abduction`, `cable-hip-abduction`, `banded-lateral-walk`, `side-lying-
hip-abduction`, `seated-calf-raise`, `single-leg-dumbbell-calf-raise`, `leg-press-calf-raise`,
`wall-tibialis-raise`, `band-dorsiflexion`, `heel-walk`.

## Risks / Trade-offs

- YouTube puede cambiar sus reglas o retirar vídeos → la ficha sigue siendo útil con clip o
  ilustración, y queda "Abrir en el navegador".
- macOS puede bloquear HTTP local en la app firmada (App Transport Security) → se comprueba en el
  Mac con build real. `NSAllowsLocalNetworking` ya está en `src-tauri/Info.plist`: solo permite HTTP
  hacia la propia máquina y la red local.
- El reproductor de YouTube no avisa a la página de sus errores → "Abrir en el navegador" está
  siempre visible debajo.
