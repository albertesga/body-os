# Body OS

App de escritorio de entrenamiento y condición física, local-first, construida con Tauri 2.
Estado: **primer módulo en desarrollo** (onboarding y mapa corporal).

## Idioma y estilo
- Conversación y documentación en español. Código, ids, nombres de tablas y commits en inglés.
- Respuestas concisas. Si una decisión no está clara, pregunta antes de implementar.

## Stack
- Shell de escritorio: Tauri 2 (crate `tauri` 2.x; última verificada 2.13.0, nov-2026).
- Núcleo: Rust stable. Dominio en crates sin dependencia de Tauri.
- Frontend: TypeScript + Vite + **React 19** (decidido por Tito, 2026-12-10).
- SQLite: **`rusqlite` (`bundled`)** con migraciones propias sobre `PRAGMA user_version`; tipos TS generados con **`ts-rs`** en `src/ipc/bindings/` al ejecutar `cargo test`.
- Datos: SQLite local gestionado desde Rust, con migraciones versionadas.
- Plataformas objetivo: macOS, Windows, Linux (confirmar si alguna sobra).

## Arquitectura
```
src-tauri/          # binario Tauri: comandos, capabilities, setup
crates/domain/      # modelos y reglas puras (e1RM, volumen, progresión) + tests
crates/storage/     # SQLite, migraciones, repositorios
src/                # frontend (UI, sin reglas de negocio ni SQL)
data/exercises/     # catálogo de ejercicios versionado (JSON) y media/ (imágenes CC BY-SA con atribución)
data/anatomy/       # catálogo anatómico versionado (regiones musculares con ids estables)
```
- La WebView solo llama a comandos tipados. Toda validación se repite en Rust.
- Un comando = un caso de uso. Errores tipados y serializables, sin detalles internos.
- Sin red por defecto. Cualquier integración remota requiere decisión explícita.

## Contratos de dominio (compartidos por todas las skills)
- Unidades internas SI: `load_kg`, `distance_m`, `duration_s`, `heart_rate_bpm`. La UI convierte. Excepción: ángulos en grados (`deg`).
- Fechas: ISO 8601 en UTC al guardar; zona local solo en la UI.
- Ejercicios: `exercise_id` kebab-case inglés, inmutable (ver skill `exercise-library`).
- Serie registrada: `{ exercise_id, set_index, load_kg, reps, rir?, rpe?, is_warmup, performed_at }`.
- Esfuerzo: RIR 0–10 (preferido) o RPE 1–10; no convertir uno en otro sin decirlo.
- Métricas versionadas (`metric_version`) y calculadas en Rust.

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
