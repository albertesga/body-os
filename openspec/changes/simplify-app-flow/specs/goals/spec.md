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
