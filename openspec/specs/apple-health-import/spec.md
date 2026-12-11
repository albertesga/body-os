# apple-health-import Specification

## Purpose

Importar la exportación de Apple Health (export.zip o export.xml) como archivo, sin extraer a disco, con límites y sin red.

## Requirements

### Requirement: Importar la exportación de Apple Health
El sistema SHALL importar `export.zip` o `export.xml` de Apple Health reconociéndolo por
contenido (zip con una entrada XML cuya raíz es `HealthData`, o XML con esa raíz), sin
depender del nombre de la entrada ni del idioma, sin extraer nada a disco y sin usar nombres
de entrada como rutas.

#### Scenario: Zip con export.xml
- **WHEN** el usuario elige un `export.zip` con `apple_health_export/export.xml`
- **THEN** el análisis detecta el adapter `apple_health_export` y muestra tipos, conteos, periodo y vista previa

#### Scenario: Nombre de entrada distinto
- **WHEN** la entrada XML tiene otro nombre (por ejemplo, traducido) y raíz `HealthData`
- **THEN** se importa igual; `export_cda.xml` se ignora

#### Scenario: Zip sin datos de Salud
- **WHEN** el zip no contiene ninguna entrada XML con raíz `HealthData`
- **THEN** se rechaza con `unsupported_format` sin leer más

### Requirement: Tipos de Apple Health admitidos
El sistema SHALL convertir `RestingHeartRate`, `VO2Max`, `HeartRateVariabilitySDNN` (método
`sdnn`), `BodyMass`, `HeartRate`, `StepCount`, `DistanceWalkingRunning`, `ActiveEnergyBurned`,
`AppleExerciseTime` y `Workout`, con el original y el valor SI. Los datos densos SHALL
guardarse como agregados diarios por fuente (`sourceName`); iPhone y Apple Watch SHALL no
sumarse. Los tipos desconocidos SHALL ignorarse y contarse sin error.

#### Scenario: Pasos de dos dispositivos
- **WHEN** el mismo día hay pasos del iPhone y del Apple Watch
- **THEN** se guardan dos agregados diarios, uno por fuente, sin sumarlos

#### Scenario: Tipo desconocido
- **WHEN** el archivo contiene registros de un tipo que Body OS no importa
- **THEN** no se importan, no hay error y el análisis informa de cuántos se ignoraron

#### Scenario: Unidad desconocida
- **WHEN** un registro admitido trae una unidad fuera de la lista blanca
- **THEN** ese registro se rechaza y se cuenta por motivo

### Requirement: Zip seguro y acotado
El sistema SHALL contar los bytes realmente descomprimidos (sin fiarse del tamaño declarado)
y rechazar el archivo al superar 4 GiB descomprimidos, 100 millones de registros relevantes o
500 000 filas a guardar; SHALL aplicar a su XML la misma protección que a GPX/TCX (sin
entidades definidas por el archivo, profundidad ≤ 64, nodo ≤ 1 MiB) y SHALL poder cancelarse.

#### Scenario: Bomba de descompresión
- **WHEN** una entrada declara un tamaño pequeño pero se descomprime por encima del límite
- **THEN** el análisis se rechaza con `too_large` indicando el límite, sin acumular memoria

#### Scenario: Entidad XML definida por el archivo
- **WHEN** el XML declara una entidad
- **THEN** no se expande y se avisa de que se ha ignorado

#### Scenario: Cancelar un export grande
- **WHEN** el usuario cancela durante el análisis de un export de varios cientos de MB
- **THEN** la lectura se detiene y no se escribe nada
