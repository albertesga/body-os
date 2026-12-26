## MODIFIED Requirements

### Requirement: Quitar una comida se puede deshacer
Quitar una comida de la semana SHALL poder deshacerse, sea una receta o un plato propio, y volver igual que estaba: su día,
hora, raciones y versión del plato, también si el plato se ha archivado o cambiado después o la comida estaba saltada.

#### Scenario: Plato propio
- **WHEN** quita su "Lentejas de la abuela" del martes y pulsa "Deshacer"
- **THEN** vuelve al martes, a la misma hora y con las mismas raciones

#### Scenario: Saltada
- **WHEN** quita una comida que había saltado, archiva el plato y pulsa "Deshacer"
- **THEN** vuelve saltada y con la versión del plato que tenía
