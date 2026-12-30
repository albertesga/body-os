# Body OS

App de escritorio, local-first, construida con Tauri 2. En la interfaz se llama **Plan OS** (aprobado por
Tito con la spec de la Semana, 2026-12-24): une entrenamiento (Cuerpo), nutrición (Comida) y estudio (Aprender) en un
solo Hoy y una sola Semana, con el diseño de Body OS en todas las pantallas.
Estado: Cuerpo, Semana, Comida y Aprender en uso, con sus herramientas avanzadas. La Semana se
sincroniza con Google Calendar a través del Calendario de macOS.

## Idioma y estilo
- Conversación y documentación en español. Código, ids, nombres de tablas y commits en inglés.
- Respuestas concisas. Si una decisión no está clara, pregunta antes de implementar.

## Stack
- Shell de escritorio: Tauri 2 (crate `tauri` 2.x; última verificada 2.13.0, nov-2026).
- Núcleo: Rust stable. Dominio en crates sin dependencia de Tauri.
- Frontend: TypeScript + Vite + **React 19** (decidido por Tito, 2026-12-10).
- SQLite: **`rusqlite` (`bundled`)** con migraciones propias sobre `PRAGMA user_version`; tipos TS generados con **`ts-rs`** en `src/ipc/bindings/` al ejecutar `cargo test`.
- Mapa de conexiones de Aprender: `cytoscape` (MIT), solo para dibujar y cargado al abrir el mapa.
- Datos: SQLite local gestionado desde Rust, con migraciones versionadas.
- Plataformas objetivo: macOS, Windows, Linux (confirmar si alguna sobra).

## Arquitectura
```
src-tauri/          # binario Tauri: comandos, capabilities, setup
crates/domain/      # modelos y reglas puras (e1RM, volumen, progresión) + tests
crates/storage/     # SQLite, migraciones, repositorios (`body-os.sqlite3`)
crates/food/        # motor de Comida, traído de Food OS: recetas, plan de comidas, compra, nutrición y su base propia (`food.sqlite3`)
crates/learn/       # motor de Aprender, traído de Learn OS: temas, tarjetas, repaso espaciado, sesiones y su base propia (`learn.sqlite3`)
crates/mac-calendar/ # Calendario de macOS (EventKit) detrás de un trait; fuera de macOS, "no disponible"
crates/adopt/       # comprobación de una base que viene de fuera (Food OS, Learn OS o una copia), común a los motores
src/                # frontend (UI, sin reglas de negocio ni SQL)
data/exercises/     # catálogo de ejercicios versionado (JSON) y media/ (imágenes CC BY-SA con atribución)
data/anatomy/       # catálogo anatómico versionado (regiones musculares con ids estables)
crates/learn/starter-pack/      # temas y catálogo de documentales; `published/` guarda las versiones ya publicadas (no editar)
crates/food/resources/recipes/  # recetas y créditos de sus fotos y vídeos (autor, licencia y origen)
public/recipe-photos/           # fotos de recetas; public/recipe-videos/ son las portadas de los vídeos
data/recipes/videos/            # vídeos de técnica, compilados en el binario y servidos por un protocolo propio
```
- La WebView solo llama a comandos tipados. Toda validación se repite en Rust.
- Un comando = un caso de uso. Errores tipados y serializables, sin detalles internos.
- Sin red por defecto. Cualquier integración remota requiere decisión explícita.

## Contratos de dominio (compartidos por todas las skills)
- Unidades internas SI: `load_kg`, `distance_m`, `duration_s`, `heart_rate_bpm`. La UI convierte. Excepción: ángulos en grados (`deg`).
- Fechas: ISO 8601 en UTC al guardar; zona local solo en la UI.
- Ejercicios: `exercise_id` kebab-case inglés, inmutable (ver skill `exercise-library`).
- Vídeos de un ejercicio: `tutorial` es el principal y `more_tutorials`, los demás (sin repetir). La interfaz pide uno por su id y Rust
  comprueba que es de ese ejercicio.
