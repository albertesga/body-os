# Design

## Context

Base del change anterior (`add-onboarding-and-body-map`, PR 5): workspace Rust
(`crates/domain`, `crates/storage`, `src-tauri`), React 19 + TS, rusqlite con migraciones por
`PRAGMA user_version`, ts-rs, catálogo anatómico en `data/anatomy/regions.json` (27 regiones
→ 24 `muscle_id`) y selección muscular en `user_muscle_selection`. Un solo usuario local.

## Goals / Non-Goals

**Goals:** catálogo como dato versionado (no en tablas) para que actualizarlo no toque datos
del usuario; todo cálculo (validación, cobertura, prescripción, búsqueda) en Rust y testeado;
UI que reutiliza la geometría del mapa para imágenes y resaltados.

**Non-Goals:** registro de entrenamientos, programas, volumen, i18n de la UI, red.

## Decisions

### D1. Catálogo en JSON embebido, datos del usuario en SQLite

`data/exercises/catalog.json` (con `version`, `sources`, `exercises`) se embebe con
`include_str!` y se valida al arrancar y en tests, como el catálogo anatómico. Las entidades
pedidas se modelan así:

| Entidad | Dónde | Forma |
|---|---|---|
| `Exercise` | JSON (catálogo) / tabla `custom_exercise` (propios) | struct `Exercise` común con `origin: catalog \| custom` |
| `ExerciseMuscle` | campo `muscles: [{muscle_id, participation, function}]` / tabla `custom_exercise_muscle` | participación `primary \| secondary \| stabilizer` |
| `ExerciseVariant` | campos `variants`, `progressions`, `regressions` (ids) / `based_on` en propios | relaciones por id |
| `MovementPattern` | enum Rust (vocabulario de `exercise-library`) | sin tabla |
| `ExerciseEquipment` | campo `equipment: [EquipmentKind]` / tabla `custom_exercise_equipment` | vocabulario de `exercise-library` |
| `ExerciseFavorite` | tabla `exercise_favorite` | catálogo o propio |
| `UserExerciseSelection` | tabla `user_exercise_selection` | con historial |

Alternativa descartada: sembrar el catálogo en tablas SQLite. Obligaría a migraciones de
datos en cada actualización y arriesgaría pisar ediciones del usuario.

Sin FK a ejercicios del catálogo (no está en tablas): los ids se validan en Rust. Un id de
catálogo desconocido en datos del usuario (catálogo antiguo) se muestra como "Ejercicio no
disponible" en vez de fallar.

### D2. Migración `0002_exercises.sql` (aditiva)

```sql
custom_exercise(id TEXT PRIMARY KEY CHECK (id LIKE 'custom-%'), name TEXT NOT NULL,
  pattern TEXT NOT NULL, level TEXT NOT NULL, tracking TEXT NOT NULL, notes TEXT NULL,
  based_on TEXT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, archived_at TEXT NULL)
custom_exercise_muscle(exercise_id TEXT REFERENCES custom_exercise(id) ON DELETE CASCADE,
  muscle_id TEXT NOT NULL, participation TEXT NOT NULL CHECK (participation IN ('primary','secondary','stabilizer')),
  PRIMARY KEY (exercise_id, muscle_id))
custom_exercise_equipment(exercise_id TEXT REFERENCES custom_exercise(id) ON DELETE CASCADE,
  equipment TEXT NOT NULL, PRIMARY KEY (exercise_id, equipment))
exercise_favorite(exercise_id TEXT PRIMARY KEY, created_at TEXT NOT NULL)
user_exercise_selection(id INTEGER PRIMARY KEY, muscle_id TEXT NOT NULL, exercise_id TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('reference','secondary','alternative')),
  alternative_for TEXT NULL, started_at TEXT NOT NULL, ended_at TEXT NULL)
  + UNIQUE INDEX (muscle_id, exercise_id) WHERE ended_at IS NULL
  + UNIQUE INDEX (muscle_id) WHERE role = 'reference' AND ended_at IS NULL
```

Historial: una fila por periodo. Cambiar de rol o quitar cierra la fila (`ended_at`) y, si
procede, abre otra. Nunca se borran filas. Todas las tablas `STRICT`. Reversible a mano
borrando las 5 tablas; no modifica tablas de 0001. Los ejercicios propios no se borran
(archivado lógico), así el historial siempre resuelve su nombre.

