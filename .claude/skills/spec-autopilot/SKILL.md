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
suposiciones) y **continuar sin esperar**.

## 3. Puertas de parada (preguntar antes de implementar)

Parar tras proponer y pedir confirmación solo si se cumple alguna:
1. Ambigüedad que cambie el comportamiento visible o los criterios de aceptación.
2. Cambio en seguridad: capabilities, CSP, permisos, comandos que tocan disco o red.
3. Migración de datos destructiva o cambio incompatible del esquema SQLite.
4. Nueva dependencia (crate o paquete npm) o servicio externo.
5. Afirmación científica o fórmula sin referencia verificada en las skills de dominio.
6. Más de ~15 tareas: proponer dividir en varios changes.

Al parar, una sola pregunta concreta con la opción recomendada.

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