- Serie registrada: `{ exercise_id, set_index, load_kg, reps, rir?, rpe?, is_warmup, performed_at }`.
- Esfuerzo: RIR 0–10 (preferido) o RPE 1–10; no convertir uno en otro sin decirlo.
- Métricas versionadas (`metric_version`) y calculadas en Rust.

## Copia de todo Plan OS (`src-tauri/src/full_copy/`)
- Un `.planosbackup` es un ZIP con un manifiesto (formato, versión, fecha, SHA-256) y las tres bases, con o sin fotos y vídeos
  de los intentos. Cada parte la crea y la comprueba su propio motor; `src-tauri` solo las junta.
- Al restaurar se preparan y comprueban **todas** las partes antes de cambiar nada, se guarda una copia previa y, si algo falla,
  se vuelve atrás. Una base que no se abre se aparta con otro nombre: la app nunca borra datos del usuario que no entiende.
- Los errores posteriores al cambio de una base no se devuelven: «Todo sigue como estaba» tiene que ser siempre verdad.
- Al arrancar, si alguna base es de una versión anterior, primero se guarda una copia en `backups/`; sin copia no se migra.
- Una migración nueva no necesita tocar nada de esto, pero una base nueva sí: tiene que entrar en la copia.

## Módulo Comida
- **Dos bases separadas**: Comida nunca escribe en la base de Cuerpo ni al revés. Si `food.sqlite3` falla, el
  resto de la app sigue funcionando y solo Comida lo avisa. Lo que une a las dos (Hoy, Semana) se compone en `src-tauri`.
- Los datos de Food OS se **copian** una vez y solo si el usuario lo acepta; la base original se abre en solo lectura.
- La energía y los nutrientes salen de los ingredientes, calculados en Rust; `recipe_id` es kebab-case inglés, inmutable.
- Lo comido es sólido y lo planificado, rayado. Una comida no registrada no se da por comida ni por saltada.
- Un dato que falta se dice («sin dato», «al menos»), nunca cuenta como cero. Los precios los escribe el usuario; un gasto sin
  todos sus precios es un mínimo y dice cuántos faltan.
- Lo que propone la app (cantidades, platos, gustos) no cambia nada hasta que el usuario lo acepta, y ningún objetivo opcional
  viene puesto. Los días de entreno suman solo si el usuario lo activa: `src-tauri` lee las sesiones al calcular y Comida no guarda nada de ellas.
- La conservación sale solo de las fichas oficiales de `crates/food`, con su fuente. Si la ficha no da un plazo, se dice.
- Ficheros y copias: las mismas reglas que Aprender (diálogos en Rust, sin rutas en la interfaz, palabra escrita y copia previa
  en `food-backups/`). Restaurar o borrar también cambia las comidas de la Semana, y nada más.
- Fuera de Plan OS, de lo que tiene Food OS: peso y medidas, Apple Health, varias listas de compra y precios de tiendas.
- Tests del frontend: `src/test/food/tools.json` son respuestas reales del motor con historia inventada; las sirve
  `src/test/foodToolsFixtures.ts`.

## Módulo Aprender
- **Base propia** (`learn.sqlite3`), con las mismas reglas que Comida: no se cruza con las otras, si falla solo Aprender lo
  avisa y los datos de Learn OS se copian una vez, con el original en solo lectura.
- Los dominios que llegan con la app después de los cuatro primeros (`core-*`) se añaden al preparar la conexión (`db/domains.rs`), sin
  migración, para que también los tengan las copias antiguas y los datos de Learn OS. Llegan sin elegir.
