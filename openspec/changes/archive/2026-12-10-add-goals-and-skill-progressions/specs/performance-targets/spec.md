## ADDED Requirements

### Requirement: Objetivo por métrica compartido con Objetivos
Un objetivo de rendimiento SHALL apuntar a un destino de `performance-targets` (métrica y
lado, o e1RM de un ejercicio) y usar su objetivo activo como única fuente del target, punto
de partida y fecha. Cambiarlo desde Objetivos MUST ser la misma operación que desde el
Dashboard. Sin objetivo activo, muestra "Sin target activo" y permite fijar uno.

#### Scenario: Mismo target en dos pantallas
- **WHEN** el usuario crea en Objetivos "10 m en 1,80 s" y abre el Dashboard
- **THEN** la tarjeta del 10 m muestra "Objetivo 1,80 s" y es el mismo registro

#### Scenario: Cambiar el target desde el Dashboard
- **WHEN** el usuario cambia en el Dashboard el objetivo del 10 m a 1,75 s
- **THEN** el objetivo de rendimiento muestra 1,75 s y su historial anota el cambio desde 1,80 s

#### Scenario: Ya existe objetivo por métrica
- **WHEN** el usuario crea un objetivo de rendimiento de dead hang y ya había un objetivo activo de 60 s en el Dashboard
- **THEN** el objetivo de rendimiento usa ese target de 60 s sin crear otro

### Requirement: Plantillas de rendimiento
La app SHALL ofrecer plantillas para press banca (test de evaluación o e1RM de
entrenamiento), dominadas, dead hang, 10 m, salto vertical (CMJ), VO2max (laboratorio o
reloj, sin mezclar) y prensión, que MUST pedir el lado.

#### Scenario: Prensión con lado
- **WHEN** el usuario elige la plantilla de prensión
- **THEN** la app pide izquierda o derecha antes de fijar el target
