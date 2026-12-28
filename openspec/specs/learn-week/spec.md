# learn-week Specification

## Purpose

Planificar las sesiones de estudio en la misma Semana que los entrenos, las comidas y las islas.

## Requirements

### Requirement: Estudio en la semana
Las sesiones de estudio planificadas SHALL verse en Semana a su hora con el color de Aprender, su dominio y su
duración. Las que no tienen hora SHALL esperar en "Por colocar". Al crear una isla de Aprender, el usuario SHALL poder
elegir qué va a estudiar; si no elige nada, SHALL ser una isla normal.

#### Scenario: Reservar estudio
- **WHEN** crea en el martes a las 19:00 una isla de Aprender de 20 minutos con Inglés
- **THEN** se ve "Inglés" a esa hora y aparece en Hoy el martes

#### Scenario: Entrada de Learn OS sin hora
- **WHEN** los datos copiados tienen "Vídeo de Roma" el miércoles, sin hora
- **THEN** está en "Por colocar" y se le puede dar hora

### Requirement: Mover, quitar y empezar
Una sesión pendiente SHALL moverse y alargarse como una isla, entre 5 minutos y el máximo por sesión del perfil,
quitarse con deshacer y empezarse desde la semana. Una hecha MUST NOT moverse. Terminar una sesión guiada SHALL dar por
hecha la que se empezó o, si se empezó desde Hoy o Camino, la pendiente de ese día y ese dominio.

#### Scenario: Empezar desde la semana
- **WHEN** pulsa "Estudiar" en la sesión de Historia de hoy y la termina
- **THEN** queda marcada como hecha

#### Scenario: No se hizo
- **WHEN** pasa el día sin hacerla
- **THEN** sigue visible en su día, sin avisos de retraso, y se puede mover

### Requirement: Repartir el estudio
Un botón SHALL proponer las sesiones que faltan de la semana según los días, los minutos y la prioridad del perfil, en
huecos libres y sin usar momentos pasados. La propuesta MUST verse antes de guardar, poder quitarse por partes y
deshacerse. Con los mismos datos MUST ser la misma.

#### Scenario: Semana con huecos
- **WHEN** el perfil dice 15 minutos de lunes a viernes y no hay estudio planificado
- **THEN** propone una sesión por día desde hoy hasta el viernes, sin pisar comidas, entrenos ni islas

#### Scenario: Día lleno
- **WHEN** el jueves no tiene hueco
- **THEN** la propuesta lo dice y no lo fuerza

### Requirement: Talleres en la semana
Una sesión de Producción musical SHALL poder ponerse en la Semana con 60 minutos, aunque el máximo por sesión del perfil sea menor. Al empezarla
SHALL abrir la siguiente del camino y al terminarla SHALL quedar hecha. "Repartir el estudio" MUST NOT proponerlas.

#### Scenario: Empezar desde la semana
- **WHEN** pulsa "Empezar" en la sesión de hoy y termina la práctica
- **THEN** la sesión de la Semana queda hecha y Camino pasa a la siguiente

#### Scenario: Máximo de 45 minutos
- **WHEN** el perfil limita las sesiones a 45 minutos y añade una de Producción musical
- **THEN** se guarda con 60 minutos

#### Scenario: Repasar sus tarjetas
- **WHEN** repasa tarjetas de Producción musical el día que tiene una sesión puesta
- **THEN** la sesión de la Semana sigue pendiente

#### Scenario: Un taller y el estudio corto
- **WHEN** ha hecho un taller de una hora hoy
- **THEN** los minutos de estudio de su perfil no cambian y hoy le sigue tocando lo suyo
