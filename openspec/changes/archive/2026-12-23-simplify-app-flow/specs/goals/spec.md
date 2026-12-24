## MODIFIED Requirements

### Requirement: Lista y vista de progresión
La pantalla Objetivos SHALL mostrar los objetivos activos y en pausa ordenados por
prioridad y fecha, con el principal destacado, cada uno con próximo hito, fase actual,
progreso, prioridad y fecha objetivo si la tiene, más las secciones "Retos completados" y abandonados. El detalle SHALL mostrar
la progresión como lista de fases según `goal-phase-plans`. La pantalla MUST NOT mostrar
puntos, rachas, rankings, insignias ni comparación con otras personas.

#### Scenario: Lista ordenada
- **WHEN** hay dos objetivos activos de calistenia, uno de prioridad alta y otro baja
- **THEN** aparece primero el de prioridad alta, destacado, con su próximo hito, "Fase k de n" y porcentaje

#### Scenario: Sin gamificación
- **WHEN** el usuario completa tres objetivos
- **THEN** la app no muestra puntos, rachas ni posición en ningún ranking

## ADDED Requirements

### Requirement: Catálogo visual de retos
Bajo los objetivos activos, la pantalla Objetivos SHALL mostrar los retos disponibles como
tarjetas ilustradas con nombre, nivel y número de fases, filtrables por categoría. Elegir uno
SHALL mostrar su camino por fases antes de crearlo y permitir crearlo solo con valores por
defecto editables.

#### Scenario: Empezar un reto
- **WHEN** el usuario elige L-sit y pulsa "Empezar este reto"
- **THEN** se crea el objetivo activo con sus fases y prioridad media, sin rellenar más campos

#### Scenario: Reto ya activo
- **WHEN** el usuario ya tiene L-sit como objetivo activo
- **THEN** la tarjeta lo indica y abre su detalle en vez de duplicarlo
