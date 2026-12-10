# Evidencia (fase 1: plan, volumen y calendario)

Capturas del 2026-12-10 con Playwright (Chromium) contra `npm run dev`, con el IPC de Tauri
simulado (`src/test/planFixtures.ts`: catálogos reales, perfil y plan de prueba). Las cifras de
volumen de las capturas salen del simulador, no del cálculo en Rust. No sustituyen a probar
`npm run tauri dev` en macOS.

- `plan-1440.png`: Workout A y B generados, huecos, ejercicio propuesto y bases.
- `editor-900.png`: editor de rutina a 900 px.
- `volume-1440.png`, `volume-900.png`: volumen por grupo (directas, indirectas, ponderada,
  referencia), mapa de incluidos y listas de músculos.
- `calendar-week-1440.png`, `calendar-week-900.png`: semana con contador «Fuerza 2/2»,
  completada, pádel, movilidad y días libres.
- `calendar-month-1440.png`: vista mensual con contador por semana.

Las capturas son anteriores a las correcciones de las revisiones: algunos textos cambiaron
después (referencia «≥10/sem (ACSM 2026)», nota de cuerpo completo, avisos de salud, opción
«Moverla a ese día» en la confirmación). Los tests de interfaz cubren los textos actuales.
