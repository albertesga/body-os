# food-costs Specification

## Purpose

Saber lo que cuestan la compra, las comidas y los platos con los precios que escribe el usuario, diciendo siempre los que faltan.

## Requirements

### Requirement: Precios del usuario
El usuario SHALL poder escribir el precio de un alimento por kilo o por litro, con su moneda y de dónde sale. Un precio
nuevo SHALL conservar los anteriores. MUST NOT inventar ni buscar precios.

#### Scenario: Precio nuevo
- **WHEN** cambia el pollo de 8 a 9 €/kg
- **THEN** las cuentas usan 9 y el historial guarda los dos con su fecha

### Requirement: Gasto estimado
Gasto SHALL estimar lo que cuestan la lista y las comidas de la semana, por día y en total, y comparar platos por ración
y por 10 g de proteína. SHALL decir que es una estimación. Si falta un precio MUST decir cuántos faltan y MUST NOT
contarlo como cero, ni sumar monedas distintas.

#### Scenario: Falta un precio
- **WHEN** 2 de 10 alimentos de la semana no tienen precio
- **THEN** el total aparece como parcial, con "faltan 2 precios", aunque salgan en más de una comida

#### Scenario: Ningún precio
- **WHEN** no ha escrito ninguno
- **THEN** Gasto explica cómo añadirlos y no enseña un total