### D3. Qué vive dónde

- **Rust domain (`exercise`)**: vocabularios (`MovementPattern`, `EquipmentKind`,
  `Participation`, `ExerciseLevel`, `Tracking`, `SelectionRole`), `Exercise`, carga y
  validación del catálogo contra `muscles` del catálogo anatómico, `CustomExerciseInput::validate()`,
  `validate_selection_change()`, `coverage(selection, exercises) -> Map<muscle_id, Coverage>`,
  `prescription(goal, kind) -> Prescription` y `search(filters)` con normalización sin tildes.
- **Rust storage**: repositorios de propios, favoritos y selección con historial
  (transaccionales). Tests en memoria y con reapertura de archivo.
- **Frontend**: `src/features/exercises/` (biblioteca, filtros, ficha, formulario de
  propio), `ExerciseFigure` (mini mapa reutilizando `geometry/` + pictograma por patrón) y
  cambios en `MusclePanel` y `BodyMap` (modos `highlight` y `coverage`). Sin reglas: muestra lo
  que devuelve Rust. La búsqueda se hace en Rust; la UI no filtra por su cuenta.

### D4. Comandos IPC nuevos

| Comando | Entrada | Salida |
|---|---|---|
| `get_exercise_library` | — | catálogo + propios no archivados + favoritos + selección actual + cobertura + prescripción según objetivo |
| `search_exercises` | `ExerciseFilters` | ids ordenados |
| `save_custom_exercise` | `CustomExerciseInput` (+ id opcional) | `Exercise` |
| `set_custom_exercise_archived` | id, bool | `Exercise` |
| `set_exercise_favorite` | id, bool | favoritos |
| `set_muscle_exercises` | `muscle_id`, `[{exercise_id, role, alternative_for?}]` | selección + cobertura |
| `get_exercise_selection_history` | `muscle_id` | periodos |

Cada uno con permiso `allow-*` en `build.rs` (`AppManifest`) y en
`capabilities/main.json`. **Capabilities**: solo esos 7 permisos nuevos de comandos propios.
**CSP**: sin cambios. Sin acceso a disco fuera de la base, sin red.

### D5. Prescripción orientativa

Tipos de ejercicio (`prescription_kind` en la ficha): `compound-free` (multiarticular con
peso libre y alta demanda técnica), `compound`, `isolation`, `isometric` (por tiempo).
Tabla en Rust por objetivo (`strength`, `hypertrophy`, `general` para el resto):

| Objetivo | Series/ejercicio/sesión | Reps | RIR | Base |
|---|---|---|---|---|
| Fuerza (multiarticular) | 2–3 | 3–6 | 1–3 | Series y carga ≥80 % 1RM: ACSM 2026. Reps y RIR: heurística sin referencia verificada |
| Hipertrofia | 2–4 | 6–15 (válido 6–30) | 0–3 (1–3 en `compound-free`) | ≥10 series/semana y carga 30–100 % 1RM con esfuerzo alto: ACSM 2026; fallo opcional: Refalo 2023. Reps por sesión: heurística |
| General / otros objetivos | 2–3 | 8–15 | 2–4 | Heurística sin referencia verificada; ≥2 días/semana todos los grandes grupos: ACSM 2026 |
| Isométrico (cualquiera) | 2–3 | 20–60 s | — | Heurística sin referencia verificada |

Fuerza con aislamiento usa la fila de hipertrofia y lo indica. Valores editables en la
selección queda fuera de alcance (se editarán al crear programas); aquí son informativos.

### D6. Imagen demostrativa

Opciones evaluadas:
1. **Propia generada (elegida)**: mini mapa con la geometría existente (principal relleno,
   secundario con trama y borde, sin depender del color) + pictograma SVG propio por patrón
   (16 patrones). Sin licencias, offline, coherente con el mapa.
2. Imágenes de wger: licencias Creative Commons distintas por entrada (algunas
   share-alike); exige auditar cada imagen y atribuir. Descartada para v1.
3. Fotos o vídeos del usuario: requiere asset protocol o acceso a disco (puerta de
   seguridad). Para un change futuro.

