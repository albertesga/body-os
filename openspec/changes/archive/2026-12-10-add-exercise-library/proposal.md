# Proposal

## Why

El mapa corporal ya permite explorar y seleccionar músculos, pero el hueco "Ejercicios" del
panel está vacío. Para planificar entrenamientos hace falta una biblioteca de ejercicios
fiable, conectada al mapa, en la que el usuario elija libremente sus ejercicios por músculo
(referencia, secundarios y alternativas) sin que la app imponga ninguno.

## What Changes

- Catálogo inicial versionado en `data/exercises/` (unos 95 ejercicios) que cubre pectoral,
  espalda, hombros, bíceps, tríceps, antebrazos, abdominales, core, glúteos, cuádriceps,
  isquiotibiales, aductores y abductores, gemelos y tibial anterior, con barra, mancuernas,
  máquinas, poleas, peso corporal, kettlebells y bandas.
- Cada ficha: nombre, músculos con su **participación** (principal, secundario,
  estabilizador) y función, patrón de movimiento, equipamiento, dificultad, requisitos
  técnicos, descripción, técnica, progresiones, regresiones, variantes y fuente o la marca
  "sin fuente verificada". Sin porcentajes EMG ni rankings de "mejor ejercicio".
- Series, repeticiones y RIR orientativos por objetivo y tipo de ejercicio, con su base
  (ACSM 2026, Refalo 2023 o "heurística sin referencia verificada"), editables por el usuario.
- Imagen demostrativa propia y sin derechos de terceros: mini mapa corporal del ejercicio
  (principales y secundarios resaltados) más pictograma del patrón de movimiento.
- Ejercicios personalizados guardados en SQLite, separados del catálogo, que nunca se
  sobrescriben al actualizar la biblioteca.
- Selección por músculo: varios ejercicios, uno de referencia, secundarios, alternativas,
  favoritos; cambios sin perder el historial de selecciones anteriores.
- Búsqueda y filtros (texto, músculo, participación, patrón, equipamiento, dificultad,
  favoritos, propios, "solo mi equipamiento").
- Conexión con el mapa: el panel del músculo muestra su selección, su referencia, el estado
  sin ejercicios y la cobertura; al seleccionar un ejercicio el mapa resalta principales y
  secundarios de forma distinguible.
- Ficha detallada con historial de rendimiento: hueco honesto "sin registros" hasta que
  exista el registro de entrenamientos.
- Nuevos comandos IPC y migración `0002_exercises.sql`.

**Afecta a**: esquema SQLite (migración nueva, aditiva), formato de datos del catálogo
(`data/exercises/`), comandos expuestos y capability `main-window` (permisos nuevos).
No afecta a datos de salud ni a CSP.

## Capabilities

### New Capabilities
- `exercise-library`: catálogo de ejercicios, fichas, prescripción orientativa, ejercicios
  personalizados, búsqueda y filtros.
- `exercise-selection`: selección de ejercicios por músculo (referencia, secundarios,
  alternativas), favoritos, historial de cambios y cobertura muscular.

### Modified Capabilities
- `body-map`: el panel de detalle deja de mostrar el hueco vacío de ejercicios y muestra la
  selección y cobertura; el mapa resalta la participación de un ejercicio.

## Fuera de alcance

- Registro de series y entrenamientos (el historial de rendimiento queda como hueco vacío).
- Generación de programas o sesiones, volumen semanal real y progresión automática.
- Imágenes, fotos o vídeos de terceros, animaciones y adjuntar archivos propios.
- Traducción completa al inglés de la UI (los nombres del catálogo sí llevan `es` y `en`).
- Nuevas regiones musculares (manguito rotador, serrato, glúteo menor...).
- Ejercicios olímpicos y de potencia (cargada, arrancada), pliometría y cardio.

## Suposiciones (sin preguntar)

- La selección se guarda por **músculo** (`muscle_id` de `muscles.md`: 24 músculos), no por
  región: pulsar pectoral superior o inferior abre la biblioteca del pectoral mayor. Así
  "Bíceps" y "Tríceps" tienen cada uno su referencia, como pide el enunciado.
- "Abductores" = glúteo medio (única región abductora del catálogo). "Abdominales" = recto
  abdominal y oblicuos; "Core" = transverso abdominal y erectores espinales.
- Un ejercicio solo se puede seleccionar para un músculo en el que participa como principal
  o secundario.
- "Cobertura del programa": como aún no hay programa, se calcula con la selección actual
  (cubierto / solo secundario / sin cubrir), sin cifras de volumen.
- Banco, rack y similares son accesorios: el filtro "solo mi equipamiento" no los exige.
- La participación se asigna por anatomía funcional (acción articular del patrón) y técnica
  NSCA, no por magnitudes EMG; se revisa con `fitness-evidence-reviewer`.

## Impact

- Código nuevo en `crates/domain` (módulo `exercise`), `crates/storage` (repositorios y
  migración 0002), `src-tauri` (comandos), `src/features/exercises` y `src/features/body-map`.
- Datos nuevos: `data/exercises/catalog.json`.
- Dependencia nueva: `uuid` (v4, generación de ids de ejercicios propios; sin acceso nativo).
- Skills actualizadas: `exercise-library` (vocabulario `participation`, prescripción, ids
  `custom-`), `fitness-science/references.md` (referencias nuevas verificadas).
