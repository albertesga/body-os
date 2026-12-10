# Tasks

## 1. Evidencia y skills

- [ ] 1.1 Actualizar `training-programming` (huecos A/B, valores ACSM 2026 verificados y lista de lo que no dice) y `fitness-science/references.md`; verificar con `node scripts/check-env.mjs`

## 2. Dominio (crates/domain)

- [ ] 2.1 `civil_date`: parseo, día de la semana, lunes de la semana y suma de días, verificado con tests (bisiestos, cambio de año)
- [ ] 2.2 `plan::slots` y generador A/B (selección, propuestas, sin repetir, huecos vacíos, orden principal → accesorio), verificado con los escenarios de "Generación" y "Alternativas"
- [ ] 2.3 Prescripción ampliada (potencia, `load_intent`, descanso, sin RIR 0 por defecto) y duración estimada, verificado con tests de "Prescripción por objetivo" y "Sesión demasiado larga"
- [ ] 2.4 Validación de rutinas y versiones (rangos, ejercicio existente, variantes), verificado con tests de "Personalización"
- [ ] 2.5 `volume`: directas, indirectas, ponderada, grupos y cobertura, verificado con los escenarios de `training-volume`
- [ ] 2.6 `calendar`: patrón → entradas de 12 semanas, contador de fuerza, próxima sesión, regla de confirmación por <2, verificado con los escenarios de `training-calendar`
- [ ] 2.7 `recovery`: validación del registro, recomendaciones y derivación por dolor, verificado con los escenarios de `recovery-check-in`
- [ ] 2.8 `progression`: doble progresión, incrementos, RIR por semana de bloque y descarga, verificado con los escenarios de `progression-rules`

## 3. Almacenamiento (crates/storage)

- [ ] 3.1 Migración `0003_training_plan.sql`, verificada con tests de primer arranque, actualización desde versión 2 con datos y restricciones CHECK
- [ ] 3.2 Repositorio de rutinas y versiones (guardar versión transaccional, archivar, historial), verificado con tests de persistencia y de sesión completada estable
- [ ] 3.3 Repositorio de calendario y patrón (regenerar sin pisar movidas, mover, completar fijando versión), verificado con tests
- [ ] 3.4 Repositorios de recuperación, ajustes, bloques y descargas, verificado con tests de persistencia

## 4. Comandos Tauri

- [ ] 4.1 Comandos de plan y rutinas con `AppError`, permisos en `build.rs` y `capabilities/main.json` y bindings ts-rs, verificado con tests de comandos
- [ ] 4.2 Comandos de calendario, volumen, recuperación y ajustes, verificado con tests de comandos (confirmación por <2, validación) y revisión de `tauri-security-reviewer`

## 5. Interfaz

- [ ] 5.1 Pantalla Plan: generar, rutinas A/B con huecos propuestos y bases, verificado con tests `mockIPC`
- [ ] 5.2 Editor de rutina (cambiar, añadir, quitar, reordenar, series, reps, RIR, descanso, duración, variantes, extra, versiones), verificado con tests `mockIPC`
- [ ] 5.3 Volumen semanal (directas e indirectas separadas, factor, grupos, referencia) y cobertura en el mapa, verificado con tests y captura a 1440 px
- [ ] 5.4 Calendario semanal y mensual (próxima, estados, días libres, contador 2/2, actividades), verificado con tests `mockIPC`
- [ ] 5.5 Reprogramar con arrastrar y soltar y con teclado, confirmación por <2, verificado con tests
- [ ] 5.6 Registro de recuperación e intensidad de actividades, recomendaciones visibles en la sesión, verificado con tests
- [ ] 5.7 Ajustes de progresión (incrementos, bloque, descarga) y vista previa explicada, verificado con tests y capturas a 1440 y 900 px

## 6. Verificación

- [ ] 6.1 `openspec validate add-weekly-planning-and-calendar --strict`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, lint, typecheck y tests de frontend en verde; revisión con `spec-verifier`, `fitness-evidence-reviewer` y `tauri-security-reviewer` sin hallazgos bloqueantes
