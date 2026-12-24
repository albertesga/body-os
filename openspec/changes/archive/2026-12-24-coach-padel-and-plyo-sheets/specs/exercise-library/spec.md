## ADDED Requirements

### Requirement: Hazlo bien
La ficha de cada ejercicio de tipo `plyometric` y de cada ejercicio usado en la guía de pádel SHALL
mostrar a la vista, sin desplegar nada, dos o tres errores típicos con su corrección, cómo saber que
sale bien y cuándo subir de nivel. Los ejercicios con un uso claro en la pista SHALL decirlo. Los textos
MUST NOT prometer que evitan lesiones ni sustituir a un profesional. Si un ejercicio no tiene estos
datos, el bloque MUST NOT aparecer.

#### Scenario: Ficha de un salto
- **WHEN** el usuario abre "Salto lateral con parada"
- **THEN** ve "Hazlo bien" con los errores y su corrección, la señal de que sale bien, cuándo avanzar y para qué sirve en la pista

#### Scenario: Ejercicio de la guía de pádel
- **WHEN** se validan los ejercicios de las rutinas de la guía de pádel
- **THEN** todos tienen el bloque y un tutorial

#### Scenario: Pliometría incompleta
- **WHEN** un ejercicio de pliometría del catálogo no tiene estos datos o tiene menos de dos errores
- **THEN** la validación del catálogo falla

#### Scenario: Sin datos
- **WHEN** el usuario abre un ejercicio propio
- **THEN** no aparece "Hazlo bien"

## MODIFIED Requirements

### Requirement: Imagen demostrativa propia
Cada ficha SHALL mostrar una imagen generada por la app: el cuerpo con los músculos
principales y secundarios resaltados de forma distinguible y un pictograma del patrón de
movimiento. Las imágenes y clips de terceros MUST ir empaquetados con la app, con atribución por
archivo y licencia compatible: CC0, CC BY 4.0 o CC BY-SA 4.0 en imágenes y clips, y además CC BY 3.0 en
clips. La ficha MUST NOT cargar contenido remoto salvo el tutorial que pide el usuario.

#### Scenario: Imagen del ejercicio
- **WHEN** se muestra la ficha de la sentadilla goblet
- **THEN** la imagen resalta cuádriceps y glúteo mayor como principales y aductores como secundario con estilos distintos

#### Scenario: Licencia no permitida
- **WHEN** el catálogo declara una imagen con una licencia fuera de la lista permitida
- **THEN** la validación del catálogo falla
