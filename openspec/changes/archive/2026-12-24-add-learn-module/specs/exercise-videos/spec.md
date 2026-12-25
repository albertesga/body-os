## MODIFIED Requirements

### Requirement: Página puente mínima
El servidor local SHALL escuchar solo en la interfaz de bucle local y responder solo a vídeos incluidos en la app: los
tutoriales del catálogo de ejercicios y los documentales del catálogo de Aprender. MUST rechazar cualquier otra ruta,
método o cabecera Host. La pantalla MUST pedir el vídeo por la clave de su catálogo, nunca con una dirección.

#### Scenario: Id desconocido
- **WHEN** se pide un vídeo que no está en ninguno de los dos catálogos
- **THEN** responde 404 sin contenido del catálogo

#### Scenario: Host ajeno
- **WHEN** la petición llega con `Host: example.com`
- **THEN** se rechaza

#### Scenario: Documental
- **WHEN** el usuario pulsa ver un documental del catálogo con "Vídeos de internet" encendido
- **THEN** el servidor entrega la página de ese vídeo
