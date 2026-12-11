## MODIFIED Requirements

### Requirement: Lista y vista de progresión
La pantalla Objetivos SHALL mostrar los objetivos activos y en pausa agrupados por categoría
y ordenados por prioridad y fecha, cada uno con nivel, próximo hito, fase actual, progreso y
fecha objetivo, más las secciones "Retos completados" y abandonados. El detalle SHALL mostrar
la progresión como lista de fases según `goal-phase-plans`. La pantalla MUST NOT mostrar
puntos, rachas, rankings, insignias ni comparación con otras personas.

#### Scenario: Lista ordenada
- **WHEN** hay dos objetivos activos de calistenia, uno de prioridad alta y otro baja
- **THEN** aparece primero el de prioridad alta, con su nivel, próximo hito, "Fase k de n" y porcentaje

#### Scenario: Sin gamificación
- **WHEN** el usuario completa tres objetivos
- **THEN** la app no muestra puntos, rachas ni posición en ningún ranking

## ADDED Requirements

### Requirement: Detalle por fases
El detalle de un objetivo SHALL listar sus fases: logradas con fecha de logro, la actual
desplegada con su plan y cuánto falta, y las pendientes plegadas.

#### Scenario: Fase actual abierta
- **WHEN** el usuario abre un objetivo con la fase 3 como actual
- **THEN** la fase 3 aparece desplegada con su plan y las demás plegadas
