# Design

## Context

Ya existen: catálogo de evaluación (`data/assessments/metrics.json`) con las 7 métricas de
las plantillas de rendimiento, objetivos por métrica (`metric_target`, migración 0006) con
progreso en `domain::dashboard::targets`, y la comprobación previa de pruebas máximas. La
CSP es estricta, `assetProtocol` está desactivado y no hay plugins con acceso a disco. Solo
macOS.

## Goals / Non-Goals

**Goals:** objetivos de habilidad, rendimiento y libres; progresiones copiadas y editables;
intentos con duración, notas y medios; historial completo; medios locales sin abrir el
sistema de archivos a la WebView.

**Non-Goals:** gamificación, recomendaciones de paso de etapa, edición de vídeo, exportación.

## Decisions

### D1. Reutilizar `metric_target` para el rendimiento
`goal.kind = 'performance'` guarda el destino (`target_kind`, `ref_id`, `side`), no un id de
`metric_target`: así, cuando el Dashboard edita (archiva y crea) el objetivo, el goal sigue
viendo el activo. El historial de targets es la lista de `metric_target` archivados de ese
destino. El cálculo de progreso usa `dashboard::targets::status` tal cual.
*Alternativa descartada*: tabla de objetivos propia con su valor → dos fuentes de verdad.

### D2. Dominio en `crates/domain/src/goals/`
- `catalog.rs`: carga y valida `data/goals/skills.json` (ids, categorías, etapas 2–20,
  criterio `seconds` 1–600 / `reps` 1–100 / `none`, `source` id de `sources` o `null`,
  `demanding: bool`) y las 7 plantillas de rendimiento (ids de métrica existentes).
- `goal.rs`: tipos `Goal`, `GoalInput`, `Stage`, `Milestone`, validación (título, unidad de
  la lista de evaluación + `stage`, rango por unidad, fecha ≤5 años con `MAX_DUE_DAYS`).
- `progress.rs`: nivel, próximo hito, progreso, hitos alcanzados y propuesta de completar.
- `media.rs`: detección de tipo por firma (JPEG `FF D8 FF`, PNG `89 50 4E 47 0D 0A 1A 0A`,
  ISO-BMFF `ftyp` en el byte 4 con marcas `heic/heix/mif1/heim` → HEIC, `qt  ` → MOV,
  `isom/iso2/mp41/mp42/avc1/M4V ` → MP4), límites de tamaño y parser de `Range`. Puro y
  testeable sin Tauri.

### D3. Esquema (migración `0007_goals.sql`, aditiva)
```
goal(id, kind skill|performance|free, title, category, skill_id NULL, target_kind NULL,
     ref_id NULL, side, unit, direction, start_si NULL, target_si NULL, due_date NULL,
     priority high|medium|low, status active|paused|completed|abandoned,
     completed_at NULL, created_at)
goal_stage(id, goal_id, position, name, criterion_kind none|seconds|reps,
           criterion_value NULL, reached_at NULL, removed_at NULL)
goal_milestone(id, goal_id, value_si, reached_at NULL)
goal_attempt(id, goal_id, stage_id NULL, performed_at, performed_on, success,
             value_si NULL, duration_s NULL, notes NULL, practice, created_at)
goal_media(id, attempt_id, kind photo|video, mime, file_name UNIQUE, size_bytes, created_at)
goal_event(id, goal_id, at, kind, detail_json)   -- historial, solo inserción (trigger)
```
CHECKs de dominio en cada columna, `STRICT`, índices por `goal_id`. Reversible borrando las
seis tablas y volviendo `user_version` a 6. `goal_event` rechaza UPDATE/DELETE por trigger.
Quitar una etapa no lograda pone `removed_at` (no se borra, para que el historial la cite).

### D4. Comandos IPC (13, en `src-tauri/src/goals.rs`)
`get_goal_catalog`, `list_goals`, `get_goal`, `create_goal`, `update_goal` (título,
prioridad, fecha, target de libres; el de rendimiento delega en `save_target`),
`set_goal_stages`, `set_goal_milestones`, `set_goal_status`, `set_stage_reached`,
`record_goal_attempt`, `delete_goal_attempt`, `attach_goal_media` y `delete_goal_media`.
Todos con `AppError` tipado, permisos generados en `build.rs` y añadidos a
la capability `main`. La regla "no completado ni abandonado" se valida en Rust.

