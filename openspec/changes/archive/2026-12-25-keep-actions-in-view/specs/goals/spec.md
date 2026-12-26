## ADDED Requirements

### Requirement: Crear un objetivo a medida
«Crear uno a mi medida» SHALL empezar por una cifra propia y ofrecer los demás tipos diciendo para qué sirve cada uno. Los retos del catálogo SHALL
seguir pudiéndose adaptar, como uno más de los tipos.

#### Scenario: Una cifra
- **WHEN** abre «Crear uno a mi medida»
- **THEN** ve primero el título, de dónde parte y adónde quiere llegar, no la lista de retos

#### Scenario: Cambiar de tipo
- **WHEN** escribe unos hitos en «Una cifra» y después elige «Una marca de la app»
- **THEN** el objetivo se crea sin esos hitos

#### Scenario: Adaptar un reto
- **WHEN** elige cambiar las fases de un reto
- **THEN** ve los retos por categoría y puede editar sus fases antes de crearlo

## MODIFIED Requirements

### Requirement: Detalle por fases
El detalle de un objetivo SHALL mostrar sus fases como un camino en el color de su zona: logradas con fecha de logro, la actual desplegada
con su plan y cuánto falta, y las pendientes plegadas. MUST haber una sola acción destacada, arriba y a la vista: entrenar la fase actual si
tiene ejercicios que se puedan entrenar y, si no, registrar un intento o un resultado. Editar, volver a la pauta de la app y marcar o
desmarcar a mano SHALL estar en "Más opciones".

#### Scenario: Fase actual abierta
- **WHEN** el usuario abre un objetivo con la fase 3 como actual
- **THEN** la fase 3 aparece desplegada con su plan y las demás plegadas

#### Scenario: Una acción principal
- **WHEN** la fase actual, la 4, tiene ejercicios de apoyo que se pueden entrenar
- **THEN** "Entrenar la fase 4" es la acción destacada, bajo el título del objetivo; en la fase siguen "Entrenar esta fase" y "Registrar intento de esta fase", y "Editar plan" está en "Más opciones"

#### Scenario: Objetivo de rendimiento
- **WHEN** el usuario abre un objetivo de sprint cuya fase actual tiene ejercicios de apoyo
- **THEN** solo entrenar la fase está destacada y "Registrar resultado" sigue disponible; sin ejercicios de apoyo, la destacada es "Registrar resultado"
