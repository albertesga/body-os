---
name: spec-autopilot
description: Flujo spec-driven automático de Body OS sobre OpenSpec. Úsala SIEMPRE que el usuario pida crear, cambiar, arreglar o quitar comportamiento de la app (funcionalidad, pantalla, comando, cálculo, modelo de datos, bug con efecto visible, refactor que cambie contratos), aunque no mencione OpenSpec ni diga propose/apply. Encadena explorar, proponer, implementar, verificar y archivar sin comandos manuales. No la uses para preguntas, explicaciones, erratas o cambios solo de documentación. Triggers - "añade", "implementa", "crea la pantalla", "quiero que la app", "arregla", "cambia", "nueva funcionalidad", "feature", "bug".
---

# Spec autopilot (Body OS)

Tito ha autorizado de forma permanente (ver CLAUDE.md, sección Flujo de trabajo) que, en
este repo, **una petición de cambio autoriza planificar e implementar** en el mismo turno.
Esta skill orquesta las skills de OpenSpec instaladas en `.claude/skills/openspec-*`
para que el usuario no tenga que escribir `propose`, `apply` ni `archive`.

Esa autorización la da CLAUDE.md, que es la fuente que manda en este repo. Por eso, cuando
la skill `openspec-propose` diga que hay que parar tras planificar, aquí se sigue a la fase
de implementación, salvo que salte una de las **puertas de parada**.

## 0. Clasificar la petición

| Tipo | Acción |
|---|---|
| Pregunta, explicación, revisión sin cambios | Responder. Sin OpenSpec. |
| Errata, formato, comentario, doc, config sin efecto en comportamiento | Hacerlo directamente. Sin OpenSpec. |
| Idea difusa ("no sé cómo enfocar X") | Fase 1 (explorar) y luego seguir. |
| Cualquier cambio de comportamiento | Fases 2 → 5. |

Si hay un change activo relacionado (`openspec list --json`), continuarlo en vez de crear otro.

## 1. Explorar (solo si hace falta)

Usar `openspec-explore` para aclarar alcance. Salir de esta fase con un nombre de change
kebab-case y una frase de objetivo. No preguntar al usuario detalles menores: asumir y
registrar la suposición en `proposal.md`.

## 2. Proponer

Seguir `openspec-propose` paso a paso (CLI `openspec`; si no está en PATH, usar
`npx -y @fission-ai/openspec@2.3.0`). Además de sus reglas:
- Cargar las skills de dominio que apliquen (tauri-desktop-engineering, fitness-science,
  exercise-library, training-programming, fitness-assessments, performance-analytics).
- Cada requisito con al menos un `#### Scenario` comprobable.
- `tasks.md` incluye tareas de test para cada requisito y una tarea final de verificación.
- Ejecutar `openspec validate <change> --strict` y corregir hasta que pase.

Mostrar al usuario un resumen de **máximo 6 líneas** (qué, por qué, requisitos clave,
suposiciones). Si no salta ninguna puerta de la fase 3, **continuar sin esperar**.

## 3. Puertas de parada (regla de Tito, 2026-12-10)

Los cambios pequeños van solos. Parar tras proponer y esperar el OK de Tito **solo** si el
change cumple alguna de estas condiciones:

| # | Puerta | Cómo detectarla |
|---|---|---|
| 1 | **Más de 8 tareas** | Contar las casillas `- [ ]` de `tasks.md`. 9 o más → parar. |
| 2 | **Datos** | Cambia el modelo de datos guardado: tablas, columnas, tipos, structs persistidos, formato de import/export, catálogo `data/exercises/` o cómo se leen o borran datos del usuario. |
| 3 | **Migraciones** | Añade o modifica una migración SQLite, sea o no destructiva. |
| 4 | **Permisos** | Toca `src-tauri/capabilities/`, permisos de plugins, comandos expuestos (`#[tauri::command]` nuevos o con firma distinta) o acceso a disco o red. |
| 5 | **Seguridad** | Toca CSP, `tauri.conf.json` (`app.security`), asset protocol, navegación, secretos, firma, updater o dependencias con acceso nativo. |

En caso de duda sobre si una puerta aplica, aplica.

Al parar:
1. Enseñar la spec: ruta del change, resumen de `proposal.md`, requisitos y escenarios
   de las deltas, y la lista de tareas. Decir qué puerta(s) han saltado.
2. Hacer una sola pregunta: "¿OK para implementar?", con la opción recomendada.
3. No editar código hasta recibir el OK. Si Tito pide cambios, aplicarlos con
   `openspec-update-change`, volver a validar y volver a enseñar la spec.

Fuera de las puertas no se para. En particular:
- Ambigüedad menor, dependencia nueva sin acceso nativo: asumir, registrarlo en
  `proposal.md` y mencionarlo en el informe final.
- Afirmación científica o fórmula sin referencia verificada: no implementarla con esa
  fuente; dejarla como tarea pendiente y avisar en el informe (CLAUDE.md, regla 2).
- Las decisiones de "Pendiente de decidir" de CLAUDE.md (framework UI, librería SQLite,
  etc.) no se deciden en un change: se preguntan siempre, porque no son del change.

## 4. Implementar

Seguir `openspec-apply-change` con el change recién creado. Reglas extra:
- Marcar `- [x]` cada tarea en `tasks.md` al terminarla, no antes.
- Test primero cuando sea viable. El dominio va en Rust puro (`cargo test`).
- Si al implementar el plan resulta incorrecto, actualizar los artefactos
  (`openspec-update-change`) antes de seguir; nunca divergir en silencio.

## 5. Verificar y archivar

1. Todas las tareas marcadas.
2. `openspec validate <change> --strict` pasa.
3. Checks del proyecto que existan: `cargo fmt --check`, `cargo clippy -- -D warnings`,
   `cargo test`, y en frontend lint, typecheck y tests.
4. Lanzar el subagente `spec-verifier` para contrastar requisitos y escenarios con código
   y tests. Si el change toca seguridad Tauri, también `tauri-security-reviewer`; si toca
   contenido o fórmulas de fitness, también `fitness-evidence-reviewer`.
5. Resolver lo que reporten. Si algo no se puede resolver, **no archivar**: informar.
6. Archivar con `openspec-archive-change` (actualiza `openspec/specs/`).

## Informe final al usuario

Qué se hizo, ruta del change archivado, checks ejecutados y su resultado real, y lo que
quede pendiente. Nunca decir que algo pasa si no se ha ejecutado.

## Reglas anti-alucinación

- No marcar tareas ni archivar sin evidencia (tests ejecutados, archivo presente).
- No inventar comandos de OpenSpec: usar los que documentan sus skills o `openspec --help`.
- Si la CLI falla, informar del error exacto; no crear archivos de `openspec/` a mano para
  sortearla.
