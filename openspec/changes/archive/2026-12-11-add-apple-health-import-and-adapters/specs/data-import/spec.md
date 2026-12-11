## MODIFIED Requirements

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
