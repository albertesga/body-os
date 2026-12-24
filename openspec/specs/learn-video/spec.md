# learn-video Specification

## Purpose

Ver vídeos propios con notas y pausas para recordar, y cerrar lo visto sin contarlo como aprendido.

## Requirements

### Requirement: Ver vídeos propios
Una fuente de vídeo SHALL verse dentro de la app si es de YouTube o un fichero del ordenador; las demás se abren en el
navegador. Los de YouTube MUST respetar "Vídeos de internet". La pantalla MUST NOT recibir ni enviar la ruta del fichero.

#### Scenario: Fichero del ordenador
- **WHEN** elige un vídeo de su equipo y pulsa verlo
- **THEN** se reproduce sin conexión y puede saltar a una marca

#### Scenario: Fichero movido
- **WHEN** el fichero ya no está
- **THEN** la app dice su nombre y permite volver a elegirlo

#### Scenario: Fichero no elegido
- **WHEN** se pide por el protocolo un vídeo que no es de ninguna fuente, o sin la clave de este arranque
- **THEN** responde 404

#### Scenario: Vídeos de internet apagados
- **WHEN** el ajuste está apagado
- **THEN** no se carga el reproductor de YouTube ni se abre el enlace

### Requirement: Sesión de vídeo
Al ver un vídeo el usuario SHALL poder tomar notas, preguntas, ideas y dudas en su minuto, y pedir pausas cada cierto
tiempo o verlo seguido. En una pausa SHALL intentar recordar antes de ver sus notas. Ver MUST NOT contar como aprendido.

#### Scenario: Pausa
- **WHEN** elige pausas cada 10 minutos y llega al 10
- **THEN** el vídeo para y le pregunta; sus notas aparecen después de responder

#### Scenario: Seguido
- **WHEN** elige verlo seguido
- **THEN** no hay pausas y puede tomar notas igual

#### Scenario: Cerrar a medias
- **WHEN** cierra la app a mitad
- **THEN** al volver a esa fuente puede seguir por donde iba, con sus notas

### Requirement: Cerrar un vídeo
Al terminar SHALL poder confirmar las ideas principales, convertir en tarjetas una a una esas ideas, las notas, las preguntas
y las marcas con nombre, revisar lo que dejó por comprobar y elegir cuándo volver a recordarlo.

#### Scenario: Ideas
- **WHEN** confirma tres ideas
- **THEN** quedan en la fuente sin repetirse

#### Scenario: De nota a tarjeta
- **WHEN** pide tarjetas, revisa una de sus notas y la guarda
- **THEN** la tarjeta queda creada con el vídeo como fuente; lo que dejó por comprobar no se propone

#### Scenario: Volver en 3 días
- **WHEN** elige volver en 3 días
- **THEN** ese día Practicar se lo recuerda, y contestar no puntúa ninguna tarjeta
