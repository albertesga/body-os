# imported-data Specification

## Purpose

Guardar los datos importados aparte de los manuales, con valor original y normalizado, procedencia por lote, sin sobrescribir nunca y con borrado por lote.

## Requirements

### Requirement: Almacenamiento separado del dato manual
El sistema SHALL guardar lo importado únicamente en tablas `import_batch`, `imported_sample`,
`imported_daily` e `imported_activity`. Ninguna importación SHALL insertar, modificar o
borrar filas de `assessment_*`, `workout_*` ni otras tablas manuales.

#### Scenario: Aislamiento
- **WHEN** se importa un lote con peso, FC en reposo y una actividad
- **THEN** el recuento de filas de todas las tablas no importadas es idéntico antes y después

### Requirement: Dato original y normalizado
Cada fila SHALL guardar el valor y unidad originales como texto y el valor normalizado en SI
(kg, m, s, kJ, bpm, ml/kg/min, ms).

#### Scenario: Conservación del original
- **WHEN** se importa `10 mi`
- **THEN** la fila guarda `10` y `mi` como original y `16093.44` m como normalizado

### Requirement: Procedencia
Cada lote SHALL registrar adaptador, formato, nombre base del archivo, SHA-256, tamaño,
instante de importación (UTC), tipos consentidos, mapeo usado y conteos. Cada fila SHALL
referenciar su lote y la fuente declarada (`source_name`).

#### Scenario: Consultar procedencia
- **WHEN** el usuario abre un dato importado
- **THEN** ve el lote, el archivo (solo nombre), la fecha y la fuente

### Requirement: Duplicados sin sobrescribir
El sistema SHALL calcular una clave natural (`natural_key`, SHA-256 de tipo, instante o día, origen; sin el valor) por fila, omitir duplicados exactos y conservar el valor
existente ante conflictos, informándolos. Nunca SHALL usar `REPLACE` ni `UPDATE` sobre filas
importadas.

#### Scenario: Reimportar el mismo archivo
- **WHEN** se importa dos veces el mismo archivo
- **THEN** la segunda vez todas las filas se cuentan como duplicadas y el total no cambia

#### Scenario: Conflicto
- **WHEN** existe un valor para `(resting_heart_rate, 2026-03-01, Watch)` y el nuevo archivo trae otro valor
- **THEN** se conserva el existente y el resultado lista el conflicto

#### Scenario: Posible duplicado entre fuentes
- **WHEN** una actividad nueva empieza ±120 s y dura ±5 % respecto de otra de otra fuente
- **THEN** se marca "posible duplicado", se omite por defecto y el usuario puede incluirla

### Requirement: Agregados diarios para datos densos
FC continua, pasos, distancia, energía activa y tiempo de ejercicio SHALL guardarse como
agregado por día local y fuente (suma; FC: mínimo, media simple, máximo y n). Las fuentes
distintas SHALL no sumarse entre sí.

#### Scenario: Dos fuentes
- **WHEN** iPhone y Watch registran pasos el mismo día
- **THEN** se guardan dos agregados separados

### Requirement: Borrado de lotes
El usuario SHALL poder borrar un lote completo tras confirmarlo. El borrado SHALL eliminar sus
filas y dejar en `import_batch` solo la constancia (fecha de borrado y contadores). Las filas
importadas SHALL no poder borrarse de otra forma.

#### Scenario: Borrar lote
- **WHEN** el usuario borra un lote
- **THEN** sus filas desaparecen, el lote queda marcado como borrado y los datos manuales no cambian

#### Scenario: Borrado directo rechazado
- **WHEN** se ejecuta `DELETE FROM imported_sample` fuera del borrado de lote
- **THEN** la base lo rechaza

#### Scenario: Reimportar tras borrar
- **WHEN** se borra un lote y se importa de nuevo el mismo archivo
- **THEN** se importa como nuevo

### Requirement: Migración aditiva
La migración `0010_imports.sql` SHALL ser aditiva y conservar los datos de la versión 9.

#### Scenario: Actualizar desde la versión 9
- **WHEN** una base v9 con datos se abre con esta versión
- **THEN** pasa a v10 y todos los datos previos siguen intactos

### Requirement: Sueño importado por noche
El sistema SHALL guardar el sueño importado en la tabla `imported_sleep` (una fila por noche
y fuente, con original en segundos y lote), con clave natural única, sin `UPDATE` y con borrado
solo por lote, igual que el resto de datos importados. Ninguna importación SHALL tocar tablas
manuales.

#### Scenario: Reimportar el mismo export
- **WHEN** se importa dos veces el mismo `export.zip` con sueño
- **THEN** la segunda vez todas las noches se cuentan como duplicadas y el total no cambia

#### Scenario: Borrar el lote
- **WHEN** se borra un lote con sueño
- **THEN** desaparecen sus noches, queda el registro del lote marcado como borrado y las tablas manuales no cambian

#### Scenario: Migración desde la versión 10
- **WHEN** se abre una base en la versión 10 con datos importados
- **THEN** se crea `imported_sleep` y los datos existentes no cambian
