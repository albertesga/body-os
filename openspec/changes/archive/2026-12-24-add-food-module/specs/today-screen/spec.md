## ADDED Requirements

### Requirement: Lo siguiente que toca
Con Comida configurada, la parte principal de Hoy SHALL ser lo primero pendiente del día por hora, sea una
comida o la sesión, con una única acción principal: "Cocinar" o "Empezar". Un entreno en curso MUST ir
siempre primero, y una sesión de hoy sin hora MUST ir antes que las comidas. Una comida pendiente cuya hora
pasó hace más de dos horas MUST dejar de ser lo principal, sin darse por comida ni por saltada.

#### Scenario: Antes de comer
- **WHEN** son las 13:20, hay comida a las 14:00 y sesión a las 18:30
- **THEN** lo principal es la comida, con su foto y "Cocinar"

#### Scenario: Entreno en curso
- **WHEN** hay un entrenamiento abierto y una comida pendiente
- **THEN** la acción principal es "Continuar"

#### Scenario: Comida sin marcar
- **WHEN** son las 18:00 y la comida de las 14:00 sigue pendiente
- **THEN** lo principal es la sesión de las 18:30 y la comida se puede marcar en el día

#### Scenario: Comida sin configurar
- **WHEN** el usuario no ha configurado Comida
- **THEN** Hoy muestra lo mismo que antes de existir Comida

### Requirement: El día en orden
Bajo lo principal, Hoy SHALL mostrar las comidas y la sesión del día en orden de hora, con su foto o
ilustración y lo hecho marcado con algo más que el color, y cuánto se ha comido frente al objetivo. Los
ejercicios de la sesión SHALL seguir viéndose cuando ella es lo principal.

#### Scenario: Un día completo
- **WHEN** hay desayuno registrado, comida, sesión a las 18:30 y cena
- **THEN** se ven los cuatro en ese orden y el desayuno, marcado como hecho

#### Scenario: Falla Comida
- **WHEN** no se pueden leer las comidas
- **THEN** la sesión de hoy y "Empezar" siguen disponibles y se dice que faltan las comidas
