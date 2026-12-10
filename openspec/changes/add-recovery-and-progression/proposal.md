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
- Doble progresión, incrementos mínimos por equipamiento, bloques con RIR por semana y
  descargas voluntarias. Motor en Rust con tests; se aplicará a datos reales cuando exista
  el registro de series.
- Migración `0004` aditiva y comandos IPC nuevos.

**Afecta a**: esquema SQLite, comandos y permisos, y **datos de salud** (fatiga, dolor,
sueño), solo en local.

## Capabilities

### New Capabilities
- `recovery-check-in`: registro de recuperación y recomendaciones no automáticas.
- `progression-rules`: reglas de progresión, incrementos, bloques y descargas voluntarias.

### Modified Capabilities
- Ninguna prevista (el diseño puede añadir deltas a `training-calendar`).

## Fuera de alcance

- Registro de series en vivo. Predicción de lesiones o semáforos de riesgo.

## Suposiciones (sin preguntar)

- Escalas: intensidad CR-10 (0–10), fatiga 1–5, dolor 0–10, sueño 1–5. Umbrales de
  recomendación (intensidad ≥7 en las 24 h previas, fatiga ≥4, sueño ≤2) son heurísticas.
- Incrementos por defecto (heurísticos, editables): barra 2,5 kg, mancuernas 2 kg, máquina y
  polea 5 kg, kettlebell 4 kg; peso corporal y bandas progresan por repeticiones.

## Impact

Pendiente de diseño (`design.md` y `tasks.md`) cuando termine la fase 1. Pasará por la
puerta de parada (datos de salud y migración).
