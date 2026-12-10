---
name: exercise-library
description: Catálogo de ejercicios de Body OS - esquema de datos, IDs estables, clasificación por patrón de movimiento, músculos, equipamiento y nivel, técnica, variantes y sustituciones. Úsala al crear, editar, validar o traducir fichas de ejercicios, al buscar un sustituto equivalente o al mapear ejercicios importados de otras apps. Triggers - "ejercicio", "ficha", "catálogo", "biblioteca de ejercicios", "sustituto", "variante", "patrón de movimiento", "músculos trabajados", "equipamiento", "exercise_id", "importar ejercicios".
---

# Exercise library (Body OS)

Define cómo se describe un ejercicio para que programación, analítica y UI usen la misma
fuente. No prescribe series ni cargas (training-programming).

## Esquema de una ficha

```json
{
  "id": "barbell-back-squat",
  "name": { "es": "Sentadilla trasera con barra", "en": "Barbell back squat" },
  "pattern": "squat",
  "primary_muscles": ["quadriceps", "gluteus-maximus"],
  "secondary_muscles": ["adductors", "erector-spinae"],
  "equipment": ["barbell", "rack"],
  "laterality": "bilateral",
  "load_type": "external",
  "level": "intermediate",
  "tracking": ["load_kg", "reps", "rir"],
  "cues": { "es": ["Pies a la anchura de hombros", "Rodillas siguen la línea de los pies"] },
  "substitutes": ["goblet-squat", "leg-press", "hack-squat"],
  "source": "NSCA Essentials 4.ª ed., cap. técnica de ejercicios"
}
```

Reglas del esquema:
- `id`: kebab-case en inglés, **inmutable** una vez publicado. Renombrar = cambiar
  `name`, nunca `id`. Para eliminar, marcar `deprecated: true` con `replaced_by`.
- Vocabularios cerrados (amplíalos solo con un cambio explícito en este archivo):
  - `pattern`: squat, hinge, lunge, horizontal-push, vertical-push, horizontal-pull,
    vertical-pull, carry, rotation, anti-rotation, anti-extension, isolation-upper,
    isolation-lower, locomotion, cardio-machine, mobility.
  - `equipment`: bodyweight, barbell, dumbbell, kettlebell, cable, machine, band,
    smith, rack, bench, pull-up-bar, dip-bars, medicine-ball, plyo-box, trx, sled, bike,
    rower, treadmill, other. El perfil de usuario añade `full-gym` (gimnasio completo), que
    no es equipo de una ficha sino un atajo del onboarding.
  - `laterality`: bilateral, unilateral, alternating.
  - `load_type`: external, bodyweight, assisted, time, distance.
  - `level`: beginner, intermediate, advanced.
  - `tracking`: subconjunto de load_kg, reps, rir, rpe, duration_s, distance_m,
    heart_rate_bpm, side.
- Músculos: usar la lista de [muscles.md](muscles.md). Un músculo solo es `primary` si es motor
  principal del patrón según la fuente; ante la duda, `secondary`.
- Unidades internas SI (kg, m, s). La UI convierte a lb/mi.

## Sustituciones

Un sustituto debe compartir `pattern` y al menos un `primary_muscle`, y respetar el
equipamiento disponible del usuario. Orden de preferencia: mismo patrón y músculos →
mismo patrón con otro equipamiento → patrón afín. Explica la diferencia (p. ej.
"menos demanda de estabilización").

## Reglas anti-alucinación

- No atribuyas porcentajes de activación EMG ni afirmaciones de "el mejor ejercicio para X"
  sin cita verificada; la EMG no equivale a hipertrofia.
- No inventes nombres de ejercicios ni variantes exóticas; si un nombre importado no
  existe en el catálogo, créalo como `pending-review` en vez de mapearlo a la fuerza.
- No incluyas contraindicaciones médicas como hechos ("prohibido con hernia"): usa
  avisos genéricos y derivación profesional.
- `cues` breves, técnicas y verificables; fuente preferente NSCA/ACSM o vídeo propio
  revisado. Si no hay fuente, deja `source: null` y señálalo.
- Valida cada ficha contra el esquema antes de guardarla: ids únicos, sustitutos que
  existan, vocabularios cerrados.

## Ejemplos

- "Añade el press militar con mancuernas" → ficha `dumbbell-overhead-press`,
  pattern `vertical-push`, primarios `deltoid-anterior`, `triceps-brachii`, sustitutos
  existentes, fuente.
- "No tengo barra, sustituye el peso muerto rumano" → `dumbbell-romanian-deadlift`
  (mismo hinge y músculos) antes que `back-extension`.
- "Importo 'Bulgarian SS' de un CSV" → mapear a `bulgarian-split-squat` si existe;
  si es ambiguo, preguntar o marcar `pending-review`.
