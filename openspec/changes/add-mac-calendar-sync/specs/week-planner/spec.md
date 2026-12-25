## ADDED Requirements

### Requirement: Eventos de fuera en la semana
Los eventos de los calendarios elegidos SHALL verse en la Semana a su hora, en gris, distinguibles de las islas con algo más que el
color, y MUST NOT poder moverse ni editarse. Los de todo el día SHALL verse encima de su día. Si no se pueden leer, la
semana MUST seguir funcionando y decirlo.

#### Scenario: Reunión
- **WHEN** hay "Comité" el martes de 10:00 a 11:00 en un calendario elegido
- **THEN** la columna del martes lo muestra a esa hora y su nombre accesible dice que es del calendario

#### Scenario: Cruza la medianoche
- **WHEN** un evento va del viernes a las 23:00 al sábado a la 01:00
- **THEN** se ve en los dos días, cada uno con su parte

### Requirement: Los eventos de fuera ocupan sitio
Las propuestas de hora de entrenos y de estudio MUST NOT coincidir con un evento de fuera con hora, salvo que esté marcado como
disponible, cancelado o rechazado. Los de todo el día MUST NOT ocupar. No SHALL sumar en el tiempo de ningún tema ni
copiarse a la próxima semana.

#### Scenario: Esquiva una reunión
- **WHEN** hay una reunión el miércoles de 18:00 a 19:00 y se propone hora para "Workout A" ese día
- **THEN** la propuesta no coincide con ese tramo

#### Scenario: Cumpleaños
- **WHEN** el jueves tiene un evento de todo el día
- **THEN** la propuesta puede usar el jueves
