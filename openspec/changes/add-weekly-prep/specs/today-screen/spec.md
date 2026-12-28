## ADDED Requirements

### Requirement: Aviso para preparar la semana
Hoy SHALL ofrecer preparar la semana el domingo desde las 15:00, para la siguiente, y el lunes hasta las 15:00, para la actual, mientras esa semana
esté sin nada con hora o tenga sesiones sin hora. El aviso SHALL poder descartarse hasta cerrar la app. Si la semana no se puede leer, MUST NOT mostrarse.

#### Scenario: Domingo por la tarde
- **WHEN** es domingo a las 17:00 y la semana siguiente está vacía
- **THEN** Hoy ofrece prepararla y el botón la abre

#### Scenario: Martes
- **WHEN** es martes
- **THEN** no hay aviso

#### Scenario: Ya preparada
- **WHEN** es lunes a las 9:00 y todo lo de la semana tiene hora
- **THEN** no hay aviso

#### Scenario: Ahora no
- **WHEN** pulsa «Ahora no», va a otra pantalla y vuelve a Hoy
- **THEN** el aviso no sale
