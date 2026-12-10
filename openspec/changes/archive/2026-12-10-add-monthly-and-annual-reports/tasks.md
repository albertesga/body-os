# Tasks

## 1. Dominio (crates/domain/src/report)

- [x] 1.1 Estados honestos reutilizando la regla del dashboard (`change_of` público, `verdict`), verificado con tests de "Cinco estados honestos" — evidencia: `report::status` (6 tests) y `format::labels_say_reliability`; neutras con objetivo dicen «Hacia/Lejos de tu objetivo»
- [x] 1.2 Periodos de mes y año, referencias −1/−3/−12 meses y semanas recortadas, verificado con tests de "Comparaciones del informe mensual" y "Semana parcial" — evidencia: `report::period` y `report::adherence` (tests de meses, años, semanas recortadas)
- [x] 1.3 Secciones del informe mensual (entrenamientos, adherencia, dimensiones, objetivos, marcas, faltan) con registros de origen, verificado con tests de `progress-reports` — evidencia: `report::series`, `report::mod` y `src-tauri report::tests::monthly_report_from_history_compares_with_previous_month`, `sections_cover_training_muscles_goals_and_missing_metrics` y `timing_methods_are_not_mixed`
- [x] 1.4 Próximas prioridades con regla visible, verificado con tests de "Próximas prioridades explicables" — evidencia: `report::priorities` (reglas y umbrales de producto visibles)
- [x] 1.5 Informe anual (meses, mejores, objetivos, progresión, acumulado, tendencia ≥3 medidas) y comparación año a año, verificado con tests de "Informe anual" y "Comparación anual" — evidencia: `series::build_annual` (tendencia con ≥3 medidas) y `report::tests::annual_report_and_period_validation`
- [x] 1.6 Escritor CSV con neutralización de fórmulas, verificado con tests de "CSV sin inyección de fórmulas" — evidencia: `report::csv` (`formula_fields_are_neutralised_and_quoted`, BOM y CRLF)

## 2. Almacenamiento y comandos

- [x] 2.1 Migración `0008_reports.sql` con trigger de inmutabilidad y repositorio (insertar, listar, leer, borrar), verificado con test de actualización desde la versión 7 y de UPDATE rechazado — evidencia: `storage` `upgrade_from_version_7_keeps_goals_and_adds_reports` y test de UPDATE rechazado
- [x] 2.2 Extraer las series compartidas del dashboard y generar informes desde la base histórica, verificado con tests de comandos con datos reales y de "Informe estable tras corregir un dato" — evidencia: `dashboard.rs` con series compartidas (tests del dashboard en verde) y `stored_report_does_not_change_after_a_correction`
- [x] 2.3 Seis comandos con `AppError`, permisos en `build.rs`, capability `main` y bindings ts-rs, verificado con tests de comandos y revisión de `tauri-security-reviewer` — evidencia: `lib.rs`, `build.rs`, `capabilities/main.json`; `ExportOutcome.ts` y demás bindings generados
- [x] 2.4 Exportación con diálogo nativo desde Rust (un diálogo a la vez, escritura atómica, JSON idéntico a la instantánea), verificado con tests de escritura y de "Ida y vuelta" — evidencia: `write_atomic_replaces_and_cleans_up`, `export_path_never_overwrites_an_unconfirmed_file`, `one_export_at_a_time`, `stored_reports_are_capped`, `exports_json_csv_and_pdf_from_the_snapshot`

## 3. PDF (crates/report-pdf)

- [x] 3.1 Geometría del mapa en `data/anatomy/body-map-geometry.json` usada por la UI y por Rust, verificado con los tests del mapa existentes — evidencia: tests del mapa (23) en verde con la geometría en JSON
- [x] 3.2 `World` cerrado (sin red ni disco), plantilla typst, fuente OFL embebida, gráficos y mapa en SVG, verificado con tests que generan PDF de un mes con datos y de uno vacío y con revisión visual de las páginas renderizadas — evidencia: `report-pdf` (8 tests: mes con datos, mes vacío con texto por sección y sin gráficos, año, bytes deterministas, World que rechaza archivos) y páginas en `evidence/`

## 4. Interfaz (src/features/reports)

- [x] 4.1 Pantalla Informes: generar mensual/anual, lista, borrar con confirmación, exportar, verificado con tests `mockIPC` — evidencia: `ReportsScreen.test.tsx` (7 tests)
- [x] 4.2 Visor de secciones con gráficos, tablas, mapa, progreso de objetivos y comparaciones con estado en texto, verificado con tests `mockIPC` y capturas a 1440 y 900 px — evidencia: `ReportsScreen.test.tsx` y capturas `evidence/rep-*-1440.png` y `-900.png`

## 5. Verificación

- [x] 5.1 `openspec validate add-monthly-and-annual-reports --strict`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, lint, typecheck y tests de frontend en verde; revisión con `spec-verifier`, `fitness-evidence-reviewer` y `tauri-security-reviewer` sin hallazgos bloqueantes — evidencia: validate, fmt, clippy, 484+65+8 tests de crates, 123 del harness de src-tauri, tsc, eslint y 161 de vitest en verde; los 3 revisores sin bloqueos y sus hallazgos corregidos (extensión al exportar, límite de 500 informes, comandos async, CSV con espacios y signos de ancho completo, fuente simulada en la muestra, MDC95 derivado indicado, «inicio → final del año», tipo de marca, sesión de hoy no cuenta como fallada, spec alineada con el dashboard en cronometrajes y series de sesiones canceladas). El comando `export_report` no se compila aquí: falta probarlo en macOS
