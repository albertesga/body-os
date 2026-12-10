# Design

## Capas de datos (decisión de producto 5: el histórico es el activo)

```
manual      assessment_measurement, workout_*      (existentes, inmutables, sin cambios)
importado   import_batch / imported_*              (nuevo, copia fiel con procedencia)
calculado   comparaciones y medias, en Rust, bajo demanda, con metric_version; no se guarda
```
Una importación **nunca** toca las tablas manuales. La comparación une capas en lectura y
rotula cada valor con su origen. Dashboard, informes y recomendaciones no consultan
`imported_*` (adapters desacoplados).

## Crate `crates/import`

Sin Tauri ni SQL. Dependencias: `csv`, `quick-xml`, `fitparser`, `zip` (fase 2), `sha2`.
```rust
pub trait FormatAdapter {            // un adapter por formato
    fn descriptor(&self) -> AdapterDescriptor;
    fn sniff(&self, head: &[u8], file_name: &str) -> Confidence;
    fn read(&self, src: &mut dyn Read, opts: &ReadOptions, sink: &mut dyn RecordSink)
        -> Result<ReadSummary, ImportError>;   // streaming, llama al sink por registro
}
pub enum Record { Sample(SampleIn), Activity(ActivityIn) }
```
Todos aplican límites (`Limits`): bytes leídos, registros, profundidad XML, longitud de
texto, cancelación (`AtomicBool`). Los registros inválidos no abortan: se cuentan por motivo
(`Rejected { reason, count, first_examples }`).

### Formatos
- **CSV**: delimitador detectado (`,` `;` tab), cabecera, separador decimal elegido, BOM UTF-8,
  UTF-8 estricto (si no, error claro). Mapeo columna → campo de destino con unidad de origen.
- **JSON**: esquema `body-os-import/v1` (`{schema, source:{name}, samples:[], activities:[]}`,
  pensado también como salida de una futura app iOS) o genérico: array de objetos, mapeado
  como CSV. Límite 64 MiB porque se lee como árbol.
- **GPX / TCX**: `quick-xml` por eventos. DOCTYPE y entidades definidas por el archivo se
  **ignoran** (solo las 5 predefinidas); nunca se resuelve nada externo. Se extrae resumen:
  deporte, inicio, duración, distancia, FC media y máxima, desnivel. Sin puntos de ruta.
- **FIT**: `fitparser` 0.12.0 sobre archivo ≤ 64 MiB; mensajes `session`/`lap`/`record` →
  resumen. CRC y cabecera verificados; archivos encadenados se leen uno a uno.
  Una pasada de `fitparser` valida el CRC antes de aceptar (error de CRC = rechazo).

### Tipos importables (`kind`) y unidades internas
| kind | unidad SI | granularidad |
|---|---|---|
| `resting_heart_rate` | bpm | registro |
| `vo2max_estimate` | ml/kg/min | registro |
| `hrv` (+ `hrv_method` sdnn/rmssd) | ms | registro |
| `body_mass` | kg | registro |
| `heart_rate` | bpm (min/media/máx por día) | agregado diario |
| `steps`, `distance_walk_run_m`, `active_energy_kj`, `exercise_time_s` | pasos, m, kJ, s | agregado diario |
| actividad (`imported_activity`) | s, m, kJ, bpm, m | registro |

Energía en kJ internos (SI); la UI muestra kcal. Conversión con whitelist en Rust
(lb→kg, mi→m, km→m, kcal→kJ, min→s…); unidad desconocida = rechazo del campo.

## Flujo y estado (sin guardar el archivo)

1. `pick_import_file` (async): diálogo nativo en Rust → abre → **hash SHA-256 y análisis en
   una pasada** (formato, adaptador, columnas, conteos por kind, rango de fechas, 20 filas
   de vista previa, avisos). Guarda en memoria solo `StagedImport { token, path, sha256,
   size, mapping, analysis }` (uno a la vez; caduca a los 30 min o al cerrar).
