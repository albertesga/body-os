# training-calendar Specification

## Purpose

Colocar en un calendario local las sesiones de fuerza y el resto de actividades (deportes,
cardio, movilidad, tests), reprogramarlas y mantener visible el mínimo de dos sesiones de
fuerza por semana.

## Requirements

### Requirement: Patrón semanal y sesiones programadas
El usuario SHALL poder definir un patrón semanal (qué rutina o actividad va cada día). Al
generar el plan, la app SHALL proponer un patrón con Workout A y Workout B en días
disponibles del perfil, separados por al menos un día cuando sea posible (heurística), y
SHALL crear las sesiones de las próximas 12 semanas. Cambiar el patrón MUST actualizar solo
las sesiones futuras pendientes que no se hayan movido a mano.

#### Scenario: Patrón propuesto
- **WHEN** los días disponibles son lunes, miércoles y jueves y se genera el plan
- **THEN** se propone Workout A el lunes y Workout B el miércoles o el jueves

#### Scenario: Sesión movida no se pisa
- **WHEN** el usuario movió la sesión B de una semana al viernes y luego cambia el patrón
- **THEN** esa sesión sigue en viernes

### Requirement: Tipos de entrada del calendario
El calendario SHALL admitir entradas de: fuerza (rutina), pádel y otros deportes, cardio
opcional, movilidad, test programado y día libre marcado. Cada entrada tiene fecha civil
local, título, duración opcional, estado (pendiente, completada, omitida) y nota. Los días
sin entradas SHALL mostrarse como libres.

#### Scenario: Añadir pádel
- **WHEN** el usuario añade pádel el martes 90 minutos
- **THEN** aparece en la vista semanal del martes con su icono de deporte y persiste tras reabrir

### Requirement: Vistas semanal y mensual
La app SHALL ofrecer vista semanal (lunes a domingo) y mensual, navegación entre periodos,
la próxima sesión pendiente destacada, y distinción visible entre completadas, pendientes,
omitidas y días libres. La vista semanal MUST mostrar el contador de sesiones de fuerza de
la semana frente al mínimo de 2.

#### Scenario: Próxima sesión
- **WHEN** hoy es martes y hay Workout B pendiente el jueves
- **THEN** la cabecera muestra "Próxima: Workout B, jueves"

#### Scenario: Contador
- **WHEN** una semana tiene A completada y B pendiente
- **THEN** la vista muestra "Fuerza 2/2" con una completada y una pendiente

### Requirement: Reprogramar
El usuario SHALL poder mover una entrada a otro día arrastrando y soltando, y también con
teclado o con un selector de fecha. Una sesión completada MUST NOT poder moverse, omitirse
ni borrarse sin reabrirla antes, y un día MUST NOT tener más de 10 entradas.

#### Scenario: Arrastrar
- **WHEN** el usuario arrastra Workout B del miércoles al jueves
- **THEN** la sesión queda el jueves y el miércoles se muestra libre

#### Scenario: Sin ratón
- **WHEN** el usuario elige "Mover" en Workout B y selecciona el jueves con el teclado
- **THEN** el resultado es el mismo que al arrastrar

### Requirement: Mínimo de dos sesiones de fuerza
La app SHALL avisar cuando una semana tenga menos de 2 sesiones de fuerza no omitidas.
Borrar, omitir o mover una sesión de fuerza que deje su semana por debajo de 2 MUST pedir
confirmación y ofrecer otro día. La app MUST NOT impedir la decisión del usuario.

#### Scenario: Omitir con confirmación
- **WHEN** el usuario omite Workout A en una semana con solo A y B
- **THEN** se pide confirmación, se ofrece reprogramarla y, si confirma, la semana muestra "Fuerza 1/2" con aviso

#### Scenario: Moverla en lugar de omitirla
- **WHEN** en esa confirmación el usuario elige otro día de la misma semana
- **THEN** la sesión se mueve a ese día, sigue pendiente y la semana mantiene 2/2

### Requirement: Marcar completada sin registro en vivo
El usuario SHALL poder marcar una sesión como completada u omitida con una nota. No se
registran series en este cambio; la sesión completada guarda la versión de rutina vigente.

#### Scenario: Completar
- **WHEN** el usuario marca Workout A de hoy como completada
- **THEN** aparece como completada y cuenta en el contador de la semana
