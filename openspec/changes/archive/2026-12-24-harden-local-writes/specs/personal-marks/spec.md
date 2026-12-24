## ADDED Requirements

### Requirement: Corregir no cambia de ejercicio
Corregir una marca SHALL cambiar solo sus valores y su fecha. Una corrección que nombre otro ejercicio MUST
rechazarse sin cambiar nada.

#### Scenario: Ejercicio distinto
- **WHEN** llega una corrección de una marca de press de banca que dice sentadilla
- **THEN** se rechaza y la marca sigue siendo de press de banca con sus valores
