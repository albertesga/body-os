## ADDED Requirements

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

## MODIFIED Requirements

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
