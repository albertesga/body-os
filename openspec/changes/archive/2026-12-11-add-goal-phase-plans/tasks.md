# Tasks

## 1. Catálogo y dominio

- [x] 1.1 Esquema `plan` de etapa y plantillas (dosis, claves, apoyos) con integridad en la carga, verificado con tests de "Plan del catálogo"
- [x] 1.2 Contenido: plan de las 138 etapas y apoyos de plantillas en `data/goals/skills.json` (versión 2), verificado con el test de carga y revisión de `fitness-evidence-reviewer`
- [x] 1.3 Fases y cuánto falta (`goals/phases.rs`): fases por etapa y por tramo, falta por fase y total, estimación por ritmo, verificado con los escenarios de `goal-progress-remaining` y "Fases de un objetivo"
- [x] 1.4 Validación de la edición del plan (rangos, textos, límites, apoyos vigentes), verificado con tests de "Editar el plan de una fase"

## 2. Almacenamiento y comandos

- [x] 2.1 Migración 0013 (renumerada desde 0012) `goal_plan_item` con CHECKs, tests de actualización desde la versión 12 con datos
- [x] 2.2 Copia del plan al crear y `ensure_goal_plans` idempotente para objetivos existentes, verificado con los escenarios de "Copia y objetivos existentes"
- [x] 2.3 `get_goal` con fases y `remaining`; comandos `set_goal_phase_plan` y `reset_goal_phase_plan` con capability `main` y bindings ts-rs, verificado con tests de comandos
- [x] 2.4 `start_workout` con `GoalPhase`, verificado con los escenarios de "Entrenar una fase" y "Fase sin apoyos"

## 3. Interfaz

- [x] 3.1 Detalle por fases: cabecera con total y estimación, fase actual abierta, plan con bases y seguridad, verificado con tests `mockIPC` y capturas a 900 y 1440 px
- [x] 3.2 Editor del plan de una fase y "Volver a la pauta de la app", verificado con tests `mockIPC`
- [x] 3.3 Lista de objetivos con "Fase k de n" y botón "Entrenar esta fase" en el detalle de la fase, verificado con tests `mockIPC`

## 4. Verificación

- [x] 4.1 `openspec validate add-goal-phase-plans --strict`, checks de Rust y frontend en verde; revisión con `spec-verifier`, `fitness-evidence-reviewer` y `tauri-security-reviewer`
