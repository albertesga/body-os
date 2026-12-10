# Evidencia (biblioteca y resultados de evaluación)

Capturas del 2026-12-10 con Playwright (Chromium) contra `npm run dev`, con el IPC de Tauri
simulado: catálogo real (`data/assessments/`) y un historial inventado de knee-to-wall para
enseñar la comparación. El veredicto de error de medición de la captura lo calcula el
simulador con el SEM verificado de Chisholm 2012 y la fórmula de Mokkink 2023, igual que
Rust; las reglas reales están en Rust y tienen sus tests. No sustituyen a probar
`npm run tauri dev` en macOS.

- `library-*.png`: categorías A–H, clase de evidencia con texto e intensidad; F vacía ofrece
  crear una métrica propia.
- `metric-*.png`: ficha completa de knee-to-wall con calidad de medición y fuentes V.
- `history-*.png`: comparación por lado (último, mejor, 3, 6 y 12 meses) con veredicto,
  nota de población y lista de resultados con "Corregir".
- `readiness-*.png`: comprobación previa antes de una prueba máxima (CMJ) con pauta de parada.

Nota: las capturas son anteriores a las correcciones de la revisión (`reviews.md`). Desde
entonces la ficha añade "Antes de empezar", la comparación añade la columna de condiciones
y los avisos de cronometraje y estimaciones, y varias métricas cambian de clase. Esos
cambios están cubiertos por tests `mockIPC`, no por capturas nuevas.
