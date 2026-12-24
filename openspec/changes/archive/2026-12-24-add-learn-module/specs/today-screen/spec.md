## MODIFIED Requirements

### Requirement: Lo siguiente que toca
Con Comida o Aprender configurados, lo principal de Hoy SHALL ser lo primero pendiente por hora, con una única
acción: "Cocinar", "Empezar" o "Estudiar". Un entreno en curso MUST ir siempre primero, una sesión sin hora MUST ir
antes que las comidas y el estudio sin hora, al final. Una comida o un estudio cuya hora pasó hace más de dos horas
MUST dejar de ser lo principal, sin darse por hechos ni por saltados.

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

#### Scenario: Hora de estudiar
- **WHEN** son las 18:50, hay Inglés a las 19:00 y cena a las 21:00
- **THEN** lo principal es Inglés, con lo que lleva la sesión, sus duraciones y "Estudiar"

#### Scenario: Solo queda estudiar
- **WHEN** el entreno y las comidas están hechos y hoy es día de estudio sin nada planificado
- **THEN** lo principal es la sesión que propone Aprender

#### Scenario: Día sin estudio
- **WHEN** hoy no es día de estudio y no hay nada más pendiente
- **THEN** Hoy no insiste en estudiar y lo ofrece como una opción más

### Requirement: El día en orden
Bajo lo principal, Hoy SHALL mostrar las comidas, el estudio y la sesión del día, o la otra actividad si no hay
sesión, en orden de hora, con su foto o ilustración y lo hecho marcado con algo más que el color, y cuánto se ha
comido frente al objetivo. Los ejercicios de la sesión SHALL seguir viéndose cuando ella es lo principal.

#### Scenario: Un día completo
- **WHEN** hay desayuno registrado, comida, sesión a las 18:30 y cena
- **THEN** se ven los cuatro en ese orden y el desayuno, marcado como hecho

#### Scenario: Día de pádel con comidas
- **WHEN** hoy hay pádel, ninguna sesión y la comida es lo siguiente
- **THEN** lo principal es la comida y el pádel se ve en el día, con su dibujo

#### Scenario: Falla Comida
- **WHEN** no se pueden leer las comidas
- **THEN** la sesión de hoy y "Empezar" siguen disponibles y se dice que faltan las comidas

#### Scenario: Falla Aprender
- **WHEN** no se puede leer el estudio
- **THEN** la sesión y las comidas siguen disponibles y se dice que falta el estudio
