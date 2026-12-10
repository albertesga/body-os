# Design

## Contexto

Datos ya disponibles: selección muscular (`muscle_selection`), ejercicios por músculo con
referencia (`exercise-selection`), plan y volumen planificado (`training-volume`), registro
inmutable de entrenamientos y e1RM (`workout-history`, `strength-estimation`), resultados de
evaluación inmutables con comparación (`assessment-results`, `assessment-comparison`).
Falta: objetivos numéricos y una vista que lo agregue sin inventar ni puntuar.

## Qué vive dónde

**Rust, `crates/domain/src/dashboard/`** (puro, con tests):
- `dimensions.rs`: carga y valida `data/dashboard/dimensions.json` (5 dimensiones fijas,
  subdimensiones, cada `metric_id` existe en el catálogo y aparece una sola vez). Métricas
  propias: dimensión por categoría (A, B, H → muscular; C → velocidad; D → cardio; E, F →
  movilidad y equilibrio; G → composición), subdimensión "Propias".
- `series.rs`: serie por métrica (assessment: resultados válidos, no corregidos, mismo
  origen y lado, como `assessment-comparison`; entrenamiento: e1RM del día por ejercicio).
  Tarjeta: actual, anterior, Δ absoluto, Δ % (regla de unidades), mejor por sentido de
  mejora (no aplica en sentido neutro), objetivo activo y puntos del periodo.
- `period.rs`: periodos `one-month|three-months|six-months|one-year|all` (1 mes, 3 meses, 6 meses, 1 año, todo) sobre fechas locales; periodo anterior de igual
  duración; último valor de cada periodo y diferencia.
- `card.rs` (clasificación): clasificación del cambio (mejorado, mantenido, empeorado, sin veredicto o
  neutro) con la regla elegida; reutiliza `assessment::compare::threshold/verdict`.
- `summary.rs`: agrupa tarjetas en mejorado / mantenido / empeorado / falta por medir /
  objetivos cerca. Nunca suma ni promedia entre métricas; el tipo no tiene campo de puntuación.
- `muscle.rs`: estado de actividad y tendencia por músculo, volumen realizado por semana.
- `targets.rs`: validación de objetivos (rango plausible por unidad de `assessment`,
  fecha futura opcional de hasta 5 años) y progreso. Un objetivo igual al valor de partida no se rechaza:
  si ya se cumple cuenta como alcanzado y, si no, queda en curso con 0 %.

**Rust, `crates/storage`**: migración 0006 y repositorio de objetivos; consultas de lectura
del dashboard sobre tablas existentes.

**Tauri, `src-tauri/src/dashboard.rs`**: comandos nuevos (un caso de uso cada uno):
- `get_dashboard(period, compare_previous)` → dimensiones con tarjetas, resumen, estado del mapa.
- `get_muscle_performance(muscle_id, period)` → detalle del panel.
- `save_metric_target(input)` → crea objetivo (archiva el activo del mismo destino).
- `archive_metric_target(target_id)`.
Permisos en `build.rs` y capability `main` (solo estos cuatro). Errores `AppError`.

**Frontend `src/features/dashboard/`**: `DashboardScreen`, `DimensionPanel`, `MetricCard`,
`MetricHistoryChart` (comparte trazo con `MetricChart`/`ProgressChart`), `SummaryPanel`,
`PeriodFilter`, `TargetForm`, capa `performance` en `BodyMap` y sección de rendimiento en
`MusclePanel`. Sin cálculo en la UI: solo formateo y unidades.

## Datos

Migración `0006_metric_targets.sql`, aditiva y reversible (solo crea tabla e índices):

```sql
CREATE TABLE metric_target (
  id          INTEGER PRIMARY KEY,
  target_kind TEXT NOT NULL CHECK (target_kind IN ('assessment', 'exercise-e1rm')),
  ref_id      TEXT NOT NULL CHECK (length(ref_id) BETWEEN 1 AND 64), -- metric_id o exercise_id
  side        TEXT NOT NULL DEFAULT 'none' CHECK (side IN ('none', 'left', 'right')),
  value_si    REAL NOT NULL,
  baseline_si REAL NULL,       -- último valor de la serie al fijarlo, si existía
  due_date    TEXT NULL CHECK (due_date IS NULL OR length(due_date) = 10), -- local, opcional, ≤5 años
  created_at  TEXT NOT NULL,   -- UTC
  archived_at TEXT NULL
) STRICT;
CREATE UNIQUE INDEX metric_target_one_active
  ON metric_target (target_kind, ref_id, side) WHERE archived_at IS NULL;
```

Los objetivos son datos del usuario editables (no históricos inmutables): editar = archivar
el activo y crear otro, para conservar el historial.

## Reglas clave

- **Sin score**: ningún tipo serializado tiene campos de puntuación, media o ranking
  entre métricas; test de contrato sobre los bindings.
- **Sin datos inventados**: el gráfico solo dibuja puntos guardados; sin interpolar huecos
  ni extrapolar; con 1 punto, punto sin línea; con 0, "sin datos en este periodo".
  Estimaciones con línea discontinua; corregidos excluidos.
- **Sin falsa precisión**: valores redondeados a la precisión de la unidad (e1RM al
  incremento), % sin decimales, tendencias con texto ("al alza, sin saber si supera la
  variabilidad") y nunca pendientes numéricas.
- **Mapa sin inferencias**: el relleno indica estado de datos, no cantidad; el volumen solo
  aparece como número en el panel. Leyenda: "Estado de tus datos, no tamaño ni activación".
- **Claridad con muchas métricas**: cada dimensión muestra primero las métricas con datos
  (tarjeta compacta con mini gráfico), y agrupa "falta por medir" plegado; una sola tarjeta
  expandida a la vez con el gráfico completo.

## Capabilities, permisos y CSP

Capability `main`: añade `allow-get-dashboard`, `allow-get-muscle-performance`,
`allow-save-metric-target`, `allow-archive-metric-target`. CSP, plugins, asset protocol y
red: **ninguno**.

## Riesgos

- Rendimiento con años de datos: consultas por métrica con índices existentes; el
  dashboard se calcula en una llamada. Aceptable para un usuario local.
- Interpretación del resumen: mitigado con textos y la regla elegida por Tito.
