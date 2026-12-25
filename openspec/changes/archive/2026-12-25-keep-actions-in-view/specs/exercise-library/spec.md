## ADDED Requirements

### Requirement: Un ejercicio propio con lo mínimo
El alta de un ejercicio propio SHALL pedir el músculo principal con una sola pregunta y dejar plegada la participación del resto. Lo que ya tenga un
ejercicio con otros músculos MUST conservarse al editarlo sin desplegarlos.

#### Scenario: Solo el principal
- **WHEN** escribe el nombre, elige «Pectoral mayor» como músculo principal y guarda
- **THEN** el ejercicio queda en el pectoral, sin tocar ningún otro músculo

#### Scenario: Cambiar el principal
- **WHEN** edita un ejercicio con pectoral principal y tríceps secundario y elige otro principal
- **THEN** el nuevo sustituye al pectoral y el tríceps sigue como secundario

#### Scenario: Dos principales
- **WHEN** edita un ejercicio con cuádriceps y glúteo como principales
- **THEN** ve que el glúteo también lo es, y elegirlo no quita el cuádriceps
