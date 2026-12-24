## MODIFIED Requirements

### Requirement: Detalle por fases
El detalle de un objetivo SHALL mostrar sus fases como un camino en el color de su zona: logradas
con fecha de logro, la actual desplegada con su plan, cuánto falta y una acción principal, y las
pendientes plegadas. La acción principal SHALL ser entrenar la fase si tiene ejercicios que se
puedan entrenar y, si no, registrar un intento o el resultado de su prueba; MUST haber una sola
destacada. Editar, volver a la pauta de la app y marcar o
desmarcar a mano SHALL estar en "Más opciones".

#### Scenario: Fase actual abierta
- **WHEN** el usuario abre un objetivo con la fase 3 como actual
- **THEN** la fase 3 aparece desplegada con su plan y las demás plegadas

#### Scenario: Una acción principal
- **WHEN** la fase actual tiene ejercicios de apoyo que se pueden entrenar
- **THEN** "Entrenar esta fase" es la acción destacada, "Registrar intento de esta fase" la segunda y "Editar plan" está en "Más opciones"

#### Scenario: Objetivo de rendimiento
- **WHEN** el usuario abre un objetivo de sprint cuya fase actual tiene ejercicios de apoyo
- **THEN** solo "Entrenar esta fase" está destacada y "Registrar resultado" sigue disponible; sin ejercicios de apoyo, la destacada es "Registrar resultado"
