# food-pantry Specification

## Purpose

Llevar lo que hay en casa para descontarlo de la compra y de lo que se come del plan.

## Requirements

### Requirement: Lo que hay en casa
En casa SHALL listar los alimentos que el usuario dice tener, con cantidad o sin ella. SHALL poder añadir, cambiar y
quitar. Lo que hay en casa MUST NOT cambiar las comidas planificadas.

#### Scenario: Sin cantidad
- **WHEN** añade "Aceite de oliva" sin cantidad
- **THEN** la lista de la compra dice que lo tiene, sin descontar gramos

### Requirement: Gastar al comer
Al registrar una comida planificada SHALL restarse de En casa lo que llevaba, si ahí hay una cantidad y se puede comparar
con ella. MUST NOT bajar de cero. Deshacer el registro SHALL devolver lo restado. Apuntar algo fuera del plan MUST NOT
restar nada.

#### Scenario: Comer lo planificado
- **WHEN** hay 500 g de pollo en casa y registra una comida con 200 g
- **THEN** quedan 300 g

#### Scenario: Deshacer
- **WHEN** deshace ese registro
- **THEN** vuelve a haber 500 g

#### Scenario: Ya cocinado
- **WHEN** la comida cuenta el arroz cocido y no se sabe a cuánto crudo equivale
- **THEN** el arroz de casa no cambia

### Requirement: Guardar la compra
La lista SHALL ofrecer pasar lo marcado a En casa con un solo botón. MUST NOT contarse dos veces. Cada entrada, gasto o
ajuste SHALL quedar en un historial que no se modifica.

#### Scenario: Guardar en casa
- **WHEN** marca 1 kg de arroz y 500 g de pollo y pulsa "Guardar en casa"
- **THEN** En casa suma las dos cantidades

#### Scenario: Pulsar dos veces
- **WHEN** vuelve a pulsarlo sin marcar nada más
- **THEN** las cantidades no cambian

#### Scenario: Se ha gastado
- **WHEN** pulsa "Gastado" en el arroz
- **THEN** deja de estar en casa y el historial lo dice
