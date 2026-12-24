## MODIFIED Requirements

### Requirement: Página puente mínima
El servidor local SHALL escuchar solo en la interfaz de bucle local y responder solo a los tutoriales y documentales
incluidos en la app y a los vídeos de YouTube de una fuente que el usuario ha pedido ver en este arranque. MUST rechazar
cualquier otra ruta, método o cabecera Host. La pantalla MUST pedir el vídeo por su clave o el número de su fuente, nunca
con una dirección.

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
