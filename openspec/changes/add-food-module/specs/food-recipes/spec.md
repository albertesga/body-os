## ADDED Requirements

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
hasta entonces MUST NOT usarse.

#### Scenario: Alergia al pescado
- **WHEN** el usuario tiene alergia al pescado
- **THEN** ninguna propuesta lleva pescado, y una receta con pescado dice por qué no se puede planificar

#### Scenario: Ingrediente sin revisar
- **WHEN** hay una alergia declarada y un ingrediente sin confirmar
- **THEN** la app pide confirmarlo antes de usar sus recetas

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
