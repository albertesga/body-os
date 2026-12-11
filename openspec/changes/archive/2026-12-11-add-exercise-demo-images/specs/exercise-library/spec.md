## MODIFIED Requirements

### Requirement: Imagen demostrativa propia
Cada ficha SHALL mostrar una imagen generada por la app: el cuerpo con los músculos
principales y secundarios resaltados de forma distinguible y un pictograma del patrón de
movimiento. La app MUST NOT incluir imágenes, vídeos ni animaciones de terceros sin licencia
compatible, ni cargar contenido remoto. Se admiten ilustraciones de terceros solo con licencia
CC0, CC BY 4.0 o CC BY-SA 4.0, empaquetadas con la app y con atribución por imagen.

#### Scenario: Imagen del ejercicio
- **WHEN** se muestra la ficha de la sentadilla goblet
- **THEN** la imagen resalta cuádriceps y glúteo mayor como principales y aductores como secundario con estilos distintos

#### Scenario: Licencia no permitida
- **WHEN** el catálogo declara una imagen con una licencia fuera de la lista permitida
- **THEN** la validación del catálogo falla

## ADDED Requirements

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
- **WHEN** se abre la ficha del heel walk
- **THEN** no hay bloque de imágenes y se muestra la figura propia

### Requirement: Metadatos de imagen en el catálogo
Cada imagen del catálogo SHALL declarar archivo, papel (`start`, `end` o `single`), coincidencia
(`exact` o `similar`) y atribución (autor, nombre y URL https de la fuente, licencia, URL de la
licencia y cambios hechos). El archivo MUST existir en `data/exercises/media/` y los papeles
MUST formar `single`, `start` o `start` + `end`. Las imágenes `similar` MUST llevar nota.

#### Scenario: Archivo ausente
- **WHEN** una entrada `media` apunta a un archivo que no existe
- **THEN** el test del catálogo falla

#### Scenario: Tamaño acotado
- **WHEN** se suman los archivos de `data/exercises/media/`
- **THEN** el total no supera 3 MB
