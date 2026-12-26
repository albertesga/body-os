## ADDED Requirements

### Requirement: Empezar con los otros módulos
Hasta el primer entrenamiento registrado, Hoy SHALL ofrecer poner en marcha Comida y Aprender si no lo están, después de lo
principal. MUST NOT ofrecer un módulo que ya se usa ni insistir después.

#### Scenario: Recién instalada
- **WHEN** termina el primer arranque y abre Hoy
- **THEN** además del plan puede empezar con Comida o con Aprender

#### Scenario: Solo quiere entrenar
- **WHEN** ya ha registrado un entrenamiento y no usa Comida ni Aprender
- **THEN** Hoy no los menciona

### Requirement: El estudio es el del día
Con la app abierta al pasar la medianoche, Hoy SHALL mostrar el estudio del día nuevo.

#### Scenario: Pasa la medianoche
- **WHEN** son las 00:00 y Hoy sigue abierto
- **THEN** muestra el estudio del día nuevo sin tener que volver a entrar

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
- **THEN** lo principal de Hoy es lo mismo que antes de existir Comida

#### Scenario: Hora de estudiar
- **WHEN** son las 18:50, hay Inglés a las 19:00 y cena a las 21:00
- **THEN** lo principal es Inglés, con lo que lleva la sesión, sus duraciones y "Estudiar"

#### Scenario: Solo queda estudiar
- **WHEN** el entreno y las comidas están hechos y hoy es día de estudio sin nada planificado
- **THEN** lo principal es la sesión que propone Aprender

#### Scenario: Día sin estudio
- **WHEN** hoy no es día de estudio y no hay nada más pendiente
- **THEN** Hoy no insiste en estudiar y lo ofrece como una opción más
