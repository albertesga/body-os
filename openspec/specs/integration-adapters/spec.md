# integration-adapters Specification

## Purpose

Listar las fuentes de datos con su estado real (qué funciona hoy y por qué las demás no), con sincronización desactivada y desacopladas del resto de la app.

## Requirements

### Requirement: Descriptor de adapter
Cada adapter SHALL exponer: nombre, fuente, tipos de datos, estado, última importación,
último error, configuración, permisos y método de importación (`file`, `api`, `companion-app`).

#### Scenario: Listar adapters
- **WHEN** se invoca `list_integrations`
- **THEN** devuelve el descriptor de cada adapter, con `last_import` calculado desde los lotes y `last_error` del último análisis fallido

### Requirement: Estados honestos
Un adapter SHALL estar `available` solo si funciona hoy. Los de API (Garmin, Polar, Withings,
Whoop, Oura, Strava, Google Health) y HealthKit directo SHALL figurar como `not_available` con
el motivo, sin código de conexión ficticio. La importación de la exportación de Apple Health
(`export.zip`/`export.xml`) SHALL figurar como `available` con método `file`.

#### Scenario: HealthKit en Mac
- **WHEN** se lista Apple Health
- **THEN** la conexión directa (HealthKit) figura `not_available` con el motivo de que no está accesible en macOS, y la importación del archivo exportado figura `available` con método `file`

### Requirement: Desacoplamiento
El dashboard, informes, recomendaciones y objetivos SHALL no depender de `crates/import` ni de
tablas `imported_*`. Solo la pantalla de datos importados y la comparación SHALL leerlos.

#### Scenario: Dependencias
- **WHEN** se inspeccionan los `Cargo.toml` y los `use` del dominio y del frontend de dashboard
- **THEN** ninguno referencia import ni `imported_` (test de arquitectura)

### Requirement: Sincronización desactivada
Toda sincronización automática SHALL estar desactivada y no existir en esta fase.

#### Scenario: Estado por defecto
- **WHEN** se abre `list_integrations` en una instalación nueva
- **THEN** cada adapter muestra `sync: off` y no hay tareas en segundo plano
