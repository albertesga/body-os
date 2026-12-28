## MODIFIED Requirements

### Requirement: Añadir pádel e islas a varios días
Los pasos Pádel y Lo tuyo SHALL añadir lo mismo a uno o varios días de la semana de una vez. Los días pasados MUST NOT poder elegirse. Un
partido SHALL poder añadirse sin hora y con rivales. En Lo tuyo SHALL haber sugerencias que rellenan el nombre y el tema; si el tema no existe, MUST
crearse al guardar y decirse antes; Trabajo y Personal salen ya entre los temas, sin ese aviso. Si un día falla, los guardados MUST quedarse y no repetirse al reintentar.

#### Scenario: Música tres días
- **WHEN** elige «Música», lunes, miércoles y viernes a las 20:00 y 45 minutos, y añade
- **THEN** la semana tiene tres islas «Música» a esa hora, en un tema «Música» nuevo

#### Scenario: Partido con rivales
- **WHEN** añade un partido el jueves a las 19:00 contra «Ana y Luis»
- **THEN** sale el jueves a las 19:00 en la semana y en Partidos con sus rivales

#### Scenario: Partido sin hora
- **WHEN** añade un partido el sábado sin hora
- **THEN** el paso lo muestra «sin hora», con un botón para ponérsela

#### Scenario: Sin días
- **WHEN** pulsa añadir sin elegir ningún día
- **THEN** se dice en el campo de los días y no se guarda nada

#### Scenario: Trabajo de lunes a miércoles
- **WHEN** elige «Trabajo» para lunes, martes y miércoles a las 9:00 y añade
- **THEN** la semana tiene tres islas en un tema Trabajo con su color
