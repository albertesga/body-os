## MODIFIED Requirements

### Requirement: Buscar alimentos
Alimentos SHALL buscar por nombre sin conexión, en español y sin importar tildes, y filtrar por tipo, por los propios y
por los que hay en casa. Cada resultado SHALL decir su energía y proteína por 100 g o 100 ml y si está crudo o cocinado.
MUST NOT llamar a un alimento sano o malo.

#### Scenario: Buscar
- **WHEN** escribe "platano"
- **THEN** encuentra "Plátano"

#### Scenario: Crudo y cocinado
- **WHEN** busca "arroz"
- **THEN** distingue el crudo del cocido

## ADDED Requirements

### Requirement: Orden de los alimentos
Los alimentos que se llaman como lo buscado SHALL ir antes que los que solo lo llevan, y en cada grupo primero los tuyos
(propios, que te gustan o que tienes en casa) y después los habituales. Uno creado por el usuario SHALL ir arriba también si
solo lo lleva. MUST NOT esconder ninguno.

#### Scenario: Lo que se llama así, primero
- **WHEN** busca "arroz", "leche", "pan" o "sal"
- **THEN** los primeros son arroces, leches, panes o sal, los corrientes delante, no tortitas, dulces ni comidas de restaurante

#### Scenario: Lo tuyo, primero
- **WHEN** tiene un "Arroz de casa" propio y busca "arroz"
- **THEN** es el primero

#### Scenario: Sin buscar nada
- **WHEN** abre Alimentos sin escribir
- **THEN** ve primero los suyos y los habituales
