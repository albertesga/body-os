# Design

## Contexto

Ya existen todas las fuentes: sesiones y series (`workout_*`), calendario (`calendar_entry`),
resultados de evaluación con correcciones (`assessment_*`), objetivos por métrica
(`metric_target`) y objetivos/retos (`goal*`). El dashboard ya define series sin mezclar
origen ni cronometraje, precisión mostrada, cambio absoluto y %, mejor marca y la regla de
cambio decidida por Tito. El informe no inventa otra lógica: la reutiliza sobre periodos de
calendario y guarda el resultado.

## Decisiones

### 1. Dominio puro en `crates/domain/src/report/`
- `status.rs`: `ReportStatus { insufficient-data, no-change, possibly-not-significant,
  improved, worsened, neutral-change }` + `reliability_known: bool`. Se calcula con
  `dashboard::card::{step_si, round_to, effective_direction, better}` y
  `assessment::compare::verdict`. Se extrae de `card.rs` una función `change_of` pública
  para no duplicar el redondeo del cambio y el %.
- `period.rs`: mes y año naturales, "mismo mes hace N meses" con `months_before`, semanas
  lunes–domingo recortadas al mes.
- `monthly.rs` / `annual.rs`: construyen las secciones a partir de entradas ya leídas
  (series, sesiones, calendario, objetivos). Sin SQL ni Tauri. Tests con datos sintéticos.
- `priorities.rs`: reglas de próximas prioridades, cada ítem con `rule_id` y datos.
- `csv.rs`: escritor RFC 4180 con neutralización de fórmulas (OWASP CSV Injection).

### 2. Tipos y contrato
`Report { format_version, kind, period, generated_at, utc_offset_min, data_until,
metric_version, weight_unit, sections…, sources: Vec<SourceRecord> }`. Todo en SI. Los
`SourceRecord` llevan `{ key, table, record_id, on, value_si }` y cada valor del informe
apunta a uno por `key`. Tipos TS con `ts-rs`. Ningún campo de score (test que lo comprueba,
como en el dashboard).

### 3. Almacenamiento (migración 0008)
```sql
CREATE TABLE report (
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('monthly','annual')),
  period TEXT NOT NULL,             -- 'AAAA-MM' o 'AAAA'
  generated_at TEXT NOT NULL,       -- UTC ISO 8601
  format_version INTEGER NOT NULL,
  metric_version INTEGER NOT NULL,
  snapshot_json TEXT NOT NULL
);
CREATE TRIGGER report_immutable BEFORE UPDATE ON report
BEGIN SELECT RAISE(ABORT, 'report is immutable'); END;
```
Solo INSERT, SELECT y DELETE. El trigger garantiza la inmutabilidad también ante errores
de código. Tamaño máximo de instantánea: 8 MiB (error tipado si se supera).

### 4. Generación desde la base histórica
`src-tauri/src/report.rs` reúne los datos con los repositorios existentes y llama al
dominio. Se extrae de `get_dashboard` el bloque que arma las series de evaluación y de
entrenamiento (`assessment_series`, `training_series`) a funciones compartidas, de forma que
dashboard e informe usen exactamente las mismas series. Las fechas locales usan el
`utc_offset_min` que manda la UI (validado como en el dashboard).

### 5. Comandos (6)
| Comando | Entrada | Salida |
|---|---|---|
| `generate_monthly_report` | `month`, `today`, `utc_offset_min` | `ReportMeta` |
| `generate_annual_report` | `year`, `today`, `utc_offset_min` | `ReportMeta` |
| `list_reports` | — | `Vec<ReportMeta>` |
| `get_report` | `report_id` | `Report` |
| `delete_report` | `report_id` | `()` |
| `export_report` | `report_id`, `format: pdf|csv|json` | `ExportOutcome { saved: Option<file_name> }` |

Validación en Rust: mes `AAAA-MM` entre 2000-01 y el mes de `today`; año entre 2000 y el
de `today`; formato por vocabulario cerrado. Permisos `allow-*` en `build.rs` y en la
capability `main`; ningún permiso de diálogo ni fs para la WebView.

### 6. Exportación
- Diálogo: `tauri-plugin-dialog` (ya en el proyecto) `blocking_save_file()` en un comando
  `async`, como en objetivos; un `AtomicBool` evita dos diálogos a la vez. Filtro por
  extensión y nombre sugerido. El comando devuelve solo el nombre del archivo.
- Escritura: a un temporal en la misma carpeta y `rename` (no deja archivos a medias).
- JSON: `snapshot_json` tal cual.
- CSV: tabla larga desde la instantánea, en el dominio (`csv.rs`).
- PDF: `typst` 0.15.1 + `typst-pdf` 0.15.1 como biblioteca. Plantilla `.typ` versionada en
  `crates/report-pdf/templates/` incluida con `include_str!`; los datos entran como un JSON
  virtual (el `World` solo sirve la plantilla, ese JSON, los SVG generados y la fuente;
  cualquier otro archivo o paquete devuelve error: sin red ni disco). Gráficos y mapa
  anatómico como SVG generados en Rust. Fuente sans OFL embebida (Inter o similar, con su
  licencia en el repo). Crate propio `crates/report-pdf` para aislar la dependencia pesada
  y poder testearlo sin Tauri.
  - Por qué no imprimir la WebView: el PDF dependería de WebKit y de un diálogo de
    impresión, no sería reproducible ni testeable en CI y no garantiza el mismo resultado.
  - Coste medido: `typst` añade ~300 crates y ~4 min a una compilación release limpia en el
    contenedor (4 núcleos). No accede a red ni a disco en nuestro `World`.
- Geometría del mapa: se mueve de `src/features/body-map/geometry/*.ts` a
  `data/anatomy/body-map-geometry.json`; la UI la importa (sin cambio visual, tests
  existentes) y Rust la lee con `include_str!`.

### 7. UI (`src/features/reports/`)
Pantalla Informes en la navegación: selector de mes/año, lista, visor por secciones con
`HistoryChart` (reutilizado), tablas, mapa anatómico (`BodyMap` con la capa del informe),
barras de progreso de objetivos y tablas de comparación con estado en texto + icono. Botones
Exportar PDF/CSV/JSON y Borrar. Tests con `mockIPC`. Capturas a 1440 y 900 px con datos
simulados en `evidence/`.

## Riesgos
- Tamaño del binario y tiempo de compilación por `typst` (aceptado; aislado en un crate).
- Informe anual con muchas series: el PDF limita un gráfico por métrica con datos, sin
  páginas vacías.
- La geometría compartida cambia imports del mapa: cubierto por los tests actuales del mapa.
