# Design

## Modelo

Catálogo (`data/goals/skills.json`, versión 2): cada etapa añade `plan`:

```json
"plan": {
  "practice": {
    "dose": { "sets": {"min":3,"max":5}, "reps": null, "seconds": {"min":5,"max":10},
              "per_side": false, "rest_s": 90, "days_per_week": {"min":3,"max":4} },
    "cues": ["Hombros abajo, lejos de las orejas", "Codos bloqueados", "..."]
  },
  "support": [ { "exercise_id": "hanging-knee-raise", "days_per_week": {"min":2,"max":3} } ]
}
```

- `practice.dose`: exactamente uno de `reps` o `seconds`. Rangos validados (series 1–10,
  reps 1–50, segundos 1–600, descanso 15–300 s, días 1–7). Base fija: "Pauta orientativa,
  sin referencia verificada".
- `support[].exercise_id` MUST existir en la biblioteca (fallo de carga si no). Su dosis no
  se guarda en el catálogo: se calcula con `item_prescription(objetivo del perfil, ejercicio,
  SlotRole::Accessory)` en el momento de copiar (series fijas, min = max; reps o segundos,
  RIR y descanso), para no duplicar la tabla de prescripción y heredar sus bases. `per_side`
  sale de la lateralidad del ejercicio.
- Plantillas de rendimiento: `support` opcional con la misma forma.

Integridad: carga falla si una etapa no tiene `plan`, si una clave está fuera de rango, si
hay >3 apoyos o un id desconocido, o si hay <2 o >4 claves.

## Almacenamiento (migración 0013, aditiva; renumerada al fusionar con la 0012 de entrenamientos editables)

```sql
CREATE TABLE goal_plan_item (
  id INTEGER PRIMARY KEY,
  goal_id INTEGER NOT NULL REFERENCES goal(id),
  stage_id INTEGER NULL REFERENCES goal_stage(id),      -- habilidad
  milestone_id INTEGER NULL REFERENCES goal_milestone(id), -- tramo que acaba en ese hito
  phase_final INTEGER NOT NULL DEFAULT 0 CHECK (phase_final IN (0,1)), -- tramo hasta target
  position INTEGER NOT NULL CHECK (position BETWEEN 1 AND 4),
  role TEXT NOT NULL CHECK (role IN ('practice','support')),
  exercise_id TEXT NULL,          -- support: id de biblioteca o propio
  name TEXT NULL,                 -- practice propia
  sets_min/sets_max, reps_min/reps_max, seconds_min/seconds_max, per_side,
  rest_s, days_min/days_max, cues TEXT NULL (JSON, ≤4 × 200 car.),
  basis TEXT NOT NULL CHECK (basis IN ('catalog','prescription','user')),
  updated_at TEXT NOT NULL,
  CHECK exactamente una de stage_id / milestone_id / phase_final
)
```

Columnas extra: `rir_target` (apoyos). Tabla `goal_plan_seed (goal_id PK, seeded_at)`: marca
los objetivos que ya recibieron su plan, para que un plan vaciado por el usuario no se
rellene otra vez. Reversible: `DROP TABLE goal_plan_item; DROP TABLE goal_plan_seed;` y
`user_version = 11`. La copia a objetivos existentes no va en SQL: `seed_goal_plans` (Rust,
idempotente, al arrancar) recorre los objetivos sin semilla y copia el plan de cada etapa
cuyo `skill_id` y nombre `es` coinciden con el catálogo (etapas propias o renombradas quedan
sin plan), y el de la plantilla de rendimiento en cada tramo. Un fallo se registra y se
reintenta en el siguiente arranque. Al crear un objetivo se siembra igual; si falla, el
objetivo queda creado y se reintenta al arrancar.

Bases (`basis`): `catalog` (práctica del catálogo), `prescription` (apoyo calculado),
`user` (cambiado por el usuario). Al guardar una fase, un elemento idéntico al guardado
conserva su base.

## Fases y cuánto falta (dominio puro, `goals/phases.rs`)

- Habilidad: fase i = etapa i no quitada. Estado: lograda, actual (primera no lograda),
  pendiente. Falta por fase: con criterio, `max(value)` de los intentos de esa etapa con
  valor (logrados o no) frente al criterio → "Mejor 6 s de 10 s · faltan 4 s" y fracción
  0–100 %; sin criterio → "Márcala al lograrla".
- Numérico: tramos [inicio→h1], [h1→h2], …, [hn→target] en el sentido del objetivo; falta
  del tramo actual y total en unidad (`|target − actual|`, 0 si alcanzado).
- Total: "Fase k de n · quedan m fases" + progreso existente (sin cambiar su fórmula).
- Ritmo: si hay ≥2 fases logradas después de crear el objetivo y ≥7 días entre la creación
  y el último logro, `días medios = (fecha último logro − creación) / logradas`;
  estimación = media × fases restantes, redondeada a semanas; texto "Estimación según tu
  ritmo hasta ahora, no es una promesa". Si `due_date` < hoy + estimación → "A este ritmo
  llegarías después de tu fecha objetivo". Con <2 logros → "Aún no hay datos para estimar".
  Sin estimación para numéricos (los valores pueden bajar; evitamos extrapolar).

## Comandos (capability `main`)

- `get_goal` devuelve además `phases: Vec<GoalPhaseView>` (plan + falta) y `remaining`.
- `set_goal_phase_plan(goal_id, phase: PhaseRef, items: Vec<PlanItemInput>)`: reemplaza
  el plan de una fase en una transacción. Valida rangos, ids de biblioteca vigentes, ≤1
  práctica y ≤3 apoyos, objetivo no completado ni abandonado.
- `reset_goal_phase_plan(goal_id, phase)`: vuelve al plan del catálogo (si existe).
- `start_workout` acepta `GoalPhase { goal_id, phase }`: crea sesión libre de hoy y añade
  los apoyos en orden con su pauta como objetivo (series × reps/segundos). Error si la fase
  no tiene apoyos de biblioteca.

## UI

Detalle del objetivo: la escalera de etapas pasa a lista de fases plegables. La fase actual
abierta por defecto con: cuánto falta, práctica (dosis + claves), apoyos (nombre con enlace
a la ficha, dosis, bases), botones "Registrar intento" (actual), "Entrenar esta fase" y
"Editar plan". Cabecera del objetivo con el resumen total y la estimación.

## Riesgos

- Volumen de contenido (138 etapas): revisión con `fitness-evidence-reviewer`; todo
  rotulado sin referencia salvo la prescripción heredada.
- Habilidades exigentes: la pauta de parada se mantiene antes de registrar intento y se
  repite en el plan de la fase.
