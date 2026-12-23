## MODIFIED Requirements

### Requirement: Visualización solo por id
La WebView SHALL mostrar los medios con un protocolo propio de solo lectura que sirve archivos
registrados, por id numérico y con un código aleatorio nuevo en cada arranque que solo conoce la
app, con su tipo MIME y rangos para vídeo. Sin ese código, o con otra ruta, MUST responder 404
sin leer fuera de la carpeta de medios. El mismo protocolo sirve los clips incluidos en la app,
que son públicos. La CSP MUST permitirlo solo en `img-src` y `media-src`.

#### Scenario: Petición con ruta
- **WHEN** la WebView pide `bodyos-media://localhost/../../etc/passwd`
- **THEN** la respuesta es 404 y no se abre ningún archivo

#### Scenario: Vídeo con rango
- **WHEN** el reproductor pide el rango de bytes 0–1023 de un vídeo adjunto
- **THEN** la respuesta es 206 con esos 1024 bytes y el tipo `video/mp4` o `video/quicktime`

#### Scenario: Petición sin el código del arranque
- **WHEN** una página dentro de un marco, como el reproductor de tutoriales, pide `bodyos-media://localhost/1`
- **THEN** la respuesta es 404, exista o no ese medio
