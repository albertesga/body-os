# learn-goals Specification

## Purpose

Metas de estudio que se miden con lo que el usuario hace, sin castigo si se pasa la fecha, y sugerencias explicadas.

## Requirements

### Requirement: Metas
Avance SHALL permitir metas que se miden con lo que el usuario hace: tarjetas creadas o recordadas, prácticas con éxito o
comprobaciones propias. SHALL ofrecer ideas para añadir con una pulsación y decir de dónde sale cada número.

#### Scenario: Con una pulsación
- **WHEN** añade una meta propuesta de Inglés
- **THEN** aparece en marcha con su avance y se puede deshacer

#### Scenario: Recordar no es usar
- **WHEN** la meta es usar 20 expresiones y solo las recuerda
- **THEN** la meta no avanza

### Requirement: Fechas sin castigo
Una meta MAY tener fecha. Al pasar SHALL decirse sin penalizar y poder moverla, pausar la meta o dejarla.

#### Scenario: Fecha pasada
- **WHEN** la fecha pasa sin llegar
- **THEN** la meta sigue y ofrece otra fecha

### Requirement: Sugerencias explicadas
Avance SHALL proponer como mucho unas pocas acciones que salen de reglas sobre datos reales, con su porqué y un botón para
hacerlas. SHALL poder posponerse o descartarse.

#### Scenario: Por qué
- **WHEN** ve una sugerencia
- **THEN** lee el dato que la causa

#### Scenario: Descartar
- **WHEN** la descarta
- **THEN** no vuelve mientras el dato no cambie

### Requirement: Objetivos de los dominios nuevos
Economía, Ciencia y Filosofía SHALL tener al menos tres plantillas de objetivo cada una. Ninguna MUST crearse sin que el usuario la
elija.

#### Scenario: Objetivo de Economía
- **WHEN** el usuario elige la plantilla "Recordar 40 ideas de economía"
- **THEN** el objetivo cuenta las tarjetas recordadas de ese dominio

### Requirement: Objetivos de Producción musical
Producción musical SHALL tener al menos tres plantillas de objetivo, una de ellas terminar ocho canciones. Ninguna MUST crearse sin que
el usuario la elija.

#### Scenario: Ocho canciones
- **WHEN** el usuario elige la plantilla "Terminar 8 canciones"
- **THEN** el objetivo avanza cuando él marca cada canción terminada
