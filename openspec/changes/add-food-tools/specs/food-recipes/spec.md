## ADDED Requirements

### Requirement: Con lo que tengo
Recetas SHALL poder ordenar las recetas aptas por cuántos de los ingredientes elegidos usan, y decir cuáles usa cada una y
cuáles faltan. SHALL poder partir de lo que hay en casa. La elección SHALL recordarse.

#### Scenario: Elegir ingredientes
- **WHEN** elige garbanzos, espinacas y huevo
- **THEN** ve primero las recetas que usan más de ellos y qué le falta para cada una

#### Scenario: Desde casa
- **WHEN** pulsa "Usar lo que hay en casa"
- **THEN** los ingredientes elegidos son esos

#### Scenario: Sin elegir
- **WHEN** no elige ninguno
- **THEN** la galería es la de siempre
