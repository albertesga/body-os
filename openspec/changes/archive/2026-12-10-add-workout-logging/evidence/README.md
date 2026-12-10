# Evidencia (registro de entrenamientos)

Capturas del 2026-12-10 con Playwright (Chromium) contra `npm run dev`, con el IPC de Tauri
simulado (`src/test/workoutFixtures.ts`: catálogo real, perfil y sesión de prueba). Las marcas,
el e1RM y las recomendaciones de las capturas salen del simulador, que simplifica las reglas
(p. ej., muestra carga × reps en vez de e1RM); las reglas reales están en Rust y tienen sus
tests. No sustituyen a probar `npm run tauri dev` en macOS.

- `workout-1440.png`, `workout-900.png`: sesión en curso (versión de rutina, progreso,
  temporizador de descanso, ejercicio con músculos, prescripción, carga anterior, series
  completadas y resumen con recomendación).
- `progress-1440.png`, `progress-900.png`: progreso por ejercicio (carga continua, e1RM
  discontinuo, leyenda y etiquetas directas, tabla con motivo cuando no hay e1RM) y
  comparación de periodos sin afirmar mejora.
