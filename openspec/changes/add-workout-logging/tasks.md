# Tasks

## 1. Evidencia y fase 2

- [x] 1.1 Añadir Reynolds 2006 y Nuzzo 2024 (V) a `fitness-assessments/references.md` y el criterio de comparabilidad a la skill; verificar con `node scripts/check-env.mjs`
- [x] 1.2 Actualizar `add-recovery-and-progression` (proposal y delta de `progression-rules`) para quitar doble progresión, incrementos y propuestas explicables; verificar con `openspec validate --all --strict`

## 2. Dominio (crates/domain)

- [x] 2.1 `units`: kg↔lb exacto, redondeo de guardado y de visualización, verificado con tests de ida y vuelta (escenario "Registrar en libras")
- [x] 2.2 `workout`: tipos, validación de serie (rangos, RIR/RPE separados) y reglas de edición (borrar solo borradores, sustituir sin series completadas), verificado con los escenarios de "Registro de series" y "Editar la sesión en curso"
- [x] 2.3 `e1rm`: Epley con criterio de validez, motivos de exclusión, redondeo al incremento y `metric_version`, verificado con los escenarios de `strength-estimation`
- [x] 2.4 `progress`: serie temporal por ejercicio y comparación de periodos con umbral de 3 sesiones, verificado con tests
- [x] 2.5 `progression`: resumen de marca, doble progresión, mantener por RIR, peso corporal, dolor, sin doble subida, incremento efectivo, verificado con los escenarios de `progression-rules`

## 3. Almacenamiento (crates/storage)

- [x] 3.1 Migración `0004_workout_log.sql` con CHECKs, índice único de sesión en curso y triggers de inmutabilidad, verificada con tests de actualización desde versión 3 con datos y de UPDATE/DELETE rechazados
- [x] 3.2 Repositorio de sesión: iniciar con instantánea, upsert de series, completar con descanso real, ejercicios (añadir, sustituir, saltar, reordenar), verificado con tests de persistencia y recuperación
- [x] 3.3 Cierre transaccional (finalizar y cancelar, borrar borradores, calendario), historial paginado y filtrado, verificado con tests de "Finalizar y cancelar" e "Independencia de rutinas"
- [x] 3.4 Consultas de progreso, último resultado, objetivo aceptado, decisiones, ajustes e incrementos, verificado con tests

## 4. Comandos Tauri

- [x] 4.1 Comandos de sesión en curso con `AppError`, permisos en `build.rs`, capability `main` y bindings ts-rs, verificado con tests de comandos (sesión única, validación, sesión cerrada inmutable)
- [ ] 4.2 Comandos de historial, progreso, progresión y ajustes; conflicto en `update/delete_calendar_entry` con sesión registrada, verificado con tests de comandos y revisión de `tauri-security-reviewer`

## 5. Interfaz

- [x] 5.1 Pantalla de entrenamiento: cabecera, progreso, ejercicios expandibles con músculos, prescripción y carga anterior, verificado con tests `mockIPC`
- [x] 5.2 Fila de serie: campos por tipo de ejercicio, controles rápidos, completar, autoguardado con debounce, dolor con texto de derivación, verificado con tests `mockIPC`
- [x] 5.3 Temporizador de descanso (±15 s, saltar, correcto tras reabrir), verificado con tests con reloj simulado
- [x] 5.4 Edición de la sesión (añadir y borrar series, cambiar, saltar, improvisar, reordenar con teclado y arrastre), finalizar, cancelar y banner de recuperación, verificado con tests `mockIPC`
- [x] 5.5 Resumen al completar ejercicio con marca, incremento y recomendación aceptable, rechazable o editable, verificado con tests `mockIPC`
- [x] 5.6 Historial (lista, filtros, detalle) y calendario (empezar, enlace al registro, registro parcial), verificado con tests `mockIPC`
- [x] 5.7 Progreso por ejercicio y comparación de periodos (e1RM discontinuo, "estimación", "solo mismo ejercicio"), siguiendo la skill `dataviz`, verificado con tests y capturas a 1440 y 900 px
- [x] 5.8 Ajustes de unidad (kg/lb) e incrementos, verificado con tests `mockIPC`

## 6. Verificación

- [ ] 6.1 `openspec validate add-workout-logging --strict`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, lint, typecheck y tests de frontend en verde; revisión con `spec-verifier`, `fitness-evidence-reviewer` y `tauri-security-reviewer` sin hallazgos bloqueantes
