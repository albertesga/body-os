## Why
La fase 1 importa CSV, JSON, GPX, TCX y FIT. Falta lo que más datos tiene: la exportación de
Apple Health (`export.zip`), única vía sin app iOS porque HealthKit no existe en macOS. Además
la pantalla de fuentes es solo una lista plegable y no hay documento de alcance de la app iOS
complementaria (que no se construye).

## What Changes
- **Adapter `apple_health_export`** (`crates/import`): lee `export.zip` o `export.xml`
  directamente, por streaming, sin extraer nada a disco, y emite los tipos de la tabla de
  `research.md`. Reutiliza el flujo, los duplicados, el consentimiento y el borrado por lote.
  Datos densos (FC, pasos, distancia, energía, ejercicio) como agregados diarios por fuente.
- **Sueño opcional**: tipo `sleep` con consentimiento propio; una fila por noche y fuente con
  minutos en cama, dormido y por etapa (migración `0011_imported_sleep.sql`, tabla
  `imported_sleep`, mismas reglas de inserción única y borrado por lote).
- **Pantalla Fuentes** (cuarta pestaña): una tarjeta por adapter con estado, motivo, tipos de
  datos, método, permisos, configuración, última importación y último error; guía paso a paso
  para exportar desde Apple Health; acceso directo a importar. Sin sincronización.
- **Alcance de la app iOS** (`ios-companion-scope.md`, solo documento): qué leería, permisos,
  formato de salida (`body-os-import/v1` ya soportado), privacidad y riesgos. **No se construye.**
- Sin cambios en dashboard, informes ni recomendaciones.

## Capabilities
- **New**: `apple-health-import`, `sleep-import`, `integrations-screen`.
- **Modified**: `imported-data` (tabla de sueño), `import-privacy` (consentimiento de sueño),
  `integration-adapters` (Apple Health por archivo pasa a disponible).

## Impact
- Nueva dependencia `zip` 9.9.0 (solo `deflate`). Sin red.
- Migración **aditiva** `0011` (una tabla, triggers como en 0010). Sin cambios en tablas manuales.
- Comandos: ninguno nuevo; `pick_import_file` ya acepta el archivo (filtro del diálogo + `zip`).
  `list_integrations` ya existe; se amplía su descriptor con la guía.
- Límites de producto (no científicos): `export.zip` ≤ 2 GiB (límite global), `export.xml`
  descomprimido ≤ 4 GiB, registros relevantes ≤ 100 M, filas a guardar ≤ 500 000 (igual que
  la fase 1), nodo XML ≤ 1 MiB, profundidad ≤ 64.
