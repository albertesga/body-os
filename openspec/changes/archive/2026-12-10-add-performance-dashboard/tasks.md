# Tasks

## 1. Dominio (crates/domain/src/dashboard)

- [x] 1.1 `data/dashboard/dimensions.json` y su carga validada (ids existentes y únicos, subdimensiones del prompt, propias por categoría), verificado con tests de "Cinco dimensiones"
  Evidencia: `crates/domain/src/dashboard/dimensions.rs` (tests `dimensions::tests`).
- [x] 1.2 Series y tarjeta por métrica (actual, anterior, Δ, Δ % con regla de unidades, mejor por sentido, redondeo), e1RM de entrenamiento separado, verificado con tests de "Tarjeta de métrica" y "Fuerza de entrenamiento separada"
  Evidencia: `card.rs` (`build_card`, `step_si`, `display_step_si`, `short_citation`), tests `card::tests`; series sin mezclar origen ni cronometraje en `src-tauri/src/dashboard.rs` (test `timing_methods_are_not_mixed_and_sides_get_cards`).
- [x] 1.3 Periodos (1m–todo, fechas locales) y comparación con el periodo anterior, verificado con tests de "Filtros de periodo" y "Comparar con el periodo anterior"
  Evidencia: `period.rs` (ids `one-month`…`all`), tests `period::tests` y `card::tests` de comparación; aviso de fiabilidad en la fila de comparación (test UI de la tarjeta de sprint).
- [x] 1.4 Clasificación del cambio y resumen de cinco listas sin campos de puntuación, verificado con tests de "Clasificación del cambio", "Resumen descriptivo" y "Sin puntuación global"
  Evidencia: `card.rs` (veredicto con el cambio redondeado), `summary.rs` (tests `lists_without_any_score`, `summary_type_has_no_score_field` con tarjetas reales).
- [x] 1.5 Estado de actividad, tendencia por ejercicio de referencia y volumen realizado por músculo, verificado con tests de `muscle-performance`
  Evidencia: `muscle.rs` (6 tests), `src-tauri/src/dashboard.rs` (`get_muscle_performance`, objetivos e1RM con su ejercicio e incremento).
- [x] 1.6 Validación y progreso de objetivos (rango, fecha, sentido, cerca, alcanzado, retroceso), verificado con tests de `performance-targets`
  Evidencia: `targets.rs` (fecha ≤5 años `MAX_DUE_DAYS`, test `validation`).

## 2. Almacenamiento y comandos

- [x] 2.1 Migración `0006_metric_targets.sql` y repositorio de objetivos (crear archivando el activo en una transacción), verificado con test de actualización desde la versión 5 con datos y de índice único
  Evidencia: `0006_metric_targets.sql`, `storage/src/dashboard.rs` (id con `u32::try_from`), test `upgrade_from_version_5_keeps_results_and_adds_targets`.
- [x] 2.2 Consultas de lectura del dashboard y del músculo sobre tablas existentes, verificado con tests de storage
  Evidencia: test `working_sets_of_closed_sessions_only`.
- [x] 2.3 Cuatro comandos con `AppError`, permisos en `build.rs`, capability `main` y bindings ts-rs, verificado con tests de comandos y revisión de `tauri-security-reviewer`
  Evidencia: 93 tests de src-tauri en arnés sin WebKitGTK; `tauri-security-reviewer` sin hallazgos altos ni medios (bajos corregidos: objetivos solo sobre métricas vigentes, fecha acotada, id sin truncar, errores de volumen propagados).

## 3. Interfaz (src/features/dashboard)

- [x] 3.1 Pantalla Dashboard como inicio, filtros de periodo y comparación, paneles plegables y tarjetas, verificado con tests `mockIPC`
  Evidencia: `DashboardScreen.test.tsx` (12 tests).
- [x] 3.2 Gráfico por métrica sin datos inventados (un punto, huecos, estimación discontinua, objetivo) siguiendo `dataviz`, verificado con tests
  Evidencia: `HistoryChart.tsx`, tests de un punto, estimación discontinua y línea de objetivo.
- [x] 3.3 Resumen con elementos explicables y enlace a la tarjeta, y formulario de objetivos, verificado con tests `mockIPC`
  Evidencia: `SummaryPanel.tsx` (también "falta por medir" enlaza a su tarjeta), `TargetForm.tsx`, tests de resumen y objetivos.
- [x] 3.4 Capa de rendimiento del mapa con leyenda y estados sin depender del color, y sección de métricas del panel de músculo, verificado con tests `mockIPC` y capturas a 1440 y 900 px
  Evidencia: capa con relleno + borde + trama, tests del mapa y del panel con e1RM, evaluación y objetivo; capturas en `evidence/`.

## 4. Verificación

- [x] 4.1 `openspec validate add-performance-dashboard --strict`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, lint, typecheck y tests de frontend en verde; revisión con `spec-verifier`, `fitness-evidence-reviewer` y `tauri-security-reviewer` sin hallazgos bloqueantes
  Evidencia: validate --strict válido; fmt, clippy -D warnings, 367 + 55 tests de Rust, 93 de src-tauri (arnés), 142 de vitest, tsc y eslint en verde. Revisores ejecutados; hallazgos corregidos (cronometraje, aviso en comparación, precisión del e1RM de test, textos de tendencia y de objetivo, enlaces del resumen).
