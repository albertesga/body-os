# Proposal

## Why

Prompt 10 de Tito: preparar Body OS para datos de otros dispositivos y servicios. La
investigación (`research.md`) concluye que **no hay conexión directa posible desde el Mac**
con Apple Health (HealthKit no tiene almacén en macOS) y que las APIs de terceros exigen
red, credenciales y condiciones (Strava limita la caché a 7 días, Fitbit/Google exige
revisión "Restricted", Garmin separa uso personal y de negocio). La vía real, offline y sin
credenciales es **importar los archivos que esos servicios exportan**. Esta fase construye
ese sistema, con procedencia, sin sobrescribir nada y sin acoplar el dashboard.

## What Changes (fase 1 de 2)

- **Crate `crates/import`** (sin Tauri ni SQL): adapters de formato con una interfaz común y
  parsers por streaming para **CSV, JSON, GPX, TCX y FIT**, con límites de tamaño, XML sin
  entidades y sin red.
- **Flujo** seleccionar → analizar → previsualizar → mapear → duplicados → confirmar →
  resultado. El archivo lo elige un diálogo nativo abierto desde Rust; la WebView nunca ve
  rutas ni lee el archivo. Una pasada por streaming que calcula el hash y deja en memoria, acotado, solo lo que se guardaría; confirmar inserta exactamente eso.
- **Almacenamiento separado** (migración `0010_imports.sql`): lotes con procedencia (hash,
  adaptador, fechas), muestras importadas, actividades importadas y agregados diarios. Valor
  original y valor normalizado a SI guardados a la vez. Nunca se escribe en tablas de
  mediciones manuales, series ni evaluaciones. Duplicados exactos se omiten; conflictos se
  informan; nada se sobrescribe.
- **Consentimiento granular** por tipo de dato en cada importación y **borrado por lote** (con
  registro de que existió).
- **Comparación** de lo importado con las mediciones manuales (peso, FC en reposo, VO2max)
  en una pantalla "Datos importados"; ni el dashboard, ni informes, ni recomendaciones leen
  datos importados.
- **Registro de adapters** (descriptor: nombre, fuente, tipos de datos, estado, última
  importación, error, configuración, permisos, método). Fase 1 solo declara adapters de
  archivo; los de API figuran como "no disponible" y la sincronización está desactivada.
- Pantalla **Datos importados** (importar, lotes y procedencia, comparar).

## Fase 2 (change propio, `add-apple-health-import-and-adapters`, no incluido aquí)

Apple Health `export.xml` (ZIP, streaming, agregados diarios), sueño opcional, pantalla de
integraciones con estado y errores, y documento de alcance de la app iOS con HealthKit.

## Capabilities

### New Capabilities
- `data-import`: flujo de importación, límites, cancelación, sin red, sin sobrescribir.
- `import-formats`: CSV, JSON (`body-os-import/v1` y genérico), GPX, TCX, FIT.
- `imported-data`: almacenamiento separado, procedencia, duplicados, borrado de lotes.
- `integration-adapters`: descriptor y registro de adapters, desacoplados del dashboard.
- `import-privacy`: consentimiento granular, sincronización desactivada, credenciales, logs.
- `imported-vs-manual`: comparación explícita sin mezclar orígenes.

### Modified Capabilities
Ninguna: el dashboard, informes y recomendaciones no cambian.

## Fuera de alcance

- Apple Health `export.xml`, sueño y pantalla de integraciones (fase 2).
- App iOS/watchOS y cualquier integración por API, OAuth o Bluetooth (solo justificación
  en `research.md`).
- Guardar los puntos de ruta de GPX/TCX/FIT (solo resumen de la actividad).
- Convertir un dato importado en medición manual o en resultado de evaluación.
- Importar entrenos de fuerza (series y repeticiones) de otras apps.
- Plantillas de mapeo reutilizables entre importaciones.

## Suposiciones (registradas sin preguntar)

- Límites de producto (no científicos): archivo ≤ 2 GiB, CSV ≤ 256 MiB, JSON ≤ 32 MiB, FIT ≤
  16 MiB, GPX/TCX ≤ 256 MiB, ≤ 20 M de registros por archivo, XML con profundidad ≤ 64.
- Tipos densos (FC continua, pasos, distancia, energía, tiempo de ejercicio) se guardan como
  **agregados diarios por fuente**; los dispersos (FC en reposo, VO2max, HRV, peso,
  actividades) se guardan **una fila por registro**. Pendiente de confirmar por Tito.
- La HRV se guarda con su método (SDNN o RMSSD) y no se compara entre métodos.
- Una sola ventana, un solo usuario local, solo macOS.

## Seguridad, datos y permisos (explícito)

- **Datos de salud**: sí. Todo queda en SQLite local; sin red; sin telemetría.
- **Esquema SQLite**: migración aditiva `0010` (reversible borrando sus tablas y
  `user_version` a 9).
- **Tauri**: comandos nuevos con permisos `allow-*` en la capability `main`; sin plugin `fs`,
  `shell` ni `http`; diálogo solo desde Rust. CSP sin cambios.
- **Dependencias nuevas** (Rust puro, sin acceso nativo): `csv`, `quick-xml`, `fitparser`,
  `zip`, `sha2`.
