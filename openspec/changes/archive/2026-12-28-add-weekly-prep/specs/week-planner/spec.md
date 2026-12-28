## ADDED Requirements

### Requirement: Entrar a preparar la semana
La Semana SHALL tener un botón para preparar la semana por pasos. MUST abrir la semana que se mira si es futura, la siguiente si hoy es
domingo y la actual en los demás casos.

#### Scenario: Desde una semana futura
- **WHEN** mira la semana siguiente y pulsa «Preparar la semana»
- **THEN** la preparación se abre en esa semana

#### Scenario: Desde una semana pasada
- **WHEN** es miércoles, mira una semana pasada y pulsa «Preparar la semana»
- **THEN** la preparación se abre en la semana actual
