## Decisions

1. **Servidor puente en Rust.** `TcpListener` en `127.0.0.1:0`, solo `GET /v/<id>`, donde `<id>` debe
   existir en el catálogo cargado (no basta con el formato). Devuelve HTML fijo con un iframe a
   `https://www.youtube-nocookie.com/embed/<id>`, CSP propia (`default-src 'none'; frame-src
   https://www.youtube-nocookie.com; style-src 'unsafe-inline'`) y `Referrer-Policy:
   strict-origin-when-cross-origin`. Arranca al pedir el primer tutorial, exige `Host: localhost:<puerto>`,
   limita tamaño, tiempo y conexiones, y no lee disco ni expone comandos.
   Alternativa descartada: `tauri-plugin-localhost` sirve toda la app por HTTP y amplía permisos.
2. **IPC**: `get_tutorial_url(exercise_id)` devuelve la URL local; `open_tutorial_in_browser(exercise_id)`
   abre la URL construida en Rust. La WebView nunca envía URLs ni ids de vídeo.
3. **CSP**: `frame-src http://localhost:*` (el puerto es dinámico) y `media-src 'self' bodyos-media:`.
   El iframe lleva `sandbox="allow-scripts allow-same-origin allow-presentation"`.
   Capabilities: ninguna nueva para el origen local, así que no tiene IPC.
4. **Clips**: H.264 MP4, 960 px, sin audio, ≤300 KB cada uno, en `data/exercises/media/<id>/clip.mp4`.
5. **Migración 0014**: tabla `app_preference(key, value)`; aditiva. Reversible borrando la tabla.

## Risks / Trade-offs

- YouTube puede cambiar sus reglas o retirar vídeos → la ficha sigue siendo útil con clip o
  ilustración, y queda "Abrir en el navegador".
- macOS puede bloquear HTTP local en la app firmada (App Transport Security) → se comprueba en el
  Mac con build real; si falla, se añade `NSAllowsLocalNetworking` al Info.plist.
