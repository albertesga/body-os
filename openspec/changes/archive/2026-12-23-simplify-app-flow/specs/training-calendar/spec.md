## MODIFIED Requirements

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
