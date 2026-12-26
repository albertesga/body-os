---
name: exercise-library
description: Catálogo de ejercicios de Body OS - esquema de datos, IDs estables, clasificación por patrón de movimiento, músculos, equipamiento y nivel, técnica, variantes y sustituciones. Úsala al crear, editar, validar o traducir fichas de ejercicios, al buscar un sustituto equivalente o al mapear ejercicios importados de otras apps. Triggers - "ejercicio", "ficha", "catálogo", "biblioteca de ejercicios", "sustituto", "variante", "patrón de movimiento", "músculos trabajados", "equipamiento", "exercise_id", "importar ejercicios".
---

# Exercise library (Body OS)

Define cómo se describe un ejercicio para que programación, analítica y UI usen la misma
fuente. No prescribe series ni cargas (training-programming).

Catálogo: `data/exercises/catalog.json` (embebido en `crates/domain`, validado en tests).
Los ejercicios propios del usuario viven en SQLite con id `custom-<hex>`; el catálogo nunca
usa ese prefijo y actualizarlo no toca datos del usuario.

## Esquema de una ficha (catálogo)

```json
{
  "id": "goblet-squat",
  "name": { "es": "Sentadilla goblet", "en": "Goblet squat" },
  "pattern": "squat",
  "equipment": ["dumbbell", "kettlebell"],
  "laterality": "bilateral",
  "load_type": "external",
  "level": "beginner",
  "tracking": ["load_kg", "reps", "rir"],
  "prescription_kind": "compound",
  "muscles": [
    { "muscle_id": "quadriceps", "participation": "primary", "function": "Extiende la rodilla." },
    { "muscle_id": "erector-spinae", "participation": "stabilizer", "function": "Mantiene la columna neutra." }
  ],
  "description": "…", "technique": ["…"], "tips": ["…"], "requirements": ["…"],
  "progressions": ["barbell-front-squat"], "regressions": ["bodyweight-squat"], "variants": [],
  "source": { "id": "nsca-etm-4", "locator": "5.7" }
}
```

- `participation`: `primary` (motor principal del patrón), `secondary` (contribuye al
  movimiento), `stabilizer` (sostiene una articulación o el tronco sin ser motor). Se
  asigna por **anatomía funcional** (acción articular del patrón, OpenStax/StatPearls) y
  técnica NSCA, nunca por amplitud EMG: la sEMG no mide activación ni predice hipertrofia
  (Vigotsky et al. 2018). Ante la duda, `secondary`. Un músculo, una sola participación.
- `prescription_kind`: `compound-free` (multiarticular con peso libre y alta demanda
  técnica), `compound`, `isolation`, `isometric` (se mide en segundos), `mobility` (estirar o
  ganar recorrido) y `plyometric` (saltos, lanzamientos y desplazamientos explosivos). Los dos
  últimos no llevan RIR, no cuentan como series de fuerza (volumen, cobertura ni propuestas) y
  se miden en segundos **o** en repeticiones, nunca en ambos. La prescripción orientativa vive
  en Rust (`crates/domain`), no en la ficha.
- En `mobility`, `participation` dice qué se estira o se mueve (`primary`) y qué sostiene la
  postura (`stabilizer`), no qué músculo hace la fuerza.
- `tips`: consejos cortos y prácticos (el error típico, cómo hacerlo más fácil, cuándo).
  Obligatorios (2 o más) en `mobility` y `plyometric`; se ven siempre, sin desplegar.
- `coaching`: `{ mistakes: [{ wrong, fix }], check, advance, on_court? }`, dos o tres errores típicos
  con su corrección, la señal de que sale bien, cuándo subir de nivel y para qué sirve en la pista de
  pádel. Obligatorio en `plyometric` y en los ejercicios de la guía de pádel. Sin promesas de salud.
- `flexibility`: `{ zones, role, how }`, solo si sirve para ganar flexibilidad. `zones`, una o más de `hamstrings`, `hips`,
  `lower-back` y `trunk-rotation`, la principal primero. `role`: `stretch` si se mantiene (se mide en segundos), `strength` o
  `mobility` si se repite. `how`, una o dos frases con lo que cambia para ese fin, sin repetir la dosis, que vive en Rust
  (`crates/domain/src/exercise/flexibility.rs`). Un ejercicio que carga el recorrido con muy poco peso lleva `prescription_kind: mobility`, para que
  ningún objetivo le pida cargas altas.
- Todo `plyometric` lleva `clip`: las posiciones en `scripts/exercise-media/motions.py` y
  `python3 scripts/exercise-media/animate.py --only <id>` (`--sheet --out <dir>` para revisarlo).
  Los clips se añaden también a `CLIPS` en `src-tauri/src/media.rs`.
- `plyometric` lleva `only_on_request: true`: solo sale si el usuario lo busca o lo elige.
- Toda ficha del catálogo lleva al menos una imagen (`media`). Si ninguna fuente con licencia la
  tiene, se dibuja con `scripts/exercise-media/figures.py` y `poses.py`.
- `source`: `{ id, locator }` con `id` en `sources` del catálogo, o `null` (la UI muestra
  "Sin fuente verificada").
- `progressions`, `regressions`, `variants`: ids existentes del catálogo.

Reglas del esquema:
- `id`: kebab-case en inglés, **inmutable** una vez publicado. Renombrar = cambiar
  `name`, nunca `id`. Para eliminar, marcar `deprecated: true` con `replaced_by`.
- Vocabularios cerrados (amplíalos solo con un cambio explícito en este archivo):
  - `pattern`: squat, hinge, lunge, horizontal-push, vertical-push, horizontal-pull,
    trunk-flexion, anti-lateral-flexion,
    vertical-pull, carry, rotation, anti-rotation, anti-extension, isolation-upper,
    isolation-lower, locomotion, cardio-machine, mobility, jump.
  - `equipment`: bodyweight, barbell, dumbbell, kettlebell, cable, machine, band,
    smith, rack, bench, pull-up-bar, dip-bars, medicine-ball, plyo-box, trx, sled, bike,
    rower, treadmill, other. El perfil de usuario añade `full-gym` (gimnasio completo), que
    no es equipo de una ficha sino un atajo del onboarding.
  - `laterality`: bilateral, unilateral, alternating.
  - `load_type`: external, bodyweight, assisted, time, distance.
  - `level`: beginner, intermediate, advanced.
  - `tracking`: subconjunto de load_kg, reps, rir, rpe, duration_s, distance_m,
    heart_rate_bpm, side.
  - `participation`: primary, secondary, stabilizer.
  - `prescription_kind`: compound-free, compound, isolation, isometric, mobility, plyometric.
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
