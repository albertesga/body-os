## ADDED Requirements

### Requirement: Partidos con resultado en el plan
Un pádel con resultado MUST NOT poder reabrirse ni omitirse desde Plan o la Semana sin quitar antes el resultado. SHALL poder cambiarse de día o
borrarse desde su formulario de partido sin reabrirlo. Cambiar la semana tipo MUST conservar los pádel con datos de partido, y
quitar uno desde Plan MUST pedir confirmación.

#### Scenario: Reabrir con resultado
- **WHEN** intenta reabrir en Plan un partido con resultado
- **THEN** se rechaza, se explica cómo quitar el resultado y este se conserva

#### Scenario: Quitar un partido desde Plan
- **WHEN** pulsa la × de un partido guardado en Plan
- **THEN** se avisa de que también se borran sus datos y solo se quita si lo confirma

#### Scenario: Cambiar los días fijos
- **WHEN** un martes tiene un partido con rivales y quita el pádel de los martes en la semana tipo
- **THEN** ese partido sigue en su martes con sus datos
