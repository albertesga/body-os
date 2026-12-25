## MODIFIED Requirements

### Requirement: Lo que hay en casa
En casa SHALL listar los alimentos que el usuario dice tener, con cantidad o sin ella. SHALL poder añadir, cambiar y
quitar. Lo que hay en casa MUST NOT cambiar las comidas planificadas. Al corregir un alimento, lo que hay de él SHALL
seguir contando para las comidas que ya estaban puestas.

#### Scenario: Sin cantidad
- **WHEN** añade "Aceite de oliva" sin cantidad
- **THEN** la lista de la compra dice que lo tiene, sin descontar gramos

#### Scenario: Alimento corregido
- **WHEN** tiene 100 g de avena, corrige sus datos y la semana pedía 400 g
- **THEN** la lista pide 300 g

### Requirement: Guardar la compra
La lista SHALL ofrecer pasar lo marcado a En casa con un solo botón. MUST NOT contarse dos veces. Cada entrada, gasto o
ajuste SHALL quedar en un historial que no se modifica. Lo guardado SHALL dejar de estar pendiente hasta que las comidas
pidan más, y sumar algo a lo que está en casa sin cantidad MUST NOT inventar cuánto hay.

#### Scenario: Guardar en casa
- **WHEN** marca 1 kg de arroz y 500 g de pollo y pulsa "Guardar en casa"
- **THEN** En casa suma las dos cantidades

#### Scenario: Pulsar dos veces
- **WHEN** vuelve a pulsarlo sin marcar nada más
- **THEN** las cantidades no cambian

#### Scenario: Se ha gastado
- **WHEN** pulsa "Gastado" en el arroz
- **THEN** deja de estar en casa y el historial lo dice

#### Scenario: En casa sin cantidad
- **WHEN** tiene aceite sin saber cuánto, compra los 20 ml de la lista y los guarda
- **THEN** la línea queda hecha y en casa sigue "sin cantidad"

#### Scenario: Después hace falta más
- **WHEN** añade otra comida con 30 ml de aceite
- **THEN** la lista vuelve a pedir 30 ml

#### Scenario: Cantidad fijada
- **WHEN** fija 1 kg de avena, aunque las comidas piden 400 g, y la guarda en casa
- **THEN** En casa tiene 1 kg y la lista no vuelve a pedir avena
