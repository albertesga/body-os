# Design

## Context

Repo sin código de app (solo entorno). Este change crea el andamiaje y la primera
funcionalidad. Restricciones de CLAUDE.md: dominio en crates sin Tauri, SQLite desde Rust,
WebView sin reglas ni SQL, unidades SI, ids kebab-case inglés, sin red.

## Goals / Non-Goals

**Goals:** andamiaje mínimo y seguro; dominio testeable con `cargo test`; mapa SVG propio
con geometría separada del catálogo; añadir músculos sin migraciones.

**Non-Goals:** ejercicios, métricas, i18n completa (textos en español, estructura
preparada para `en`), unidades imperiales, empaquetado.

## Decisions

### D1. Decisiones abiertas de CLAUDE.md (RECOMENDACIÓN, requiere OK de Tito)

| Tema | Recomendación | Alternativas | Motivo |
|---|---|---|---|
| Framework UI | **React 19 + TypeScript** (Vite) | Svelte 5, Solid, Vue | Ecosistema de tests (`@testing-library/react` + `mockIPC`), accesibilidad y mantenimiento; el mapa es SVG declarativo y no necesita librería extra. Svelte 5 sería más ligero; diferencia de rendimiento irrelevante aquí. |
| SQLite en Rust | **`rusqlite` con `bundled`** | `sqlx` | App monousuario y síncrona: sin runtime async ni pool; SQLite compilado igual en las 3 plataformas. `sqlx` aporta consultas verificadas en compilación a costa de más complejidad. |
| Migraciones | Runner propio con `PRAGMA user_version` y archivos `.sql` embebidos | `rusqlite_migration`, `refinery` | Unas 40 líneas, sin dependencia, transacción por migración. |
| Tipos TS | **`ts-rs`** (export desde structs Rust, comprobado en test) | `specta`/`tauri-specta` | Estable; `tauri-specta` para Tauri 2 sigue en RC. |

Si Tito elige otra opción, solo cambian D1, la tarea 1.3 y el código de UI; las specs no.

### D2. Estructura

```
Cargo.toml                 # workspace: src-tauri, crates/*
crates/domain/             # perfil, objetivos, equipamiento, anatomía (sin Tauri ni SQL)
crates/storage/            # rusqlite, migraciones, repositorios
src-tauri/                 # comandos, estado, capabilities, tauri.conf.json
data/anatomy/regions.json  # catálogo versionado (include_str! en domain)
src/                       # React: app/, features/onboarding, features/body-map, features/settings, ipc/
```

### D3. Qué vive dónde

- **Rust (domain)**: enums `Sex`, `TrainingExperience`, `EquipmentId`, `GoalId`, `Weekday`;
  `UserProfileInput::validate()` con rangos; `MuscleGroup`, `MuscleRegion`, carga y
  validación del catálogo; `validate_selection(ids)`.
- **Rust (storage)**: `Db` (conexión `Mutex<Connection>`), migraciones, `ProfileRepo`,
  `SelectionRepo`. Tests con SQLite en memoria y en archivo temporal (reapertura).
- **Frontend**: wizard, Settings, mapa, panel. Valida para dar feedback inmediato, pero la
  validación que manda es la de Rust. La geometría SVG vive en
  `src/features/body-map/geometry/{anterior,posterior}.ts`: `Record<RegionId, PathSpec[]>`.
  El catálogo llega por IPC; un test de frontend importa `regions.json` para comprobar la
  coherencia geometría ↔ catálogo.

### D4. Modelo de datos

Catálogos (en código/JSON, no en tablas): `Equipment`, `Goal`, `MuscleGroup`, `MuscleRegion`.
Datos del usuario (SQLite, migración `0001_initial.sql`):

```sql
user_profile(id INTEGER PRIMARY KEY CHECK (id = 1), display_name TEXT NOT NULL,
  age_years INTEGER NOT NULL, age_recorded_at TEXT NOT NULL, sex TEXT NULL CHECK (sex IN ('female','male')),
  height_m REAL NOT NULL, body_mass_kg REAL NOT NULL, waist_circumference_m REAL NULL,
  training_experience TEXT NOT NULL, preferred_session_duration_s INTEGER NOT NULL,
  max_session_duration_s INTEGER NOT NULL, onboarding_completed_at TEXT NOT NULL,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL)
user_equipment(equipment_id TEXT PRIMARY KEY)
user_goal(goal_id TEXT PRIMARY KEY, is_primary INTEGER NOT NULL CHECK (is_primary IN (0,1)))
  + UNIQUE INDEX ON user_goal(is_primary) WHERE is_primary = 1
user_available_day(weekday INTEGER PRIMARY KEY CHECK (weekday BETWEEN 1 AND 7))  -- ISO 8601
user_muscle_selection(region_id TEXT PRIMARY KEY, selected_at TEXT NOT NULL)
```

`UserProfile` y `UserGoal` del enunciado = `user_profile` y `user_goal`;
`UserMuscleSelection` = `user_muscle_selection`. Los ids de catálogo se validan en Rust (no
hay FK porque el catálogo no está en tablas: así añadir músculos no requiere migración).
Fechas ISO 8601 UTC.

Migración reversible a mano (borrar tablas), sin datos previos que migrar. Un
`user_version` mayor que el conocido aborta sin tocar la base.

