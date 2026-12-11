# integrations-screen Specification

## Purpose

Mostrar en la pestaña Fuentes el estado real de cada integración, con guía de exportación y sin credenciales ni sincronización.

## Requirements

### Requirement: Pestaña Fuentes
La pantalla de importación SHALL tener una pestaña **Fuentes** con una tarjeta por adapter que
muestre nombre, fuente, tipos de datos, método, estado y su motivo, permisos, configuración,
última importación, último error y sincronización (siempre desactivada).

#### Scenario: Adapters disponibles y no disponibles
- **WHEN** se abre Fuentes
- **THEN** los formatos de archivo y Apple Health por archivo figuran disponibles; HealthKit directo y las APIs de terceros figuran no disponibles con su motivo y sin botón de conectar

#### Scenario: Sin sincronización
- **WHEN** se inspeccionan todas las tarjetas
- **THEN** ninguna ofrece un interruptor de sincronización ni pide credenciales

### Requirement: Guía de exportación de Apple Health
La tarjeta de Apple Health SHALL explicar cómo exportar desde el iPhone y avisar de que el
archivo puede pesar cientos de MB y tardar en analizarse, y SHALL ofrecer ir a Importar.

#### Scenario: Ir a importar
- **WHEN** el usuario pulsa «Importar archivo» en una tarjeta disponible
- **THEN** se abre la pestaña Importar