2. `set_import_mapping(token, mapping)`: solo CSV/JSON genérico; reanaliza.
3. `check_import_duplicates(token)`: segunda pasada; consulta `dedup_key` por lotes de 1 000
   contra la base. Devuelve nuevos, duplicados exactos, **conflictos** (misma clave natural,
   valor distinto) y **posibles duplicados de actividad** (inicio ±120 s y duración ±5 %
   frente a otra fuente). Máx. 200 ejemplos.
4. `confirm_import(token, consent, decisions)`: recalcula el hash; si cambió, aborta. Tercera
   lectura en streaming con **una transacción** `BEGIN IMMEDIATE`; inserta lote + filas.
   Cancelar o fallar = rollback, nada queda a medias.
5. `cancel_import(token)` y `cancel` cooperativo durante lecturas.

La WebView solo envía token, mapeo y decisiones; **nunca rutas**. El nombre de archivo
guardado es solo el *basename*.

## Duplicados y no sobrescritura
- `dedup_key = sha256(kind | start_utc | end_utc | value_normalizado | source_name)` para
  registros; para agregados `(kind, day, source_name)`; actividades
  `(sport, start_utc al segundo, duration_s redondeada, source_name)`.
- `UNIQUE(dedup_key)` en tablas `imported_*`; insertar con `INSERT … ON CONFLICT DO NOTHING`
  nunca `REPLACE`/`UPDATE`. Conflicto de valor distinto = se conserva el original y se informa.
- Posible duplicado entre fuentes: omitido por defecto; el usuario puede incluirlo.
- Pasos de iPhone y Apple Watch no se suman: cada fuente es una serie.

## Borrado
`delete_import_batch(batch_id)`: transacción que borra las filas `imported_*` del lote y
marca `import_batch.deleted_at` con contadores (queda constancia, sin datos). Los triggers
prohíben `UPDATE` en `imported_*` y permiten `DELETE` solo si el lote tiene `deleting=1`
(flag puesta en la misma transacción), de modo que ninguna otra ruta borre.

## Comparación
`get_imported_comparison(metric)` para `body-mass`, `resting-heart-rate`, `vo2max-wearable`:
empareja cada valor manual (`assessment_measurement`, `value_kind` según cada fila) con el
importado más cercano **del mismo día local** (o ±3 días, indicado) y devuelve pares
`{manual, imported, diff, days_apart}`. No hay media ni "valor combinado". Estimaciones de
wearable se rotulan "estimación de dispositivo". VO2max importado nunca se compara con
`vo2max-lab`.

## Comandos IPC (nuevos)
`pick_import_file`, `set_import_mapping`, `check_import_duplicates`, `confirm_import`,
`cancel_import`, `list_import_batches`, `delete_import_batch`, `get_imported_series`,
`get_imported_comparison`, `list_integrations`. Todos con `AppError` tipado; validación
repetida en Rust (token, enums, rangos, tamaños).

## Capabilities, CSP y migraciones
- Capability `main`: +10 permisos `allow-*` propios. Sin plugins nuevos de Tauri ni scopes
  de archivos. CSP sin cambios.
- Migración `0010_imports.sql` aditiva y reversible (ver proposal).

## Frontend (`src/features/imports`)
Pantalla **Datos importados** con tres pestañas: Importar (asistente de 7 pasos con
consentimiento por tipo), Lotes y procedencia (detalle y borrado con confirmación), Comparar.
Textos: "dato importado, no medido por ti en Body OS", "estimación de dispositivo", sin
diagnósticos.

## Riesgos
- Formato de Apple Health no documentado (fase 2; se contrastará con su exportación real).
- `fitparser` no cubre todos los campos de fabricantes; se leen solo los estándar.
- Procesar 2 GiB en tres pasadas tarda; se informa con progreso y se puede cancelar.