### D5. Medios: diálogo desde Rust y protocolo propio
- Dependencia `tauri-plugin-dialog` 2.9.0 (oficial). Se registra el plugin pero **no** se
  añade ningún permiso `dialog:*` a la capability: la WebView no puede abrir diálogos. El
  comando async `attach_goal_media(attempt_id)` llama a
  `app.dialog().file().add_filter(...).blocking_pick_file()` (permitido en comando async,
  no en el hilo principal), lee los primeros 16 bytes, decide el tipo, comprueba el tamaño
  con `metadata`, copia en streaming a `<app_data_dir>/goal-media/<uuid>.<ext>.part`, hace
  `fsync` y renombra; si algo falla borra el `.part`. Nombre con 128 bits aleatorios
  (`getrandom`, ya transitiva; si no, se añade).
- Protocolo `bodyos-media` con `register_asynchronous_uri_scheme_protocol`: la ruta debe ser
  `/<u32>`; busca `file_name` y `mime` en `goal_media`, construye la ruta solo con
  `media_dir.join(file_name)` (el nombre es generado y validado `^[0-9a-f]{32}\.(jpg|png|heic|mp4|mov)$`),
  responde 200 o 206 con `Range` y `Content-Type`, 404 en todo lo demás, 416 si el rango no
  es válido. Solo GET.
- CSP: `img-src 'self' bodyos-media:` y `media-src bodyos-media:` (hoy `img-src 'self'`; sin
  `media-src`). `assetProtocol` sigue desactivado.
*Alternativas descartadas*: `<input type=file>` + bytes por IPC (vídeos grandes en memoria
de la WebView); asset protocol con scope de carpeta (expone rutas y es un scope con
comodín); plugin `fs` (permisos amplios para la WebView).

### D6. Frontend (`src/features/goals/`)
Pantalla Objetivos en la navegación: lista por categoría, "Retos completados", asistente de
nuevo objetivo (categoría → habilidad/plantilla/libre), detalle con escalera de etapas,
hitos, gráfico de valor para libres/rendimiento (reutiliza `HistoryChart`), historial y
formulario de intento con cronómetro. Sin reglas de negocio: progreso y validación vienen de
Rust. Tests con `mockIPC`.

### D7. Contenido del catálogo
26 habilidades con 4–7 etapas. Ninguna fuente de progresiones de habilidades está verificada
en las `references.md` de las skills: todas salen con `source: null` y el rótulo de
progresión orientativa, salvo que `fitness-evidence-reviewer` verifique alguna con
localizador. Etapas redactadas en es con el nombre técnico habitual en inglés entre
paréntesis cuando ayuda.

## Capabilities, permisos y CSP

- Capability `main`: +13 permisos `allow-<comando>`. Ningún permiso de plugin.
- Plugin nuevo: `tauri-plugin-dialog` (solo uso desde Rust).
- CSP: `img-src` y `media-src` amplían a `bodyos-media:`.
- Protocolo propio nuevo `bodyos-media` (solo lectura, por id).

## Risks / Trade-offs

- **Metadatos en fotos/vídeos** (ubicación): se guardan tal cual, solo en local, con aviso.
  Quitar EXIF queda fuera (requiere parsers por formato).
- **Disco**: vídeos grandes. Límite de 500 MB por archivo y tamaño total visible en Ajustes;
  sin cuota global.
- **src-tauri no compila en el contenedor** (sin WebKitGTK): la lógica de medios vive en el
  dominio con tests; el protocolo y el diálogo se comprueban en CI y en `npm run tauri dev`
  en el Mac de Tito.
- **HEIC** se muestra en WKWebView de macOS; si una versión antigua no lo pinta, la ficha
  muestra "Vista previa no disponible" y el archivo se conserva.
