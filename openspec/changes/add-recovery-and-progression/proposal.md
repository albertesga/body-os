# Proposal

## Why

Fase 2 del prompt 3 (decisión de Tito, 2026-12-10: dividir en dos fases). Con el plan y el
calendario ya hechos en `add-weekly-planning-and-calendar`, falta registrar la recuperación
(pádel y otras actividades, fatiga, dolor, sueño, disponibilidad) para recomendar ajustes
sin aplicarlos, y definir reglas de progresión configurables.

## What Changes

- Registro de recuperación por día y de intensidad (CR-10) y duración real de cada
  actividad del calendario.
- Recomendaciones explicables y marcadas como heurística; nunca reducen, mueven ni
  cancelan sesiones solas. Derivación a un profesional ante dolor alto o persistente.
- Bloques con RIR por semana y descargas voluntarias. La doble progresión, los incrementos
  mínimos por equipamiento y aceptar o rechazar recomendaciones pasaron a
  `add-workout-logging` (prompt 4), que crea la capability `progression-rules`.
- Migración aditiva (el siguiente número libre tras `0004_workout_log`) y comandos IPC nuevos.

**Afecta a**: esquema SQLite, comandos y permisos, y **datos de salud** (fatiga, dolor,
sueño), solo en local.

## Capabilities

### New Capabilities
- `recovery-check-in`: registro de recuperación y recomendaciones no automáticas.

### Modified Capabilities
- `progression-rules` (creada por `add-workout-logging`): añade bloques y descargas.
- El diseño puede añadir deltas a `training-calendar`.

## Fuera de alcance

- Registro de series y doble progresión (en `add-workout-logging`). Predicción de lesiones o semáforos de riesgo.

## Suposiciones (sin preguntar)

- Escalas: intensidad CR-10 (0–10), fatiga 1–5, dolor 0–10, sueño 1–5. Umbrales de
  recomendación (intensidad ≥7 en las 24 h previas, fatiga ≥4, sueño ≤2) son heurísticas.

## Impact

Pendiente de diseño (`design.md` y `tasks.md`) cuando termine la fase 1. Pasará por la
puerta de parada (datos de salud y migración).
