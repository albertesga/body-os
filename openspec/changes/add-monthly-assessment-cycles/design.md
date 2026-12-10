# Design (borrador, se completa tras implementar la fase 1)

- Dominio: `assessment::planning` puro: `months_due(frequency, start_month, month)`,
  `distribute(items, window_start, rules) -> Vec<(item, date)>` determinista (orden estable
  por categoría e id), con tests de los escenarios.
- Generación perezosa: comando `ensure_current_assessment_cycle` al arrancar la vista; la
  fecha local la envía la UI y Rust la valida (sin procesos en segundo plano ni plugins).
- Tablas nuevas (migración aditiva, siguiente número libre):
  `assessment_plan_item(metric_id, metric_origin, frequency CHECK IN ('monthly','quarterly'),
  start_month, active, created_at)`, `assessment_cycle(id, month TEXT UNIQUE, generated_at,
  late_generation INT)`, `assessment_cycle_item(id, cycle_id, metric_id, metric_origin,
  scheduled_on, status CHECK IN ('scheduled','done','skipped'), skip_reason, result_id
  REFERENCES assessment_result, origin CHECK IN ('plan','added'))`.
  Trigger: `done` no vuelve atrás; `result_id` no cambia una vez puesto.
- Comandos: `get/set_assessment_plan`, `ensure_current_assessment_cycle`,
  `list_assessment_cycle`, `schedule_cycle_item`, `skip_cycle_item`, `add_cycle_item`,
  `complete_cycle_item`, `set_assessment_distribution_settings`. Capability `main`; CSP y
  plugins: ninguno.
- UI: `src/features/assessment/calendar/` reutilizando componentes de vista semana/mes del
  calendario de entrenamiento sin compartir datos.
