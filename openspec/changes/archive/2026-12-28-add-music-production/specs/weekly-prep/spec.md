## ADDED Requirements

### Requirement: Talleres en la preparación
Con Producción musical elegida, el paso Estudio SHALL dejar añadir sus sesiones de una hora a uno o varios días de una vez, a una hora. MUST NOT
sugerirse entonces la isla "Música" en Lo tuyo, y las islas "Música" que ya existan MUST NOT cambiar.

#### Scenario: Tres sesiones
- **WHEN** elige lunes, miércoles y viernes a las 20:00 y añade
- **THEN** la semana tiene tres sesiones de Producción musical de 60 minutos a esa hora

#### Scenario: Sin el dominio
- **WHEN** no estudia Producción musical
- **THEN** el paso Estudio no cambia y Lo tuyo sigue sugiriendo "Música"
