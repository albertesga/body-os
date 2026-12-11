## ADDED Requirements

### Requirement: Iniciar una sesión desde una fase de objetivo
El usuario SHALL poder iniciar una sesión libre desde una fase de un objetivo: la sesión
MUST tener los ejercicios de apoyo de la fase añadidos en orden, con su pauta copiada como
prescripción, y respetar la regla de una sola sesión en curso.

#### Scenario: Entrenar una fase
- **WHEN** el usuario pulsa "Entrenar esta fase" en una fase con apoyos remo invertido y colgado activo
- **THEN** se crea una sesión libre de hoy con esos dos ejercicios en ese orden y su pauta como objetivo

#### Scenario: Fase sin apoyos
- **WHEN** la fase no tiene ejercicios de apoyo de la biblioteca
- **THEN** el botón no aparece y el comando, si se llama, devuelve un error de validación
