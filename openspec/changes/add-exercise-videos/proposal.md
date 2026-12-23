## Why

Se piden vídeos embebidos. Hoy la app no tiene ninguno y su CSP bloquea todo contenido remoto.

## What Changes

- **Clips locales en bucle** para los levantamientos principales: 9 vídeos de 6 s de FitnessScape
  (Wikimedia Commons, CC BY 3.0), sin sonido, con el rótulo traducido. Funcionan sin conexión.
- **Tutorial de YouTube en cada ficha** que tenga uno revisado, en español cuando exista. No se
  carga nada de YouTube hasta pulsar "Ver tutorial".
- **Reproductor aislado**: YouTube rechaza las apps que cargan desde `tauri://localhost`
  (error 153, tauri-apps/tauri#14422). Rust sirve una única página puente en
  `http://localhost:<puerto>` que contiene el reproductor.
- **Salida de emergencia**: si no carga, "Abrir en el navegador".
- Interruptor en Ajustes para desactivar los vídeos de internet.

## Capabilities

### New Capabilities
- `exercise-videos`: clips locales y tutoriales de YouTube bajo demanda.

### Modified Capabilities
- `app-foundation`: única excepción al bloqueo de contenido remoto.
- `image-credits`: créditos de vídeo.

## Impact

- **Seguridad**: CSP (`frame-src http://localhost:*` y `media-src 'self'`), servidor local de solo
  lectura en Rust y un comando para abrir un vídeo del catálogo en el navegador.
- **Privacidad**: al pulsar "Ver tutorial", YouTube recibe la IP y el vídeo pedido. Se usa
  `youtube-nocookie.com`. No se envía ningún dato de la app.
- **Datos**: campos `clip` y `tutorial` opcionales en `data/exercises/catalog.json`, e
  interruptor en los ajustes (migración 0014, tabla nueva de preferencias).

## Fuera de alcance

- Descargar o empaquetar vídeos de YouTube: sus condiciones no lo permiten.
- Clips con licencia dudosa: se descartan 4 de Commons marcados para borrado en noviembre de 2026
  y la biblioteca MoveKit, que prohíbe redistribuir sus vídeos.

## Suposiciones

- Los tutoriales se eligen por título, canal y permiso de inserción (oEmbed). Claude no puede
  ver los vídeos, así que cualquiera se puede cambiar editando el catálogo.
- El reproductor se prueba en un Mac antes de fusionar: en el contenedor no se puede.
