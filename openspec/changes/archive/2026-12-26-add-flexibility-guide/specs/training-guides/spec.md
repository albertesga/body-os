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

#### Scenario: Rutina añadida
- **WHEN** el usuario abre en Mis rutinas la dosis de un estiramiento añadido desde la guía
- **THEN** ve la fuente de la tabla de flexibilidad, no la de la dosis general
- **AND** la duración es la misma que decía la guía

#### Scenario: Jefferson curl no entra solo
- **WHEN** el usuario añade cualquiera de las tres rutinas
- **THEN** ninguna incluye el Jefferson curl

## MODIFIED Requirements

### Requirement: Guías en Plan
Plan SHALL mostrar "Recomendaciones para mejorar" con cinco guías: pádel, músculo, fuerza, longevidad y
flexibilidad. Cada una SHALL tener un dibujo, su nombre y una frase, y abrirse con un toque.

#### Scenario: Abrir la guía de pádel
- **WHEN** el usuario pulsa "Mejorar en el pádel" en Plan
- **THEN** ve lo que más cuenta y las rutinas de pádel, con los ejercicios dibujados

### Requirement: Dosis con las reglas de la app
Series, repeticiones, margen y descanso SHALL salir de las reglas del resto de rutinas, con el objetivo de la guía, que
solo MAY bajar las series y el descanso. La guía de flexibilidad SHALL usar su propia tabla. Con menos de 18 años, la guía
de fuerza MUST usar los valores generales, sin cargas altas, y decirlo. Un básico sin peso que añadirle con el material del
perfil MUST usarlos también, y la guía SHALL explicarlo.

#### Scenario: Fuerza en adultos
- **WHEN** un adulto con barra abre la guía de fuerza
- **THEN** los básicos salen con 3–6 repeticiones y "≥80 % 1RM"

#### Scenario: Fuerza con 16 años
- **WHEN** el perfil tiene 16 años
- **THEN** ninguna rutina de fuerza pide "≥80 % 1RM" y la guía avisa de que usa valores generales
- **AND** no ve las recomendaciones para adultos: ve las de su edad

#### Scenario: Fuerza sin pesas
- **WHEN** un adulto que solo tiene bandas abre la guía de fuerza
- **THEN** los básicos salen con repeticiones generales, sin "≥80 % 1RM", y la guía dice por qué

## RENAMED Requirements
- FROM: `### Requirement: Cuatro guías en Plan`
- TO: `### Requirement: Guías en Plan`