Ids de región: `pectoralis-major-clavicular`, `pectoralis-major-sternocostal`,
`latissimus-dorsi`, `trapezius-upper|middle|lower`, `rhomboids`, `deltoid-anterior|lateral|posterior`,
`biceps-brachii`, `brachialis`, `triceps-brachii`, `forearm-flexors`, `forearm-extensors`,
`rectus-abdominis`, `obliques`, `transversus-abdominis`, `erector-spinae`, `gluteus-maximus`,
`gluteus-medius`, `adductors`, `quadriceps`, `hamstrings`, `gastrocnemius`, `soleus`,
`tibialis-anterior`. Cada región lleva `muscle_id` (vocabulario de `exercise-library/muscles.md`,
p. ej. las dos porciones del pectoral → `pectoralis-major`) para que ejercicios y volumen
sigan usando el vocabulario existente. Se añaden a `muscles.md`: `forearm-extensors`,
`transversus-abdominis`, `tibialis-anterior` (grupo `shins`).

Equipamiento: `full-gym`, `dumbbell`, `barbell`, `machine`, `cable`, `kettlebell`, `band`,
`pull-up-bar`, `dip-bars`, `medicine-ball`, `plyo-box`, `bodyweight` (reutiliza el
vocabulario de `exercise-library`; se añaden los 4 nuevos).
Objetivos: `health-longevity`, `strength`, `hypertrophy`, `power`, `speed`,
`cardiorespiratory-endurance`, `agility`, `mobility`, `calisthenics`, `body-control`.

### D5. Comandos IPC (nuevos)

| Comando | Entrada | Salida |
|---|---|---|
| `get_user_profile` | — | `Option<UserProfile>` (con equipo, objetivos, días) |
| `save_user_profile` | `UserProfileInput` | `UserProfile` (transacción única; fija `onboarding_completed_at` la primera vez) |
| `list_muscle_regions` | — | `AnatomyCatalog { version, groups, regions }` |
| `get_muscle_selection` | — | `Vec<RegionId>` |
| `set_muscle_selection` | `Vec<RegionId>` | `Vec<RegionId>` (reemplaza el conjunto) |

Error: `AppError { kind: "validation" | "unavailable" | "internal", field?, message }`.
`unavailable` = la base local no se pudo abrir (p. ej. esquema de una versión futura); el
catálogo sigue disponible. `get_muscle_selection` omite ids retirados del catálogo.
Entradas acotadas: nombre sin caracteres de control ni bidi; selección de como máximo
2×(nº de regiones) ids de ≤64 bytes; los errores no repiten la entrada.

### D6. Seguridad (cambios de capabilities, permisos y CSP)

- `src-tauri/capabilities/main.json`: ventana `main`, plataformas linux/macOS/windows,
  solo los 5 permisos `allow-*` de los comandos propios generados por `tauri_build` con
  `AppManifest::commands` (sin `core:default`: la UI no lo usa). Nada de `fs`, `shell`,
  `http` ni `sql`.
- `tauri.conf.json`: CSP `default-src 'self'; img-src 'self' data:; style-src 'self';
  script-src 'self'; connect-src ipc: http://ipc.localhost`, `freezePrototype: true`,
  asset protocol desactivado, sin URLs remotas. La ruta de la base se resuelve en Rust con
  `app.path().app_data_dir()`, sin exponer rutas a la WebView.
- Revisión con el subagente `tauri-security-reviewer` antes de archivar.

### D7. Mapa SVG

- Una ilustración propia por vista en un `viewBox` fijo (p. ej. 0 0 400 900). Siluetas en
  `<path>` estáticos no interactivos; cada región, `<path>`(s) con `data-region-id`,
  `role="checkbox"`, `aria-checked`, `aria-label`, `tabIndex`. Lados izquierdo y derecho
  comparten id. Capa profunda: grupo separado, oculto por defecto.
- Estados por CSS (`--fill-idle|hover|selected|focus`), transiciones de 150–250 ms y
  `prefers-reduced-motion`. Vista anterior/posterior con fundido + leve escala.
- Zoom: transformación sobre el `viewBox` (botones +/−/restablecer y rueda con Ctrl/Cmd).
- Teclado: orden de foco anatómico (de arriba abajo), flechas mueven el foco, Enter/Espacio
  alterna, `F` cambia de vista, `Escape` cierra el panel.
- Persistencia: cada cambio llama a `set_muscle_selection` con el conjunto completo, en
  orden (cola de promesas, sin debounce para no perder el último cambio al cerrar);
  actualización optimista con reversión si falla.
- El foco causado por un clic no abre el panel (solo el foco de teclado): si el panel se
  abriera en `mousedown`, el mapa se movería antes del `mouseup` y el clic se perdería.
- Ventana estrecha (≤1180 px): la lista de músculos pasa a un cajón y el panel se superpone
  a la derecha; el mapa se desplaza para no quedar tapado.

## Risks / Trade-offs

- [Ilustración esquemática poco "real"] → formas basadas en la anatomía de superficie de
  referencia, revisión visual con capturas; mejoras posteriores sin tocar ids.
- [Build de Tauri no probado en macOS desde la nube] → CI compila en macOS, Windows y Linux
  al hacer push a main; Tito prueba `npm run tauri dev` en su Mac.
- [Textos anatómicos sin fuente] → cada región cita OpenStax 2e o StatPearls (consultados
  el 2026-12-10); textos propios, no copiados; revisión con `fitness-evidence-reviewer`.
- [Edad que caduca] → se guarda la fecha de declaración.

## Migration Plan

Primera migración, sin datos previos. Rollback: borrar el archivo de base de datos local
(solo tiene datos de esta versión de desarrollo).
