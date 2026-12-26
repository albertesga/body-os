## ADDED Requirements

### Requirement: Semana sin nada
Si en la semana no hay nada con hora, el panel MUST decirlo y explicar cómo empezar. MUST NOT decir que todo tiene hora, ni
afirmar nada de las comidas o el estudio si no se han podido leer.

#### Scenario: Semana vacía
- **WHEN** abre una semana sin sesiones, islas, comidas ni estudio
- **THEN** lee que no hay nada con hora y cómo añadir la primera isla

#### Scenario: Comida no se puede leer
- **WHEN** no se pueden leer las comidas y no hay nada más
- **THEN** el panel solo dice que no hay nada por colocar
