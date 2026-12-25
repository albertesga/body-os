# food-dishes Specification

## Purpose

Crear platos propios, ajustarlos a un objetivo, cambiar un ingrediente por otro parecido y recibir propuestas que el usuario acepta o no.

## Requirements

### Requirement: Crear un plato
Mis platos SHALL dejar crear un plato con nombre, ingredientes, cantidades, raciones y, si se quiere, preparación,
notas y etiquetas. A cada cambio SHALL mostrar energía, proteína, hidratos, grasa y fibra por ración, calculados en
Rust, y decir qué ingrediente no tiene un dato. Un ingrediente excluido MUST NOT poder añadirse.

#### Scenario: Cambiar una cantidad
- **WHEN** sube el arroz de 60 a 80 g
- **THEN** ve los totales nuevos sin guardar

#### Scenario: Ingrediente sin un dato
- **WHEN** un ingrediente no tiene fibra conocida
- **THEN** la fibra aparece como parcial y se dice por cuál

#### Scenario: Alergia
- **WHEN** es alérgico a los frutos secos y busca almendras
- **THEN** salen como no aptas y no se pueden añadir

### Requirement: Adaptar una receta
Desde una receta SHALL poder abrirse una copia como plato propio, con sus ingredientes y pasos. La receta original
MUST NOT cambiar, y el plato SHALL decir de qué receta sale.

#### Scenario: Cambiar un ingrediente
- **WHEN** adapta "Salmón teriyaki", cambia el salmón por tofu y guarda
- **THEN** tiene un plato propio con tofu y la receta sigue con salmón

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

### Requirement: Versiones y archivo
Guardar cambios en un plato SHALL crear una versión nueva: las comidas ya planificadas o registradas conservan la suya,
y una pendiente SHALL poder pasar a la nueva. Un plato SHALL poder duplicarse y archivarse; archivado, MUST NOT
ofrecerse para planificar y SHALL poder recuperarse.

#### Scenario: Plato ya comido
- **WHEN** cambia un plato que comió el lunes
- **THEN** los valores del lunes no cambian

#### Scenario: Archivar
- **WHEN** archiva un plato planificado para el viernes
- **THEN** el viernes sigue igual y el plato deja de ofrecerse

### Requirement: Planificar un plato propio
Un plato SHALL poder ponerse en la Semana, elegirse en «Cambiar» y cocinarse con sus pasos, si los tiene.

#### Scenario: En la semana
- **WHEN** pone su "Bol de lentejas" el jueves en la comida
- **THEN** está en la Semana, en Hoy el jueves y en la Compra

### Requirement: Las propuestas se ven al pedirlas
Al pedir propuestas de un plato, la app SHALL llevar la vista y el foco a las propuestas, o al aviso de que no hay ninguna.

#### Scenario: Ventana baja
- **WHEN** pulsa «Ver propuestas» y las propuestas quedan por debajo de la ventana
- **THEN** la capa se desplaza hasta ellas
