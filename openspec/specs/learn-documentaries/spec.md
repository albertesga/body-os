# learn-documentaries Specification

## Purpose

Ver documentales y películas que acompañan a los temas, sin usar la red hasta que el usuario lo pide y sin contar
lo visto como aprendido.

## Requirements

### Requirement: Catálogo de documentales
Biblioteca SHALL tener una pestaña con los documentales y películas incluidos, con dominio, duración, idioma, de qué
tratan y su tema. La nota y los votos SHALL mostrarse solo si se conocen, con la fecha en que se consultaron.
Verlo sin conexión MUST NOT fallar.

#### Scenario: Buscar por tema
- **WHEN** filtra por Historia y busca "Roma"
- **THEN** ve los documentales sobre Roma con su duración

### Requirement: Ver y después recordar
Un documental con vídeo gratuito SHALL verse dentro de la app solo al pulsarlo, y una película SHALL abrir su página en
el navegador. La app MUST NOT conectarse antes, y con "Vídeos de internet" apagado MUST NOT ofrecer verlo. Haberlo visto
MUST NOT contar como aprendido: al terminar SHALL ofrecer sus preguntas y estudiar su tema.

#### Scenario: Antes de pulsar
- **WHEN** el usuario abre la pestaña de documentales
- **THEN** no se hace ninguna petición de red

#### Scenario: Después de verlo
- **WHEN** termina de ver "Los neandertales" y pulsa "Ya lo he visto"
- **THEN** ve sus tres preguntas y un botón para estudiar ese tema

#### Scenario: No carga
- **WHEN** el vídeo no se puede reproducir
- **THEN** ve un mensaje y "Abrir en el navegador"

### Requirement: Vídeos de los dominios nuevos
El catálogo SHALL incluir al menos cinco documentales, charlas o clases de Economía, de Ciencia y de Filosofía, cada uno con canal,
idioma, duración y los temas a los que acompaña.

#### Scenario: Documental de un tema nuevo
- **WHEN** el usuario abre un tema de Ciencia que tiene documental
- **THEN** ve su título, canal y duración, y no se conecta a internet hasta que lo pulsa
