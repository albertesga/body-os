# training-calendar Specification

## Purpose

Colocar en un calendario local las sesiones de fuerza y el resto de actividades (deportes,
cardio, movilidad, tests), reprogramarlas y mantener visible el mínimo de dos sesiones de
fuerza por semana.

## Requirements

### Requirement: Patrón semanal y sesiones programadas
El usuario SHALL poder definir un patrón semanal (qué rutina o actividad va cada día). Al
generar el plan, la app SHALL proponer un patrón que alterna Workout A y Workout B en días
disponibles del perfil: tres días (A, B, A) si caben con al menos uno libre entre cada dos, y
si no, dos días lo más separados posible (heurística). SHALL crear las sesiones de las próximas
12 semanas. Cambiar el patrón MUST actualizar solo las sesiones futuras pendientes que no se
hayan movido a mano.

#### Scenario: Patrón propuesto
- **WHEN** los días disponibles son lunes, miércoles y jueves y se genera el plan
- **THEN** se propone Workout A el lunes y Workout B el miércoles o el jueves

#### Scenario: Tres días separados
- **WHEN** los días disponibles son lunes, miércoles y viernes y se genera el plan
- **THEN** se propone Workout A el lunes, Workout B el miércoles y Workout A el viernes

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
- **THEN** aparece en la vista semanal del martes con su tipo escrito y persiste tras reabrir

### Requirement: Vistas semanal y mensual
La app SHALL ofrecer vista semanal (lunes a domingo) y mensual, navegación entre periodos,
la próxima sesión pendiente destacada, y distinción visible entre completadas, pendientes,
omitidas y días libres. La vista semanal MUST mostrar cuántas sesiones de fuerza tiene la
semana y cuántas están hechas, y avisar cuando no llegue al mínimo de 2.

#### Scenario: Próxima sesión
- **WHEN** hoy es martes y hay Workout B pendiente el jueves
- **THEN** la cabecera muestra "La próxima es la sesión B" con el día

#### Scenario: Contador
- **WHEN** una semana tiene A completada y B pendiente
- **THEN** la vista muestra "2 sesiones de fuerza, 1 hecha"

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
- **THEN** se pide confirmación, se ofrece reprogramarla y, si confirma, la semana muestra "1 sesión de fuerza" y que está por debajo del mínimo recomendado de 2

#### Scenario: Moverla en lugar de omitirla
- **WHEN** en esa confirmación el usuario elige otro día de la misma semana
- **THEN** la sesión se mueve a ese día, sigue pendiente y la semana mantiene 2 sesiones sin aviso

### Requirement: Completar sesiones de fuerza
Una sesión de fuerza SHALL completarse al finalizar su entrenamiento registrado (ver
`workout-logging`), guardando la versión de rutina usada. El usuario SHALL poder seguir
marcándola completada u omitida con una nota sin registrar series, y entonces guarda la
versión vigente. Una entrada con un entrenamiento cancelado sigue pendiente y SHALL mostrar
"registro parcial".

#### Scenario: Completar sin registro
- **WHEN** el usuario marca Workout A de hoy como completada sin empezar el entrenamiento
- **THEN** aparece como completada, cuenta en el contador de la semana y no tiene series

#### Scenario: Completada con registro
- **WHEN** el usuario finaliza el entrenamiento de Workout A de hoy
- **THEN** la entrada aparece completada con enlace al registro y la opción "Reabrir" no está disponible

#### Scenario: Cancelada
- **WHEN** el usuario cancela el entrenamiento de Workout B tras 4 series
- **THEN** la entrada sigue pendiente con la marca "registro parcial" y cuenta como pendiente en el contador

### Requirement: Entradas con registro protegidas
Una entrada con un entrenamiento en curso o finalizado MUST NOT poder reabrirse, moverse,
omitirse ni completarse a mano (solo editar su nota). Una entrada con cualquier registro,
también cancelado, MUST NOT poder borrarse. Las entradas sin registro siguen las reglas de
"Reprogramar".

#### Scenario: Borrar con registro
- **WHEN** el usuario intenta borrar Workout A completada con registro
- **THEN** se rechaza con "Esta sesión tiene un registro y no se puede borrar." y la entrada se conserva

### Requirement: Hora de una sesión
Una entrada del calendario SHALL poder tener hora a través de su isla de la semana, y Plan SHALL
mostrarla. Mover la entrada o su isla a otro día MUST mover las dos a la vez con las reglas de
"Reprogramar", "Mínimo de dos sesiones de fuerza" y "Entradas con registro protegidas". Borrar la
entrada MUST quitar su isla.

#### Scenario: Mover desde Plan
- **WHEN** "Workout B" tiene isla el jueves a las 18:00 y el usuario la mueve al viernes en Plan
- **THEN** su isla queda el viernes a las 18:00

#### Scenario: Mover desde Semana con aviso
- **WHEN** el usuario cambia el día de la isla de "Workout B" a la semana siguiente y la actual se quedaría con una sesión de fuerza
- **THEN** se pide la misma confirmación que en Plan y, si se cancela, ni la isla ni la sesión cambian

#### Scenario: Con registro
- **WHEN** el usuario intenta mover la isla de una sesión con registro
- **THEN** se rechaza con el mismo mensaje que en Plan

#### Scenario: Cambiar los días fijos
- **WHEN** el usuario guarda otros días fijos y una sesión sigue el mismo día
- **THEN** conserva la hora que tenía
