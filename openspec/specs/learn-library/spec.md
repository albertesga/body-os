# learn-library Specification

## Purpose

Buscar, leer, crear, editar y archivar las tarjetas, con lo que se sabe de cada una y las respuestas que lo apoyan.

## Requirements

### Requirement: Buscar tarjetas
Biblioteca SHALL buscar en el título, el contenido y los ejemplos sin distinguir tildes, y filtrar por dominio, por
estado, por favoritas y por archivadas. SHALL separar las propias de las que vienen con la app.

#### Scenario: Sin tildes
- **WHEN** busca "socrates"
- **THEN** aparece "Sócrates"

#### Scenario: Biblioteca vacía
- **WHEN** no hay tarjetas
- **THEN** se explica qué son y se ofrece empezar por el primer tema

### Requirement: Ficha de tarjeta
La ficha SHALL mostrar su contenido, ejemplos y fuentes, qué se sabe de ella (reconocerla, recordarla, usarla) con la
evidencia que lo apoya, y cuándo vuelve. El estado MUST salir de las respuestas y no poder ponerse a mano sin evidencia.

#### Scenario: Qué se sabe
- **WHEN** el usuario acertó dos veces el significado y nunca la ha usado
- **THEN** la ficha dice que la recuerda y que falta usarla

### Requirement: Crear y editar
El usuario SHALL poder crear tarjetas de los tipos de cada dominio y editar cualquiera. Cada cambio SHALL guardar la
versión anterior y poder volver a ella. Una tarjeta SHALL archivarse, nunca borrarse, y archivada MUST NOT salir en
sesiones ni repasos.

#### Scenario: Tarjeta propia
- **WHEN** crea la expresión "to be on the fence" con su significado y un ejemplo
- **THEN** queda en Inglés y puede salir en la próxima sesión

#### Scenario: Volver atrás
- **WHEN** edita una tarjeta y restaura la versión anterior
- **THEN** recupera el contenido y sus repasos siguen iguales

#### Scenario: Cambiada en otro sitio
- **WHEN** guarda una tarjeta que cambió después de abrirla
- **THEN** la app avisa y no pisa el cambio

### Requirement: Preguntas y usos de una tarjeta
La ficha SHALL enseñar las preguntas con que se repasa la tarjeta y permitir añadir, cambiar o retirar las propias. SHALL
poder anotarse que se ha usado en la vida real, y eso cuenta como uso, no como recuerdo.

#### Scenario: Pregunta propia
- **WHEN** añade una pregunta con su respuesta
- **THEN** entra en los repasos como las demás

#### Scenario: La he usado
- **WHEN** anota que usó la expresión en una reunión
- **THEN** la ficha dice que la ha usado, con la fecha
