# Evidencias de los informes

**Todos los datos son simulados** (muestra de `crates/report-pdf/src/sample.rs`, la misma
que usan los tests del frontend en `src/test/reports/`). No son de una persona ni de un
estudio.

Pantalla (Chromium y Playwright, backend simulado con `mockIPC`), a 1440 y 900 px:
- `rep-top-*`: generar, informes guardados, cabecera con exportación, índice y resumen.
- `rep-strength-*`: una serie con gráfico, tabla de comparaciones y estado en texto.
- `rep-muscular-*`: mapa del periodo (solo lectura) con leyenda y tabla.
- `rep-goals-*`: objetivos con progreso, marcas, métricas que faltan.
- `rep-annual-*`: informe anual, entrenamiento acumulado por mes.

PDF (typst en Rust, A4):
- `sample-monthly.pdf`: el informe mensual de muestra completo.
- `pdf-monthly-1..3.png`, `pdf-annual-2.png`: páginas renderizadas con `pdftoppm`.

Falta la prueba nativa (`npm run tauri dev` en macOS): el diálogo de guardar y la
escritura del archivo no se han probado fuera del contenedor.