### D7. Catálogo inicial (≈95 ejercicios)

Fuente técnica principal: NSCA, *Exercise Technique Manual for Resistance Training*, 4.ª ed.
(Human Kinetics, 2022), que incluye la mayoría de estos ejercicios con número de sección.
Los que no están en él (p. ej. flexiones, dominadas, plancha de Copenhague, elevación tibial)
llevan `source: null` y la marca "Sin fuente verificada" salvo que se verifique otra.

- Pectoral: press banca barra, press inclinado barra, press mancuernas, press inclinado
  mancuernas, press en máquina, contractor (pec deck), aperturas mancuernas, cruce de poleas,
  flexiones, fondos en paralelas, press con banda.
- Espalda: dominada prona, dominada supina, jalón al pecho, remo con barra, remo a una mano,
  remo en polea baja, remo en máquina, jalón con brazos rectos, remo invertido, remo con banda,
  encogimientos con barra, pullover con mancuerna.
- Hombros: press militar con barra, press sentado mancuernas, press en máquina, press
  landmine, press a una mano con kettlebell, elevaciones laterales (mancuerna, polea, banda),
  elevación frontal, pájaros, face pull, contractor inverso, flexión pica.
- Bíceps: curl barra, curl barra EZ, curl alterno, curl martillo, curl en polea, curl
  predicador, curl con banda.
- Tríceps: extensión en polea, extensión sobre la cabeza (mancuerna y polea), press francés,
  press banca agarre estrecho, fondos en banco, flexiones diamante, extensión con banda.
- Antebrazos: curl de muñeca, extensión de muñeca, curl invertido, paseo del granjero,
  colgarse de la barra.
- Abdominales: curl-up, crunch, crunch en polea, crunch en máquina, elevación de rodillas
  colgado, rueda abdominal, giro ruso.
- Core: plancha frontal, plancha lateral, press Pallof (polea y banda), dead bug, bird dog,
  leñador en polea, extensión lumbar en banco romano, paseo de maleta.
- Glúteos: hip thrust con barra, hip thrust a una pierna, puente de glúteo, swing con
  kettlebell, pull-through en polea, puente con banda.
- Cuádriceps: sentadilla trasera, sentadilla frontal, sentadilla goblet, sentadilla frontal
  con kettlebell, prensa, sentadilla hack, extensión de rodilla, sentadilla búlgara, zancada
  adelante, subida al cajón, sentadilla con peso corporal, sentadilla a una pierna (pistol).
- Isquiotibiales: peso muerto rumano (barra y mancuernas), peso muerto convencional, peso
  muerto piernas rígidas, buenos días, curl femoral sentado y tumbado, curl nórdico, glute-ham
  raise, peso muerto rumano a una pierna con kettlebell, curl femoral con fitball.
- Aductores y abductores: aducción en máquina, aducción en polea, plancha de Copenhague,
  abducción en máquina, abducción en polea, paso lateral con banda, abducción tumbado.
- Gemelos: elevación de talones de pie (máquina), sentado (máquina), a una pierna con
  mancuerna, en prensa.
- Tibial anterior: elevación tibial contra la pared, dorsiflexión con banda.

## Risks / Trade-offs

- [Asignación de participación discutible] → criterio funcional documentado en la skill;
  revisión con `fitness-evidence-reviewer`; ante la duda, secundario.
- [Rangos de repeticiones sin referencia fuerte] → etiqueta visible "heurística" y
  base por valor; nunca como norma.
- [Catálogo grande en un solo JSON] → tests de integridad; ids inmutables; `version`.
- [Ejercicio del catálogo eliminado con selección] → obsoleto, nunca borrado; la UI muestra
  "no disponible" si un id desaparece.
- [Pictogramas simples] → explícitamente esquemáticos; la técnica va en texto.

## Migration Plan

`0002_exercises.sql` se aplica al arrancar tras 0001, en transacción. Bases existentes
conservan perfil y selección muscular. Rollback: versión anterior de la app rechaza la base
(`FutureSchema`) sin tocarla; reversión manual borrando las 5 tablas nuevas y poniendo
`user_version = 1`.

## Open Questions

- Ninguna que cambie specs o tareas (las decisiones de producto se piden en la revisión).
