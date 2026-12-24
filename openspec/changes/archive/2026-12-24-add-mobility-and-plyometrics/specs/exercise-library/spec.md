## ADDED Requirements

### Requirement: Movilidad y pliometría en la biblioteca
El catálogo SHALL incluir al menos 35 ejercicios de tipo `mobility` y 29 de tipo `plyometric`. Cada uno
MUST tener ilustración, técnica, tutorial de vídeo y al menos dos consejos. La pliometría MUST indicar
qué hay que dominar antes y MUST NOT proponerse sin que el usuario la elija.

#### Scenario: Ficha de movilidad completa
- **WHEN** se valida un ejercicio de movilidad del catálogo
- **THEN** tiene imagen, tutorial, técnica y dos consejos o más

#### Scenario: Plan automático sin saltos
- **WHEN** la app genera un plan o sugiere ejercicios para subir el volumen
- **THEN** no propone ejercicios de movilidad ni de pliometría que el usuario no haya elegido

### Requirement: Zonas de movilidad y pliometría
La galería SHALL ofrecer seis zonas: empuje, tirón, pierna, core, movilidad y pliometría, cada una con
su color y texto con contraste AA. El tipo del ejercicio MUST decidir las dos últimas; el resto sigue
el patrón de movimiento.

#### Scenario: Filtrar movilidad
- **WHEN** el usuario pulsa "Movilidad"
- **THEN** ve solo los ejercicios de movilidad, sea cual sea el músculo

#### Scenario: Lanzamiento de balón
- **WHEN** el usuario pulsa "Pliometría"
- **THEN** aparecen los saltos, los desplazamientos y los lanzamientos de balón medicinal

### Requirement: Consejos en la ficha
La ficha SHALL mostrar los consejos del ejercicio a la vista, junto a la técnica y sin desplegar nada.
Si un ejercicio no tiene consejos, el bloque MUST NOT aparecer.

#### Scenario: Ver consejos
- **WHEN** el usuario abre "Salto al cajón"
- **THEN** ve sus consejos debajo de los pasos

### Requirement: Dosis de movilidad y pliometría
La prescripción orientativa SHALL tener tabla propia para movilidad y pliometría, sin RIR y en segundos
o repeticiones según cómo se registre el ejercicio. En pliometría, repeticiones por series MUST NOT
pasar de 24 por defecto y la nota MUST decir que se para al saltar menos. Cada valor MUST llevar su base.

#### Scenario: Estiramiento por tiempo
- **WHEN** el usuario mira la dosis de un estiramiento que se mide en segundos
- **THEN** ve series y segundos, con un máximo de 60 s en total por ejercicio, y no ve RIR ni repeticiones

#### Scenario: Salto por repeticiones
- **WHEN** se calcula la dosis de un salto medido en repeticiones
- **THEN** el máximo de repeticiones por el número de series no pasa de 24

#### Scenario: Añadir un salto o un estiramiento a una rutina
- **WHEN** el usuario añade a una rutina un salto o un estiramiento
- **THEN** entra con la dosis de su tipo, no con la de un ejercicio de fuerza

### Requirement: Dibujos propios identificados
Una ilustración hecha por el proyecto SHALL llevar la misma atribución completa que las demás, con
"Body OS" como autor y la licencia de la carpeta, y MUST poder regenerarse con un script del repositorio.

#### Scenario: Créditos
- **WHEN** el usuario abre los créditos de imágenes
- **THEN** los dibujos propios aparecen con autor y licencia

## MODIFIED Requirements

### Requirement: Metadatos de imagen en el catálogo
Cada imagen del catálogo SHALL declarar archivo, papel (`start`, `end` o `single`), coincidencia
(`exact` o `similar`) y atribución (autor, nombre y URL https de la fuente, licencia, URL de la
licencia y cambios hechos). El archivo MUST existir en `data/exercises/media/` y los papeles
MUST formar `single`, `start` o `start` + `end`. Las imágenes `similar` MUST llevar nota.

#### Scenario: Archivo ausente
- **WHEN** una entrada `media` apunta a un archivo que no existe
- **THEN** el test del catálogo falla

#### Scenario: Tamaño acotado
- **WHEN** se suman las imágenes de `data/exercises/media/`, sin los clips
- **THEN** el total no supera 5 MB

### Requirement: Imágenes de ejecución en la ficha
Cuando una ficha del catálogo tenga imágenes de ejecución, la ficha SHALL mostrar la posición
inicial y, si existe, la final (o una sola imagen de ejecución), con su pie, junto a los pasos
de técnica y requisitos. Si la
imagen representa una variante parecida, SHALL avisarlo con la nota del catálogo. Sin imágenes,
la ficha SHALL mostrar solo la figura propia.

#### Scenario: Ficha con inicio y final
- **WHEN** se abre la ficha del press de banca con barra
- **THEN** se ven "Posición inicial" y "Posición final", la atribución "Everkinetic · CC BY-SA 4.0" y los pasos de técnica

#### Scenario: Variante parecida
- **WHEN** la imagen de una ficha está marcada como `similar`
- **THEN** la ficha muestra "Imagen de una variante parecida" con la nota

#### Scenario: Sin imagen
- **WHEN** se abre la ficha de un ejercicio propio, que no tiene imágenes
- **THEN** no hay bloque de imágenes y se muestra la figura propia
