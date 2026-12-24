# goal-media Specification

## Purpose

Fotos y vídeos de un intento guardados solo en local, elegidos con el diálogo nativo,
validados por contenido y mostrados a la WebView sin exponer rutas del sistema.

## Requirements

### Requirement: Adjuntar foto o vídeo
El usuario SHALL poder adjuntar a un intento hasta 5 archivos de foto (JPEG, PNG o HEIC) o
vídeo (MP4 o MOV) elegidos en el diálogo nativo de archivos. La ruta elegida MUST NOT llegar
a la WebView ni venir de ella: el diálogo lo abre el núcleo. El tipo MUST decidirse por el
contenido del archivo (firma), no por la extensión ni por lo que diga la WebView. Límites de
producto: foto ≤25 MB, vídeo ≤500 MB.

#### Scenario: Adjuntar un vídeo
- **WHEN** el usuario elige `intento.mov` de 80 MB con contenido QuickTime válido
- **THEN** el vídeo queda adjunto al intento y se puede reproducir en la ficha

#### Scenario: Extensión engañosa
- **WHEN** el usuario elige `foto.jpg` cuyo contenido es un ejecutable
- **THEN** la app rechaza el archivo con "Formato no admitido" y no copia nada

#### Scenario: Demasiado grande
- **WHEN** el usuario elige un vídeo de 700 MB
- **THEN** la app lo rechaza indicando el límite de 500 MB y no queda ningún archivo parcial

#### Scenario: Diálogo cancelado
- **WHEN** el usuario cierra el diálogo sin elegir
- **THEN** no cambia nada y no se muestra error

### Requirement: Almacenamiento local y privado
Los medios SHALL copiarse a una carpeta propia dentro de los datos de la app con un nombre
aleatorio y la extensión del tipo detectado; el nombre original MUST NOT guardarse. Nunca
salen del dispositivo. Al adjuntar, la app SHALL avisar de que el archivo se guarda tal cual
y puede contener metadatos como la ubicación.

#### Scenario: Nombre del archivo guardado
- **WHEN** se adjunta `Mi handstand Barcelona.jpg`
- **THEN** el archivo guardado tiene un nombre aleatorio `.jpg` y la base de datos no contiene "Barcelona"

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

### Requirement: Borrar medios
El usuario SHALL poder quitar un medio de un intento con confirmación, lo que borra el archivo
y su registro. Si el archivo ya no existe en disco, la ficha MUST mostrar "Archivo no
disponible" y permitir quitar el registro.

#### Scenario: Archivo perdido
- **WHEN** el archivo de un vídeo adjunto se ha borrado fuera de la app
- **THEN** la ficha muestra "Archivo no disponible" con la opción de quitarlo
