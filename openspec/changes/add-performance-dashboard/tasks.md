# Tasks

## 1. Dominio (crates/domain/src/dashboard)

- [ ] 1.1 `data/dashboard/dimensions.json` y su carga validada (ids existentes y únicos, subdimensiones del prompt, propias por categoría), verificado con tests de "Cinco dimensiones"
- [ ] 1.2 Series y tarjeta por métrica (actual, anterior, Δ, Δ % con regla de unidades, mejor por sentido, redondeo), e1RM de entrenamiento separado, verificado con tests de "Tarjeta de métrica" y "Fuerza de entrenamiento separada"
- [ ] 1.3 Periodos (1m–todo, fechas locales) y comparación con el periodo anterior, verificado con tests de "Filtros de periodo" y "Comparar con el periodo anterior"
- [ ] 1.4 Clasificación del cambio y resumen de cinco listas sin campos de puntuación, verificado con tests de "Clasificación del cambio", "Resumen descriptivo" y "Sin puntuación global"
- [ ] 1.5 Estado de actividad, tendencia por ejercicio de referencia y volumen realizado por músculo, verificado con tests de `muscle-performance`
- [ ] 1.6 Validación y progreso de objetivos (rango, fecha, sentido, cerca, alcanzado, retroceso), verificado con tests de `performance-targets`

## 2. Almacenamiento y comandos

- [ ] 2.1 Migración `0006_metric_targets.sql` y repositorio de objetivos (crear archivando el activo en una transacción), verificado con test de actualización desde la versión 5 con datos y de índice único
- [ ] 2.2 Consultas de lectura del dashboard y del músculo sobre tablas existentes, verificado con tests de storage
- [ ] 2.3 Cuatro comandos con `AppError`, permisos en `build.rs`, capability `main` y bindings ts-rs, verificado con tests de comandos y revisión de `tauri-security-reviewer`

## 3. Interfaz (src/features/dashboard)

- [ ] 3.1 Pantalla Dashboard como inicio, filtros de periodo y comparación, paneles plegables y tarjetas, verificado con tests `mockIPC`
- [ ] 3.2 Gráfico por métrica sin datos inventados (un punto, huecos, estimación discontinua, objetivo) siguiendo `dataviz`, verificado con tests
- [ ] 3.3 Resumen con elementos explicables y enlace a la tarjeta, y formulario de objetivos, verificado con tests `mockIPC`
- [ ] 3.4 Capa de rendimiento del mapa con leyenda y estados sin depender del color, y sección de métricas del panel de músculo, verificado con tests `mockIPC` y capturas a 1440 y 900 px

## 4. Verificación

- [ ] 4.1 `openspec validate add-performance-dashboard --strict`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, lint, typecheck y tests de frontend en verde; revisión con `spec-verifier`, `fitness-evidence-reviewer` y `tauri-security-reviewer` sin hallazgos bloqueantes
