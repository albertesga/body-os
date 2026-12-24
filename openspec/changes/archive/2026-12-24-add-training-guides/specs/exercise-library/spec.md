## MODIFIED Requirements

### Requirement: Movilidad y pliometría en la biblioteca
El catálogo SHALL incluir al menos 35 ejercicios de tipo `mobility` y 29 de tipo `plyometric`. Cada uno
MUST tener ilustración, técnica, tutorial de vídeo y al menos dos consejos. La pliometría MUST indicar
qué hay que dominar antes y MUST NOT proponerse sin que el usuario la elija. Añadir una rutina de una guía
cuenta como elegir sus ejercicios.

#### Scenario: Ficha de movilidad completa
- **WHEN** se valida un ejercicio de movilidad del catálogo
- **THEN** tiene imagen, tutorial, técnica y dos consejos o más

#### Scenario: Plan automático sin saltos
- **WHEN** la app genera un plan o sugiere ejercicios para subir el volumen
- **THEN** no propone ejercicios de movilidad ni de pliometría que el usuario no haya elegido

#### Scenario: Saltos desde una guía
- **WHEN** el usuario añade "Pádel: saltos y pies rápidos" desde su guía
- **THEN** la rutina incluye los saltos, y el plan automático sigue sin proponerlos
