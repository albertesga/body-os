# data-import Specification

## Purpose

Importar archivos de otras apps y dispositivos paso a paso (elegir, analizar, previsualizar, mapear, duplicados, confirmar) sin guardar nada antes de confirmar, con límites de tamaño, cancelación y sin red.

## Requirements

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
SHALL rechazar los que superen los límites: archivo 2 GiB, CSV 256 MiB, JSON 32 MiB, FIT
16 MiB, GPX/TCX 256 MiB, 100 millones de registros (el export de Apple Health puede tener decenas de millones; el zip descomprimido se limita a 4 GiB), profundidad XML 64, texto de campo 1 000
caracteres.

#### Scenario: Archivo demasiado grande
- **WHEN** el archivo supera el límite de su formato
- **THEN** el análisis se rechaza con un error que indica el límite, sin leer más

#### Scenario: Memoria acotada
- **WHEN** se analiza un CSV de 1 millón de filas de datos densos (pasos, FC)
- **THEN** se pliegan en agregados diarios y las filas que se guardarían quedan acotadas (máximo 500 000; si se superan, se rechaza con un error que lo indica), sin crecer con el número de registros leídos

### Requirement: Confirmación atómica de lo analizado
El sistema SHALL calcular el hash SHA-256 durante el análisis, mantener en memoria (un solo
archivo a la vez, 30 min) exactamente lo analizado y SHALL insertar eso y nada más al
confirmar, en una sola transacción. No se vuelve a leer el archivo al confirmar, de modo que
lo guardado es siempre lo que el usuario vio en la vista previa.

#### Scenario: Importación caducada o cancelada
- **WHEN** el token caducó, se canceló o ya se confirmó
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
