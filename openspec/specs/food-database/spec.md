# food-database Specification

## Purpose

Buscar alimentos con sus nutrientes y su fuente, crear los propios y corregirlos sin cambiar lo ya comido.

## Requirements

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

### Requirement: Ficha de un alimento
La ficha SHALL reunir sus nutrientes con su fuente, sus raciones, si te gusta, si lo tienes en casa, su precio, sus
minutos de preparación y sus alérgenos. Un nutriente sin dato MUST decirlo y MUST NOT mostrarse como cero.

#### Scenario: Sin dato
- **WHEN** abre un alimento sin vitamina D conocida
- **THEN** lee "sin dato"

### Requirement: Alimentos propios
SHALL poder crearse un alimento con los datos de su etiqueta, por 100 g, por 100 ml o por ración, con sal o sodio. La
app SHALL avisar, sin impedir guardarlo, si la energía no cuadra con los macronutrientes. Con alergias declaradas, MUST
pedir sus alérgenos antes de usarlo.

#### Scenario: Por ración
- **WHEN** escribe 6 g de proteína en una ración de 30 g
- **THEN** el alimento tiene 20 g de proteína por 100 g

#### Scenario: No cuadra
- **WHEN** escribe 100 kcal con 50 g de grasa por 100 g
- **THEN** ve el aviso y puede corregirlo o guardarlo

### Requirement: Corregir un alimento
SHALL poder corregirse cualquier alimento. La corrección SHALL usarse desde entonces en los platos y registros nuevos; el
original, lo ya comido y las recetas incluidas MUST NOT cambiar. Lo que se dijo del original (si gusta, precio, si está
en casa) SHALL valer para la corregida, y una exclusión o alergia al original MUST seguir bloqueándola.

#### Scenario: Corregir un dato
- **WHEN** corrige la proteína de un yogur que comió ayer
- **THEN** los platos nuevos usan el dato corregido y ayer sigue igual

#### Scenario: Corregir algo que no come
- **WHEN** corrige el salmón, que tiene excluido por salud
- **THEN** el salmón corregido sigue bloqueado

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
