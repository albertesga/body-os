# Evidencia

Capturas de la vista previa (`npm run preview:demo`, datos simulados de `src/test/goalsFixtures.ts`)
a 1440 y 900 px: lista de objetivos con "Fase k de n", detalle por fases de L-sit con la fase
actual abierta, editor del plan de una fase y fases por tramos de un objetivo de rendimiento.

Revisiones (2026-12-11): `spec-verifier`, `fitness-evidence-reviewer` y `tauri-security-reviewer`.
Hallazgos corregidos: pautas más prudentes en habilidades exigentes (frecuencia 2–3 días,
claves de parada, German hang), apoyos de nivel avanzado en etapas iniciales sustituidos,
"por lado" coherente, bases conservadas al editar, fase quitada no entrenable, sin
caracteres de control en textos, estimación con mínimo de 7 días, siembra tolerante a fallos.
Pendiente fuera de este change: `per_side` no pasa a la sesión de entrenamiento
(`PlannedPrescription` no tiene ese campo).
