## MODIFIED Requirements

### Requirement: Imagen demostrativa propia
Cada ficha SHALL mostrar una imagen generada por la app: el cuerpo con los músculos
principales y secundarios resaltados de forma distinguible y un pictograma del patrón de
movimiento. Las imágenes y clips de terceros MUST ir empaquetados con la app, con atribución por
archivo y licencia compatible: CC0, CC BY 4.0 o CC BY-SA 4.0 en imágenes, y además CC BY 3.0 en
clips. La ficha MUST NOT cargar contenido remoto salvo el tutorial que pide el usuario.

#### Scenario: Imagen del ejercicio
- **WHEN** se muestra la ficha de la sentadilla goblet
- **THEN** la imagen resalta cuádriceps y glúteo mayor como principales y aductores como secundario con estilos distintos

#### Scenario: Licencia no permitida
- **WHEN** el catálogo declara una imagen con una licencia fuera de la lista permitida
- **THEN** la validación del catálogo falla
