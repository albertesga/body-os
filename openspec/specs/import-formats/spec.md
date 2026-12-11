# import-formats Specification

## Purpose

Leer CSV, JSON, GPX, TCX y FIT de forma robusta y segura (detección por contenido, XML sin entidades, CRC de FIT), cada formato con su adapter.

## Requirements

### Requirement: Adapters de formato extensibles
El sistema SHALL definir una interfaz `FormatAdapter` y registrar CSV, JSON, GPX, TCX y FIT.
Añadir un formato SHALL requerir solo un nuevo adapter y su registro, sin tocar el flujo.

#### Scenario: Detección por contenido
- **WHEN** se abre un archivo con extensión `.txt` cuyo contenido empieza por `<gpx`
- **THEN** se detecta GPX por contenido y se avisa de la extensión

#### Scenario: Formato desconocido
- **WHEN** el contenido no coincide con ningún adapter
- **THEN** el análisis falla con `unsupported_format` sin escribir nada

### Requirement: CSV con mapeo de campos
El sistema SHALL leer CSV UTF-8 (con o sin BOM) detectando delimitador `,` `;` o tabulador, y
SHALL permitir mapear columnas a: instante, tipo de dato, valor y unidad de origen. SHALL
permitir elegir separador decimal y desfase horario para fechas sin zona.

#### Scenario: Mapeo y conversión
- **WHEN** una columna "Weight (lb)" se mapea a `body_mass` con unidad `lb`
- **THEN** el valor normalizado se guarda en kg y el original ("176,4 lb") se conserva

#### Scenario: Coma decimal
- **WHEN** el separador decimal es coma y la celda es `"72,5"`
- **THEN** se lee 72.5

#### Scenario: Fila inválida
- **WHEN** una fila tiene un valor no numérico
- **THEN** se rechaza esa fila con motivo `invalid_value` y el resto continúa

#### Scenario: Codificación no UTF-8
- **WHEN** el archivo no es UTF-8 válido
- **THEN** el análisis falla con un mensaje que lo indica

### Requirement: JSON propio y genérico
El sistema SHALL aceptar el esquema `body-os-import/v1` y un array genérico de objetos mapeable
como CSV. Un `schema` desconocido SHALL rechazarse.

#### Scenario: Esquema v1
- **WHEN** el JSON tiene `"schema":"body-os-import/v1"` con `samples` y `activities`
- **THEN** se importan sin mapeo manual

#### Scenario: Esquema futuro
- **WHEN** `schema` es `body-os-import/v9`
- **THEN** se rechaza con `unsupported_schema_version`

### Requirement: GPX y TCX seguros
El sistema SHALL leer GPX 1.1 y TCX por eventos extrayendo un resumen de actividad (deporte,
inicio, duración, distancia, FC media y máxima, desnivel positivo). SHALL ignorar DOCTYPE y
entidades definidas por el archivo y no resolver recursos externos.

#### Scenario: Entidad externa
- **WHEN** un GPX declara `<!ENTITY x SYSTEM "file:///etc/passwd">` y la usa
- **THEN** el contenido no se lee ni aparece en los datos y el análisis informa de entidad ignorada

#### Scenario: Bomba de entidades
- **WHEN** el archivo define entidades anidadas que se expandirían a gigabytes
- **THEN** no se expanden y el uso de memoria no crece

#### Scenario: Resumen de TCX
- **WHEN** un TCX tiene una vuelta con 5 000 m, 1 500 s y FC media 150
- **THEN** se crea una actividad con esos valores normalizados

### Requirement: FIT validado
El sistema SHALL leer archivos FIT verificando cabecera y CRC y SHALL extraer un resumen de
sesión. Un CRC erróneo SHALL rechazar el archivo.

#### Scenario: CRC erróneo
- **WHEN** se altera un byte del cuerpo de un FIT válido
- **THEN** el archivo se rechaza con `corrupt_file`

#### Scenario: Archivo truncado
- **WHEN** el FIT acaba antes de lo que indica su cabecera
- **THEN** se rechaza sin pánico

### Requirement: Robustez ante entradas hostiles
Los parsers SHALL no entrar en pánico ni consumir memoria no acotada con entradas malformadas.

#### Scenario: Fuzz de humo
- **WHEN** se alimenta cada parser con 1 000 entradas aleatorias o mutadas
- **THEN** todas terminan con resultado o error tipado, sin pánico
