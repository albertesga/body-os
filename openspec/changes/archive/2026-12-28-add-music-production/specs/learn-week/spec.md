## ADDED Requirements

### Requirement: Talleres en la semana
Una sesión de Producción musical SHALL poder ponerse en la Semana con 60 minutos, aunque el máximo por sesión del perfil sea menor. Al empezarla
SHALL abrir la siguiente del camino y al terminarla SHALL quedar hecha. "Repartir el estudio" MUST NOT proponerlas.

#### Scenario: Empezar desde la semana
- **WHEN** pulsa "Empezar" en la sesión de hoy y termina la práctica
- **THEN** la sesión de la Semana queda hecha y Camino pasa a la siguiente

#### Scenario: Máximo de 45 minutos
- **WHEN** el perfil limita las sesiones a 45 minutos y añade una de Producción musical
- **THEN** se guarda con 60 minutos

#### Scenario: Repasar sus tarjetas
- **WHEN** repasa tarjetas de Producción musical el día que tiene una sesión puesta
- **THEN** la sesión de la Semana sigue pendiente

#### Scenario: Un taller y el estudio corto
- **WHEN** ha hecho un taller de una hora hoy
- **THEN** los minutos de estudio de su perfil no cambian y hoy le sigue tocando lo suyo
