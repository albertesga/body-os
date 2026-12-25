## ADDED Requirements

### Requirement: Quitar una comida se puede deshacer
Quitar una comida de la semana SHALL poder deshacerse, sea una receta o un plato propio, y volver con su día, hora y raciones.
Si el plato ya no se puede planificar, SHALL decir por qué.

#### Scenario: Plato propio
- **WHEN** quita su "Lentejas de la abuela" del martes y pulsa "Deshacer"
- **THEN** vuelve al martes, a la misma hora y con las mismas raciones
