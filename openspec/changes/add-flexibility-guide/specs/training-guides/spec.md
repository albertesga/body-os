## ADDED Requirements

### Requirement: Guía de flexibilidad
Plan SHALL ofrecer una quinta guía, «Ganar flexibilidad», con tres rutinas: fuerza, estiramientos, y giro y espalda. Sus dosis
SHALL salir de una tabla propia de flexibilidad. La guía MUST decir que fuerza y estiramiento dan resultados parecidos, que
hay menos pruebas para la rotación y la espalda baja, y cuándo parar.

#### Scenario: Abrir la guía
- **WHEN** el usuario pulsa «Ganar flexibilidad» en Plan
- **THEN** ve las ideas con su fuente, los avisos y las tres rutinas, que puede añadir a las suyas

#### Scenario: Dosis de estiramiento
- **WHEN** se calcula la rutina de estiramientos
- **THEN** ningún músculo pasa de 4 minutos por sesión

#### Scenario: Jefferson curl no entra solo
- **WHEN** el usuario añade cualquiera de las tres rutinas
- **THEN** ninguna incluye el Jefferson curl
