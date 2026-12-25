## ADDED Requirements

### Requirement: Economía, Ciencia y Filosofía
Aprender SHALL ofrecer los dominios Economía, Ciencia y Filosofía, con al menos 12 temas y 96 tarjetas cada uno. Cada tarjeta MUST
llevar su fuente. SHALL llegar sin seleccionar y MUST NOT cambiar los dominios, tarjetas ni repasos que ya tiene el usuario.

#### Scenario: Primera vez tras actualizar
- **WHEN** el usuario abre la app actualizada con sus datos de siempre
- **THEN** puede elegir los tres dominios nuevos y sus sesiones siguen igual hasta que lo haga

#### Scenario: Estudiar un tema nuevo
- **WHEN** elige Economía y pulsa "Estudiar este tema" en el primero
- **THEN** empieza una sesión con sus tarjetas

#### Scenario: Dominio propio con el mismo nombre
- **WHEN** el usuario ya había creado un dominio llamado "Economía"
- **THEN** el suyo no cambia y el de la app aparece como "Economía (Plan OS)"

#### Scenario: Copia antigua
- **WHEN** restaura una copia hecha antes de esta versión
- **THEN** recupera sus datos y los dominios nuevos siguen disponibles
