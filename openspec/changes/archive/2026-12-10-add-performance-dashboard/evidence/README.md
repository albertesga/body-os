# Capturas del dashboard de rendimiento

Capturas a 1440 y 900 px de ancho (Chromium, Playwright) del frontend con el backend
simulado por `mockIPC` (`src/test/dashboardFixtures.ts`). **Los datos son de prueba**, no
de una persona ni de un estudio; el umbral de fiabilidad del sprint es inventado para el
test y no aparece en la app real.

- `dash-map-*`: mapa en modo Rendimiento con leyenda (relleno = actividad, trama = tendencia).
- `dash-panel-*`: panel de un músculo; a 900 px el panel se superpone al mapa.
- `dash-summary-*`: resumen del periodo y primeros paneles.
- `dash-card-*`: tarjeta de peso desplegada con objetivo como línea de referencia.

La prueba nativa (`npm run tauri dev` en macOS) sigue pendiente.