- El motor compone las sesiones, decide qué se repasa y corrige lo escrito; la interfaz solo pinta pasos y guarda respuestas.
- Los días del estudio son los del reloj del usuario: el núcleo recibe su desfase y no usa el día UTC.
- Una tarjeta añadida, vista o emparejada no cuenta como recordada; en Avance, estudiar, recordar y usar van por separado y sin porcentajes.
- Talleres (`crates/learn/src/db/workshop.rs`, dominio `core-music-production`): cada módulo del camino es una sesión de 60 minutos con
  vídeo, práctica en Live y cierre, guardada como `focus_session` (su objetivo, «Taller NN · …», dice cuál es). Solo cuenta como hecha
  si se termina la práctica. No entra en el reparto del estudio ni añade tarjetas antes de empezarla.
- Documentales: catálogo local. Nada de red hasta pulsar, con el mismo ajuste y la misma página puente que los vídeos de ejercicios.
- Vídeos propios: los del ordenador se eligen en el diálogo del sistema y se sirven por `bodyos-media:` con una clave
  suelta, nunca con su ruta; los de YouTube, por la página puente. La app no puede saber por dónde va un vídeo de YouTube:
  lleva su propio reloj.
- Ficheros (importar, exportar, informes, copias): el diálogo lo abre Rust y la interfaz nunca recibe ni envía rutas.
- Antes de restaurar una copia o de borrar los datos, la app guarda otra en `learn-backups/`, al lado de la base. Las dos
  cosas piden una palabra escrita, que Rust vuelve a comprobar, y afectan también a las sesiones de estudio de la Semana.
- Una copia solo entra si tiene todo el esquema de Aprender y ninguna vista ni disparador ajeno; de un vídeo cuya ruta no estaba ya aquí solo queda
  el nombre. Exportar no saca rutas ni textos que una hoja de cálculo leería como fórmulas.
- Las conexiones, las sugerencias y los avances salen de los datos o del usuario; la app no inventa ninguna.
- Tests del frontend: `src/test/learn/sample.json` y `tools.json` son respuestas reales del motor con historia inventada;
  `src/test/learnBackend.ts` monta el módulo entero.

## Partidos de pádel
- Un partido es una actividad «Pádel» del calendario (`calendar_entry`, con su isla si tiene hora) más una fila en `padel_match`; no hay otro tipo de
  actividad. Por eso sale en Plan, Semana, Hoy y las copias sin nada propio.
- Rivales, descripción y resultado no salen de la app: al calendario del Mac solo van el título de la actividad («Pádel») y su hora.
- Quién ganó sale de los sets, en Rust. Un partido pasado sin resultado no se da por ganado ni por perdido.
- «Partidos» no tiene atajo de teclado, para no mover los de ⌘1 a ⌘9.

## Preparar la semana
- Es un modo de la Semana (`src/features/week/prep/`), con su misma cuadrícula y sin comandos propios: siete pasos en la columna lateral.
- No se guarda si una semana está preparada: el aviso de Hoy (domingo desde las 15:00, lunes hasta las 15:00) sale de lo que falta por colocar.

## Calendario del Mac
- Va por EventKit, sin red, cuentas ni claves en la app. Permiso solo al pulsar "Conectar"; macOS 14 o posterior.
- Se escribe en **un solo calendario** elegido por el usuario y solo se tocan los eventos que creó la app. Nunca notas ni datos de salud.
- Las reglas (`crates/domain/src/calendar_sync.rs`) comparan plan, calendario y lo último sincronizado (`calendar_link`). Si cambian
  los dos lados manda el plan. Traer un cambio usa las reglas de cada módulo.
- Si faltan muchos eventos de golpe o falta el calendario, no se quita nada: se pausa y se pregunta.
- Los eventos de fuera no se guardan, no salen en informes y su título nunca va a los registros.

