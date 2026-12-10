# Tasks

## 1. Dominio (crates/domain/src/report)

- [ ] 1.1 Estados honestos reutilizando la regla del dashboard (`change_of` público, `verdict`), verificado con tests de "Cinco estados honestos"
- [ ] 1.2 Periodos de mes y año, referencias −1/−3/−12 meses y semanas recortadas, verificado con tests de "Comparaciones del informe mensual" y "Semana parcial"
- [ ] 1.3 Secciones del informe mensual (entrenamientos, adherencia, dimensiones, objetivos, marcas, faltan) con registros de origen, verificado con tests de `progress-reports`
- [ ] 1.4 Próximas prioridades con regla visible, verificado con tests de "Próximas prioridades explicables"
- [ ] 1.5 Informe anual (meses, mejores, objetivos, progresión, acumulado, tendencia ≥3 medidas) y comparación año a año, verificado con tests de "Informe anual" y "Comparación anual"
- [ ] 1.6 Escritor CSV con neutralización de fórmulas, verificado con tests de "CSV sin inyección de fórmulas"

## 2. Almacenamiento y comandos

- [ ] 2.1 Migración `0008_reports.sql` con trigger de inmutabilidad y repositorio (insertar, listar, leer, borrar), verificado con test de actualización desde la versión 7 y de UPDATE rechazado
- [ ] 2.2 Extraer las series compartidas del dashboard y generar informes desde la base histórica, verificado con tests de comandos con datos reales y de "Informe estable tras corregir un dato"
- [ ] 2.3 Seis comandos con `AppError`, permisos en `build.rs`, capability `main` y bindings ts-rs, verificado con tests de comandos y revisión de `tauri-security-reviewer`
- [ ] 2.4 Exportación con diálogo nativo desde Rust (un diálogo a la vez, escritura atómica, JSON idéntico a la instantánea), verificado con tests de escritura y de "Ida y vuelta"

## 3. PDF (crates/report-pdf)

- [ ] 3.1 Geometría del mapa en `data/anatomy/body-map-geometry.json` usada por la UI y por Rust, verificado con los tests del mapa existentes
- [ ] 3.2 `World` cerrado (sin red ni disco), plantilla typst, fuente OFL embebida, gráficos y mapa en SVG, verificado con tests que generan PDF de un mes con datos y de uno vacío y con revisión visual de las páginas renderizadas

## 4. Interfaz (src/features/reports)

- [ ] 4.1 Pantalla Informes: generar mensual/anual, lista, borrar con confirmación, exportar, verificado con tests `mockIPC`
- [ ] 4.2 Visor de secciones con gráficos, tablas, mapa, progreso de objetivos y comparaciones con estado en texto, verificado con tests `mockIPC` y capturas a 1440 y 900 px

## 5. Verificación

- [ ] 5.1 `openspec validate add-monthly-and-annual-reports --strict`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, lint, typecheck y tests de frontend en verde; revisión con `spec-verifier`, `fitness-evidence-reviewer` y `tauri-security-reviewer` sin hallazgos bloqueantes
