## MODIFIED Requirements

### Requirement: Ajustar a mi objetivo
En un plato SHALL poder pedirse que las cantidades se acerquen al objetivo de una comida, subir proteína o fibra, bajar
energía o cambiar un ingrediente por otro parecido. Los ingredientes con candado MUST NOT cambiar. La propuesta SHALL
enseñar cada cantidad y los totales de antes y después, y MUST NOT aplicarse sin aceptarla. Si el plato cambia con una
propuesta abierta, la propuesta SHALL desaparecer.

#### Scenario: Candado
- **WHEN** pone el candado al pollo y pide ajustar a la cena
- **THEN** cambian los demás ingredientes y el pollo no

#### Scenario: No se puede
- **WHEN** con esos ingredientes no se llega a la proteína pedida
- **THEN** la app dice qué falta y no cambia nada

#### Scenario: Cambiar algo con una propuesta abierta
- **WHEN** pide más proteína y, sin aceptarla, cambia el aceite a 25 g
- **THEN** la propuesta desaparece y el aceite sigue en 25 g

### Requirement: Proponer platos
SHALL poder pedir platos nuevos eligiendo la comida del día, qué se prioriza y, si se quiere, ingredientes, minutos o
gasto máximos. MUST respetar alergias, intolerancias, forma de comer y exclusiones, y MUST decir que las cantidades son
un cálculo y no una receta probada. El gasto MUST calcularse como en Gasto: si no se sabe lo que cuesta un alimento, MUST
decirlo en vez de dar por cumplido el máximo.

#### Scenario: Con lo que hay en casa
- **WHEN** elige "Cena" y "Usar lo que tengo en casa"
- **THEN** ve hasta tres platos que usan primero lo que hay en casa y puede abrir uno para guardarlo

#### Scenario: Ninguno
- **WHEN** ningún plato cumple lo pedido
- **THEN** la app dice qué condición lo impide

#### Scenario: Precio de algo que se pesa cocinado
- **WHEN** solo tiene precio de los garbanzos, que en el plato van cocidos, y pone un gasto máximo
- **THEN** la app dice que no ha podido tener en cuenta el gasto
