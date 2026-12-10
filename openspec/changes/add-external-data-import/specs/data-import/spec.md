## ADDED Requirements

### Requirement: Flujo de importación en siete pasos
El sistema SHALL guiar la importación por seleccionar, analizar, previsualizar, mapear,
comprobar duplicados, confirmar y mostrar resultado. No SHALL escribir ningún dato
importado antes de la confirmación.

#### Scenario: Previsualización sin escritura
- **WHEN** el usuario selecciona un archivo y llega a la previsualización
- **THEN** se muestran formato, conteos por tipo de dato, rango de fechas y 20 filas
- **AND** las tablas `import_batch` e `imported_*` siguen sin cambios

#### Scenario: Resultado tras confirmar
- **WHEN** el usuario confirma
- **THEN** se muestran filas importadas, duplicados omitidos, conflictos y rechazadas por motivo

### Requirement: El archivo lo elige Rust
El sistema SHALL abrir el diálogo de selección desde Rust y conservar la ruta solo en memoria
del proceso. La WebView SHALL enviar únicamente un token de importación, nunca rutas.

#### Scenario: Token desconocido
- **WHEN** se invoca `confirm_import` con un token inexistente o caducado
- **THEN** devuelve un error tipado `stale` y no se escribe nada

#### Scenario: Cancelar el diálogo
- **WHEN** el usuario cierra el diálogo sin elegir archivo
- **THEN** no se crea ninguna importación y no hay error

### Requirement: Lectura por streaming con límites
El sistema SHALL leer los archivos sin cargarlos enteros en memoria (salvo JSON, limitado) y
SHALL rechazar los que superen los límites: archivo 2 GiB, CSV 256 MiB, JSON 64 MiB, FIT
64 MiB, GPX/TCX 256 MiB, 20 millones de registros, profundidad XML 64, texto de campo 1 000
caracteres.

#### Scenario: Archivo demasiado grande
- **WHEN** el archivo supera el límite de su formato
- **THEN** el análisis se rechaza con un error que indica el límite, sin leer más

#### Scenario: Memoria constante
- **WHEN** se analiza un CSV de 5 millones de filas
- **THEN** la memoria usada no crece con el número de filas (test con contador de registros en el sink)

### Requirement: Confirmación atómica y verificada
El sistema SHALL volver a calcular el hash SHA-256 del archivo al confirmar y SHALL abortar si
difiere del analizado. La escritura SHALL ocurrir en una sola transacción.

#### Scenario: Archivo modificado entre análisis y confirmación
- **WHEN** el archivo cambia tras el análisis
- **THEN** la confirmación falla con `stale` y no se inserta nada

#### Scenario: Fallo a mitad
- **WHEN** ocurre un error al escribir la fila 1 000
- **THEN** se revierte la transacción y la base queda igual que antes

### Requirement: Cancelación
El sistema SHALL permitir cancelar una lectura en curso y descartar la importación staged.

#### Scenario: Cancelar durante el análisis
- **WHEN** el usuario cancela mientras se analiza un archivo grande
- **THEN** la lectura se detiene, se libera el token y no se escribe nada

### Requirement: Sin red
El sistema SHALL funcionar offline: ni el análisis ni la importación abren conexiones de red.

#### Scenario: Sin dependencias de red
- **WHEN** se inspeccionan las dependencias de `crates/import`
- **THEN** no incluyen cliente HTTP, TLS ni sockets (test que lee `cargo metadata`)
