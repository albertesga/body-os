## ADDED Requirements

### Requirement: Catálogo ampliado
El catálogo SHALL incluir al menos 150 ejercicios, conservar todos los ids publicados antes y
tener en cada ejercicio nuevo ilustración con licencia, técnica, músculos y al menos una
alternativa más fácil o equivalente.

#### Scenario: Ids conservados
- **WHEN** se compara con la lista de los 116 ids anteriores
- **THEN** todos siguen presentes

#### Scenario: Ejercicio nuevo completo
- **WHEN** se valida un ejercicio añadido en esta versión
- **THEN** tiene al menos una imagen y una variante o regresión existente

### Requirement: Propuestas automáticas prudentes
La app MUST NOT proponer por su cuenta, ni en el plan ni entre las alternativas para subir el
volumen, los ejercicios nuevos de potencia o alta exigencia; el usuario puede elegirlos.

#### Scenario: Plan de un principiante
- **WHEN** un principiante sin selección genera su plan
- **THEN** no aparece ningún ejercicio de nivel avanzado añadido en esta versión

#### Scenario: Cambiar de ejercicio en la sesión
- **WHEN** el usuario pide cambiar el press militar
- **THEN** los ejercicios de alta exigencia salen al final de la lista

#### Scenario: Alternativas de volumen
- **WHEN** a un músculo le faltan series y el usuario no ha elegido burpees
- **THEN** las alternativas sugeridas no incluyen burpees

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
- **THEN** el total no supera 3 MB
