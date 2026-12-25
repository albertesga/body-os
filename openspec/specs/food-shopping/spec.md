# food-shopping Specification

## Purpose

Sacar la lista de la compra de las comidas planificadas de la semana, marcar lo comprado y añadir lo que falte.

## Requirements

### Requirement: Compra de la semana
Compra SHALL reunir lo necesario para las comidas pendientes de la semana elegida, agrupado por secciones
y con las cantidades sumadas por alimento. Cantidades en medidas distintas MUST NOT sumarse.

#### Scenario: Mismo alimento en tres comidas
- **WHEN** tres comidas llevan 150, 180 y 120 g de pechuga de pollo
- **THEN** la lista dice 450 g una sola vez

#### Scenario: Sin comidas
- **WHEN** la semana no tiene comidas pendientes
- **THEN** la pantalla lo dice y ofrece crear las comidas

### Requirement: Marcar y añadir
El usuario SHALL poder marcar lo comprado, quitar una línea, añadir algo propio y copiar la lista como
texto. Si cambian las comidas, la lista SHALL actualizarse conservando lo marcado, lo quitado y lo añadido.

#### Scenario: Cambia una cena
- **WHEN** hay cinco cosas marcadas y el usuario cambia la cena del sábado
- **THEN** la lista incluye lo nuevo y las cinco siguen marcadas si aún hacen falta
