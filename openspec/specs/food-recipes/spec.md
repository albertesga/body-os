# food-recipes Specification

## Purpose

Elegir qué comer entre recetas que respetan de forma estricta las alergias, intolerancias y dieta del
usuario, y cocinarlas paso a paso.

## Requirements

### Requirement: Galería de recetas
Recetas SHALL mostrar las recetas aptas con foto, nombre, minutos, energía y proteína por ración, búsqueda
por nombre o ingrediente y filtros por momento del día, tiempo y preferidas. Una receta sin foto SHALL
mostrar un bloque de color con su nombre. Los valores MUST venir del motor.

#### Scenario: Buscar por ingrediente
- **WHEN** el usuario escribe "salmón"
- **THEN** ve las recetas que lo llevan, aunque no lo digan en el nombre

#### Scenario: Sin foto
- **WHEN** una receta no tiene foto
- **THEN** se ve un bloque de color con su nombre, no un hueco

### Requirement: Restricciones estrictas
Una receta con un ingrediente excluido por alergia, intolerancia o forma de comer MUST NOT proponerse ni
planificarse. Los ingredientes sin datos verificados SHALL listarse para que el usuario los confirme, y
hasta entonces MUST NOT usarse. Al añadir una alergia, lo confirmado que dependa de la marca SHALL volver a
pedirse. Sin datos de un ingrediente, la app MUST NOT decir que no lleva alérgenos.

#### Scenario: Alergia al pescado
- **WHEN** el usuario tiene alergia al pescado
- **THEN** ninguna propuesta lleva pescado, y una receta con pescado dice por qué no se puede planificar

#### Scenario: Ingrediente sin revisar
- **WHEN** hay una alergia declarada y un ingrediente sin confirmar
- **THEN** la app pide confirmarlo antes de usar sus recetas

#### Scenario: Alergia nueva
- **WHEN** el usuario confirmó "Caldo de verduras" sin alergia al apio y después añade esa alergia
- **THEN** la app vuelve a pedirle que confirme el caldo, con la pista de que puede llevar apio

#### Scenario: Comida planificada que ya no encaja
- **WHEN** añade una alergia al pescado con salmón planificado para el jueves
- **THEN** la comida sigue en su sitio, y Semana, Hoy y Cocinar avisan de que lleva algo que no come

### Requirement: Preferidas y descartadas
El usuario SHALL poder marcar una receta como preferida o descartada desde su ficha. Las descartadas
MUST NOT volver a proponerse, y lo ya planificado MUST NOT cambiar.

#### Scenario: Descartar
- **WHEN** marca "No me gusta" en una receta que está en la cena del viernes
- **THEN** la cena del viernes sigue igual y la receta no aparece en nuevas propuestas

### Requirement: Cocinar paso a paso
Cocinar SHALL abrirse a pantalla completa con la foto o el vídeo, los ingredientes en las cantidades
planificadas y un paso cada vez, con teclado. Un paso con minutos SHALL ofrecer un temporizador. MUST NOT
registrar la comida sin que el usuario lo pida.

#### Scenario: Raciones
- **WHEN** la comida tiene 1,5 raciones y la receta lleva 100 g de arroz por ración
- **THEN** la ficha de cocina dice 150 g

#### Scenario: Terminar
- **WHEN** pulsa "Me lo he comido" en el último paso
- **THEN** la comida queda registrada y vuelve a Hoy

#### Scenario: Salir sin terminar
- **WHEN** pulsa Escape en el segundo paso
- **THEN** la comida sigue pendiente

### Requirement: Con lo que tengo
Recetas SHALL poder ordenar las recetas aptas por cuántos de los ingredientes elegidos usan, y decir cuáles usa cada una y
cuáles faltan. SHALL poder partir de lo que hay en casa. La elección SHALL recordarse.

#### Scenario: Elegir ingredientes
- **WHEN** elige garbanzos, espinacas y huevo
- **THEN** ve primero las recetas que usan más de ellos y qué le falta para cada una

#### Scenario: Desde casa
- **WHEN** pulsa "Usar lo que hay en casa"
- **THEN** los ingredientes elegidos son esos

#### Scenario: Sin elegir
- **WHEN** no elige ninguno
- **THEN** la galería es la de siempre

### Requirement: Recetario ampliado
El recetario SHALL tener al menos 727 recetas y conservar todos los ids publicados. Toda receta añadida en esta ampliación MUST
tener foto con autor, licencia y origen, y sus nutrientes MUST salir de sus ingredientes.

#### Scenario: Plato español
- **WHEN** el usuario busca "fabada"
- **THEN** encuentra la receta con su foto, sus pasos y sus nutrientes

#### Scenario: Receta ya planificada
- **WHEN** el usuario tenía planificada una receta anterior y actualiza la app
- **THEN** sigue en su semana sin cambios
