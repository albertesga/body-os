## MODIFIED Requirements

### Requirement: Pestaña Fuentes
La pantalla de importación SHALL tener una pestaña **Fuentes** con una tarjeta por adapter que
muestre nombre, fuente, tipos de datos, método, estado y su motivo, permisos, configuración,
última importación, último error y sincronización. La tarjeta "Calendario del Mac"
SHALL llevar a Ajustes, Calendario, donde se conecta; en las demás la sincronización está siempre desactivada.

#### Scenario: Adapters disponibles y no disponibles
- **WHEN** se abre Fuentes
- **THEN** los formatos de archivo y Apple Health por archivo figuran disponibles; HealthKit directo y las APIs de terceros figuran no disponibles con su motivo y sin botón de conectar

#### Scenario: Sin sincronización
- **WHEN** se inspeccionan todas las tarjetas
- **THEN** ninguna pide credenciales ni ofrece conectar, y la del calendario del Mac abre Ajustes, Calendario
