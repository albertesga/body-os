# Tasks

## 1. Evidencia

- [x] 1.1 Confirmar la fórmula MDC95 y el uso de TE/CV (hecho con Mokkink 2023 y Hopkins 2000, ambas V; Weir 2005 no se pudo leer y queda C, ver design.md); añadir las fuentes nuevas a `fitness-assessments/references.md` con V/C; verificar con `node scripts/check-env.mjs`
- [x] 1.2 Buscar y verificar fuentes por métrica (protocolo y fiabilidad) y confirmar volumen y páginas; lo no verificado queda vacío con nota; verificar con revisión de `fitness-evidence-reviewer`

## 2. Dominio (crates/domain)

- [x] 2.1 Tipos y carga de `metrics.json` y `sources.json` con validación (ids, fuentes, fiabilidad, clases, `exercise_id`), verificado con tests de "Catálogo", "Calidad de la medición" y "Fuentes"
- [x] 2.2 Catálogo A–D (fuerza, potencia, velocidad, cardio) (nombre es/en, textos es), verificado con test de presencia de las pruebas del prompt
- [x] 2.3 Catálogo E–H (movilidad, equilibrio, composición, calistenia) (nombre es/en, textos es), verificado con el mismo test
- [x] 2.4 Validación de resultados por unidad, puntuación de intentos (mejor, media, inválidos), lados y e1RM, verificado con los escenarios de `assessment-results`
- [x] 2.5 Referencias de comparación (último, mejor por sentido, 3/6/12 meses, mismo origen y lado), comparación de meses y veredicto de error de medición, verificado con los escenarios de `assessment-comparison`
- [x] 2.6 Reglas de la comprobación previa y bloqueo de pruebas máximas, verificado con los escenarios de `assessment-safety`

## 3. Almacenamiento (crates/storage)

- [x] 3.1 Migración con CHECKs, índices y triggers de inmutabilidad, verificada con tests de actualización desde la versión anterior con datos y de UPDATE/DELETE rechazados
- [x] 3.2 Repositorio: métricas propias con versiones, registrar, corregir, historial y consultas de comparación, verificado con tests de persistencia

## 4. Comandos Tauri

- [x] 4.1 Nueve comandos con `AppError`, permisos en `build.rs`, capability `main` y bindings ts-rs, verificado con tests de comandos y revisión de `tauri-security-reviewer`

## 5. Interfaz

- [x] 5.1 Biblioteca y ficha (filtros por categoría y clase, "sin dato verificado", estado de fuentes), verificado con tests `mockIPC`
- [x] 5.2 Métricas propias (crear, editar con versión, archivar), verificado con tests `mockIPC`
- [x] 5.3 Formulario de registro por tipo (intentos, lados, fuerza, dead hang, sprint, condiciones, origen) y corrección, verificado con tests `mockIPC`
- [x] 5.4 Comprobación previa y pautas de parada antes de pruebas máximas, verificado con tests `mockIPC`
- [x] 5.5 Historial, gráfico y comparación (referencias, meses, aviso de error), siguiendo `dataviz`, verificado con tests y capturas a 1440 y 900 px

## 6. Verificación

- [x] 6.1 `openspec validate add-assessment-library-and-results --strict`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, lint, typecheck y tests de frontend en verde; revisión con `spec-verifier`, `fitness-evidence-reviewer` y `tauri-security-reviewer` sin hallazgos bloqueantes
