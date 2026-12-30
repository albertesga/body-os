# exercise-videos Specification

## Purpose

Ver el movimiento de cada ejercicio: clips cortos incluidos en la app, que funcionan sin
conexión, y tutoriales de YouTube que solo se cargan cuando el usuario los pide y que puede
desactivar en Ajustes.

## Requirements

### Requirement: Clips locales en bucle
Los ejercicios con clip empaquetado SHALL mostrarlo en bucle y sin sonido en Hoy, la sesión y la
ficha, en lugar de la ilustración animada. MUST funcionar sin conexión y MUST poder pararse. El clip MUST verse entero,
sin recortar a la persona ni el rótulo con el nombre.

#### Scenario: Sin conexión
- **WHEN** el usuario abre la sentadilla trasera sin conexión
- **THEN** ve el clip en movimiento

#### Scenario: Movimiento reducido
- **WHEN** el sistema pide reducir el movimiento
- **THEN** el clip aparece parado, con un botón para reproducirlo

#### Scenario: Hoy
- **WHEN** algún ejercicio de la sesión de hoy tiene clip
- **THEN** la imagen grande de Hoy es ese clip

#### Scenario: Clip que no se puede reproducir
- **WHEN** el clip falla al cargar
- **THEN** se ve la ilustración del ejercicio

#### Scenario: Ventana estrecha
- **WHEN** la ventana mide 900 px de ancho y Hoy enseña el clip de press militar
- **THEN** se ve el fotograma completo con el rótulo "Press militar", sobre el color de la zona

### Requirement: Tutorial de YouTube bajo demanda
La ficha y la sesión SHALL ofrecer "Ver tutorial" si el ejercicio tiene un vídeo revisado, con su
título y canal. La app MUST NOT conectarse a YouTube antes de que el usuario lo pulse y MUST
avisar de que se abre contenido de YouTube.

#### Scenario: Antes de pulsar
- **WHEN** el usuario abre una ficha con tutorial
- **THEN** no se hace ninguna petición de red

#### Scenario: Reproducir
- **WHEN** pulsa "Ver tutorial" con conexión
- **THEN** el vídeo se reproduce dentro de la app

#### Scenario: No carga
- **WHEN** el vídeo no se puede reproducir o no hay conexión
- **THEN** ve un mensaje y "Abrir en el navegador", y la ficha sigue funcionando

#### Scenario: Desactivado
- **WHEN** el usuario desactiva los vídeos de internet en Ajustes
- **THEN** no aparece "Ver tutorial" en ninguna pantalla y Rust no entrega ninguna dirección de vídeo

### Requirement: Página puente mínima
El servidor local SHALL escuchar solo en la interfaz de bucle local y responder solo a los tutoriales y documentales
incluidos en la app y a los vídeos de YouTube de una fuente que el usuario ha pedido ver en este arranque. MUST rechazar
cualquier otra ruta, método o cabecera Host. La pantalla MUST pedir el vídeo por su clave, por su id dentro de los
de ese ejercicio o por el número de su fuente, nunca con una dirección.

#### Scenario: Id desconocido
- **WHEN** se pide un vídeo que no está en los catálogos ni se ha pedido ver
- **THEN** responde 404 sin contenido del catálogo

#### Scenario: Host ajeno
- **WHEN** la petición llega con `Host: example.com`
- **THEN** se rechaza

#### Scenario: Documental
- **WHEN** el usuario pulsa ver un documental del catálogo con "Vídeos de internet" encendido
- **THEN** el servidor entrega la página de ese vídeo

#### Scenario: Vídeo de una fuente
- **WHEN** el usuario pulsa ver un vídeo de YouTube que guardó como fuente
- **THEN** el servidor entrega su página, desde el minuto pedido

### Requirement: Metadatos de vídeo en el catálogo
Cada clip SHALL declarar archivo y atribución completa, y cada tutorial, id de 11 caracteres,
título, canal, idioma y fecha de revisión.

#### Scenario: Id mal formado
- **WHEN** un tutorial tiene un id que no es de 11 caracteres válidos
- **THEN** el test del catálogo falla

### Requirement: Clips propios de pliometría
Todos los ejercicios de tipo `plyometric` SHALL tener un clip local animado por el proyecto que recorra el
movimiento completo y escriba en español el nombre de cada fase. Cada clip MUST llevar a "Body OS" como
autor, ocupar 300 KB o menos y poder regenerarse con un script del repositorio.

#### Scenario: Salto vertical
- **WHEN** el usuario abre "Salto vertical" sin conexión
- **THEN** ve el salto en bucle con sus fases, de la preparación a la caída

#### Scenario: Pliometría sin clip
- **WHEN** un ejercicio de pliometría del catálogo no tiene clip
- **THEN** el test del catálogo falla

### Requirement: Vídeo en todos los ejercicios
Todo ejercicio del catálogo SHALL tener un clip local o un tutorial de YouTube comprobado. Los tutoriales MUST seguir las reglas de
«Tutorial de YouTube bajo demanda».

#### Scenario: Ejercicio que no tenía vídeo
- **WHEN** el usuario abre "Curl predicador" con los vídeos de internet encendidos
- **THEN** ve "Ver tutorial" con el título y el canal

#### Scenario: Ejercicio sin vídeo
- **WHEN** un ejercicio del catálogo no tiene clip ni tutorial
- **THEN** el test del catálogo falla

### Requirement: Varios tutoriales por ejercicio
Un ejercicio SHALL poder tener más de un tutorial, y al menos 60 ejercicios del catálogo SHALL tener dos o más. La ficha y la sesión
SHALL dejar elegir cuál ver, con su título y canal. Todos MUST seguir las reglas de «Tutorial de YouTube bajo demanda» y Rust MUST
rechazar un vídeo que no sea de ese ejercicio.

#### Scenario: Elegir el segundo
- **WHEN** el usuario abre "Sentadilla trasera" y pulsa el segundo vídeo
- **THEN** se reproduce ese vídeo dentro de la app

#### Scenario: Un solo vídeo
- **WHEN** el ejercicio tiene un solo tutorial
- **THEN** la ficha es igual que ahora

#### Scenario: Vídeo de otro ejercicio
- **WHEN** se pide para un ejercicio un vídeo que no está en su lista
- **THEN** Rust lo rechaza y no entrega ninguna dirección

#### Scenario: Vídeo repetido
- **WHEN** un ejercicio del catálogo tiene dos veces el mismo vídeo
- **THEN** el test del catálogo falla
