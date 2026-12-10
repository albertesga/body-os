# Tasks

## 1. Dominio (crates/domain/src/recommend)

- [x] 1.1 Tipos (`Recommendation`, `RuleRef`, `Evidence`, `ActionOption`, `Confidence`), ajustes con rangos y validación, verificado con tests de "Umbrales configurables"
- [x] 1.2 Confianza (base por cantidad, rebajas por calidad, motivos), verificado con tests de "Nivel de confianza basado en los datos"
- [x] 1.3 Reglas `exercise-stagnation` y `volume-deficit` (con alternativas), verificado con tests de sus escenarios
- [x] 1.4 Reglas `recovery-decline` y `power-decline` reutilizando `change_of`/`better` y el veredicto de error, verificado con tests de sus escenarios
- [x] 1.5 Reglas `side-difference` y `goal-stalled` (escalón intermedio), verificado con tests de sus escenarios
- [x] 1.6 `evaluate` determinista, `evidence_key`, visibilidad por decisión y utilidad por regla, verificado con tests de "Cálculo determinista" y "Visibilidad tras decidir"
- [x] 1.7 Contrato `RecommendationAssistant` con `OfflineAssistant` y validación de claves citadas, verificado con tests de `assistant-interface`

## 2. Almacenamiento y comandos

- [x] 2.1 Migración `0009_recommendations.sql` (ajustes, objetivos de volumen, decisiones solo inserción) y repositorio, verificado con test de actualización desde la versión 8 y de UPDATE/DELETE rechazados
- [x] 2.2 Reunir entradas desde la base reutilizando las series del dashboard, sesiones, volumen y objetivos, verificado con tests de comandos con datos reales
- [x] 2.3 Cinco comandos con `AppError` (incluido `stale`), permisos en `build.rs`, capability `main` y bindings ts-rs, verificado con tests de comandos, test de contrato "nunca modifica el programa" y revisión de `tauri-security-reviewer`

## 3. Interfaz (src/features/recommendations)

- [x] 3.1 Pantalla con Activas (tarjetas transparentes, decisiones, pregunta de fatiga, enlaces) y estado vacío, verificado con tests `mockIPC`
- [x] 3.2 Historial y utilidad (restaurar) y Reglas (umbrales y objetivos por grupo), verificado con tests `mockIPC`
- [x] 3.3 Textos sin lenguaje diagnóstico y con derivación, verificado con test de textos; capturas a 1440 y 900 px

## 4. Verificación

- [ ] 4.1 `openspec validate add-recommendation-engine --strict`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, lint, typecheck y tests de frontend en verde; revisión con `spec-verifier`, `fitness-evidence-reviewer` y `tauri-security-reviewer` sin hallazgos bloqueantes