## Flujo de trabajo: spec-driven automático (OpenSpec 2.3)
- **Autorización permanente de Tito**: en este repo, una petición de cambio de comportamiento autoriza planificar **e implementar** en el mismo turno. No hace falta que diga propose, apply ni archive.
- Toda petición así pasa por la skill `spec-autopilot`: explorar si hace falta → proponer (`openspec/changes/<change>/`) → implementar → verificar → archivar en `openspec/specs/`.
- Los cambios pequeños van solos. Se para, enseña la spec y espera el OK de Tito solo si el change tiene **más de 8 tareas** o toca **datos, migraciones, permisos o seguridad** (detalle en `spec-autopilot`, fase 3).
- Preguntas, erratas y cambios solo de documentación no usan OpenSpec.
- El hook `guard-edit` impide editar código de la app (`src/`, `src-tauri/src/`, `crates/`) sin un change activo. Para desactivarlo puntualmente: `BODYOS_SPEC_GUARD=off`.
- `openspec/specs/` es la fuente de verdad del comportamiento actual.

## Harness (`.claude/`)
- `settings.json`: plugins oficiales, permisos (allow/ask/deny), telemetría de OpenSpec desactivada y hooks.
- `hooks/harness.mjs` (Node, sin dependencias): contexto al iniciar sesión y en cada prompt, bloqueo de comandos peligrosos, push/release con confirmación, guard de spec, formateo tras editar y aviso de seguridad, y en Stop impide terminar con changes completos sin archivar o con specs inválidas.
- `agents/`: `spec-verifier`, `tauri-security-reviewer` y `fitness-evidence-reviewer`.
- Puesta en marcha: `bash scripts/setup.sh` (idempotente; `--check` solo comprueba). `scripts/check-env.mjs` valida skills, subagentes, settings y hooks, también en CI.
- CI (`.github/workflows/ci.yml`): OpenSpec validate siempre. Rust, frontend y build en macOS, Windows y Linux se activan cuando existan esos archivos.

## Skills del proyecto (`.claude/skills/`)
| Skill | Cuándo |
|---|---|
| `tauri-desktop-engineering` | Rust, IPC, capabilities, CSP, SQLite, build, tests |
| `fitness-science` | Justificar reglas y textos con evidencia |
| `exercise-library` | Fichas de ejercicios, ids, sustituciones |
| `training-programming` | Planes, sesiones, progresión, descargas |
| `fitness-assessments` | Cribado, tests, fórmulas (1RM, FC, composición) |
| `performance-analytics` | Métricas, tendencias, gráficos, insights |
| `spec-autopilot` | Orquesta OpenSpec automáticamente en cada cambio |
| `openspec-*` | Skills oficiales de OpenSpec que usa `spec-autopilot` (no editar a mano; `openspec update`) |

Plugins oficiales habilitados en `.claude/settings.json` (marketplace `claude-plugins-official`):
`frontend-design`, `feature-dev`, `pr-review-toolkit`, `plugin-dev`.

## Reglas generales
0. El repo es **público**: nada de secretos, claves de firma ni datos personales en commits.
1. **No inventar**: ni citas, ni DOIs, ni APIs, ni permisos de Tauri, ni versiones. Si no se puede verificar, decirlo.
2. Citas científicas solo de `references.md` de cada skill o verificadas online; las marcadas **C** no se muestran al usuario sin comprobar.
3. Seguridad Tauri: capabilities por ventana con mínimo privilegio, CSP estricta, sin asset scope comodín, sin contenido remoto.
4. Salud: la app no diagnostica ni sustituye a un profesional. Cribado antes de tests máximos o planes intensos; derivar ante síntomas o patologías.
5. Privacidad: datos de salud solo en local; nada de telemetría sin consentimiento explícito.
6. Tests: dominio con `cargo test`; frontend con `mockIPC`. Toda fórmula con test y comentario de referencia y rango de validez.
7. No ejecutar builds de release, firmas, publicaciones, `git push` ni instalaciones globales sin permiso.
8. Commits pequeños, mensaje en inglés en imperativo.

## Pendiente de decidir
- Sincronización o backup en la nube (por defecto: no).
- Idiomas de la UI (por defecto: es, en).
