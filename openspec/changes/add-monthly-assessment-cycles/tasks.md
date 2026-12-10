# Tasks

## 1. Dominio

- [ ] 1.1 Frecuencia (mensual, trimestral con mes de inicio) y meses que tocan, verificado con tests de "Plan de evaluación"
- [ ] 1.2 Reparto en días 1–7 con límites por día, orden potencia/velocidad antes de fuerza y generación tardía, verificado con los escenarios de "Reparto" y "Generación"
- [ ] 1.3 Transiciones de estado (programada, hecha, omitida) y reprogramación dentro del mes, verificado con los escenarios de "Estados"

## 2. Almacenamiento y comandos

- [ ] 2.1 Migración con CHECKs, ciclo único por mes y triggers de estado, verificada con tests de actualización con datos
- [ ] 2.2 Repositorio y comandos con permisos, capability `main` y bindings ts-rs, verificado con tests de comandos e idempotencia

## 3. Interfaz

- [ ] 3.1 Selección de métricas del plan y frecuencia, verificado con tests `mockIPC`
- [ ] 3.2 Calendario de assessment (semana y mes) con acciones y aviso informativo, verificado con tests `mockIPC` y capturas
- [ ] 3.3 Comparación de ciclos con omitidas, verificado con tests `mockIPC`

## 4. Verificación

- [ ] 4.1 `openspec validate add-monthly-assessment-cycles --strict`, checks de Rust y frontend en verde; revisión con `spec-verifier` y `tauri-security-reviewer`
