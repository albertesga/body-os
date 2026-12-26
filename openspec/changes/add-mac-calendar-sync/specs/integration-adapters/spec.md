## MODIFIED Requirements

### Requirement: Sincronización desactivada
Toda sincronización automática SHALL estar desactivada en una instalación nueva. Solo el adapter "Calendario del Mac" SHALL poder
sincronizar, y solo después de que el usuario lo conecte. El resto MUST NOT tener sincronización.

#### Scenario: Estado por defecto
- **WHEN** se abre `list_integrations` en una instalación nueva
- **THEN** cada adapter muestra `sync: off` y no hay tareas en segundo plano

#### Scenario: Calendario conectado
- **WHEN** el usuario ha conectado el calendario del Mac
- **THEN** solo ese adapter muestra la sincronización activada
